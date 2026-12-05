//! 任务与事件循环 —— 对应 CPython 的 `asyncio`（`Lib/asyncio/base_events.py`、
//! `Modules/selectmodule.c` 里的 `select`）。
//!
//! 与「把协程一路驱动到结束」的朴素做法相比，这里有两件事是新的：
//!
//! 1. **任务有自己的一份帧栈**。`等待` 遇到「还没完成的未来」时，整个任务
//!    就地挂起（帧留在 `Task.frames` 里），控制权回到循环；未来就绪后再搬回
//!    虚拟机继续跑。因此 `等待` 不再阻塞别人。
//! 2. **定时器与就绪队列**。`睡眠(秒)` 产生一个带截止时刻的未来，循环在没有
//!    任务可跑时睡到最近的截止时刻，而不是忙等。
//!
//! 尚未做的是 socket 就绪队列（`select`）：`src/网络.y` 那种非阻塞 I/O
//! 要等下一轮，机制已经就位 —— 加一种 `PendingOp` 并在 `step` 里
//! 用 `select` 等待即可。

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::error::RuntimeError;
use crate::value::Value;
use crate::vm::{Frame, Vm};

/// 还没完成的操作。
pub enum PendingOp {
    /// 睡到这个时刻。
    Sleep(Instant),
    /// 等用户代码调 `完成(未来, 值)`。也可能永远没人完成它 ——
    /// 循环停下来时就是靠它判断死锁的。
    Manual,
}

/// 未来对象的状态。
pub enum FutureState {
    /// 还没完成。
    Pending(PendingOp),
    /// 已经完成，带着结果值。
    Ready(Value),
}

/// 一个未来对象（可以被多个任务等待）。
pub struct Future {
    pub state: FutureState,
    /// 正在等它的任务编号。
    pub waiters: Vec<u64>,
}

impl Future {
    pub fn pending(op: PendingOp) -> Rc<RefCell<Future>> {
        Rc::new(RefCell::new(Future {
            state: FutureState::Pending(op),
            waiters: Vec::new(),
        }))
    }

    pub fn ready(v: Value) -> Rc<RefCell<Future>> {
        Rc::new(RefCell::new(Future {
            state: FutureState::Ready(v),
            waiters: Vec::new(),
        }))
    }

    pub fn is_pending(&self) -> bool {
        matches!(self.state, FutureState::Pending(_))
    }

    pub fn result(&self) -> Option<Value> {
        match &self.state {
            FutureState::Ready(v) => Some(v.clone()),
            FutureState::Pending(_) => None,
        }
    }

    /// 完成它（已经完成就忽略），并交回等待者名单。
    pub fn complete(&mut self, v: Value) -> Vec<u64> {
        if !self.is_pending() {
            return Vec::new();
        }
        self.state = FutureState::Ready(v);
        std::mem::take(&mut self.waiters)
    }
}

/// 一个任务：一段可以挂起的执行，外加它自己的帧栈。
pub struct Task {
    pub id: u64,
    pub name: String,
    /// 这个任务自己的帧栈（挂起时存在这里）。
    pub frames: Vec<Frame>,
    /// 正在等的未来。
    pub waiting: Option<Rc<RefCell<Future>>>,
    pub done: bool,
    /// 跑完时的结果。
    pub result: Option<Value>,
    /// 交给 `创建任务` 调用者的「把手」：任务结束时被完成。
    pub handle: Rc<RefCell<Future>>,
}

/// 事件循环。
pub struct EventLoop {
    next_id: u64,
    ready: VecDeque<u64>,
    tasks: HashMap<u64, Rc<RefCell<Task>>>,
    timers: Vec<(Instant, Rc<RefCell<Future>>)>,
    /// 已经跑了多少轮（供测试与调试观察）。
    pub steps: usize,
    /// 一轮最多跑多少步，防止「任务自己死循环」把进程挂死。
    pub step_limit: usize,
}

impl Default for EventLoop {
    fn default() -> Self {
        EventLoop::new()
    }
}

impl EventLoop {
    pub fn new() -> EventLoop {
        EventLoop {
            next_id: 1,
            ready: VecDeque::new(),
            tasks: HashMap::new(),
            timers: Vec::new(),
            steps: 0,
            step_limit: 5_000_000,
        }
    }

    /// 登记一个定时器未来。
    pub fn add_timer(&mut self, deadline: Instant, f: Rc<RefCell<Future>>) {
        self.timers.push((deadline, f));
    }

    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    /// 把协程包成任务并放进就绪队列。
    pub fn submit(
        &mut self,
        coro: &Rc<RefCell<crate::vm::Generator>>,
    ) -> Result<Rc<RefCell<Future>>, RuntimeError> {
        let handle = Future::pending(PendingOp::Manual);
        self.adopt(coro, handle.clone())?;
        Ok(handle)
    }

