//! 任务与事件循环 —— 对应 CPython 的 `asyncio`（`Lib/asyncio/base_events.py`、
//! `Modules/selectmodule.c` 里的 `select`）。
//!
//! 与「把协程一路驱动到结束」的朴素做法相比，这里有两件事是新的：
//!
//! 1. **任务有自己的一份帧栈**。`等待` 遇到「还没完成的未来」时，整个任务
//!    就地挂起（帧留在 `任务.frames` 里），控制权回到循环；未来就绪后再搬回
//!    虚拟机继续跑。因此 `等待` 不再阻塞别人。
//! 2. **定时器与就绪队列**。`睡眠(秒)` 产生一个带截止时刻的未来，循环在没有
//!    任务可跑时睡到最近的截止时刻，而不是忙等。
//!
//! 尚未做的是 socket 就绪队列（`select`）：`src/网络.y` 那种非阻塞 I/O
//! 要等下一轮，机制已经就位 —— 加一种 `待办操作` 并在 `step` 里
//! 用 `select` 等待即可。

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::错误::运行时错误;
use crate::值模块::值;
use crate::虚拟机::{帧, 虚拟机};

/// 还没完成的操作。
pub enum 待办操作 {
    /// 睡到这个时刻。
    Sleep(Instant),
    /// 等用户代码调 `完成(未来, 值)`。也可能永远没人完成它 ——
    /// 循环停下来时就是靠它判断死锁的。
    Manual,
}

/// 未来对象的状态。
pub enum 未来状态 {
    /// 还没完成。
    Pending(待办操作),
    /// 已经完成，带着结果值。
    Ready(值),
}

/// 一个未来对象（可以被多个任务等待）。
pub struct 未来对象 {
    pub 状态: 未来状态,
    /// 正在等它的任务编号。
    pub 等待者: Vec<u64>,
}

impl 未来对象 {
    pub fn pending(op: 待办操作) -> Rc<RefCell<未来对象>> {
        Rc::new(RefCell::new(未来对象 {
            状态: 未来状态::Pending(op),
            等待者: Vec::new(),
        }))
    }

    pub fn ready(v: 值) -> Rc<RefCell<未来对象>> {
        Rc::new(RefCell::new(未来对象 {
            状态: 未来状态::Ready(v),
            等待者: Vec::new(),
        }))
    }

    pub fn is_pending(&self) -> bool {
        matches!(self.状态, 未来状态::Pending(_))
    }

    pub fn result(&self) -> Option<值> {
        match &self.状态 {
            未来状态::Ready(v) => Some(v.clone()),
            未来状态::Pending(_) => None,
        }
    }

    /// 完成它（已经完成就忽略），并交回等待者名单。
    pub fn complete(&mut self, v: 值) -> Vec<u64> {
        if !self.is_pending() {
            return Vec::new();
        }
        self.状态 = 未来状态::Ready(v);
        std::mem::take(&mut self.等待者)
    }
}

/// 一个任务：一段可以挂起的执行，外加它自己的帧栈。
pub struct 任务 {
    pub 编号: u64,
    pub 名称: String,
    /// 这个任务自己的帧栈（挂起时存在这里）。
    pub 帧列表: Vec<帧>,
    /// 正在等的未来。
    pub 等待中: Option<Rc<RefCell<未来对象>>>,
    pub 已完成: bool,
    /// 跑完时的结果。
    pub 结果值: Option<值>,
    /// 交给 `创建任务` 调用者的「把手」：任务结束时被完成。
    pub 句柄: Rc<RefCell<未来对象>>,
}

/// 事件循环。
pub struct 事件循环对象 {
    下一个编号: u64,
    就绪: VecDeque<u64>,
    任务表: HashMap<u64, Rc<RefCell<任务>>>,
    定时器表: Vec<(Instant, Rc<RefCell<未来对象>>)>,
    /// 已经跑了多少轮（供测试与调试观察）。
    pub 步数: usize,
    /// 一轮最多跑多少步，防止「任务自己死循环」把进程挂死。
    pub 步数上限: usize,
}

impl Default for 事件循环对象 {
    fn default() -> Self {
        事件循环对象::新建()
    }
}

impl 事件循环对象 {
    pub fn 新建() -> 事件循环对象 {
        事件循环对象 {
            下一个编号: 1,
            就绪: VecDeque::new(),
            任务表: HashMap::new(),
            定时器表: Vec::new(),
            步数: 0,
            步数上限: 5_000_000,
        }
    }

    /// 登记一个定时器未来。
    pub fn add_timer(&mut self, deadline: Instant, f: Rc<RefCell<未来对象>>) {
        self.定时器表.push((deadline, f));
    }

    pub fn task_count(&self) -> usize {
        self.任务表.len()
    }

    /// 把协程包成任务并放进就绪队列。
    pub fn submit(
        &mut self,
        coro: &Rc<RefCell<crate::虚拟机::生成器对象>>,
    ) -> Result<Rc<RefCell<未来对象>>, 运行时错误> {
        let handle = 未来对象::pending(待办操作::Manual);
        self.adopt(coro, handle.clone())?;
        Ok(handle)
    }