    /// 同上，但用调用者给的「把手」（任务跑完时完成它）。
    pub fn adopt(
        &mut self,
        coro: &Rc<RefCell<crate::vm::Generator>>,
        handle: Rc<RefCell<Future>>,
    ) -> Result<(), RuntimeError> {
        let frame = {
            let mut b = coro.borrow_mut();
            if b.done {
                // 已经跑完了：把手就是它的结果。
                let v = b.return_value.clone().unwrap_or(Value::None);
                drop(b);
                let waiters = handle.borrow_mut().complete(v);
                self.wake(waiters);
                return Ok(());
            }
            match b.frame.take() {
                Some(mut f) => {
                    // 任务的根帧不是「生成器帧」：它返回时要把返回值交出去，
                    // 而不是当成迭代结束。
                    f.generator = false;
                    f
                }
                None => {
                    return Err(RuntimeError::new(
                        "RuntimeError",
                        "这个协程已经在运行了，不能重复提交",
                    ))
                }
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        let name = frame.name.clone();
        if handle.borrow().is_pending() {
            // 交进来的把手还没完成，任务结束后由 loop 完成它。
        }
        self.tasks.insert(
            id,
            Rc::new(RefCell::new(Task {
                id,
                name,
                frames: vec![frame],
                waiting: None,
                done: false,
                result: None,
                handle: handle.clone(),
            })),
        );
        self.ready.push_back(id);
        Ok(())
    }

    /// 未来完成：把它名下的任务放回就绪队列。
    pub fn wake(&mut self, waiters: Vec<u64>) {
        for id in waiters {
            self.ready.push_back(id);
        }
    }

    /// 走一步。返回 `false` 表示既没有可跑的任务，也没有还没到点的定时器。
    fn step(&mut self, vm: &mut Vm) -> Result<bool, RuntimeError> {
        self.steps += 1;
        if self.steps > self.step_limit {
            return Err(RuntimeError::new(
                "RuntimeError",
                "事件循环空转超过上限（可能有任务在死循环）",
            ));
        }

        // 0. 任务运行期间用 `创建任务` / `睡眠` / `完成` 登记的东西，先收进来。
        if !vm.pending_wake.is_empty() {
            let ids: Vec<u64> = vm.pending_wake.drain(..).collect();
            for id in ids {
                self.ready.push_back(id);
            }
            return Ok(true);
        }
        if !vm.pending_submits.is_empty() {
            let submits: Vec<_> = vm.pending_submits.drain(..).collect();
            for (coro, handle) in submits {
                self.adopt(&coro, handle)?;
            }
            return Ok(true);
        }
        if !vm.pending_timers.is_empty() {
            let timers: Vec<_> = vm.pending_timers.drain(..).collect();
            for (at, f) in timers {
                self.timers.push((at, f));
            }
            return Ok(true);
        }

        // 1. 到点的定时器先完成。
        let now = Instant::now();
        let mut fired: Vec<Rc<RefCell<Future>>> = Vec::new();
        self.timers.retain(|(at, f)| {
            if *at <= now {
                fired.push(f.clone());
                false
            } else {
                true
            }
        });
        if !fired.is_empty() {
            for f in fired {
                let waiters = { f.borrow_mut().complete(Value::None) };
                self.wake(waiters);
            }
            return Ok(true);
        }

        // 2. 有就绪任务就跑一个。
        if let Some(id) = self.ready.pop_front() {
            self.resume(vm, id)?;
            return Ok(true);
        }

        // 3. 没活干但还有定时器：睡到最近的那个。
        if let Some(at) = self.timers.iter().map(|(at, _)| *at).min() {
            let wait = at.saturating_duration_since(Instant::now());
            // 上限 1 毫秒，保证 `完成()` 这类外部事件也不会被拖太久。
            std::thread::sleep(wait.min(Duration::from_millis(1)));
            return Ok(true);
        }

        Ok(false)
    }

    fn resume(&mut self, vm: &mut Vm, id: u64) -> Result<(), RuntimeError> {
        let task = match self.tasks.get(&id) {
            Some(t) => t.clone(),
            None => return Ok(()),
        };
        if task.borrow().done {
            return Ok(());
        }
        vm.resume_task(&task)?;
        let (done, waiting, result) = {
            let t = task.borrow();
            (t.done, t.waiting.clone(), t.result.clone())
        };
        if done {
            // 「把手」也是个未来：任务跑完后它变成就绪，
            // 于是 `等待 创建任务(...)` 能拿到任务的返回值。
            let handle = task.borrow().handle.clone();
            let waiters = handle.borrow_mut().complete(result.unwrap_or(Value::None));
            self.wake(waiters);
            return Ok(());
        }
        if let Some(f) = waiting {
            if f.borrow().is_pending() {
                f.borrow_mut().waiters.push(id);
            } else {
                self.ready.push_back(id);
            }
        }
        Ok(())
    }

    /// 跑到所有任务结束、所有定时器到点为止。
    pub fn run(&mut self, vm: &mut Vm) -> Result<(), RuntimeError> {
        while self.step(vm)? {}
        // 剩下的都是「等一个永远不会被完成的未来」。
        let stuck: Vec<String> = self
            .tasks
            .values()
            .filter(|t| !t.borrow().done)
            .map(|t| t.borrow().name.clone())
            .collect();
        if !stuck.is_empty() {
            let mut names = stuck.clone();
            names.sort();
            names.dedup();
            return Err(RuntimeError::new(
                "RuntimeError",
                format!(
                    "事件循环停下来了，但还有任务在等待永远不会完成的未来：{}",
                    names.join("、")
                ),
            ));
        }
        Ok(())
    }
}