    /// 同上，但用调用者给的「把手」（任务跑完时完成它）。
    pub fn adopt(
        &mut self,
        coro: &Rc<RefCell<crate::虚拟机::生成器对象>>,
        handle: Rc<RefCell<未来对象>>,
    ) -> Result<(), 运行时错误> {
        let frame = {
            let mut b = coro.borrow_mut();
            if b.已完成 {
                // 已经跑完了：把手就是它的结果。
                let v = b.return_value.clone().unwrap_or(值::空);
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
                    return Err(运行时错误::新建(
                        "RuntimeError",
                        "这个协程已经在运行了，不能重复提交",
                    ))
                }
            }
        };
        let id = self.下一个编号;
        self.下一个编号 += 1;
        let name = frame.名称.clone();
        if handle.borrow().is_pending() {
            // 交进来的把手还没完成，任务结束后由 loop 完成它。
        }
        self.任务表.insert(
            id,
            Rc::new(RefCell::new(任务 {
                编号: id,
                名称: name,
                帧列表: vec![frame],
                等待中: None,
                已完成: false,
                结果值: None,
                句柄: handle.clone(),
            })),
        );
        self.就绪.push_back(id);
        Ok(())
    }

    /// 未来完成：把它名下的任务放回就绪队列。
    pub fn wake(&mut self, waiters: Vec<u64>) {
        for id in waiters {
            self.就绪.push_back(id);
        }
    }

    /// 走一步。返回 `false` 表示既没有可跑的任务，也没有还没到点的定时器。
    fn step(&mut self, vm: &mut 虚拟机) -> Result<bool, 运行时错误> {
        self.步数 += 1;
        if self.步数 > self.步数上限 {
            return Err(运行时错误::新建(
                "RuntimeError",
                "事件循环空转超过上限（可能有任务在死循环）",
            ));
        }

        // 0. 任务运行期间用 `创建任务` / `睡眠` / `完成` 登记的东西，先收进来。
        if !vm.pending_wake.is_empty() {
            let ids: Vec<u64> = vm.pending_wake.drain(..).collect();
            for id in ids {
                self.就绪.push_back(id);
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
                self.定时器表.push((at, f));
            }
            return Ok(true);
        }

        // 1. 到点的定时器先完成。
        let now = Instant::now();
        let mut fired: Vec<Rc<RefCell<未来对象>>> = Vec::new();
        self.定时器表.retain(|(at, f)| {
            if *at <= now {
                fired.push(f.clone());
                false
            } else {
                true
            }
        });
        if !fired.is_empty() {
            for f in fired {
                let waiters = { f.borrow_mut().complete(值::空) };
                self.wake(waiters);
            }
            return Ok(true);
        }

        // 2. 有就绪任务就跑一个。
        if let Some(id) = self.就绪.pop_front() {
            self.resume(vm, id)?;
            return Ok(true);
        }

        // 3. 没活干但还有定时器：睡到最近的那个。
        if let Some(at) = self.定时器表.iter().map(|(at, _)| *at).min() {
            let wait = at.saturating_duration_since(Instant::now());
            // 上限 1 毫秒，保证 `完成()` 这类外部事件也不会被拖太久。
            std::thread::sleep(wait.min(Duration::from_millis(1)));
            return Ok(true);
        }

        Ok(false)
    }

    fn resume(&mut self, vm: &mut 虚拟机, id: u64) -> Result<(), 运行时错误> {
        let task = match self.任务表.get(&id) {
            Some(t) => t.clone(),
            None => return Ok(()),
        };
        if task.borrow().已完成 {
            return Ok(());
        }
        vm.resume_task(&task)?;
        let (done, waiting, result) = {
            let t = task.borrow();
            (t.已完成, t.等待中.clone(), t.结果值.clone())
        };
        if done {
            // 「把手」也是个未来：任务跑完后它变成就绪，
            // 于是 `等待 创建任务(...)` 能拿到任务的返回值。
            let handle = task.borrow().句柄.clone();
            let waiters = handle.borrow_mut().complete(result.unwrap_or(值::空));
            self.wake(waiters);
            return Ok(());
        }
        if let Some(f) = waiting {
            if f.borrow().is_pending() {
                f.borrow_mut().等待者.push(id);
            } else {
                self.就绪.push_back(id);
            }
        }
        Ok(())
    }

    /// 跑到所有任务结束、所有定时器到点为止。
    pub fn run(&mut self, vm: &mut 虚拟机) -> Result<(), 运行时错误> {
        while self.step(vm)? {}
        // 剩下的都是「等一个永远不会被完成的未来」。
        let stuck: Vec<String> = self
            .任务表
            .values()
            .filter(|t| !t.borrow().已完成)
            .map(|t| t.borrow().名称.clone())
            .collect();
        if !stuck.is_empty() {
            let mut names = stuck.clone();
            names.sort();
            names.dedup();
            return Err(运行时错误::新建(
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
