//! 虚拟机 —— 对应 CPython 的 `Python/ceval.c`。
//!
//! ## 帧模型
//!
//! 虚拟机用**显式帧栈**（而不是 Rust 的递归调用）执行代码：
//!
//! ```text
//! frames: [模块帧, 函数帧, 函数帧, …]
//! ```
//!
//! 这样生成器可以在 `让出`（`yield`）处挂起、之后恢复，也便于实现
//! 尾调用优化。Rust 侧回调用户代码（内建函数里调用 Python 函数）时，
//! 走的是「压入新帧 → `run(base)` → 取回返回值」的路径。
//!
//! ## 异常
//!
//! 沿用 CPython 3.10 的**块栈**模型：帧上维护一个处理器栈，
//! `PushHandler` / `PopHandler` 维护它。异常发生时从栈顶往下找处理器：
//!
//! - `Except`：把异常值压栈，跳到分派块（分派块负责匹配类型）；
//! - `Finally`：弹掉自己，把异常压栈，跳到 `finally` 的异常副本；
//! - `With`：弹掉自己，调用 `__退出__`，返回真则抑制异常。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{BinOp, CmpOp, UnOp};
use crate::builtin_types::BuiltinTypes;
use crate::code::{CodeObject, Handler, HandlerKind, Instr, Op};
use crate::error::{RuntimeError, TraceEntry};
use crate::exceptions::ExceptionRegistry;
use crate::value::{
    decimal_align, decimal_cmp_parts, decimal_parse, decimal_to_string, BoundMethod, Function,
    Instance, IteratorSource, Module, PyDict, PyIterator, Value,
};

/// 一次执行的控制流。
enum Flow {
    /// 继续执行下一条指令。
    Continue,
    /// 从当前帧返回。
    Return(Value),
    /// 生成器让出（帧已回存到生成器对象里，执行循环应当退出）。
    Suspend,
    /// 任务在等一个还没完成的未来（帧原样留在任务里，执行循环应当退出）。
    Await,
}

/// `让出自` 的委托目标。
#[derive(Clone)]
pub enum Delegate {
    /// 委托给另一个生成器：`发送`/`抛入`/`关闭` 都要转发过去。
    Gen(Rc<RefCell<Generator>>),
    /// 委托给普通迭代器：只逐个取出元素，不接收发送值。
    Iter(Value),
}

/// 生成器对象。
///
/// 对应 CPython 的 `PyGenObject`：挂起时把整个 `Frame` 存在这里，
/// 恢复时再推回帧栈继续跑。
pub struct Generator {
    /// 挂起的帧；`None` 表示从未开始或已结束。
    pub frame: Option<Frame>,
    /// 是否已经跑完。
    pub done: bool,
    /// 生成器函数的限定名（用于显示）。
    pub name: String,
    /// 跑完时的返回值（`返回 x`；生成器通常为 `空`）。
    pub return_value: Option<Value>,
    /// 是协程（`异步 定义`）还是普通生成器（`让出`）。
    pub is_coroutine: bool,
    /// 是否已经开始执行（第一个 `下一个` 之前为假）。
    ///
    /// CPython 据此拒绝「向刚创建的生成器发送非空值」。
    pub started: bool,
    /// `让出自` 的委托目标（`None` 表示没有在委托）。
    pub delegate: Option<Delegate>,
}

/// 一个执行帧 —— 对应 CPython 的 `_PyInterpreterFrame`。
pub struct Frame {
    /// 当前代码对象。
    pub code: Rc<CodeObject>,
    /// 下一条要执行的指令下标。
    pub pc: usize,
    /// 值栈。
    pub stack: Vec<Value>,
    /// 局部变量槽（与 `code.varnames` 一一对应）。
    pub locals: Vec<Value>,
    /// 闭包单元数组：`[自由变量..., 闭包单元...]`。
    pub cells: Vec<Rc<RefCell<Value>>>,
    /// 处理器栈。
    pub handlers: Vec<Handler>,
    /// 全局命名空间。
    pub globals: Rc<RefCell<HashMap<String, Value>>>,
    /// 帧名（用于回溯）。
    pub name: String,
    /// 本帧是否为生成器帧（决定 `Op::Return` 是结束迭代还是返回值）。
    pub generator: bool,
    /// 本帧是「`等待` 某个协程」压进来的子帧时指向那个协程对象，
    /// 返回时要把结果回填（标记完成 + 存返回值）。
    pub await_target: Option<Rc<RefCell<Generator>>>,
    /// 类体帧的命名空间映射（`__准备__` 的返回值或新建的字典）。
    pub class_ns: Option<Value>,
    /// 类体里按执行顺序记录下来的 `名字 → 值`（供自定义映射建类时用）。
    pub class_entries: Vec<(String, Value)>,
    /// 本帧正在处理的异常（`except` 体里最内层那个），用于给新抛出的异常
    /// 自动挂上 `__上下文__`；帧弹出时整体丢弃，相当于 CPython 的
    /// 「按帧保存 exc_info」。
    pub handled_exc: Vec<Value>,
}

impl Frame {
    fn new(
        code: Rc<CodeObject>,
        globals: Rc<RefCell<HashMap<String, Value>>>,
        closure: Vec<Rc<RefCell<Value>>>,
    ) -> Frame {
        let mut cells = closure;
        for _ in 0..code.cellvars.len() {
            cells.push(Rc::new(RefCell::new(Value::None)));
        }
        let locals_len = code.varnames.len();
        Frame {
            name: code.name.clone(),
            code,
            pc: 0,
            stack: Vec::new(),
            locals: vec![Value::None; locals_len],
            cells,
            handlers: Vec::new(),
            globals,
            generator: false,
            await_target: None,
            class_ns: None,
            class_entries: Vec::new(),
            handled_exc: Vec::new(),
        }
    }
}

/// 把一个名字按执行顺序记进类体的 `class_entries`（同名覆盖，保留首次出现的位置）。
fn record_class_entry(entries: &mut Vec<(String, Value)>, name: &str, value: Value) {
    if let Some(slot) = entries.iter_mut().find(|(n, _)| n == name) {
        slot.1 = value;
    } else {
        entries.push((name.to_string(), value));
    }
}

/// 调试器状态（精简 pdb：断点 / 单步 / 查看栈）。
///
/// 只有显式启用时才存在（命令行 `--调试`、环境变量 `源语言调试=1`，
/// 或程序里调用 `调试.断点()`）。没有开启时，主循环里的判断只是一次
/// `Option` 检查，没有额外开销。
pub struct 调试状态 {
    /// 断点列表：`(文件, 行)`。
    pub 断点: Vec<(String, u32)>,
    /// 单步：下一个换行处停下。
    pub 单步: bool,
    /// 「下一步」的目标帧深度：回到该深度或更浅时才停。
    pub 步过深度: Option<usize>,
    pub 步出深度: Option<usize>,
    /// 上一次停下的位置，用于判断「是否换行」。
    pub 上次位置: Option<(String, u32)>,
    /// 函数断点：进入这些函数时立刻停下（按函数名匹配）。
    pub 断点函数: Vec<String>,
}

impl 调试状态 {
    pub fn new() -> 调试状态 {
        调试状态 {
            断点: Vec::new(),
            单步: false,
            步过深度: None,
            步出深度: None,
            上次位置: None,
            断点函数: Vec::new(),
        }
    }
}

/// 虚拟机。
/// 性能分析：按「文件:函数名」累计调用次数与累计耗时。
#[derive(Default)]
pub struct ProfileData {
    pub calls: std::collections::HashMap<String, u64>,
    pub cumulative_ns: std::collections::HashMap<String, u64>,
    pub started: Option<std::time::Instant>,
}

/// 「性能分析」模块使用的只读快照。
pub struct ProfileReport {
    pub entries: Vec<(String, u64, u64)>,
    pub total_ns: u64,
}

pub struct Vm {
    /// 全局命名空间。
    pub globals: Rc<RefCell<HashMap<String, Value>>>,
    /// 内建命名空间。
    pub builtins: Rc<RefCell<HashMap<String, Value>>>,
    /// 已导入的模块。
    pub modules: Rc<RefCell<HashMap<String, Value>>>,
    /// 帧栈。
    pub frames: Vec<Frame>,
    /// 内建类型。
    pub btypes: Rc<BuiltinTypes>,
    /// 异常类型注册表。
    pub exceptions: ExceptionRegistry,
    /// 最大调用深度。
    pub max_depth: usize,
    /// 最近一次未处理的异常。
    pub last_error: Option<RuntimeError>,
    /// 最近一个执行完毕的帧（`exec_class_body` 用它取类命名空间）。
    pub finished: Option<Frame>,
    /// 交互模式：记录模块层最后一个被丢弃的表达式值，供 REPL 回显。
    pub repl_echo: bool,
    /// 性能分析状态；`性能分析.开始()` 时置为 Some。
    pub profile: Option<ProfileData>,
    /// 交互模式下最后一个被 `Pop` 掉的模块层值。
    pub last_popped: Option<Value>,
    /// 模块搜索目录（按顺序查找 `<名字>.y`）。
    pub script_dirs: Vec<std::path::PathBuf>,
    /// 正在执行的模块名栈（栈顶是当前模块），相对导入靠它算基准包。
    pub import_stack: Vec<String>,
    /// 哪些模块是「包」（文件是 `__初始化__.y`）。
    pub module_is_package: HashMap<String, bool>,
    /// 正在恢复的生成器（让出时把当前帧回存到这里）。
    pub gen_stack: Vec<Rc<RefCell<Generator>>>,
    /// 最近一次让出的值。
    pub last_yield: Option<Value>,
    /// 生成器是否刚好跑完（用于把「跑完」与「让出空」区分开）。
    pub gen_finished: bool,
    /// 任务模式：`等待` 未完成的未来时挂起，而不是当成普通值。
    pub task_mode: bool,
    /// 挂起原因：正在等的那个未来。
    pub pending_future: Option<Rc<RefCell<crate::eventloop::Future>>>,
    /// 事件循环状态（任务表、定时器、就绪队列）。
    pub evloop: crate::eventloop::EventLoop,
    /// 任务运行期间登记的定时器（此时 `evloop` 正被借出去跑，先暂存在这里）。
    pub pending_timers: Vec<(std::time::Instant, Rc<RefCell<crate::eventloop::Future>>)>,
    /// 任务运行期间提交的子任务（同上）。
    pub pending_submits: Vec<(
        Rc<RefCell<Generator>>,
        Rc<RefCell<crate::eventloop::Future>>,
    )>,
    /// 任务运行期间被 `完成()` 唤醒的任务编号（同上）。
    pub pending_wake: Vec<u64>,
    /// 是否保留刚结束的帧（只有执行类体时用得到）。
    /// 平时不保留，否则最后一帧的局部变量会一直被占着，
    /// 它们引用的对象就永远回收不掉。
    pub keep_finished: bool,
    /// 内建函数被带关键字调用时暂存的关键字实参（`类型.__新建__` 要用）。
    pub pending_kwargs: Vec<(String, Value)>,
    /// 类语句按执行顺序记下的 `名字 → 值`，建类时取走。
    pub pending_class_entries: Option<Vec<(String, Value)>>,
    /// 调试器状态（`None` 表示没开调试）。
    pub 调试: Option<调试状态>,
}

impl Vm {
    /// 新建虚拟机。
    pub fn new() -> Result<Vm, RuntimeError> {
        let btypes = BuiltinTypes::new()?;
        let mut vm = Vm {
            globals: Rc::new(RefCell::new(HashMap::new())),
            builtins: Rc::new(RefCell::new(HashMap::new())),
            modules: Rc::new(RefCell::new(HashMap::new())),
            frames: Vec::new(),
            btypes,
            exceptions: ExceptionRegistry::new(),
            max_depth: 200,
            last_error: None,
            finished: None,
            repl_echo: false,
            profile: None,
            last_popped: None,
            gen_stack: Vec::new(),
            last_yield: None,
            gen_finished: false,
            task_mode: false,
            pending_future: None,
            evloop: crate::eventloop::EventLoop::new(),
            pending_timers: Vec::new(),
            pending_submits: Vec::new(),
            pending_wake: Vec::new(),
            keep_finished: false,
            pending_kwargs: Vec::new(),
            pending_class_entries: None,
            import_stack: Vec::new(),
            module_is_package: HashMap::new(),
            script_dirs: {
                let mut dirs = Vec::new();
                if let Ok(cwd) = std::env::current_dir() {
                    dirs.push(cwd);
                }
                if let Ok(p) = std::env::var("源语言路径") {
                    for part in p.split(';') {
                        if !part.trim().is_empty() {
                            dirs.push(std::path::PathBuf::from(part.trim()));
                        }
                    }
                }
                dirs
            },
            调试: None,
        };
        crate::builtins::install(&mut vm)?;
        crate::stdlib::install(&mut vm)?;
        Ok(vm)
    }

    /// 真值判定（会查自定义对象的 `__布尔__` 槽）。
    pub fn is_truthy(&mut self, v: &Value) -> Result<bool, RuntimeError> {
        match v {
            Value::Instance(i) => {
                let t = i.borrow().class.clone();
                if let Some(f) = t.lookup_special("__布尔__", "__bool__") {
                    let r = self.call_value(&f, vec![v.clone()], vec![])?;
                    return Ok(r.is_truthy());
                }
                Ok(true)
            }
            _ => Ok(v.is_truthy()),
        }
    }

    /// 把一个值当字节（0..=255）取出来。
    /// 取浮点值（整数/布尔/大整数/文本都可转换）。
    pub fn float_from_value(&mut self, v: &Value) -> Result<f64, RuntimeError> {
        match v {
            Value::Float(f) => Ok(*f),
            Value::Int(i) => Ok(*i as f64),
            Value::Bool(b) => Ok(*b as i64 as f64),
            Value::Big(b) => Ok(b.到_f64()),
            Value::Str(s) => s.trim().parse::<f64>().map_err(|_| {
                self.runtime_error("ValueError", format!("无法把文本“{}”转换成浮点数", s))
            }),
            other => Err(self.runtime_error(
                "TypeError",
                format!("需要浮点数，却得到「{}」", other.type_name()),
            )),
        }
    }

    pub fn byte_from_value(&mut self, v: &Value) -> Result<u8, RuntimeError> {
        match v {
            Value::Int(n) => {
                if *n < 0 || *n > 255 {
                    Err(self.runtime_error(
                        "ValueError",
                        format!("byte must be in range(0, 256)，得到 {}", n),
                    ))
                } else {
                    Ok(*n as u8)
                }
            }
            Value::Bool(b) => Ok(*b as u8),
            other => Err(self.runtime_error(
                "TypeError",
                format!("序列元素应当是整数，却得到「{}」", other.type_name()),
            )),
        }
    }

    /// 取值的类型对象。
    pub fn type_of(&self, v: &Value) -> Rc<crate::types::TypeObject> {
        let b = &self.btypes;
        match v {
            Value::None => b.none_type.clone(),
            Value::NotImplemented => b.object_type.clone(),
            Value::Bool(_) => b.bool_type.clone(),
            Value::Int(_) => b.int_type.clone(),
            Value::Big(_) => b.int_type.clone(),
            Value::Float(_) => b.float_type.clone(),
            Value::Complex(_, _) => b.complex_type.clone(),
            Value::Fraction(_, _) => b.fraction_type.clone(),
            Value::Decimal(_, _) => b.decimal_type.clone(),
            Value::Str(_) => b.str_type.clone(),
            Value::Bytes(_) => b.bytes_type.clone(),
            Value::ByteArray(_) => b.bytearray_type.clone(),
            Value::MemoryView(_) => b.memoryview_type.clone(),
            Value::Partial(_) => b.object_type.clone(),
            Value::List(_) => b.list_type.clone(),
            Value::Tuple(_) => b.tuple_type.clone(),
            Value::Dict(_) => b.dict_type.clone(),
            Value::DictView(_, 0) => b.dict_keys_type.clone(),
            Value::DictView(_, 1) => b.dict_values_type.clone(),
            Value::DictView(_, _) => b.dict_items_type.clone(),
            Value::Set(_) => b.set_type.clone(),
            Value::FrozenSet(_) => b.frozen_set_type.clone(),
            Value::Instance(i) => i.borrow().class.clone(),
            // 类对象是它元类的实例：`类型(整数)` 是 `类型`，而 `元类(某类)`
            // 返回用户定义的元类。没登记元类时退回内建 `类型`。
            Value::Type(t) => t
                .metaclass
                .borrow()
                .clone()
                .unwrap_or_else(|| b.type_type.clone()),
            Value::Function(_) => b.function_type.clone(),
            Value::Builtin(_) => b.builtin_type.clone(),
            Value::BoundMethod(_) => b.method_type.clone(),
            Value::Module(_) => b.module_type.clone(),
            Value::Iterator(it) => {
                // 惰性范围用专门的范围类型，`类型(范围(5))` 才是「范围」。
                if matches!(it.borrow().source, crate::value::IteratorSource::Range { .. }) {
                    b.range_type.clone()
                } else {
                    b.iterator_type.clone()
                }
            }
            Value::Generator(g) => {
                if g.borrow().is_coroutine {
                    b.coroutine_type.clone()
                } else {
                    b.generator_type.clone()
                }
            }
            Value::Future(_) => b.future_type.clone(),
            Value::Slice { .. } => b.object_type.clone(),
        }
    }

    // —— 执行 ——

    /// 执行一段代码（模块）。
    /// 交互模式执行：返回模块层最后一个表达式语句的值。
    pub fn run_repl_code(&mut self, code: Rc<CodeObject>) -> Result<Value, RuntimeError> {
        self.last_popped = None;
        self.repl_echo = true;
        let result = self.run_code(code);
        self.repl_echo = false;
        match result {
            Ok(Value::None) => Ok(self.last_popped.take().unwrap_or(Value::None)),
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn run_code(&mut self, code: Rc<CodeObject>) -> Result<Value, RuntimeError> {
        let frame = Frame::new(code, self.globals.clone(), Vec::new());
        let base = self.frames.len();
        self.frames.push(frame);
        let r = self.run(base);
        self.frames.truncate(base);
        r
    }

    /// 主循环：一直执行，直到帧栈深度回到 `base`。
    fn run(&mut self, base: usize) -> Result<Value, RuntimeError> {
        let mut result = Value::None;
        loop {
            if self.frames.len() <= base {
                return Ok(result);
            }
            // 安全点：这里处在指令边界上，做循环垃圾回收是安全的。
            if crate::gc::due() {
                self.collect_garbage();
            }
            let instr = {
                let f = self.frames.last().unwrap();
                if f.pc >= f.code.instrs.len() {
                    return Err(self.runtime_error("SystemError", "代码对象意外结束"));
                }
                f.code.instrs[f.pc].clone()
            };
            {
                let f = self.frames.last_mut().unwrap();
                f.pc += 1;
            }
            // 调试钩子：只在显式开启调试时生效，且只在「换行」时判断。
            if self.调试.is_some() {
                self.调试检查(&instr)?;
            }
            // 快路径：最常见的几条指令直接在这里处理，省掉一次函数调用与完整分发。
            let fast_done = {
                let f = self.frames.last_mut().unwrap();
                match &instr.op {
                    crate::code::Op::LoadFast(i) => {
                        let v = f.locals.get(*i).cloned().unwrap_or(Value::None);
                        f.stack.push(v);
                        true
                    }
                    crate::code::Op::StoreFast(i) => {
                        let v = f.stack.pop().unwrap_or(Value::None);
                        if *i < f.locals.len() {
                            f.locals[*i] = v;
                        }
                        true
                    }
                    crate::code::Op::LoadConst(i) => {
                        let v = f.code.consts.get(*i).cloned().unwrap_or(Value::None);
                        f.stack.push(v);
                        true
                    }
                    crate::code::Op::Jump(t) => {
                        f.pc = *t;
                        true
                    }
                    crate::code::Op::PopJumpIfFalse(t) => {
                        let v = f.stack.pop().unwrap_or(Value::None);
                        match v {
                            Value::Bool(false) => {
                                f.pc = *t;
                                true
                            }
                            Value::Bool(true) => true,
                            other => {
                                f.stack.push(other);
                                false
                            }
                        }
                    }
                    crate::code::Op::BinaryOp(op) => {
                        let b = f.stack.pop().unwrap_or(Value::None);
                        let a = f.stack.pop().unwrap_or(Value::None);
                        let mut handled = false;
                        if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
                            let r = match op {
                                crate::ast::BinOp::Add => x.checked_add(*y),
                                crate::ast::BinOp::Sub => x.checked_sub(*y),
                                crate::ast::BinOp::Mul => x.checked_mul(*y),
                                _ => None,
                            };
                            if let Some(z) = r {
                                f.stack.push(Value::Int(z));
                                handled = true;
                            }
                        }
                        if !handled {
                            f.stack.push(a);
                            f.stack.push(b);
                        }
                        handled
                    }
                    _ => false,
                }
            };
            if fast_done {
                continue;
            }
            match self.exec(instr) {
                Ok(Flow::Continue) => {}
                Ok(Flow::Await) => {
                    // 任务挂起在某个未来上：帧原样留在任务里，直接退出。
                    return Ok(result);
                }
                Ok(Flow::Suspend) => {
                    // 生成器让出或结束：帧已经被取走，若已到 base 层就收尾。
                    if self.frames.len() <= base {
                        return Ok(result);
                    }
                }
                Ok(Flow::Return(v)) => {
                    let f = self.frames.pop().unwrap();
                    if self.keep_finished {
                        self.finished = Some(f);
                    }
                    if self.frames.len() <= base {
                        result = v;
                    } else {
                        self.frames.last_mut().unwrap().stack.push(v);
                    }
                }
                Err(err) => {
                    // 尝试在当前帧处理异常。
                    match self.handle_exception(err)? {
                        Some(()) => continue,
                        None => {
                            self.frames.truncate(base);
                            return Err(self
                                .last_error
                                .clone()
                                .unwrap_or_else(|| RuntimeError::new("RuntimeError", "未知错误")));
                        }
                    }
                }
            }
        }
    }

    // —— 调试器 ——

    /// 开启调试器（可带初始断点）。
    /// 追加一个函数断点：进入名字匹配的函数时停下。
    pub fn 加函数断点(&mut self, 名: String) {
        if self.调试.is_none() {
            self.调试 = Some(调试状态::new());
        }
        if let Some(st) = self.调试.as_mut() {
            if !st.断点函数.iter().any(|n| n == &名) {
                st.断点函数.push(名);
            }
        }
    }

    /// 清掉所有断点（行断点与函数断点），保留调试会话本身。
    pub fn 清除断点(&mut self) {
        if let Some(st) = self.调试.as_mut() {
            st.断点.clear();
            st.断点函数.clear();
        }
    }

    pub fn 启用调试(&mut self, 断点: Vec<(String, u32)>) {
        let mut st = 调试状态::new();
        st.断点 = 断点;
        self.调试 = Some(st);
    }

    /// 主循环里每条指令调用一次：只在换行时判断要不要停下。
    fn 调试检查(&mut self, instr: &Instr) -> Result<(), RuntimeError> {
        let (file, line, func, depth) = {
            let f = self.frames.last().unwrap();
            (
                f.code.filename.clone(),
                instr.line,
                f.name.clone(),
                self.frames.len(),
            )
        };
        let stop = {
            let st = match self.调试.as_mut() {
                Some(s) => s,
                None => return Ok(()),
            };
            let pos = (file.clone(), line);
            if st.上次位置.as_ref() == Some(&pos) {
                return Ok(());
            }
            st.上次位置 = Some(pos);
            let hit = st.断点.iter().any(|(f, l)| f == &file && *l == line);
            let step = st.单步;
            let over = st.步过深度.map(|d| depth <= d).unwrap_or(false);
            let out = st.步出深度.map(|d| depth < d).unwrap_or(false);
            if hit || step || over || out {
                st.单步 = false;
                st.步过深度 = None;
                st.步出深度 = None;
                true
            } else {
                false
            }
        };
        if stop {
            return self.调试会话(&file, line, &func, depth);
        }
        Ok(())
    }

    /// 程序里调用 `调试.断点()`：在当前位置停下（没有调试状态就临时开一个）。
    pub fn 调试断点(&mut self) -> Result<(), RuntimeError> {
        if self.调试.is_none() {
            self.调试 = Some(调试状态::new());
        }
        let (file, line, func, depth) = match self.frames.last() {
            Some(f) => {
                let line = f
                    .code
                    .instrs
                    .get(f.pc.saturating_sub(1))
                    .map(|i| i.line)
                    .unwrap_or(f.code.firstlineno);
                (f.code.filename.clone(), line, f.name.clone(), self.frames.len())
            }
            None => return Ok(()),
        };
        if let Some(st) = self.调试.as_mut() {
            st.上次位置 = Some((file.clone(), line));
        }
        self.调试会话(&file, line, &func, depth)
    }

    /// 交互式调试会话：读命令，直到「继续」或输入结束。
    fn 调试会话(
        &mut self,
        file: &str,
        line: u32,
        func: &str,
        depth: usize,
    ) -> Result<(), RuntimeError> {
        println!();
        println!("-- 调试：停在 {}:{}（{}）", file, line, func);
        self.打印源码行(file, line);
        let mut last = String::new();
        loop {
            {
                use std::io::Write as _;
                print!("(调试) ");
                let _ = std::io::stdout().flush();
            }
            let mut input = String::new();
            match std::io::stdin().read_line(&mut input) {
                Ok(0) | Err(_) => return Ok(()), // 输入结束：继续跑
                _ => {}
            }
            let raw = input.trim().trim_start_matches('\u{feff}').trim().to_string();
            let cmd = if raw.is_empty() { last.clone() } else { raw };
            if cmd.is_empty() {
                continue;
            }
            last = cmd.clone();
            let mut parts = cmd.split_whitespace();
            let head = parts.next().unwrap_or("");
            match head {
                "继续" | "c" | "cont" | "continue" | "g" => return Ok(()),
                "单步" | "s" | "step" => {
                    if let Some(st) = self.调试.as_mut() {
                        st.单步 = true;
                    }
                    return Ok(());
                }
                "步出" | "finish" => {
                    if let Some(st) = self.调试.as_mut() {
                        st.步过深度 = Some(depth);
                        st.步出深度 = Some(depth);
                    }
                    println!("（步出：执行到当前函数返回）");
                    return Ok(());
                }
                "下一步" | "n" | "next" => {
                    if let Some(st) = self.调试.as_mut() {
                        st.步过深度 = Some(depth);
                    }
                    return Ok(());
                }
                "栈" | "bt" | "where" => self.调试打印栈(),
                "局部" | "l" | "locals" => {
                    let text = self.调试局部文本()?;
                    print!("{}", text);
                }
                "源码" | "行" | "src" => self.打印源码行(file, line),
                "断点" | "b" | "break" => match parts.next().and_then(|s| s.parse::<u32>().ok()) {
                    Some(l) => {
                        if let Some(st) = self.调试.as_mut() {
                            if !st.断点.iter().any(|(f, x)| f == file && *x == l) {
                                st.断点.push((file.to_string(), l));
                            }
                        }
                        println!("已在 {}:{} 设断点", file, l);
                    }
                    None => {
                        let mut list = String::new();
                        if let Some(st) = self.调试.as_ref() {
                            for (f, l) in &st.断点 {
                                list.push_str(&format!("  {}:{}\n", f, l));
                            }
                        }
                        if list.is_empty() {
                            println!("（没有断点）");
                        } else {
                            print!("{}", list);
                        }
                    }
                },
                "看" | "p" | "print" => match parts.next() {
                    Some(name) => println!("{}", self.调试查名字(name)?),
                    None => println!("用法：看 名字"),
                },
                "帮助" | "h" | "?" => {
                    println!(
                        "命令：继续(cont) 单步(step) 下一步(next) 栈(bt) 局部(locals)\n      源码(src) 断点 [行] 看 名字 退出(quit)"
                    );
                }
                "退出" | "q" | "quit" => {
                    return Err(RuntimeError::new("SystemExit", "调试器退出"));
                }
                _ => println!("未知命令：{}（输入 帮助 查看命令）", head),
            }
        }
    }

    /// 打印源码某一行（文件读不到就静默跳过）。
    fn 打印源码行(&self, file: &str, line: u32) {
        if let Ok(text) = std::fs::read_to_string(file) {
            if let Some(l) = text.lines().nth((line as usize).saturating_sub(1)) {
                println!("  {:>4} | {}", line, l);
            }
        }
    }

    /// 打印从内到外的帧栈。
    fn 调试打印栈(&self) {
        for i in (0..self.frames.len()).rev() {
            let f = &self.frames[i];
            let line = f
                .code
                .instrs
                .get(f.pc.saturating_sub(1))
                .map(|x| x.line)
                .unwrap_or(f.code.firstlineno);
            println!("  #{} {}:{} 在 {}", i, f.code.filename, line, f.name);
        }
    }

    /// 当前帧的局部变量文本。
    fn 调试局部文本(&mut self) -> Result<String, RuntimeError> {
        let (names, vals) = match self.frames.last() {
            Some(f) => (f.code.varnames.clone(), f.locals.clone()),
            None => return Ok("（没有帧）\n".into()),
        };
        let mut out = String::new();
        for (n, v) in names.iter().zip(vals.iter()) {
            let r = self.repr_of(v)?;
            out.push_str(&format!("  {} = {}\n", n, r));
        }
        if out.is_empty() {
            out.push_str("（没有局部变量）\n");
        }
        Ok(out)
    }

    /// 按名字查值：从最内层帧的局部变量往外找，再找全局。
    fn 调试查名字(&mut self, name: &str) -> Result<String, RuntimeError> {
        for i in (0..self.frames.len()).rev() {
            let v = {
                let f = &self.frames[i];
                match f.code.varnames.iter().position(|n| n == name) {
                    Some(pos) => Some(f.locals[pos].clone()),
                    None => None,
                }
            };
            if let Some(v) = v {
                return Ok(format!("{} = {}", name, self.repr_of(&v)?));
            }
        }
        let 全局值 = self.globals.borrow().get(name).cloned();
        if let Some(v) = 全局值 {
            return Ok(format!("{} = {}", name, self.repr_of(&v)?));
        }
        Ok(format!("（没有名字 {}）", name))
    }

    /// 构造运行时错误（附带当前帧的行号）。
    pub fn runtime_error(&self, exc_type: &str, message: impl Into<String>) -> RuntimeError {
        let mut e = RuntimeError::new(exc_type, message);
        if let Some(f) = self.frames.last() {
            let line = f
                .code
                .instrs
                .get(f.pc.saturating_sub(1))
                .map(|i| i.line)
                .unwrap_or(f.code.firstlineno);
            e.traceback.push(TraceEntry {
                file: Rc::from(f.code.filename.as_str()),
                line,
                func: Rc::from(f.name.as_str()),
            });
        }
        e
    }

    /// 把当前帧记进错误的回溯里（`抛出` 时调用；同一帧重复记录会去重）。
    fn push_trace_frame(&self, e: &mut RuntimeError) {
        if let Some(f) = self.frames.last() {
            let line = f
                .code
                .instrs
                .get(f.pc.saturating_sub(1))
                .map(|i| i.line)
                .unwrap_or(f.code.firstlineno);
            let entry = TraceEntry {
                file: Rc::from(f.code.filename.as_str()),
                line,
                func: Rc::from(f.name.as_str()),
            };
            if e.traceback.last().map(|t| (t.file.clone(), t.line, t.func.clone()))
                != Some((entry.file.clone(), entry.line, entry.func.clone()))
            {
                e.traceback.push(entry);
            }
        }
    }

    /// 把错误里收集到的帧链物化成 `回溯` 对象链（异常实例的 `__回溯__`）。
    fn traceback_chain(&self, entries: &[TraceEntry]) -> Value {
        let mut frames: Vec<(String, usize, String)> = Vec::new();
        if entries.is_empty() {
            if let Some(f) = self.frames.last() {
                let line = f
                    .code
                    .instrs
                    .get(f.pc.saturating_sub(1))
                    .map(|i| i.line)
                    .unwrap_or(f.code.firstlineno);
                frames.push((f.code.filename.to_string(), line as usize, f.name.to_string()));
            }
        } else {
            for e in entries {
                frames.push((e.file.to_string(), e.line as usize, e.func.to_string()));
            }
        }
        // `err.traceback` 按「最内层在最前」收集；逐层向后串，链头就是最外层。
        let mut next = Value::None;
        for (file, line, func) in frames.into_iter() {
            let mut d = HashMap::new();
            d.insert("文件名".to_string(), Value::Str(Rc::from(file.as_str())));
            d.insert("行号".to_string(), Value::Int(line as i64));
            d.insert("函数名".to_string(), Value::Str(Rc::from(func.as_str())));
            d.insert("下一层".to_string(), next);
            next = Value::new_instance(Instance {
                class: self.btypes.traceback_type.clone(),
                dict: RefCell::new(d),
                payload: RefCell::new(None),
            });
        }
        next
    }

    /// 在当前帧寻找处理器。返回 `None` 表示没有处理器，异常继续向上传播。
    fn handle_exception(&mut self, err: RuntimeError) -> Result<Option<()>, RuntimeError> {
        self.last_error = Some(err.clone());
        let exc_value = match err.payload.clone() {
            Some(v) => v,
            None => {
                self.exceptions.make_instance(&err.exc_type, &err.message)?
            }
        };
        // 异常实例上的 `__回溯__`：把错误里收集到的帧链物化成 `回溯` 对象。
        // 跨帧传播时回溯条目才逐渐齐全；每次覆盖成更完整的一条链。
        if !err.traceback.is_empty() {
            if let Value::Instance(i) = &exc_value {
                let tb = self.traceback_chain(&err.traceback);
                let inst = i.borrow();
                let mut d = inst.dict.borrow_mut();
                d.insert("__回溯__".to_string(), tb.clone());
                d.insert("__traceback__".to_string(), tb);
            }
        }
        loop {
            // 「等待 协程」压进来的子帧和调用者的帧在**同一个**帧栈上，
            // 所以这里没处理器时要把它弹掉、让父帧继续处理 ——
            // 否则异常会跳过父帧的 `尝试`，直接从最外层漏出去。
            let awaited = self
                .frames
                .last()
                .map(|f| f.await_target.is_some() && f.handlers.is_empty())
                .unwrap_or(false);
            if awaited {
                self.frames.pop();
                continue;
            }
            let handler = match self.frames.last_mut() {
                Some(f) => f.handlers.pop(),
                None => return Ok(None),
            };
            let handler = match handler {
                Some(h) => h,
                None => return Ok(None),
            };
            match handler.kind {
                HandlerKind::Except => {
                    let tb = self.traceback_chain(&err.traceback);
                    let f = self.frames.last_mut().unwrap();
                    // 与 CPython 的 exc_info 栈一致：进入新的 `except` 体时，
                    // 只有仍然挂在本帧处理器栈上的那些「正在处理」才算数，
                    // 处理器体里逃逸出去的旧异常要丢掉。
                    let keep = f.handlers.len();
                    f.handled_exc.truncate(keep);
                    f.handled_exc.push(exc_value.clone());
                    f.stack.push(exc_value.clone());
                    // 同一帧内抛出并捕获时没有跨帧条目，就用当前帧补一层。
                    if let Value::Instance(i) = &exc_value {
                        let inst = i.borrow();
                        if !inst.dict.borrow().contains_key("__回溯__") {
                            let mut d = inst.dict.borrow_mut();
                            d.insert("__回溯__".to_string(), tb.clone());
                            d.insert("__traceback__".to_string(), tb);
                        }
                    }
                    f.pc = handler.target;
                    return Ok(Some(()));
                }
                HandlerKind::Finally => {
                    let f = self.frames.last_mut().unwrap();
                    f.stack.push(exc_value.clone());
                    f.pc = handler.target;
                    return Ok(Some(()));
                }
                HandlerKind::With => {
                    // 调用 `__退出__(异常类型, 异常值, None)`。
                    let exit = match handler.data.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let exc_type = match &exc_value {
                        Value::Instance(i) => Value::Type(i.borrow().class.clone()),
                        _ => Value::None,
                    };
                    let r = self.call_value(&exit, vec![exc_type, exc_value.clone(), Value::None], vec![])?;
                    if r.is_truthy() {
                        let f = self.frames.last_mut().unwrap();
                        f.pc = handler.target;
                        return Ok(Some(()));
                    }
                    // 返回假 → 异常继续传播。
                    continue;
                }
                HandlerKind::WithAsync => {
                    // 与 `With` 相同，但退出可调用对象返回的等待对象要驱动完。
                    let exit = match handler.data.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let exc_type = match &exc_value {
                        Value::Instance(i) => Value::Type(i.borrow().class.clone()),
                        _ => Value::None,
                    };
                    let r = self.call_value(&exit, vec![exc_type, exc_value.clone(), Value::None], vec![])?;
                    let r = self.await_value(r)?;
                    if r.is_truthy() {
                        let f = self.frames.last_mut().unwrap();
                        f.pc = handler.target;
                        return Ok(Some(()));
                    }
                    continue;
                }
            }
        }
    }

    /// 执行一条指令。
    fn exec(&mut self, instr: crate::code::Instr) -> Result<Flow, RuntimeError> {        let op = instr.op;
        let line = instr.line;
        let _ = line;
        macro_rules! frame {
            () => {
                self.frames.last_mut().unwrap()
            };
        }
        macro_rules! pop {
            () => {
                frame!().stack.pop().unwrap_or(Value::None)
            };
        }
        macro_rules! popn {
            ($n:expr) => {{
                let f = frame!();
                let n = $n;
                let at = f.stack.len() - n;
                f.stack.drain(at..).collect::<Vec<_>>()
            }};
        }

        match op {
            Op::LoadConst(i) => {
                let v = frame!().code.consts.get(i).cloned().unwrap_or(Value::None);
                frame!().stack.push(v);
            }
            // 模块作用域的名字就是模块的全局命名空间；类体帧有 `class_ns`，
            // 先查类命名空间，再落到全局命名空间与内建命名空间。
            Op::LoadName(i) => {
                let (name, class_ns, recorded) = {
                    let f = frame!();
                    let recorded = f
                        .class_entries
                        .iter()
                        .rev()
                        .find(|(n, _)| n == &f.code.names[i])
                        .map(|(_, v)| v.clone());
                    (f.code.names[i].clone(), f.class_ns.clone(), recorded)
                };
                let mut value = recorded;
                if value.is_none() {
                    if let Some(ns) = &class_ns {
                        value = self.ns_lookup(ns, &name)?;
                    }
                }
                match value {
                    Some(v) => frame!().stack.push(v),
                    None => {
                        let g = frame!().globals.clone();
                        let v = self.lookup_in(&g, &name)?;
                        frame!().stack.push(v);
                    }
                }
            }
            Op::StoreName(i) => {
                let (name, class_ns, globals) = {
                    let f = frame!();
                    (f.code.names[i].clone(), f.class_ns.clone(), f.globals.clone())
                };
                let v = pop!();
                match class_ns {
                    Some(ns) => {
                        self.ns_set(&ns, &name, &v)?;
                        let f = frame!();
                        record_class_entry(&mut f.class_entries, &name, v);
                    }
                    None => {
                        globals.borrow_mut().insert(name, v);
                    }
                }
            }
            Op::DeleteName(i) => {
                let (name, class_ns, globals) = {
                    let f = frame!();
                    (f.code.names[i].clone(), f.class_ns.clone(), f.globals.clone())
                };
                match class_ns {
                    Some(ns) => {
                        self.ns_delete(&ns, &name)?;
                        let f = frame!();
                        f.class_entries.retain(|(n, _)| n != &name);
                    }
                    None => {
                        globals.borrow_mut().remove(&name);
                    }
                }
            }
            Op::LoadGlobal(i) => {
                let name = frame!().code.names[i].clone();
                let g = frame!().globals.clone();
                let v = self.lookup_in(&g, &name)?;
                frame!().stack.push(v);
            }
            Op::StoreGlobal(i) => {
                let name = frame!().code.names[i].clone();
                let v = pop!();
                let g = frame!().globals.clone();
                g.borrow_mut().insert(name, v);
            }
            Op::DeleteGlobal(i) => {
                let name = frame!().code.names[i].clone();
                let g = frame!().globals.clone();
                g.borrow_mut().remove(&name);
            }
            Op::LoadFast(i) => {
                let v = frame!().locals.get(i).cloned().unwrap_or(Value::None);
                frame!().stack.push(v);
            }
            Op::StoreFast(i) => {
                let v = pop!();
                let f = frame!();
                if i < f.locals.len() {
                    f.locals[i] = v;
                }
            }
            Op::DeleteFast(i) => {
                let f = frame!();
                if i < f.locals.len() {
                    f.locals[i] = Value::None;
                }
            }
            Op::LoadCell(i) | Op::LoadFree(i) => {
                let cell = frame!().cells.get(i).cloned();
                let v = match cell {
                    Some(c) => c.borrow().clone(),
                    None => Value::None,
                };
                frame!().stack.push(v);
            }
            Op::StoreCell(i) | Op::StoreFree(i) => {
                let v = pop!();
                if let Some(c) = frame!().cells.get(i) {
                    *c.borrow_mut() = v;
                }
            }
            Op::DeleteFree(i) => {
                if let Some(c) = frame!().cells.get(i) {
                    *c.borrow_mut() = Value::None;
                }
            }
            Op::Pop => {
                let v = frame!().stack.pop();
                if self.repl_echo && self.frames.len() <= 1 {
                    self.last_popped = v;
                }
            }
            Op::Dup => {
                let v = frame!().stack.last().cloned().unwrap_or(Value::None);
                frame!().stack.push(v);
            }
            Op::Swap => {
                let f = frame!();
                let n = f.stack.len();
                if n >= 2 {
                    f.stack.swap(n - 1, n - 2);
                }
            }
            Op::Rotate3 => {
                let f = frame!();
                let n = f.stack.len();
                if n >= 3 {
                    let v = f.stack.remove(n - 3);
                    f.stack.push(v);
                }
            }
            Op::LoadAttr(i) => {
                let name = frame!().code.names[i].clone();
                let obj = pop!();
                let v = self.get_attr(&obj, &name)?;
                frame!().stack.push(v);
            }
            Op::StoreAttr(i) => {
                let name = frame!().code.names[i].clone();
                let value = pop!();
                let obj = pop!();
                self.set_attr(&obj, &name, value)?;
            }
            Op::DeleteAttr(i) => {
                let name = frame!().code.names[i].clone();
                let obj = pop!();
                self.del_attr(&obj, &name)?;
            }
            Op::Call(n) => {
                let args = popn!(n);
                let callee = pop!();
                let v = self.call_value(&callee, args, vec![])?;
                frame!().stack.push(v);
            }
            Op::CallKw { nargs, nkw, kwnames } => {
                let kwnames_v = frame!().code.consts.get(kwnames).cloned();
                let names: Vec<String> = match kwnames_v {
                    Some(Value::Tuple(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let vals = popn!(nkw);
                let args = popn!(nargs);
                let callee = pop!();
                let kwargs: Vec<(String, Value)> = names
                    .into_iter()
                    .zip(vals)
                    .collect();
                let v = self.call_value(&callee, args, kwargs)?;
                frame!().stack.push(v);
            }
            Op::CallArgs => {
                let kw = pop!();
                let tup = pop!();
                let callee = pop!();
                let args: Vec<Value> = match tup {
                    Value::Tuple(t) => t.as_ref().clone(),
                    other => vec![other],
                };
                let kwargs: Vec<(String, Value)> = match &kw {
                    Value::Dict(d) => d
                        .borrow()
                        .items()
                        .into_iter()
                        .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v)))
                        .collect(),
                    _ => Vec::new(),
                };
                let v = self.call_value(&callee, args, kwargs)?;
                frame!().stack.push(v);
            }
            Op::CallMethod(name_i, n) => {
                let name = frame!().code.names[name_i].clone();
                let args = popn!(n);
                let obj = pop!();
                let m = self.get_attr(&obj, &name)?;
                let v = self.call_value(&m, args, vec![])?;
                frame!().stack.push(v);
            }
            Op::CallMethodKw(name_i, n, kwnames_i) => {
                let name = frame!().code.names[name_i].clone();
                let kwnames_v = frame!().code.consts.get(kwnames_i).cloned();
                let names: Vec<String> = match kwnames_v {
                    Some(Value::Tuple(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let nkw = names.len();
                let vals = popn!(nkw);
                let args = popn!(n);
                let obj = pop!();
                let m = self.get_attr(&obj, &name)?;
                let kwargs: Vec<(String, Value)> = names.into_iter().zip(vals).collect();
                let v = self.call_value(&m, args, kwargs)?;
                frame!().stack.push(v);
            }
            Op::BinaryOp(op) => {
                let b = pop!();
                let a = pop!();
                let v = self.binary_op(op, &a, &b)?;
                frame!().stack.push(v);
            }
            Op::UnaryOp(op) => {
                let a = pop!();
                let v = self.unary_op(op, &a)?;
                frame!().stack.push(v);
            }
            Op::Compare(op) => {
                let b = pop!();
                let a = pop!();
                let v = self.compare(op, &a, &b)?;
                frame!().stack.push(v);
            }
            Op::BuildList(n) => {
                let items = popn!(n);
                frame!().stack.push(Value::new_list(items));
            }
            Op::BuildTuple(n) => {
                let items = popn!(n);
                frame!().stack.push(Value::Tuple(Rc::new(items)));
            }
            Op::BuildSet(n) => {
                let items = popn!(n);
                let mut set: Vec<Value> = Vec::new();
                for it in items {
                    if !set.contains(&it) {
                        set.push(it);
                    }
                }
                frame!().stack.push(Value::new_set(set));
            }
            Op::BuildDict(n) => {
                let items = popn!(n * 2);
                let mut d = PyDict::new();
                let mut i = 0;
                while i + 1 < items.len() {
                    d.insert(items[i].clone(), items[i + 1].clone());
                    i += 2;
                }
                frame!().stack.push(Value::new_dict(d));
            }
            Op::FormatValue(code) => {
                let spec = pop!();
                let v = pop!();
                let spec_text = match &spec {
                    Value::Str(s) => s.to_string(),
                    other => self.to_str(other)?,
                };
                let mut val = v;
                if code != 0 {
                    let text = match code {
                        2 | 3 => self.repr_of(&val)?,
                        _ => self.to_str(&val)?,
                    };
                    val = Value::Str(Rc::from(text.as_str()));
                }
                let rendered = crate::builtin_types::apply_format_spec(self, &val, &spec_text)?;
                frame!().stack.push(Value::Str(Rc::from(rendered.as_str())));
            }
            Op::BuildString(n) => {
                let items = popn!(n);
                let mut s = String::new();
                for it in items {
                    s.push_str(&self.to_str(&it)?);
                }
                frame!().stack.push(Value::Str(Rc::from(s.as_str())));
            }
            Op::BuildSlice => {
                let step = pop!();
                let upper = pop!();
                let lower = pop!();
                frame!().stack.push(Value::Slice {
                    lower: if matches!(lower, Value::None) {
                        None
                    } else {
                        Some(Box::new(lower))
                    },
                    upper: if matches!(upper, Value::None) {
                        None
                    } else {
                        Some(Box::new(upper))
                    },
                    step: if matches!(step, Value::None) {
                        None
                    } else {
                        Some(Box::new(step))
                    },
                });
            }
            Op::GetIter => {
                let v = pop!();
                let it = self.get_iter(&v)?;
                frame!().stack.push(it);
            }
            Op::GetAsyncIter => {
                let v = pop!();
                match self.get_attr(&v, "__异步迭代__") {
                    Ok(f) => {
                        let r = self.call_value(&f, vec![], vec![])?;
                        frame!().stack.push(r);
                    }
                    Err(_) => {
                        return Err(self.runtime_error(
                            "TypeError",
                            format!("{} 不可异步迭代", self.display_type_name(&self.type_of(&v))),
                        ));
                    }
                }
            }
            Op::AsyncForIter(target) => {
                let it = frame!().stack.last().cloned().unwrap_or(Value::None);
                let next = self.get_attr(&it, "__异步下一个__")?;
                let step = self
                    .call_value(&next, vec![], vec![])
                    .and_then(|awaitable| self.await_value(awaitable));
                match step {
                    Ok(v) => {
                        frame!().stack.push(v);
                    }
                    Err(e) if e.exc_type.as_ref() == "StopAsyncIteration" => {
                        frame!().stack.pop();
                        frame!().pc = target;
                    }
                    Err(e) => return Err(e),
                }
            }
            Op::ForIter(target) => {
                let it = frame!().stack.last().cloned().unwrap_or(Value::None);
                match self.iter_next(&it)? {
                    Some(v) => frame!().stack.push(v),
                    None => {
                        frame!().stack.pop();
                        frame!().pc = target;
                    }
                }
            }
            Op::Jump(t) => {
                frame!().pc = t;
            }
            Op::PopJumpIfFalse(t) => {
                let v = pop!();
                if !self.is_truthy(&v)? {
                    frame!().pc = t;
                }
            }
            Op::PopJumpIfTrue(t) => {
                let v = pop!();
                if self.is_truthy(&v)? {
                    frame!().pc = t;
                }
            }
            Op::Return => {
                let v = pop!();
                // 「等待 某协程」压进来的子帧：返回时把结果交回协程对象。
                let awaited = self.frames.last().and_then(|f| f.await_target.clone());
                if let Some(g) = awaited {
                    let mut b = g.borrow_mut();
                    b.done = true;
                    b.return_value = Some(v.clone());
                    b.frame = None;
                }
                // 生成器帧的「返回」表示迭代结束，不返回值。
                let is_gen = self
                    .frames
                    .last()
                    .map(|f| f.generator)
                    .unwrap_or(false);
                if is_gen {
                    let f = self.frames.pop().unwrap();
                    if let Some(g) = self.gen_stack.last() {
                        let mut b = g.borrow_mut();
                        b.frame = None;
                        b.done = true;
                        b.return_value = Some(v.clone());
                    }
                    self.gen_finished = true;
                    if self.keep_finished {
                        self.finished = Some(f);
                    }
                    return Ok(Flow::Suspend);
                }
                return Ok(Flow::Return(v));
            }
            Op::AwaitValue => {
                let v = pop!();
                match &v {
                    // 未来：完成了就取值，没完成就让整个任务挂起。
                    Value::Future(f) => {
                        let f = f.clone();
                        let ready = f.borrow().result();
                        match ready {
                            Some(r) => frame!().stack.push(r),
                            None => {
                                if !self.task_mode {
                                    return Err(self.runtime_error(
                                        "RuntimeError",
                                        "等待 一个还没完成的未来只能在任务里做（先用 运行(协程) 或 创建任务 调度它）",
                                    ));
                                }
                                self.pending_future = Some(f);
                                return Ok(Flow::Await);
                            }
                        }
                    }
                    // 协程：把它的帧压进来当子帧，天然共享同一个任务帧栈，
                    // 于是它里头的 `等待` 挂起时整个任务一起挂起。
                    Value::Generator(g) => {
                        let g = g.clone();
                        let (done, is_coro, ret) = {
                            let b = g.borrow();
                            (b.done, b.is_coroutine, b.return_value.clone())
                        };
                        if done {
                            frame!().stack.push(ret.unwrap_or(Value::None));
                        } else if !is_coro {
                            // 普通生成器：照旧驱动到结束。
                            let out = self.drive_coroutine(&g)?;
                            frame!().stack.push(out);
                        } else {
                            let fr = { g.borrow_mut().frame.take() };
                            match fr {
                                Some(mut f) => {
                                    f.generator = false;
                                    f.await_target = Some(g.clone());
                                    self.frames.push(f);
                                }
                                None => frame!().stack.push(Value::None),
                            }
                        }
                    }
                    other => frame!().stack.push(other.clone()),
                }
            }
            Op::Yield => {
                let v = pop!();
                self.last_yield = Some(v);
                self.gen_finished = false;
                // 把当前帧整个存进生成器对象，退出执行循环实现「挂起」。
                if let Some(f) = self.frames.pop() {
                    match self.gen_stack.last() {
                        Some(g) => g.borrow_mut().frame = Some(f),
                        None => {
                            return Err(self.runtime_error(
                                "SystemError",
                                "在非生成器里出现让出",
                            ))
                        }
                    }
                }
                return Ok(Flow::Suspend);
            }
            Op::YieldFrom => {
                let v = pop!();
                let parent = match self.gen_stack.last() {
                    Some(g) => g.clone(),
                    None => {
                        return Err(
                            self.runtime_error("SystemError", "在非生成器里出现让出自")
                        )
                    }
                };
                if let Value::Generator(child) = &v {
                    parent.borrow_mut().delegate = Some(Delegate::Gen(child.clone()));
                } else {
                    let it = self.get_iter(&v)?;
                    parent.borrow_mut().delegate = Some(Delegate::Iter(it));
                }
                match self.drive_delegate(&parent) {
                    Ok(Some(y)) => {
                        // 委托目标让出了一个值：父生成器跟着挂起。
                        self.last_yield = Some(y);
                        self.gen_finished = false;
                        if let Some(f) = self.frames.pop() {
                            parent.borrow_mut().frame = Some(f);
                        }
                        return Ok(Flow::Suspend);
                    }
                    Ok(None) => {
                        // 委托结束，返回值已经压在栈上，继续执行。
                    }
                    Err(e) => {
                        parent.borrow_mut().delegate = None;
                        if self.handle_exception(e.clone())?.is_none() {
                            return Err(e);
                        }
                    }
                }
            }
            Op::PushHandler { target, kind, slot } => {
                let data = match slot {
                    Some(s) => frame!().locals.get(s).cloned(),
                    None => None,
                };
                frame!().handlers.push(Handler {
                    target,
                    kind,
                    data,
                });
            }
            Op::PopHandler => {
                frame!().handlers.pop();
            }
            Op::PopException => {
                // 只退出「正在处理」状态；异常值早在处理器体开头就丢弃了。
                frame!().handled_exc.pop();
            }
            Op::FinallyEnd { .. } => {
                // `finally` 收尾：正常路径继续往下走。
            }
            Op::Raise => {
                let v = pop!();
                let mut err = self.exception_value_to_error(&v)?;
                self.push_trace_frame(&mut err);
                self.attach_implicit_context(&mut err);
                self.sync_chain_from_instance(&mut err, &v);
                return Err(err);
            }
            Op::RaiseFrom => {
                let exc = pop!();
                let cause = pop!();
                let mut err = self.exception_value_to_error(&exc)?;
                self.push_trace_frame(&mut err);
                self.attach_implicit_context(&mut err);
                // 显式原因：写入 `__原因__`，并标记「抑制上下文」——
                // 对应 CPython 的 `raise ... from ...`（含 `from None`）。
                if let Value::Instance(i) = &exc {
                    let inst = i.borrow();
                    let mut d = inst.dict.borrow_mut();
                    d.insert("__原因__".to_string(), cause.clone());
                    d.insert("__cause__".to_string(), cause);
                    d.insert("__抑制上下文__".to_string(), Value::Bool(true));
                    d.insert("__suppress_context__".to_string(), Value::Bool(true));
                }
                self.sync_chain_from_instance(&mut err, &exc);
                return Err(err);
            }
            Op::Reraise => {
                let cur = self.frames.last().and_then(|f| f.handled_exc.last()).cloned();
                return match cur {
                    Some(v) => Err(self.exception_value_to_error(&v)?),
                    None => Err(self.runtime_error("RuntimeError", "没有正在处理的异常")),
                };
            }
            Op::SetPendingExc => {
                frame!().stack.pop();
            }
            Op::Import(i) => {
                let name = frame!().code.names[i].clone();
                // 导入 包.子 要先把整条链都导进来，但**绑定的名字是顶层包**
                // （与 Python 一致：import a.b 之后只有  可见）。
                let full = self.import_module(&name)?;
                let top = name.split('.').next().unwrap_or(name.as_str()).to_string();
                let m = if top == name { full } else { self.import_module(&top)? };
                frame!().stack.push(m);
            }
            Op::ImportFrom {
                module,
                name,
                level,
            } => {
                let mname = match frame!().code.consts.get(module) {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                let attr = match frame!().code.consts.get(name) {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                let full = self.resolve_import_name(mname.as_str(), level)?;
                let v = self.import_member(&full, &attr)?;
                frame!().stack.push(v);
            }
            Op::ImportStar { module, level } => {
                let mname = match frame!().code.consts.get(module) {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                let mname = self.resolve_import_name(mname.as_str(), level)?;
                let module = self.import_module(&mname)?;
                if let Value::Module(mm) = &module {
                    let items: Vec<(String, Value)> = mm
                        .borrow()
                        .dict
                        .borrow()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (k, v) in items {
                        if !k.starts_with('_') {
                            self.globals.borrow_mut().insert(k, v);
                        }
                    }
                }
            }
            Op::Assert(msg) => {
                let v = pop!();
                if !self.is_truthy(&v)? {
                    let text = match msg {
                        Some(i) => match frame!().code.consts.get(i) {
                            Some(Value::Str(s)) => s.to_string(),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    let e = if text.is_empty() {
                        self.runtime_error("AssertionError", "断言失败")
                    } else {
                        self.runtime_error("AssertionError", text)
                    };
                    return Err(e);
                }
            }
            Op::AssertFail => {
                let v = pop!();
                let text = self.to_str(&v)?;
                return Err(self.runtime_error("AssertionError", text));
            }
            Op::CheckExcept { target, bind, fail } => {
                let typ = pop!();
                let exc = frame!().stack.last().cloned().unwrap_or(Value::None);
                if self.exception_matches(&exc, &typ)? {
                    if let Some(slot) = bind {
                        let f = frame!();
                        if slot < f.locals.len() {
                            f.locals[slot] = exc;
                        }
                    }
                    frame!().pc = target;
                } else {
                    // 不匹配：跳到下一个 `except` 的类型判断（或最后抛出）。
                    frame!().pc = fail;
                }
            }
            Op::CheckStar { target, fail, bind, rest } => {
                let typ = pop!();
                let exc = frame!().stack.last().cloned().unwrap_or(Value::None);
                // 首次进入分派块时把异常组拆成子异常列表，之后每个分支
                // 都在这份「剩余」列表上继续拆。
                let current = frame!().locals.get(rest).cloned().unwrap_or(Value::None);
                let rest_list = match current {
                    Value::List(l) => l,
                    _ => {
                        let items = self.excgroup_call("剥", vec![exc.clone()])?;
                        let l = match items {
                            Value::List(l) => l,
                            other => Rc::new(RefCell::new(self.iterate_to_vec(&other)?)),
                        };
                        if rest < frame!().locals.len() {
                            frame!().locals[rest] = Value::List(l.clone());
                        }
                        l
                    }
                };
                let split = self.excgroup_call(
                    "拆开",
                    vec![Value::new_list(rest_list.borrow().clone()), typ.clone()],
                )?;
                let (matched, remains) = match split {
                    Value::Tuple(t) if t.len() == 2 => (t[0].clone(), t[1].clone()),
                    other => {
                        let shown = self.repr_of(&other)?;
                        return Err(self.runtime_error(
                            "SystemError",
                            format!("异常组拆分返回了意外的值：{}", shown),
                        ));
                    }
                };
                let matched_items = match &matched {
                    Value::List(l) => l.borrow().clone(),
                    _ => Vec::new(),
                };
                if matched_items.is_empty() {
                    frame!().pc = fail;
                } else {
                    let group = self.excgroup_call("成组", vec![matched.clone(), exc.clone()])?;
                    let f = frame!();
                    if bind < f.locals.len() {
                        f.locals[bind] = group;
                    }
                    if rest < f.locals.len() {
                        f.locals[rest] = remains.clone();
                    }
                    frame!().pc = target;
                }
            }
            Op::StarEnd { rest } => {
                let exc = pop!();
                let remains = frame!().locals.get(rest).cloned().unwrap_or(Value::None);
                let count = match &remains {
                    Value::List(l) => l.borrow().len(),
                    _ => 0,
                };
                if count > 0 {
                    // 还有没人认领的子异常：把剩下的重新包成组抛出。
                    let err = match self.excgroup_call("重抛", vec![exc, remains]) {
                        Ok(_) => self.runtime_error("RuntimeError", "异常组里还有未处理的异常"),
                        Err(e) => e,
                    };
                    return Err(err);
                }
            }
            Op::CatchAll { target, bind } => {
                let exc = frame!().stack.last().cloned().unwrap_or(Value::None);
                if let Some(slot) = bind {
                    let f = frame!();
                    if slot < f.locals.len() {
                        f.locals[slot] = exc;
                    }
                }
                frame!().pc = target;
            }
            Op::SetupWith => {
                let ctx = pop!();
                let enter = self.special(&ctx, "__进入__", "__enter__")?;
                let exit = self.special(&ctx, "__退出__", "__exit__")?;
                let exit_bound = match &exit {
                    Some(e) => self.bind_descriptor(e, &ctx)?,
                    None => Value::None,
                };
                let result = match enter {
                    Some(f) => self.call_value(&f, vec![ctx.clone()], vec![])?,
                    None => ctx.clone(),
                };
                // 栈序：先压 `__进入__` 的返回值，再压退出可调用对象（它在栈顶，
                // 紧跟着的 `StoreFast(exit_slot)` 正好把它存起来）。
                frame!().stack.push(result);
                frame!().stack.push(exit_bound);
            }
            Op::SetupWithAsync => {
                let ctx = pop!();
                let enter = self.get_attr(&ctx, "__异步进入__")?;
                let exit = self.get_attr(&ctx, "__异步退出__")?;
                let entered = self.call_value(&enter, vec![], vec![])?;
                let result = self.await_value(entered)?;
                // 栈序：先压 `__进入异步__` 的结果，再压退出可调用对象。
                frame!().stack.push(result);
                frame!().stack.push(exit);
            }
            Op::EndWithAsync { exit_slot } => {
                let exit = frame!().locals.get(exit_slot).cloned().unwrap_or(Value::None);
                let r = self.call_value(&exit, vec![Value::None, Value::None, Value::None], vec![])?;
                self.await_value(r)?;
            }
            Op::EndWith { exit_slot } => {
                let exit = frame!().locals.get(exit_slot).cloned().unwrap_or(Value::None);
                self.call_value(&exit, vec![Value::None, Value::None, Value::None], vec![])?;
            }
            Op::MakeFunction {
                code,
                ndefaults,
                nkwdefaults,
                closure,
                ..
            } => {
                let kwdefaults_v = popn!(nkwdefaults);
                let defaults_v = popn!(ndefaults);
                let code_obj = {
                    let f = frame!();
                    f.code.codes.get(code).cloned()
                };
                let code_obj = match code_obj {
                    Some(c) => c,
                    None => {
                        return Err(self.runtime_error("SystemError", "找不到嵌套代码对象"));
                    }
                };
                let cells: Vec<Rc<RefCell<Value>>> = {
                    let f = frame!();
                    closure
                        .iter()
                        .filter_map(|i| f.cells.get(*i).cloned())
                        .collect()
                };
                // 仅关键字参数的默认值：按 `code.kwdefault_names` 的顺序配对。
                let mut kwdefaults: Vec<(String, Value)> = Vec::new();
                for (i, name) in code_obj.kwdefault_names.iter().enumerate() {
                    if let Some(v) = kwdefaults_v.get(i) {
                        kwdefaults.push((name.clone(), v.clone()));
                    }
                }
                let f = Function {
                    name: code_obj.name.clone(),
                    qualname: code_obj.qualname.clone(),
                    code: code_obj,
                    globals: frame!().globals.clone(),
                    closure: cells,
                    defaults: defaults_v,
                    kwdefaults,
                    doc: None,
                };
                frame!().stack.push(Value::Function(Rc::new(f)));
            }
            Op::MakeClass { code, nbases, name, kwnames } => {
                let kwvals = popn!(kwnames.len());
                let bases = popn!(nbases);
                let code_obj = {
                    let f = frame!();
                    f.code.codes.get(code).cloned()
                };
                let code_obj = match code_obj {
                    Some(c) => c,
                    None => {
                        return Err(self.runtime_error("SystemError", "找不到类的代码对象"));
                    }
                };
                let (cname, kw_names) = {
                    let f = frame!();
                    let cname = match f.code.consts.get(name) {
                        Some(Value::Str(s)) => s.to_string(),
                        _ => code_obj.name.clone(),
                    };
                    let kws: Vec<String> = kwnames
                        .iter()
                        .map(|i| f.code.names[*i].clone())
                        .collect();
                    (cname, kws)
                };
                // 类关键字：`元类=` 单独取出来，其余转给 `__准备__` 与 `__初始化子类__`。
                let mut kwargs: Vec<(String, Value)> = Vec::new();
                for (n, v) in kw_names.into_iter().zip(kwvals) {
                    kwargs.push((n, v));
                }
                let meta_kw = kwargs
                    .iter()
                    .position(|(k, _)| k == "元类" || k == "metaclass");
                let explicit_meta = meta_kw.map(|i| kwargs.remove(i).1);
                // 基类必须是类型。
                let mut base_types = Vec::new();
                for b in &bases {
                    match b {
                        Value::Type(t) => base_types.push(t.clone()),
                        other => {
                            return Err(self.runtime_error(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", other.type_name()),
                            ))
                        }
                    }
                }
                // 元类：显式指定优先；否则取所有基类元类里最派生的那个。
                let type_t = self.btypes.type_type.clone();
                let meta = match explicit_meta {
                    Some(Value::Type(m)) => m,
                    Some(other) => {
                        return Err(self.runtime_error(
                            "TypeError",
                            format!("元类必须是类型，得到的是{}", other.type_name()),
                        ))
                    }
                    None => {
                        let mut m = type_t.clone();
                        for b in &base_types {
                            let bm = b
                                .metaclass
                                .borrow()
                                .clone()
                                .unwrap_or_else(|| type_t.clone());
                            if !bm.mro.borrow().iter().any(|x| Rc::ptr_eq(x, &type_t)) {
                                continue;
                            }
                            if bm.mro.borrow().iter().any(|x| Rc::ptr_eq(x, &m)) {
                                m = bm;
                            }
                        }
                        m
                    }
                };
                // `__准备__`：元类上的实现（若有）先造命名空间。
                // 按 CPython 的调用约定传 `(元类, 名字, 基类元组, **类关键字)`。
                let bases_tuple = Value::Tuple(Rc::new(bases.clone()));
                let ns = match meta.lookup_special("__准备__", "__prepare__") {
                    Some(mut prep) => {
                        let cm_func = match &prep {
                            Value::Instance(i) => {
                                let is_cm =
                                    i.borrow().class.name.borrow().as_str() == "类方法";
                                if is_cm {
                                    i.borrow().dict.borrow().get("函数").cloned()
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        };
                        if let Some(f) = cm_func {
                            prep = f;
                        }
                        self.call_value(
                            &prep,
                            vec![
                                Value::Type(meta.clone()),
                                Value::Str(Rc::from(cname.as_str())),
                                bases_tuple.clone(),
                            ],
                            kwargs.clone(),
                        )?
                    }
                    None => Value::new_dict(PyDict::new()),
                };
                match &ns {
                    Value::Dict(_) => {}
                    Value::Instance(i) => {
                        let has = i
                            .borrow()
                            .class
                            .lookup_special("__设置项__", "__setitem__")
                            .is_some();
                        if !has {
                            return Err(self.runtime_error(
                                "TypeError",
                                "`__准备__` 必须返回字典或支持 `__设置项__` 的映射",
                            ));
                        }
                    }
                    other => {
                        return Err(self.runtime_error(
                            "TypeError",
                            format!(
                                "`__准备__` 必须返回字典或映射，得到的是{}",
                                other.type_name()
                            ),
                        ))
                    }
                }
                // 执行类体，再把命名空间交给元类建类。
                let (ns, entries) = self.exec_class_body(&code_obj, ns)?;
                self.pending_class_entries = Some(entries);
                let result = self.call_value(
                    &Value::Type(meta.clone()),
                    vec![Value::Str(Rc::from(cname.as_str())), bases_tuple, ns],
                    kwargs,
                );
                self.pending_class_entries = None;
                let result = result?;
                // 让直接写在类体里的函数知道「自己定义在哪个类」，零参 `超级()` 要用。
                if let Value::Type(t) = &result {
                    for child in &code_obj.codes {
                        *child.defining_class.borrow_mut() = Some(t.clone());
                    }
                }
                frame!().stack.push(result);
            }
            Op::IterToTuple => {
                let v = pop!();
                let items = self.iterate_to_vec(&v)?;
                frame!().stack.push(Value::Tuple(Rc::new(items)));
            }
            Op::TupleToList => {
                let v = pop!();
                let items = match v {
                    Value::Tuple(t) => t.as_ref().clone(),
                    other => vec![other],
                };
                frame!().stack.push(Value::new_list(items));
            }
            Op::ListToTuple => {
                let v = pop!();
                let items = match v {
                    Value::List(l) => l.borrow().clone(),
                    other => vec![other],
                };
                frame!().stack.push(Value::Tuple(Rc::new(items)));
            }
            Op::TupleToSet => {
                let v = pop!();
                let items = match v {
                    Value::Tuple(t) => t.as_ref().clone(),
                    other => vec![other],
                };
                let mut set = Vec::new();
                for it in items {
                    if !set.contains(&it) {
                        set.push(it);
                    }
                }
                frame!().stack.push(Value::new_set(set));
            }
            Op::ToDict => {
                let v = pop!();
                let mut d = PyDict::new();
                if let Value::Dict(src) = &v {
                    for (k, val) in src.borrow().items() {
                        d.insert(k, val);
                    }
                }
                frame!().stack.push(Value::new_dict(d));
            }
            Op::DictMerge => {
                let b = pop!();
                let a = pop!();
                let mut d = PyDict::new();
                if let Value::Dict(x) = &a {
                    for (k, v) in x.borrow().items() {
                        d.insert(k, v);
                    }
                }
                if let Value::Dict(x) = &b {
                    for (k, v) in x.borrow().items() {
                        d.insert(k, v);
                    }
                }
                frame!().stack.push(Value::new_dict(d));
            }
            Op::ConcatTuples { count } => {
                let items = popn!(count);
                let mut out = Vec::new();
                for it in items {
                    match it {
                        Value::Tuple(t) => out.extend(t.iter().cloned()),
                        other => out.push(other),
                    }
                }
                frame!().stack.push(Value::Tuple(Rc::new(out)));
            }
            Op::Unpack { count, star } => {
                let v = pop!();
                let src = self.iterate_to_vec(&v)?;
                let mut vals: Vec<Value> = Vec::new();
                match star {
                    None => {
                        for x in src.into_iter().take(count) {
                            vals.push(x);
                        }
                    }
                    Some(s) => {
                        // `a, *b, c = …`：星号吃掉中间的一段。
                        let n = count;
                        let tail_len = n.saturating_sub(s + 1);
                        if src.len() + 1 < n {
                            return Err(self.runtime_error(
                                "ValueError",
                                format!("解包时值太少：需要 {} 个，得到 {} 个", n, src.len()),
                            ));
                        }
                        let split = src.len() - tail_len;
                        let head_end = s.min(split);
                        for x in src[..head_end].iter() {
                            vals.push(x.clone());
                        }
                        let middle: Vec<Value> = src[head_end..split].to_vec();
                        vals.push(Value::new_list(middle));
                        for x in src[split..].iter() {
                            vals.push(x.clone());
                        }
                    }
                }
                // **逆序**压栈：首个元素在栈顶。
                for it in vals.into_iter().rev() {
                    frame!().stack.push(it);
                }
            }
            Op::GetItem => {
                let idx = pop!();
                let obj = pop!();
                let v = self.get_item(&obj, &idx)?;
                frame!().stack.push(v);
            }
            Op::Len => {
                let obj = pop!();
                let n = self.iterate_to_vec(&obj)?.len();
                frame!().stack.push(Value::Int(n as i64));
            }
            Op::SetItem => {
                let value = pop!();
                let idx = pop!();
                let obj = pop!();
                self.set_item(&obj, &idx, value)?;
            }
            Op::DelItem => {
                let idx = pop!();
                let obj = pop!();
                self.del_item(&obj, &idx)?;
            }
            Op::ListAppend(slot) => {
                let v = pop!();
                let f = frame!();
                if let Some(Value::List(l)) = f.locals.get(slot) {
                    l.borrow_mut().push(v);
                }
            }
            Op::ListExtend(slot) => {
                let v = pop!();
                let items = self.iterate_to_vec(&v)?;
                let f = frame!();
                if let Some(Value::List(l)) = f.locals.get(slot) {
                    l.borrow_mut().extend(items);
                }
            }
            Op::SetAdd(slot) => {
                let v = pop!();
                let f = frame!();
                if let Some(Value::Set(s)) = f.locals.get(slot) {
                    s.borrow_mut().insert(v);
                }
            }
            Op::DictSetItem(slot) => {
                let value = pop!();
                let key = pop!();
                let f = frame!();
                if let Some(Value::Dict(d)) = f.locals.get(slot) {
                    d.borrow_mut().insert(key, value);
                }
            }
            Op::DictUpdate(slot) => {
                let v = pop!();
                // 字典解包要按键值对合并；`iterate_to_vec` 对字典只给键。
                let pairs: Vec<(Value, Value)> = match &v {
                    Value::Dict(src) => src.borrow().items(),
                    other => {
                        let items = self.iterate_to_vec(other)?;
                        items
                            .into_iter()
                            .filter_map(|it| match it {
                                Value::Tuple(t) if t.len() == 2 => {
                                    Some((t[0].clone(), t[1].clone()))
                                }
                                _ => None,
                            })
                            .collect()
                    }
                };
                let f = frame!();
                if let Some(Value::Dict(d)) = f.locals.get(slot) {
                    for (k, val) in pairs {
                        d.borrow_mut().insert(k, val);
                    }
                }
            }
            Op::ListCompPush => {
                // 保留操作码，语义与 `ListAppend` 相同。
            }
        }
        Ok(Flow::Continue)
    }

    // —— 垃圾回收 ——

    /// 从所有根出发做一次标记-清除，回收只能被自己引用的环状垃圾。
    ///
    /// 返回这次清掉的对象数。调用方应当保证处在**指令边界**上（安全点）。
    pub fn collect_garbage(&mut self) -> usize {
        let mut roots: Vec<Value> = Vec::new();
        for (k, v) in self.globals.borrow().iter() {
            roots.push(Value::Str(Rc::from(k.as_str())));
            roots.push(v.clone());
        }
        for v in self.builtins.borrow().values() {
            roots.push(v.clone());
        }
        for v in self.modules.borrow().values() {
            roots.push(v.clone());
        }
        for f in self.frames.iter() {
            push_frame_roots(f, &mut roots);
        }
        if let Some(f) = self.finished.as_ref() {
            push_frame_roots(f, &mut roots);
        }
        for g in self.gen_stack.iter() {
            let b = g.borrow();
            if let Some(f) = b.frame.as_ref() {
                push_frame_roots(f, &mut roots);
            }
            if let Some(rv) = b.return_value.as_ref() {
                roots.push(rv.clone());
            }
        }
        if let Some(v) = self.last_yield.as_ref() {
            roots.push(v.clone());
        }
        if let Some(v) = self.last_popped.as_ref() {
            roots.push(v.clone());
        }
        if let Some(e) = self.last_error.as_ref() {
            if let Some(v) = e.payload.as_ref() {
                roots.push(v.clone());
            }
        }
        crate::gc::collect(&roots)
    }

    // —— 名字查找 ——

    /// 在**指定**的全局命名空间里找名字（先全局、再内建）。
    ///
    /// 必须按帧来找：模块 `甲` 里的函数读的是 `甲` 的全局命名空间，
    /// 而不是「当前 `self.globals`」—— 导入多个模块之后 `self.globals`
    /// 指向主程序那一份，用错就会报「名字没有定义」。
    fn lookup_in(
        &mut self,
        globals: &Rc<RefCell<HashMap<String, Value>>>,
        name: &str,
    ) -> Result<Value, RuntimeError> {
        if let Some(v) = globals.borrow().get(name) {
            return Ok(v.clone());
        }
        if let Some(v) = self.builtins.borrow().get(name) {
            return Ok(v.clone());
        }
        Err(self.runtime_error(
            "NameError",
            format!(
                "名字 “{}” 没有定义{}",
                name,
                crate::spec::hint_suffix(name)
            ),
        ))
    }

    // —— 类命名空间映射 ——

    /// 从类命名空间映射里读一个名字。映射可以是字典，也可以是带
    /// `__获取项__` 的实例（`__准备__` 返回的自定义映射）。
    fn ns_lookup(&mut self, ns: &Value, name: &str) -> Result<Option<Value>, RuntimeError> {
        match ns {
            Value::Dict(d) => {
                let key = Value::Str(Rc::from(name));
                Ok(d.borrow().get(&key).cloned())
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__获取项__", "__getitem__") {
                    let key = Value::Str(Rc::from(name));
                    // 缺键通常抛 `键错误`，类体的名字查找要退回全局命名空间。
                    match self.call_value(&f, vec![ns.clone(), key], vec![]) {
                        Ok(v) => Ok(Some(v)),
                        Err(_) => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    /// 往类命名空间映射里写一个名字。
    fn ns_set(&mut self, ns: &Value, name: &str, value: &Value) -> Result<(), RuntimeError> {
        match ns {
            Value::Dict(d) => {
                let key = Value::Str(Rc::from(name));
                d.borrow_mut().insert(key, value.clone());
                Ok(())
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__设置项__", "__setitem__") {
                    let key = Value::Str(Rc::from(name));
                    self.call_value(&f, vec![ns.clone(), key, value.clone()], vec![])?;
                    Ok(())
                } else {
                    Err(self.runtime_error(
                        "TypeError",
                        "类命名空间必须是字典或支持 __设置项__ 的映射",
                    ))
                }
            }
            _ => Err(self.runtime_error(
                "TypeError",
                "类命名空间必须是字典或支持 __设置项__ 的映射",
            )),
        }
    }

    /// 从类命名空间映射里删一个名字。
    fn ns_delete(&mut self, ns: &Value, name: &str) -> Result<(), RuntimeError> {
        match ns {
            Value::Dict(d) => {
                let key = Value::Str(Rc::from(name));
                d.borrow_mut().remove(&key);
                Ok(())
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__删除项__", "__delitem__") {
                    let key = Value::Str(Rc::from(name));
                    // 删除不存在的键时忽略（`删除 名字` 的语义由调用方决定）。
                    let _ = self.call_value(&f, vec![ns.clone(), key], vec![]);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    // —— 属性 ——

    /// 取属性。
    pub fn get_attr(&mut self, obj: &Value, name: &str) -> Result<Value, RuntimeError> {
        match obj {
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if t.name.borrow().as_str() == "超级" {
                    return self.super_attr(inst, name);
                }
                match name {
                    "__类__" => return Ok(Value::Type(t.clone())),
                    "__字典__" => {
                        let mut d = PyDict::new();
                        for (k, v) in inst.borrow().dict.borrow().iter() {
                            d.insert(Value::Str(Rc::from(k.as_str())), v.clone());
                        }
                        return Ok(Value::new_dict(d));
                    }
                    // 异常链：CPython 里没设过也返回 `None`，不会报属性错误。
                    "__原因__" | "__上下文__"
                        if t.is_exception =>
                    {
                        return Ok(inst
                            .borrow()
                            .dict
                            .borrow()
                            .get(name)
                            .cloned()
                            .unwrap_or(Value::None))
                    }
                    "__抑制上下文__" | "__suppress_context__" if t.is_exception => {
                        return Ok(inst
                            .borrow()
                            .dict
                            .borrow()
                            .get(name)
                            .cloned()
                            .unwrap_or(Value::Bool(false)))
                    }
                    _ => {}
                }
                // 1. 数据描述符优先。
                if let Some(desc) = t.lookup_in_mro(name) {
                    if crate::types::is_data_descriptor(&desc) {
                        return self.bind_descriptor(&desc, obj);
                    }
                }
                // 2. 实例字典。
                if let Some(v) = inst.borrow().dict.borrow().get(name) {
                    return Ok(v.clone());
                }
                // 3. 类型 MRO（普通方法要绑定）。
                if let Some(v) = t.lookup_in_mro(name) {
                    return self.bind_descriptor(&v, obj);
                }
                // 4. `__获取属性__` 兜底。
                if let Some(f) = t.lookup_special("__获取属性__", "__getattr__") {
                    return self.call_value(
                        &f,
                        vec![obj.clone(), Value::Str(Rc::from(name))],
                        vec![],
                    );
                }
                Err(self.runtime_error(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                obj.type_name(),
                name,
                crate::spec::hint_suffix(name)
            ),
                ))
            }
            Value::Type(t) => {
                // 类对象的内建属性：比类型字典优先。
                match name {
                    "__名称__" | "__限定名__" => {
                        return Ok(Value::Str(Rc::from(self.display_type_name(&t).as_str())))
                    }
                    "__模块__" => {
                        return Ok(t
                            .dict
                            .borrow()
                            .get("__模块__")
                            .cloned()
                            .unwrap_or_else(|| Value::Str(Rc::from("内建"))))
                    }
                    "__文档__" => {
                        return Ok(t
                            .dict
                            .borrow()
                            .get("__文档__")
                            .cloned()
                            .unwrap_or(Value::None))
                    }
                    "__基类__" => {
                        let bases: Vec<Value> = t
                            .bases
                            .borrow()
                            .iter()
                            .map(|b| Value::Type(b.clone()))
                            .collect();
                        return Ok(Value::Tuple(Rc::new(bases)));
                    }
                    "__方法解析顺序__" => {
                        let mro: Vec<Value> = t
                            .mro
                            .borrow()
                            .iter()
                            .map(|b| Value::Type(b.clone()))
                            .collect();
                        return Ok(Value::Tuple(Rc::new(mro)));
                    }
                    "__类__" => {
                        return Ok(Value::Type(self.type_of(obj)));
                    }
                    _ => {}
                }
                // 元类的数据描述符优先于类自己的字典（CPython 的查找顺序）。
                let meta = self.type_of(obj);
                if let Some(desc) = meta.lookup_in_mro(name) {
                    if crate::types::is_data_descriptor(&desc) {
                        return self.bind_descriptor(&desc, obj);
                    }
                }
                if let Some(v) = t.lookup_in_mro(name) {
                    // 类上访问描述符：`__获取描述器__(描述符, 空, 类)`。
                    // 这样 `类.类方法` 绑定到类、`类.静态方法` 原样返回、`类.属性` 返回属性对象。
                    if let Value::Instance(_) = v {
                        let dt = self.type_of(&v);
                        if let Some(g) = dt.lookup_special("__获取描述器__", "__get__") {
                            return self.call_value(
                                &g,
                                vec![v.clone(), Value::None, Value::Type(t.clone())],
                                vec![],
                            );
                        }
                    }
                    return Ok(v);
                }
                // 类自己的字典里没有：看元类（元类方法会绑定到类对象）。
                if let Some(v) = meta.lookup_in_mro(name) {
                    return self.bind_descriptor(&v, obj);
                }
                Err(self.runtime_error(
                    "AttributeError",
                    format!(
                "类型 “{}” 没有属性 “{}”{}",
                t.name.borrow(),
                name,
                crate::spec::hint_suffix(name)
            ),
                ))
            }
            Value::Module(m) => {
                if let Some(v) = m.borrow().dict.borrow().get(name) {
                    return Ok(v.clone());
                }
                Err(self.runtime_error(
                    "AttributeError",
                    format!(
                "模块 “{}” 没有属性 “{}”{}",
                m.borrow().name,
                name,
                crate::spec::hint_suffix(name)
            ),
                ))
            }
            Value::Complex(re, im) => match name {
                "实部" => Ok(Value::Float(*re)),
                "虚部" => Ok(Value::Float(*im)),
                "模" => Ok(Value::Float(re.hypot(*im))),
                _ => {
                    let t = self.type_of(obj);
                    if let Some(v) = t.lookup_in_mro(name) {
                        return self.bind_descriptor(&v, obj);
                    }
                    Err(self.runtime_error(
                        "AttributeError",
                        format!(
                "复数 没有属性 “{}”{}",
                name,
                crate::spec::hint_suffix(name)
            ),
                    ))
                }
            },
            Value::Fraction(num, den) => match name {
                "分子" => Ok(Value::Int(*num)),
                "分母" => Ok(Value::Int(*den)),
                _ => {
                    let t = self.type_of(obj);
                    if let Some(v) = t.lookup_in_mro(name) {
                        return self.bind_descriptor(&v, obj);
                    }
                    Err(self.runtime_error(
                        "AttributeError",
                        format!(
                "分数 没有属性 “{}”{}",
                name,
                crate::spec::hint_suffix(name)
            ),
                    ))
                }
            },
            Value::Dict(d) => {
                // 字典的点号访问：CPython 没有这个语法，但源语言里
                // 库函数返回的字典用点号取字段更顺手，这里作为扩展支持。
                let key = Value::Str(Rc::from(name));
                if let Some(v) = d.borrow().get(&key) {
                    return Ok(v.clone());
                }
                // 字典自己的方法（`键`/`值`/`项目` 等）走类型字典。
                let t = self.type_of(obj);
                if let Some(v) = t.lookup_in_mro(name) {
                    return self.bind_descriptor(&v, obj);
                }
                Err(self.runtime_error(
                    "AttributeError",
                    format!(
                "字典 没有属性 “{}”{}",
                name,
                crate::spec::hint_suffix(name)
            ),
                ))
            }
            Value::Str(_) | Value::Bytes(_) | Value::List(_) | Value::Tuple(_)
            | Value::Set(_) | Value::Generator(_) | Value::ByteArray(_) | Value::FrozenSet(_)
            | Value::Decimal(_, _) | Value::MemoryView(_) | Value::Int(_) | Value::Float(_)
            | Value::Bool(_) => {
                // 内建类型的方法直接挂在自己的类型字典里。
                let t = self.type_of(obj);
                if let Some(v) = t.lookup_in_mro(name) {
                    return self.bind_descriptor(&v, obj);
                }
                Err(self.runtime_error(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                obj.type_name(),
                name,
                crate::spec::hint_suffix(name)
            ),
                ))
            }
            other => Err(self.runtime_error(
                "AttributeError",
                format!(
                "{} 没有属性 “{}”{}",
                other.type_name(),
                name,
                crate::spec::hint_suffix(name)
            ),
            )),
        }
    }

    /// 设属性。
    pub fn set_attr(&mut self, obj: &Value, name: &str, value: Value) -> Result<(), RuntimeError> {
        match obj {
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                // 数据描述符优先。
                if let Some(desc) = t.lookup_in_mro(name) {
                    if crate::types::is_data_descriptor(&desc) {
                        // 注意：`__设置描述器__` 在**描述符自己的类型**上，不在实例的类型上。
                        let dt = self.type_of(&desc);
                        if let Some(s) = dt.lookup_special("__设置描述器__", "__set__") {
                            self.call_value(&s, vec![desc.clone(), obj.clone(), value], vec![])?;
                            return Ok(());
                        }
                    }
                }
                if let Some(f) = t.lookup_special("__设置属性__", "__setattr__") {
                    self.call_value(
                        &f,
                        vec![obj.clone(), Value::Str(Rc::from(name)), value],
                        vec![],
                    )?;
                    return Ok(());
                }
                // `__slots__`：只允许出现声明过的字段（以及 MRO 上任一类型的类属性）。
                if let Some(allowed) = slots_of(&t) {
                    if !allowed.iter().any(|s| s == name) && t.lookup_in_mro(name).is_none() {
                        return Err(self.runtime_error(
                            "AttributeError",
                            format!(
                                "{} 用了 __槽位__，不能添加字段 “{}”（允许：{}）",
                                t.name.borrow(),
                                name,
                                allowed.join("、")
                            ),
                        ));
                    }
                }
                inst.borrow_mut().dict.borrow_mut().insert(name.to_string(), value);
                Ok(())
            }
            Value::Module(m) => {
                m.borrow_mut()
                    .dict
                    .borrow_mut()
                    .insert(name.to_string(), value);
                Ok(())
            }
            Value::Type(t) => {
                // 给类设属性（`计数.总数 = ...`）。CPython 里这是完全合法的。
                t.dict.borrow_mut().insert(name.to_string(), value);
                Ok(())
            }
            other => Err(self.runtime_error(
                "AttributeError",
                format!("不能给{}设置属性 “{}”", other.type_name(), name),
            )),
        }
    }

    /// 删属性。
    pub fn del_attr(&mut self, obj: &Value, name: &str) -> Result<(), RuntimeError> {
        match obj {
            Value::Instance(inst) => {
                inst.borrow_mut().dict.borrow_mut().remove(name);
                Ok(())
            }
            Value::Module(m) => {
                m.borrow_mut().dict.borrow_mut().remove(name);
                Ok(())
            }
            other => Err(self.runtime_error(
                "AttributeError",
                format!("不能删除{}的属性 “{}”", other.type_name(), name),
            )),
        }
    }

    /// 把描述符绑定到实例。
    pub fn bind_descriptor(&mut self, desc: &Value, obj: &Value) -> Result<Value, RuntimeError> {
        match desc {
            Value::Function(_) | Value::Builtin(_) => Ok(Value::BoundMethod(Rc::new(BoundMethod {
                func: desc.clone(),
                self_obj: obj.clone(),
            }))),
            Value::Instance(i) => {
                let t = i.borrow().class.clone();
                if let Some(getter) = t.lookup_special("__获取描述器__", "__get__") {
                    // 槽的第一个参数恒是「描述符自己」，之后才是 (对象, 属主)。
                    let owner = self.type_of(obj);
                    return self.call_value(
                        &getter,
                        vec![desc.clone(), obj.clone(), Value::Type(owner)],
                        vec![],
                    );
                }
                Ok(desc.clone())
            }
            _ => Ok(desc.clone()),
        }
    }

    /// `超级` 对象的属性访问：从指定类的**下一个**类型开始沿 MRO 找。
    fn super_attr(
        &mut self,
        inst: &Rc<RefCell<crate::value::Instance>>,
        name: &str,
    ) -> Result<Value, RuntimeError> {
        let (cls, obj) = {
            let i = inst.borrow();
            let d = i.dict.borrow();
            (d.get("类").cloned(), d.get("对象").cloned())
        };
        let cls = match cls {
            Some(Value::Type(t)) => t,
            _ => return Err(self.runtime_error("TypeError", "超级：第一个参数必须是类")),
        };
        let obj = match obj {
            Some(v) => v,
            None => return Err(self.runtime_error("TypeError", "超级：缺少对象")),
        };
        // 选 MRO：与 CPython 的 `super(type, obj)` 一致——类对象先用它
        // **自己的** MRO（`__初始化子类__` 里的 `超级()`、元类 `__新建__`
        // 里的 `超级()` 都属于这种），自己的 MRO 里找不到 `cls` 时再退回
        // 元类的 MRO（元类 `__初始化__(cls, ...)` 里 `obj` 是刚建的类）。
        let meta = self.type_of(&obj);
        let start = match &obj {
            Value::Type(tt) if tt.mro.borrow().iter().any(|t| Rc::ptr_eq(t, &cls)) => tt.clone(),
            _ => meta,
        };
        let mro = start.mro.borrow().clone();
        let pos = match mro.iter().position(|t| Rc::ptr_eq(t, &cls)) {
            Some(p) => p,
            None => {
                return Err(self.runtime_error(
                    "TypeError",
                    format!(
                        "超级：{} 不是 {} 的基类",
                        cls.name.borrow(),
                        start.name.borrow()
                    ),
                ))
            }
        };
        for ty in mro.iter().skip(pos + 1) {
            if let Some(v) = ty.dict.borrow().get(name).cloned() {
                return self.bind_descriptor(&v, &obj);
            }
        }
        Err(self.runtime_error(
            "AttributeError",
            format!(
                "超级({}) 没有属性 “{}”{}",
                cls.name.borrow(),
                name,
                crate::spec::hint_suffix(name)
            ),
        ))
    }

    /// 从**当前帧**按名字读一个局部（含闭包单元），零参 `超级()` 要用。
    pub fn frame_local(
        &self,
        code: &Rc<CodeObject>,
        name: &str,
    ) -> Result<Value, RuntimeError> {
        let f = match self.frames.last() {
            Some(f) => f,
            None => return Err(self.runtime_error("RuntimeError", "当前没有正在执行的帧")),
        };
        if let Some(i) = code.varnames.iter().position(|n| n == name) {
            return Ok(f.locals.get(i).cloned().unwrap_or(Value::None));
        }
        if let Some(i) = code.cellvars.iter().position(|n| n == name) {
            let idx = code.freevars.len() + i;
            return Ok(f.cells.get(idx).map(|c| c.borrow().clone()).unwrap_or(Value::None));
        }
        if let Some(i) = code.freevars.iter().position(|n| n == name) {
            return Ok(f.cells.get(i).map(|c| c.borrow().clone()).unwrap_or(Value::None));
        }
        Ok(Value::None)
    }

    /// 查找特殊方法（中文名优先）。
    pub fn special(&self, obj: &Value, cn: &str, en: &str) -> Result<Option<Value>, RuntimeError> {
        let t = self.type_of(obj);
        Ok(t.lookup_special(cn, en))
    }

    // —— 下标 ——

    /// 把索引值归一成整数：`真`/`假` 当 0/1，自定义对象走 `__索引__` 槽。
    pub fn normalize_index(&mut self, idx: &Value) -> Result<Value, RuntimeError> {
        match idx {
            Value::Int(_) => Ok(idx.clone()),
            Value::Bool(b) => Ok(Value::Int(*b as i64)),
            Value::Instance(i) => {
                let t = i.borrow().class.clone();
                if let Some(f) = t.lookup_special("__索引__", "__index__") {
                    let r = self.call_value(&f, vec![idx.clone()], vec![])?;
                    return self.normalize_index(&r);
                }
                Ok(idx.clone())
            }
            _ => Ok(idx.clone()),
        }
    }

    pub fn get_item(&mut self, obj: &Value, idx: &Value) -> Result<Value, RuntimeError> {
        let idx = &self.normalize_index(idx)?;
        match obj {
            // 惰性范围按下标取值：先算长度、再算偏移，不materialize。
            Value::Iterator(it) => {
                let borrowed = it.borrow();
                if let crate::value::IteratorSource::Range { current, end, step } = borrowed.source
                {
                    let n = if step > 0 {
                        if end <= current { 0 } else { (end - current + step - 1) / step }
                    } else if end >= current {
                        0
                    } else {
                        (current - end + (-step) - 1) / (-step)
                    };
                    if matches!(idx, Value::Slice { .. }) {
                        // 切片：范围本身不materialize，切片时才展开成列表。
                        let mut items = Vec::new();
                        let mut cur = current;
                        while (step > 0 && cur < end) || (step < 0 && cur > end) {
                            items.push(Value::Int(cur));
                            cur += step;
                        }
                        drop(borrowed);
                        let list = Value::new_list(items);
                        return self.get_item(&list, idx);
                    }
                    let Value::Int(i) = idx else {
                        return Err(self.runtime_error("TypeError", "范围的索引必须是整数"));
                    };
                    let i = if *i < 0 { i + n } else { *i };
                    if i < 0 || i >= n {
                        return Err(self.runtime_error(
                            "IndexError",
                            format!("范围索引越界：{}", i),
                        ));
                    }
                    return Ok(Value::Int(current + i * step));
                }
                drop(borrowed);
                Err(self.runtime_error("TypeError", "这个迭代器不支持下标"))
            }
            Value::List(l) => {
                let items = l.borrow();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        Ok(items[i as usize].clone())
                    }
                    Value::Slice { .. } => {
                        let out = self.slice_items(&items, idx)?;
                        Ok(Value::new_list(out))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Tuple(t) => {
                let items = t.as_ref().clone();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("元组索引越界：{}", i),
                            ));
                        }
                        Ok(items[i as usize].clone())
                    }
                    Value::Slice { .. } => {
                        let out = self.slice_items(&items, idx)?;
                        Ok(Value::Tuple(Rc::new(out)))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("元组的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Str(s) => {
                let chars: Vec<char> = s.chars().collect();
                match idx {
                    Value::Int(i) => {
                        let n = chars.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("文本索引越界：{}", i),
                            ));
                        }
                        Ok(Value::Str(Rc::from(chars[i as usize].to_string().as_str())))
                    }
                    Value::Slice { .. } => {
                        let out = self.slice_items(&chars, idx)?;
                        Ok(Value::Str(Rc::from(out.iter().collect::<String>().as_str())))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("文本的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Bytes(b) => {
                let items: Vec<Value> = b.iter().map(|x| Value::Int(*x as i64)).collect();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("字节串索引越界：{}", i),
                            ));
                        }
                        Ok(items[i as usize].clone())
                    }
                    Value::Slice { .. } => {
                        let out = self.slice_items(&items, idx)?;
                        Ok(Value::Bytes(Rc::new(
                            out.iter().map(|v| v.as_int().unwrap_or(0) as u8).collect(),
                        )))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("字节串的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::ByteArray(b) => {
                let items: Vec<Value> = b
                    .borrow()
                    .iter()
                    .map(|x| Value::Int(*x as i64))
                    .collect();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        Ok(items[i as usize].clone())
                    }
                    Value::Slice { .. } => {
                        let out = self.slice_items(&items, idx)?;
                        Ok(Value::ByteArray(Rc::new(RefCell::new(
                            out.iter().map(|v| v.as_int().unwrap_or(0) as u8).collect(),
                        ))))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::MemoryView(m) => {
                match idx {
                    Value::Int(i) => {
                        if m.shape.len() > 1 {
                            // 多维：返回降一维的子视图（与 CPython 一致）。
                            let n = m.len() as i64;
                            let i = if *i < 0 { i + n } else { *i };
                            if i < 0 || i >= n {
                                return Err(self.runtime_error(
                                    "IndexError",
                                    format!("内存视图索引越界：{}", i),
                                ));
                            }
                            return Ok(Value::MemoryView(Rc::new(m.child(i as usize))));
                        }
                        let n = m.len() as i64;
                        let i = if *i < 0 { i + n } else { *i };
                        if i < 0 || i >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("内存视图索引越界：{}", i),
                            ));
                        }
                        match m.decode(i as usize) {
                            Some(v) => Ok(v),
                            None => Err(self.runtime_error(
                                "ValueError",
                                "无法解码内存视图元素",
                            )),
                        }
                    }
                    Value::Slice { .. } => {
                        if m.shape.len() > 1 && m.strides.first().copied() != Some(m.itemsize as isize) {
                            return Err(self.runtime_error(
                                "TypeError",
                                "多维内存视图切片暂只支持步长 1",
                            ));
                        }
                        let n = m.len() as i64;
                        let (start, stop, st) = self.slice_bounds(m.len(), idx)?;
                        let s = start.max(0).min(n) as usize;
                        let e = stop.max(s as i64).min(n) as usize;
                        if st > 0 {
                            Ok(Value::MemoryView(Rc::new(m.slice_first(
                                s,
                                e as isize,
                                st as isize,
                            ))))
                        } else {
                            let s2 = (start.max(0).min(n) as usize).min(n.saturating_sub(1) as usize);
                            let e2: isize = if stop < 0 { -1 } else { stop.min(n) as isize };
                            Ok(Value::MemoryView(Rc::new(m.slice_first(
                                s2,
                                e2,
                                st as isize,
                            ))))
                        }
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("内存视图的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Dict(d) => {
                if let Some(v) = d.borrow().get(idx) {
                    return Ok(v.clone());
                }
                // `__缺失__` 钩子。
                let t = self.btypes.dict_type.clone();
                if let Some(missing) = t.lookup_special("__缺失__", "__missing__") {
                    let dict_value = obj.clone();
                    return self.call_value(&missing, vec![dict_value, idx.clone()], vec![]);
                }
                {
                    let shown = self.repr_of(idx)?;
                    Err(self.runtime_error("KeyError", format!("字典里没有键 {}", shown)))
                }
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__获取项__", "__getitem__") {
                    return self.call_value(&f, vec![obj.clone(), idx.clone()], vec![]);
                }
                Err(self.runtime_error(
                    "TypeError",
                    format!("{} 不支持下标访问", obj.type_name()),
                ))
            }
            other => Err(self.runtime_error(
                "TypeError",
                format!("{} 不支持下标访问", other.type_name()),
            )),
        }
    }

    pub fn set_item(&mut self, obj: &Value, idx: &Value, value: Value) -> Result<(), RuntimeError> {
        let idx = &self.normalize_index(idx)?;
        match obj {
            Value::List(l) => {
                let mut items = l.borrow_mut();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        items[i as usize] = value;
                        Ok(())
                    }
                    Value::Slice { .. } => {
                        let new_items = self.iterate_to_vec(&value)?;
                        let old = items.clone();
                        let (start, stop, st) = self.slice_bounds(old.len(), idx)?;
                        let n = old.len() as i64;
                        // 收集被替换的位置。
                        let mut targets: Vec<i64> = Vec::new();
                        let mut i = start;
                        if st > 0 {
                            while i < stop && i < n {
                                targets.push(i);
                                i += st;
                            }
                        } else {
                            while i > stop && i >= 0 {
                                targets.push(i);
                                i += st;
                            }
                        }
                        let mut out: Vec<Value> = Vec::new();
                        let mut it = old.into_iter();
                        let mut new_it = new_items.into_iter();
                        let mut t = 0usize;
                        let mut pos = 0i64;
                        // 先复制到第一个替换点之前的部分。
                        while t < targets.len() && pos < targets[t] {
                            out.push(it.next().unwrap_or(Value::None));
                            pos += 1;
                        }
                        while t < targets.len() {
                            out.push(new_it.next().unwrap_or(Value::None));
                            // 跳过被替换的旧元素。
                            if pos < n {
                                it.next();
                            }
                            pos += 1;
                            t += 1;
                        }
                        // 复制剩余部分。
                        for x in it {
                            out.push(x);
                        }
                        *items = out;
                        Ok(())
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::ByteArray(b) => {
                let mut bytes = b.borrow_mut();
                match idx {
                    Value::Int(i) => {
                        let n = bytes.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        bytes[i as usize] = self.byte_from_value(&value)?;
                        Ok(())
                    }
                    Value::Slice { .. } => {
                        let new_items = self.iterate_to_vec(&value)?;
                        let (start, stop, st) = self.slice_bounds(bytes.len(), idx)?;
                        let mut targets: Vec<usize> = Vec::new();
                        let mut i = start;
                        if st > 0 {
                            while i < stop && i < bytes.len() as i64 {
                                targets.push(i as usize);
                                i += st;
                            }
                        } else {
                            while i > stop && i >= 0 {
                                targets.push(i as usize);
                                i += st;
                            }
                        }
                        if new_items.len() != targets.len() {
                            return Err(self.runtime_error(
                                "ValueError",
                                "字节数组的切片赋值必须等长（暂不支持改变长度）",
                            ));
                        }
                        for (pos, item) in targets.iter().zip(new_items.iter()) {
                            bytes[*pos] = self.byte_from_value(item)?;
                        }
                        Ok(())
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Dict(d) => {
                d.borrow_mut().insert(idx.clone(), value);
                Ok(())
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__设置项__", "__setitem__") {
                    self.call_value(&f, vec![obj.clone(), idx.clone(), value], vec![])?;
                    return Ok(());
                }
                Err(self.runtime_error(
                    "TypeError",
                    format!("{} 不支持下标赋值", obj.type_name()),
                ))
            }
            other => Err(self.runtime_error(
                "TypeError",
                format!("{} 不支持下标赋值", other.type_name()),
            )),
        }
    }

    pub fn del_item(&mut self, obj: &Value, idx: &Value) -> Result<(), RuntimeError> {
        let idx = &self.normalize_index(idx)?;
        match obj {
            Value::List(l) => {
                let mut items = l.borrow_mut();
                match idx {
                    Value::Int(i) => {
                        let n = items.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.runtime_error(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        items.remove(i as usize);
                        Ok(())
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", other.type_name()),
                    )),
                }
            }
            Value::Dict(d) => {
                if d.borrow_mut().remove(idx).is_none() {
                    let shown = self.repr_of(idx)?;
                    return Err(self.runtime_error("KeyError", format!("字典里没有键 {}", shown)));
                }
                Ok(())
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__删除项__", "__delitem__") {
                    self.call_value(&f, vec![obj.clone(), idx.clone()], vec![])?;
                    return Ok(());
                }
                Err(self.runtime_error(
                    "TypeError",
                    format!("{} 不支持下标删除", obj.type_name()),
                ))
            }
            other => Err(self.runtime_error(
                "TypeError",
                format!("{} 不支持下标删除", other.type_name()),
            )),
        }
    }

    /// 计算切片边界：返回 `(起始, 结束, 步长)`，结束为开区间。
    fn slice_bounds(&self, len: usize, idx: &Value) -> Result<(i64, i64, i64), RuntimeError> {
        let (lower, upper, step) = match idx {
            Value::Slice { lower, upper, step } => (lower, upper, step),
            _ => return Ok((0, len as i64, 1)),
        };
        let n = len as i64;
        let st = match step {
            Some(s) => s.as_int().unwrap_or(1),
            None => 1,
        };
        if st == 0 {
            return Err(self.runtime_error("ValueError", "切片的步长不能为 0"));
        }
        if st > 0 {
            let mut start = match lower {
                Some(v) => v.as_int().unwrap_or(0),
                None => 0,
            };
            let mut stop = match upper {
                Some(v) => v.as_int().unwrap_or(n),
                None => n,
            };
            if start < 0 {
                start += n;
                if start < 0 {
                    start = 0;
                }
            }
            if stop < 0 {
                stop += n;
                if stop < 0 {
                    stop = 0;
                }
            }
            Ok((start.min(n), stop.min(n), st))
        } else {
            // Python 的规则：负步长时缺省的起点是「末尾」，缺省的终点是「0 之前」（-1）。
            // 这个 -1 是**哨兵**，绝不能被当成显式负索引去加 n —— 否则 `[::-1]` 会算成空列表。
            let mut start = match lower {
                Some(v) => v.as_int().unwrap_or(n - 1),
                None => n - 1,
            };
            let stop = match upper {
                Some(v) => {
                    let mut s = v.as_int().unwrap_or(-1);
                    if s < 0 {
                        s += n;
                        if s < 0 {
                            s = -1;
                        }
                    }
                    s
                }
                None => -1,
            };
            if start < 0 {
                start += n;
                if start < 0 {
                    start = -1;
                }
            }
            Ok((start.min(n - 1), stop, st))
        }
    }

    /// 按切片取出元素。
    fn slice_items<T: Clone>(&self, items: &[T], idx: &Value) -> Result<Vec<T>, RuntimeError> {
        let (start, stop, st) = self.slice_bounds(items.len(), idx)?;
        let n = items.len() as i64;
        let mut out = Vec::new();
        let mut i = start;
        if st > 0 {
            while i < stop && i < n {
                if i >= 0 {
                    out.push(items[i as usize].clone());
                }
                i += st;
            }
        } else {
            while i > stop && i >= 0 {
                if i < n {
                    out.push(items[i as usize].clone());
                }
                i += st;
            }
        }
        Ok(out)
    }

    // —— 迭代 ——

    /// 取迭代器。
    pub fn get_iter(&mut self, v: &Value) -> Result<Value, RuntimeError> {
        let it = match v {
            Value::Iterator(_) => v.clone(),
            Value::Generator(g) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Gen {
                    value: Value::Generator(g.clone()),
                },
            }))),
            Value::List(l) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: l.borrow().clone(),
                    index: 0,
                },
            }))),
            Value::Tuple(t) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: t.as_ref().clone(),
                    index: 0,
                },
            }))),
            Value::Set(s) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: s.borrow().to_vec(),
                    index: 0,
                },
            }))),
            Value::FrozenSet(s) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: s.as_ref().clone(),
                    index: 0,
                },
            }))),
            Value::Str(s) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Str {
                    chars: s.chars().collect(),
                    index: 0,
                },
            }))),
            Value::Bytes(b) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: b.iter().map(|x| Value::Int(*x as i64)).collect(),
                    index: 0,
                },
            }))),
            Value::ByteArray(b) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: b
                        .borrow()
                        .iter()
                        .map(|x| Value::Int(*x as i64))
                        .collect(),
                    index: 0,
                },
            }))),
            Value::MemoryView(m) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: if m.shape.len() > 1 {
                        (0..m.len())
                            .map(|i| Value::MemoryView(Rc::new(m.child(i))))
                            .collect()
                    } else {
                        (0..m.elem_count())
                            .filter_map(|i| m.decode_elem(i))
                            .collect()
                    },
                    index: 0,
                },
            }))),
            Value::Dict(d) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Dict {
                    items: d.borrow().keys(),
                    index: 0,
                },
            }))),
            Value::DictView(d, kind) => Value::Iterator(Rc::new(RefCell::new(PyIterator {
                source: IteratorSource::Seq {
                    items: crate::value::dict_view_items(d, *kind),
                    index: 0,
                },
            }))),
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                // 优先用 `__迭代器__`。
                if let Some(f) = t.lookup_special("__迭代器__", "__iter__") {
                    let r = self.call_value(&f, vec![v.clone()], vec![])?;
                    return Ok(r);
                }
                // 其次用 `__下一个__`。
                if t.lookup_special("__下一个__", "__next__").is_some() {
                    return Ok(Value::Iterator(Rc::new(RefCell::new(PyIterator {
                        source: IteratorSource::Custom { obj: v.clone() },
                    }))));
                }
                // 否则按序列处理。
                if let Some(Value::List(l)) = inst.borrow().payload.borrow().as_ref() {
                    let items = l.borrow().clone();
                    return Ok(Value::Iterator(Rc::new(RefCell::new(PyIterator {
                        source: IteratorSource::Seq { items, index: 0 },
                    }))));
                }
                return Err(self.runtime_error(
                    "TypeError",
                    format!("{} 不是可迭代对象", v.type_name()),
                ));
            }
            other => {
                return Err(self.runtime_error(
                    "TypeError",
                    format!("{} 不是可迭代对象", other.type_name()),
                ))
            }
        };
        Ok(it)
    }

    /// 取下一个值。返回 `None` 表示迭代结束。
    pub fn iter_next(&mut self, it: &Value) -> Result<Option<Value>, RuntimeError> {
        let iter = match it {
            Value::Iterator(i) => i.clone(),
            _ => return Ok(None),
        };
        // 生成器要先取出句柄、放掉对迭代器的借用，再恢复它的帧。
        let gen = {
            let b = iter.borrow();
            match &b.source {
                IteratorSource::Gen { value } => match value {
                    Value::Generator(g) => Some(g.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        if let Some(g) = gen {
            return self.resume_generator(&g);
        }
        let mut borrowed = iter.borrow_mut();
        match &mut borrowed.source {
            IteratorSource::Seq { items, index } => {
                if *index < items.len() {
                    let v = items[*index].clone();
                    *index += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            IteratorSource::Range {
                current,
                end,
                step,
            } => {
                let done = if *step > 0 { *current >= *end } else { *current <= *end };
                if done {
                    Ok(None)
                } else {
                    let v = Value::Int(*current);
                    *current += *step;
                    Ok(Some(v))
                }
            }
            IteratorSource::Dict { items, index } => {
                if *index < items.len() {
                    let v = items[*index].clone();
                    *index += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            IteratorSource::Str { chars, index } => {
                if *index < chars.len() {
                    let v = Value::Str(Rc::from(chars[*index].to_string().as_str()));
                    *index += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            IteratorSource::Gen { .. } => {
                // 上面已经处理过（生成器要先放掉借用再恢复帧）。
                Ok(None)
            }
            IteratorSource::Custom { obj } => {
                let obj = obj.clone();
                drop(borrowed);
                let t = self.type_of(&obj);
                if let Some(f) = t.lookup_special("__下一个__", "__next__") {
                    match self.call_value(&f, vec![obj], vec![]) {
                        Ok(v) => Ok(Some(v)),
                        Err(e) if e.exc_type.as_ref() == "StopIteration" => Ok(None),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// 把可迭代对象展开成 `Vec<Value>`。
    /// 让生成器跑到下一次 `让出`。
    ///
    /// 返回 `Ok(Some(v))` 表示让出了 `v`，`Ok(None)` 表示已经结束。
    pub fn resume_generator(
        &mut self,
        g: &Rc<RefCell<Generator>>,
    ) -> Result<Option<Value>, RuntimeError> {
        self.resume_generator_ex(g, None, None)
    }

    /// 推进 `让出自` 的委托目标一次（父帧仍在执行栈上，用于 `Op::YieldFrom`）。
    ///
    /// `Ok(Some(v))` 表示委托目标让出了 `v`；`Ok(None)` 表示委托已经结束，
    /// 结束值（子生成器的返回值，或普通迭代器的 `空`）已经压进父帧栈。
    fn drive_delegate(
        &mut self,
        g: &Rc<RefCell<Generator>>,
    ) -> Result<Option<Value>, RuntimeError> {
        let d = g.borrow().delegate.clone();
        match d {
            Some(Delegate::Gen(child)) => match self.resume_generator_ex(&child, None, None)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let rv = child.borrow().return_value.clone().unwrap_or(Value::None);
                    g.borrow_mut().delegate = None;
                    if let Some(f) = self.frames.last_mut() {
                        f.stack.push(rv);
                    }
                    Ok(None)
                }
            },
            Some(Delegate::Iter(it)) => match self.iter_next(&it)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().delegate = None;
                    if let Some(f) = self.frames.last_mut() {
                        f.stack.push(Value::None);
                    }
                    Ok(None)
                }
            },
            None => Ok(None),
        }
    }

    /// 父生成器挂在 `让出自` 上时，把恢复动作转发给委托目标。
    ///
    /// 返回 `Ok(Some(v))` 表示委托目标让出了 `v`（父生成器继续挂起），
    /// `Ok(None)` 表示委托结束（结束值已压进父帧，父生成器接着跑）。
    fn step_delegate(
        &mut self,
        g: &Rc<RefCell<Generator>>,
        sent: Option<Value>,
        thrown: Option<Value>,
    ) -> Result<Option<Value>, RuntimeError> {
        let d = g.borrow().delegate.clone();
        match d {
            Some(Delegate::Gen(child)) => match self.resume_generator_ex(&child, sent, thrown)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let rv = child.borrow().return_value.clone().unwrap_or(Value::None);
                    g.borrow_mut().delegate = None;
                    if let Some(f) = g.borrow_mut().frame.as_mut() {
                        f.stack.push(rv);
                    }
                    Ok(None)
                }
            },
            Some(Delegate::Iter(it)) => match self.iter_next(&it)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().delegate = None;
                    if let Some(f) = g.borrow_mut().frame.as_mut() {
                        f.stack.push(Value::None);
                    }
                    Ok(None)
                }
            },
            None => Ok(None),
        }
    }

    /// 让生成器前进，支持 `发送`（`send`）与 `抛出`（`throw`）/`关闭`（`close`）。
    ///
    /// - `sent`：从 `让出` 处恢复时要交给 `让出` 表达式的值；
    /// - `thrown`：在挂起点注入的异常（生成器内部的 `尝试` 能接住）。
    pub fn resume_generator_ex(
        &mut self,
        g: &Rc<RefCell<Generator>>,
        sent: Option<Value>,
        thrown: Option<Value>,
    ) -> Result<Option<Value>, RuntimeError> {
        let mut thrown = thrown;
        let mut pushed = false;
        // 挂在 `让出自` 上：先把动作转发给委托目标。
        if g.borrow().delegate.is_some() {
            match self.step_delegate(g, sent.clone(), thrown.take()) {
                Ok(Some(v)) => {
                    self.last_yield = Some(v.clone());
                    return Ok(Some(v));
                }
                Ok(None) => {
                    // 委托结束：结束值已经压进父帧栈，不能再压发送值。
                    g.borrow_mut().delegate = None;
                    pushed = true;
                }
                Err(e) => {
                    // 委托目标抛出的异常，按「在 `让出自` 处抛出」注入父生成器。
                    g.borrow_mut().delegate = None;
                    let exc = match e.payload.clone() {
                        Some(p) => p,
                        None => self.exceptions.make_instance(&e.exc_type, &e.message)?,
                    };
                    thrown = Some(exc);
                }
            }
        }
        let frame = {
            let mut b = g.borrow_mut();
            if b.done {
                return Ok(None);
            }
            if b.frame.is_none() {
                return Ok(None);
            }
            b.started = true;
            b.frame.take()
        };
        let mut frame = match frame {
            Some(f) => f,
            None => return Ok(None),
        };
        // 从 `让出` 处恢复：把发送的值压回栈上，作为 `让出` 表达式的值。
        // 注入异常时没有值可压——`让出` 处直接抛异常。
        if frame.pc > 0 && thrown.is_none() && !pushed {
            frame.stack.push(sent.unwrap_or(Value::None));
        }
        let base = self.frames.len();
        self.frames.push(frame);
        self.gen_stack.push(g.clone());
        self.last_yield = None;
        self.gen_finished = false;
        let result = (|| -> Result<(), RuntimeError> {
            if let Some(exc) = thrown {
                // 注入异常：生成器内部有处理器就跳进去，否则异常从这里出去。
                let err = self.exception_value_to_error(&exc)?;
                match self.handle_exception(err.clone())? {
                    Some(()) => {}
                    None => return Err(err),
                }
            }
            self.run(base)?;
            Ok(())
        })();
        self.gen_stack.pop();
        if let Err(e) = result {
            // 异常穿出生成器：它从此结束，帧不再保留。
            self.frames.truncate(base);
            let mut b = g.borrow_mut();
            b.done = true;
            b.frame = None;
            return Err(e);
        }
        if self.gen_finished && self.last_yield.is_none() {
            g.borrow_mut().done = true;
        }
        Ok(self.last_yield.take())
    }

    /// 跑一个任务，直到它结束或挂起在某个未来上。
    ///
    /// 任务的帧栈是它**私有**的：进入时搬到 `self.frames`，退出时搬回去。
    /// 这样「任务挂起」就等于「帧还留在任务里」，恢复时原样接着跑。
    pub fn resume_task(
        &mut self,
        task: &Rc<RefCell<crate::eventloop::Task>>,
    ) -> Result<(), RuntimeError> {
        let (outer, waiting) = {
            let mut t = task.borrow_mut();
            let frames = std::mem::take(&mut t.frames);
            (std::mem::replace(&mut self.frames, frames), t.waiting.take())
        };
        // 上次挂起是因为 `等待` 一个未来：这次恢复要把它的结果压回栈上
        // （`等待` 挂起时已经把未来从栈上弹掉了）。
        if let Some(f) = waiting {
            if let Some(r) = f.borrow().result() {
                if let Some(top) = self.frames.last_mut() {
                    top.stack.push(r);
                }
            }
        }
        self.task_mode = true;
        self.pending_future = None;
        let r = self.run(0);
        self.task_mode = false;
        let inner = std::mem::replace(&mut self.frames, outer);
        let suspended = self.pending_future.take();
        match r {
            Ok(v) => {
                let mut t = task.borrow_mut();
                t.frames = inner;
                if t.frames.is_empty() && suspended.is_none() {
                    t.done = true;
                    t.result = Some(v);
                } else {
                    t.waiting = suspended;
                }
                Ok(())
            }
            Err(e) => {
                let mut t = task.borrow_mut();
                t.frames.clear();
                t.done = true;
                Err(e)
            }
        }
    }

    /// 驱动一个等待对象（`等待` 的值）：协程跑到结束返回结果，其他值原样返回。
    pub fn await_value(&mut self, v: Value) -> Result<Value, RuntimeError> {
        match v {
            Value::Generator(g) => self.drive_coroutine(&g),
            other => Ok(other),
        }
    }

    /// 把协程跑到结束，返回它的返回值。
    ///
    /// 这是本实现的「事件循环」：没有真正的 I/O 调度，`等待` 就是把子协程
    /// 一路推到结束（子协程里再 `等待` 会递归驱动），语义与 CPython 一致，
    /// 只是没有并发。
    pub fn drive_coroutine(&mut self, g: &Rc<RefCell<Generator>>) -> Result<Value, RuntimeError> {
        loop {
            if g.borrow().done {
                break;
            }
            let step = self.resume_generator(g)?;
            if step.is_none() && g.borrow().done {
                break;
            }
        }
        let ret = g.borrow().return_value.clone();
        Ok(ret.unwrap_or(Value::None))
    }

    /// 把生成器函数变成一个生成器对象（此时**还不会执行函数体**）。
    pub fn make_generator(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value, RuntimeError> {
        let code = f.code.clone();
        let mut frame = Frame::new(code.clone(), f.globals.clone(), f.closure.clone());
        self.bind_arguments(&code, &f.defaults, args, kwargs, &mut frame)?;
        frame.generator = true;
        let g = Rc::new(RefCell::new(Generator {
            frame: Some(frame),
            done: false,
            name: f.qualname.clone(),
            return_value: None,
            is_coroutine: code.flags & crate::code::flags::COROUTINE != 0,
            started: false,
            delegate: None,
        }));
        crate::gc::register_generator(&g);
        Ok(Value::Generator(g))
    }

    pub fn iterate_to_vec(&mut self, v: &Value) -> Result<Vec<Value>, RuntimeError> {
        match v {
            Value::List(l) => Ok(l.borrow().clone()),
            Value::Tuple(t) => Ok(t.as_ref().clone()),
            Value::Set(s) => Ok(s.borrow().to_vec()),
            Value::FrozenSet(s) => Ok(s.as_ref().clone()),
            Value::Dict(d) => Ok(d.borrow().keys()),
            Value::Str(s) => Ok(s.chars().map(|c| Value::Str(Rc::from(c.to_string().as_str()))).collect()),
            other => {
                let it = self.get_iter(other)?;
                let mut out = Vec::new();
                loop {
                    match self.iter_next(&it)? {
                        Some(x) => out.push(x),
                        None => break,
                    }
                    if out.len() > 100_000_000 {
                        return Err(self.runtime_error("MemoryError", "展开的对象过大"));
                    }
                }
                Ok(out)
            }
        }
    }

    // —— 运算 ——

    /// 任意精度整数的二元运算。
    fn big_binary(&mut self, op: BinOp, a: &Value, b: &Value) -> Result<Value, RuntimeError> {
        use BinOp::*;
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => {
                return Err(self.runtime_error(
                    "TypeError",
                    format!("不支持的操作：{} 和 {}", a.type_name(), b.type_name()),
                ))
            }
        };
        match op {
            Add => Ok(Value::整数(x.加(&y))),
            Sub => Ok(Value::整数(x.减(&y))),
            Mul => Ok(Value::整数(x.乘(&y))),
            Div => {
                if y.是否为零() {
                    return Err(self.runtime_error("ZeroDivisionError", "除以零"));
                }
                Ok(Value::Float(x.到_f64() / y.到_f64()))
            }
            FloorDiv => {
                let (q, _) = self.big_divmod(&x, &y)?;
                Ok(Value::整数(q))
            }
            Mod => {
                let (_, r) = self.big_divmod(&x, &y)?;
                Ok(Value::整数(r))
            }
            Pow => self.big_pow(&Value::整数(x), &Value::整数(y)),
            LShift => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.runtime_error("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.runtime_error("OverflowError", "移位数超出范围"));
                }
                Ok(Value::整数(x.左移(n as u32)))
            }
            RShift => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.runtime_error("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.runtime_error("OverflowError", "移位数超出范围"));
                }
                let (q, _) = self.big_divmod(&x, &crate::bigint::大整数::一().左移(n as u32))?;
                Ok(Value::整数(q))
            }
            BitOr | BitXor | BitAnd => Err(self.runtime_error(
                "TypeError",
                "大整数的按位运算暂未实现（请先用 整数() 收窄到 64 位）",
            )),
            _ => Err(self.runtime_error("TypeError", "不支持的大整数运算")),
        }
    }

    /// 大整数整除与取余，按 Python 语义：商向下取整，余数与被除数同号。
    fn big_divmod(
        &mut self,
        x: &crate::bigint::大整数,
        y: &crate::bigint::大整数,
    ) -> Result<(crate::bigint::大整数, crate::bigint::大整数), RuntimeError> {
        if y.是否为零() {
            return Err(self.runtime_error("ZeroDivisionError", "整数除零"));
        }
        let (q, r) = x
            .除余(y)
            .ok_or_else(|| self.runtime_error("ZeroDivisionError", "整数除零"))?;
        if !r.是否为零() && (r.负 != y.负) {
            Ok((q.减(&crate::bigint::大整数::一()), r.加(y)))
        } else {
            Ok((q, r))
        }
    }

    /// 大整数幂：指数必须是非负且不大，结果位数也设上限。
    fn big_pow(&mut self, a: &Value, b: &Value) -> Result<Value, RuntimeError> {
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => return Err(self.runtime_error("TypeError", "乘方的操作数不是整数")),
        };
        if y.负 {
            return Ok(Value::Float(x.到_f64().powf(y.到_f64())));
        }
        let n = match y.到_i64() {
            Some(n) if n >= 0 => n as u32,
            _ => return Err(self.runtime_error("OverflowError", "乘方的指数太大")),
        };
        let bits = x.位长().saturating_mul(n as usize);
        if bits > 8_000_000 {
            return Err(self.runtime_error(
                "OverflowError",
                "乘方结果太大（超过 8 兆位），已拒绝计算",
            ));
        }
        Ok(Value::整数(x.幂(n)))
    }

    pub fn binary_op(&mut self, op: BinOp, a: &Value, b: &Value) -> Result<Value, RuntimeError> {
        use BinOp::*;
        // 任意精度整数：只要有一边是大整数，整体走高精度路径。
        if matches!(a, Value::Big(_)) || matches!(b, Value::Big(_)) {
            return self.big_binary(op, a, b);
        }
        // 内建类型的快速路径。
        match (op, a, b) {
            (Mod, Value::Str(f), other) => {
                return self.percent_format(f, other);
            }
            (BitOr, Value::Dict(x), Value::Dict(y)) => {
                let mut d = crate::value::PyDict::new();
                for (k, v) in x.borrow().items() {
                    d.insert(k, v);
                }
                for (k, v) in y.borrow().items() {
                    d.insert(k, v);
                }
                return Ok(Value::new_dict(d));
            }
            (Add, Value::Str(x), Value::Str(y)) => {
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                return Ok(Value::Str(Rc::from(s.as_str())));
            }
            (Add, Value::List(x), Value::List(y)) => {
                let mut v = x.borrow().clone();
                v.extend(y.borrow().iter().cloned());
                return Ok(Value::new_list(v));
            }
            (Add, Value::Tuple(x), Value::Tuple(y)) => {
                let mut v = x.as_ref().clone();
                v.extend(y.iter().cloned());
                return Ok(Value::Tuple(Rc::new(v)));
            }
            (Add, Value::Int(x), Value::Int(y)) => {
                return Ok(match x.checked_add(*y) {
                    Some(v) => Value::Int(v),
                    None => Value::整数(to_big(&Value::Int(*x)).加(&to_big(&Value::Int(*y)))),
                })
            }
            (Sub, Value::Int(x), Value::Int(y)) => {
                return Ok(match x.checked_sub(*y) {
                    Some(v) => Value::Int(v),
                    None => Value::整数(to_big(&Value::Int(*x)).减(&to_big(&Value::Int(*y)))),
                })
            }
            (Mul, Value::Int(x), Value::Int(y)) => {
                return Ok(match x.checked_mul(*y) {
                    Some(v) => Value::Int(v),
                    None => Value::整数(to_big(&Value::Int(*x)).乘(&to_big(&Value::Int(*y)))),
                })
            }
            (LShift, Value::Int(x), Value::Int(y)) => {
                if *y < 0 {
                    return Err(self.runtime_error("ValueError", "负数移位"));
                }
                if *y >= 127 {
                    return Ok(Value::整数(to_big(&Value::Int(*x)).左移(*y as u32)));
                }
                let wide = (*x as i128) << (*y as u32);
                return Ok(match i64::try_from(wide) {
                    Ok(v) => Value::Int(v),
                    Err(_) => Value::整数(to_big(&Value::Int(*x)).左移(*y as u32)),
                });
            }
            (RShift, Value::Int(x), Value::Int(y)) => {
                if *y < 0 {
                    return Err(self.runtime_error("ValueError", "负数移位"));
                }
                // 算术右移等价于「除以 2 的幂并向下取整」，负数也正确。
                if *y >= 63 {
                    return Ok(Value::Int(if *x < 0 { -1 } else { 0 }));
                }
                return Ok(Value::Int(*x >> (*y as u32)));
            }
            (BitOr, Value::Int(x), Value::Int(y)) => return Ok(Value::Int(*x | *y)),
            (BitXor, Value::Int(x), Value::Int(y)) => return Ok(Value::Int(*x ^ *y)),
            (BitAnd, Value::Int(x), Value::Int(y)) => return Ok(Value::Int(*x & *y)),
            (Mul, Value::Str(x), Value::Int(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                return Ok(Value::Str(Rc::from(x.repeat(n).as_str())));
            }
            (Mul, Value::List(x), Value::Int(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                let mut v = Vec::new();
                for _ in 0..n {
                    v.extend(x.borrow().iter().cloned());
                }
                return Ok(Value::new_list(v));
            }
            _ => {}
        }
        // 集合类运算：`集合`/`冻结集合`/字典视图（与 CPython 的 Set 抽象一致）。
        if matches!(op, BitOr | BitAnd | BitXor | Sub) {
            let sa = set_like_items(a);
            let sb = set_like_items(b);
            if let (Some(xs), Some(ys)) = (sa, sb) {
                let mut out: Vec<Value> = Vec::new();
                match op {
                    BitOr => {
                        for x in xs.iter().chain(ys.iter()) {
                            if !out.contains(x) {
                                out.push(x.clone());
                            }
                        }
                    }
                    BitAnd => {
                        for x in xs.iter() {
                            if ys.contains(x) && !out.contains(x) {
                                out.push(x.clone());
                            }
                        }
                    }
                    Sub => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !out.contains(x) {
                                out.push(x.clone());
                            }
                        }
                    }
                    BitXor => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !out.contains(x) {
                                out.push(x.clone());
                            }
                        }
                        for y in ys.iter() {
                            if !xs.contains(y) && !out.contains(y) {
                                out.push(y.clone());
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                return Ok(Value::new_set(out));
            }
        }
        if matches!(a, Value::Decimal(_, _)) || matches!(b, Value::Decimal(_, _)) {
            let (x, y) = match (as_decimal(a), as_decimal(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.runtime_error(
                        "TypeError",
                        format!(
                            "十进制不能与 {} 直接运算",
                            if matches!(a, Value::Decimal(_, _)) {
                                b.type_name()
                            } else {
                                a.type_name()
                            }
                        ),
                    ))
                }
            };
            if matches!(op, Add | Sub | Mul | Div | FloorDiv | Mod | Pow) {
                return self.decimal_op(op, x, y);
            }
        }
        if matches!(a, Value::Fraction(_, _)) || matches!(b, Value::Fraction(_, _)) {
            if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
                let (x, y) = (as_f64_any(a), as_f64_any(b));
                if let (Some(x), Some(y)) = (x, y) {
                    if matches!(op, Add | Sub | Mul | Div | FloorDiv | Mod | Pow) {
                        return self.number_op(
                            op,
                            crate::value::Number::Float(x),
                            crate::value::Number::Float(y),
                        );
                    }
                }
            } else if let (Some(x), Some(y)) = (as_fraction(a), as_fraction(b)) {
                if matches!(op, Add | Sub | Mul | Div | FloorDiv | Mod | Pow) {
                    return self.fraction_op(op, x, y);
                }
            }
        }
        // 数值塔。
        if matches!(a, Value::Complex(_, _)) || matches!(b, Value::Complex(_, _)) {
            if let (Some(x), Some(y)) = (as_complex(a), as_complex(b)) {
                if matches!(op, Add | Sub | Mul | Div | Pow) {
                    return self.complex_op(op, x, y);
                }
                return Err(self.runtime_error(
                    "TypeError",
                    "复数不支持整除、取模和移位",
                ));
            }
        }
        if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
            if matches!(op, Add | Sub | Mul | Div | FloorDiv | Mod | Pow) {
                return Ok(self.number_op(op, x, y)?);
            }
        }
        // 特殊方法分派。
        let (cn, en) = binop_slot(op);
        let ta = self.type_of(a);
        if let Some(f) = ta.lookup_special(cn, en) {
            let r = self.call_value(&f, vec![a.clone(), b.clone()], vec![])?;
            if !matches!(r, Value::NotImplemented) {
                return Ok(r);
            }
        }
        // 反向分派。
        if let Some((rcn, ren)) = binop_reflected(op) {
            let tb = self.type_of(b);
            if let Some(f) = tb.lookup_special(rcn, ren) {
                let r = self.call_value(&f, vec![b.clone(), a.clone()], vec![])?;
                if !matches!(r, Value::NotImplemented) {
                    return Ok(r);
                }
            }
        }
        Err(self.runtime_error(
            "TypeError",
            format!(
                "不支持的运算：{} {} {}",
                a.type_name(),
                op.symbol(),
                b.type_name()
            ),
        ))
    }

    /// `%` 字符串格式化（CPython 风格）。
    fn percent_format(&mut self, fmt: &str, arg: &Value) -> Result<Value, RuntimeError> {
        let mut used = 0usize;
        let (items, named) = match arg {
            Value::Tuple(t) => (t.as_ref().clone(), None),
            Value::Dict(d) => (Vec::new(), Some(d.clone())),
            other => (vec![other.clone()], None),
        };
        let mut out = String::new();
        let chars: Vec<char> = fmt.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c != '%' {
                out.push(c);
                i += 1;
                continue;
            }
            i += 1;
            if i < chars.len() && chars[i] == '%' {
                out.push('%');
                i += 1;
                continue;
            }
            let mut left = false;
            let mut plus = false;
            let mut space = false;
            let mut zero = false;
            while i < chars.len() {
                match chars[i] {
                    '-' => left = true,
                    '+' => plus = true,
                    ' ' => space = true,
                    '0' => zero = true,
                    '#' => {}
                    _ => break,
                }
                i += 1;
            }
            let mut width = 0usize;
            while i < chars.len() && chars[i].is_ascii_digit() {
                width = width * 10 + chars[i].to_digit(10).unwrap() as usize;
                i += 1;
            }
            let mut prec: Option<usize> = None;
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                let mut p = 0usize;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    p = p * 10 + chars[i].to_digit(10).unwrap() as usize;
                    i += 1;
                }
                prec = Some(p);
            }
            let mut key: Option<String> = None;
            if i < chars.len() && chars[i] == '(' {
                let mut k = String::new();
                i += 1;
                while i < chars.len() && chars[i] != ')' {
                    k.push(chars[i]);
                    i += 1;
                }
                i += 1;
                key = Some(k);
            }
            if i >= chars.len() {
                return Err(self.runtime_error("ValueError", "格式字符串在 % 处意外结束"));
            }
            let conv = chars[i];
            i += 1;
            let v = if let Some(k) = key {
                match &named {
                    Some(d) => {
                        match d.borrow().get(&Value::Str(Rc::from(k.as_str()))) {
                            Some(x) => x.clone(),
                            None => {
                                return Err(self.runtime_error(
                                    "KeyError",
                                    format!("格式字符串的键 “{}” 不存在", k),
                                ))
                            }
                        }
                    }
                    None => {
                        return Err(self.runtime_error(
                            "TypeError",
                            "命名格式需要字典参数",
                        ))
                    }
                }
            } else if used < items.len() {
                let v = items[used].clone();
                used += 1;
                v
            } else {
                return Err(self.runtime_error("TypeError", "格式字符串的参数不足"));
            };
            let body = self.percent_item(conv, &v, prec)?;
            out.push_str(&pad_text(body, width, left, zero, plus, space));
        }
        if named.is_none() && used < items.len() {
            return Err(self.runtime_error("TypeError", "格式字符串还有多余参数"));
        }
        Ok(Value::Str(Rc::from(out.as_str())))
    }

    fn percent_item(
        &mut self,
        conv: char,
        v: &Value,
        prec: Option<usize>,
    ) -> Result<String, RuntimeError> {
        let as_float = |v: &Value| -> Option<f64> { v.as_number().map(|n| n.as_f64()) };
        let as_int = |v: &Value| -> Option<i128> {
            match v {
                Value::Int(n) => Some(*n as i128),
                Value::Bool(b) => Some(if *b { 1 } else { 0 }),
                Value::Float(f) => Some(*f as i128),
                _ => None,
            }
        };
        match conv {
            's' => {
                let mut s = self.to_str(v)?;
                if let Some(p) = prec {
                    s = s.chars().take(p).collect();
                }
                Ok(s)
            }
            'r' | 'a' => self.repr_of(v),
            'd' | 'i' | 'u' => match v {
                Value::Big(b) => Ok(b.到文本()),
                _ => match as_int(v) {
                    Some(n) => Ok(n.to_string()),
                    None => Err(self.runtime_error(
                        "TypeError",
                        format!("%{} 需要整数", conv),
                    )),
                },
            },
            'x' | 'X' | 'o' => match v {
                Value::Big(_) => Err(self.runtime_error(
                    "TypeError",
                    "大整数的进制格式暂不支持",
                )),
                _ => match as_int(v) {
                    Some(n) => Ok(match conv {
                        'x' => format!("{:x}", n),
                        'X' => format!("{:X}", n),
                        _ => format!("{:o}", n),
                    }),
                    None => Err(self.runtime_error(
                        "TypeError",
                        format!("%{} 需要整数", conv),
                    )),
                },
            },
            'f' | 'F' => match as_float(v) {
                Some(x) => {
                    let p = prec.unwrap_or(6);
                    Ok(format!("{:.*}", p, x))
                }
                None => Err(self.runtime_error("TypeError", format!("%{} 需要数字", conv))),
            },
            'e' | 'E' => match as_float(v) {
                Some(x) => {
                    let p = prec.unwrap_or(6);
                    let s = format!("{:.*e}", p, x);
                    let (mant, exp) = s.split_once('e').unwrap_or((s.as_str(), "0"));
                    let e: i32 = exp.parse().unwrap_or(0);
                    let mut out = format!(
                        "{}e{}{:02}",
                        mant,
                        if e < 0 { '-' } else { '+' },
                        e.abs()
                    );
                    if conv == 'E' {
                        out = out.to_uppercase();
                    }
                    Ok(out)
                }
                None => Err(self.runtime_error("TypeError", format!("%{} 需要数字", conv))),
            },
            'g' | 'G' => match as_float(v) {
                Some(x) => {
                    let p = prec.unwrap_or(6).max(1);
                    Ok(format_g(x, p, conv == 'G'))
                }
                None => Err(self.runtime_error("TypeError", format!("%{} 需要数字", conv))),
            },
            'c' => match v {
                Value::Str(s) if s.chars().count() == 1 => Ok(s.to_string()),
                Value::Int(n) => match u32::try_from(*n).ok().and_then(char::from_u32) {
                    Some(c) => Ok(c.to_string()),
                    None => Err(self.runtime_error("ValueError", "%c 的整数超出范围")),
                },
                _ => Err(self.runtime_error("TypeError", "%c 需要整数或单字符文本")),
            },
            other => Err(self.runtime_error(
                "ValueError",
                format!("不支持的格式字符 “{}”", other),
            )),
        }
    }

    fn number_op(&mut self, op: BinOp, x: crate::value::Number, y: crate::value::Number) -> Result<Value, RuntimeError> {
        use crate::value::Number;
        use BinOp::*;
        let both_int = x.is_int() && y.is_int();
        match op {
            Add => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    return Ok(match a.checked_add(b) {
                        Some(v) => Value::Int(v),
                        None => Value::Float(a as f64 + b as f64),
                    });
                }
                Ok(Value::Float(x.as_f64() + y.as_f64()))
            }
            Sub => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    return Ok(match a.checked_sub(b) {
                        Some(v) => Value::Int(v),
                        None => Value::Float(a as f64 - b as f64),
                    });
                }
                Ok(Value::Float(x.as_f64() - y.as_f64()))
            }
            Mul => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    return Ok(match a.checked_mul(b) {
                        Some(v) => Value::Int(v),
                        None => Value::Float(a as f64 * b as f64),
                    });
                }
                Ok(Value::Float(x.as_f64() * y.as_f64()))
            }
            Div => {
                if y.as_f64() == 0.0 {
                    return Err(self.runtime_error("ZeroDivisionError", "除以零"));
                }
                Ok(Value::Float(x.as_f64() / y.as_f64()))
            }
            FloorDiv => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    if b == 0 {
                        return Err(self.runtime_error("ZeroDivisionError", "整数除以零"));
                    }
                    return Ok(Value::Int(py_divmod(a, b).0));
                }
                if y.as_f64() == 0.0 {
                    return Err(self.runtime_error("ZeroDivisionError", "整除的除数为零"));
                }
                Ok(Value::Float((x.as_f64() / y.as_f64()).floor()))
            }
            Mod => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    if b == 0 {
                        return Err(self.runtime_error("ZeroDivisionError", "整数取模除以零"));
                    }
                    return Ok(Value::Int(py_divmod(a, b).1));
                }
                // 浮点也一样：Python 的 `%` 结果与除数同号，不是 C 的 `fmod`。
                let (xf, yf) = (x.as_f64(), y.as_f64());
                if yf == 0.0 {
                    return Err(self.runtime_error("ZeroDivisionError", "浮点取模除以零"));
                }
                Ok(Value::Float(xf - (xf / yf).floor() * yf))
            }
            Pow => {
                if both_int {
                    let (a, b) = (x.as_i64(), y.as_i64());
                    if b >= 0 {
                        if let Some(v) = a.checked_pow(b as u32) {
                            return Ok(Value::Int(v));
                        }
                        // 溢出：走任意精度整数（Python 的整数幂就是精确的）。
                        return self.big_pow(&Value::Int(a), &Value::Int(b));
                    }
                }
                Ok(Value::Float(x.as_f64().powf(y.as_f64())))
            }
            _ => {
                let _ = Number::Int(0);
                Err(self.runtime_error("TypeError", "不支持的数值运算"))
            }
        }
    }

    /// 十进制数的四则运算与乘方。
    fn decimal_op(
        &mut self,
        op: BinOp,
        x: (i128, u32),
        y: (i128, u32),
    ) -> Result<Value, RuntimeError> {
        use BinOp::*;
        let overflow = || self.runtime_error("OverflowError", "十进制运算结果超出范围");
        let zero = |me: &mut Self| me.runtime_error("ZeroDivisionError", "十进制除以零");
        let make = |v: i128, s: u32| Value::Decimal(v, s);
        match op {
            Add | Sub => {
                let (x1, y1, s) = match decimal_align(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(overflow()),
                };
                let v = if matches!(op, Add) {
                    x1.checked_add(y1)
                } else {
                    x1.checked_sub(y1)
                };
                match v {
                    Some(v) => Ok(make(v, s)),
                    None => Err(overflow()),
                }
            }
            Mul => match x.0.checked_mul(y.0) {
                Some(v) => Ok(make(v, x.1 + y.1)),
                None => Err(overflow()),
            },
            Div => {
                if y.0 == 0 {
                    return Err(zero(self));
                }
                // 精确除法：尝试让结果为有限小数。
                let mut num = x.0;
                let mut den = y.0;
                let mut scale: i64 = x.1 as i64 - y.1 as i64;
                let mut extra: u32 = 0;
                loop {
                    if den != 0 && num % den == 0 {
                        break;
                    }
                    if extra >= 24 {
                        break;
                    }
                    match num.checked_mul(10) {
                        Some(n) => num = n,
                        None => return Err(overflow()),
                    }
                    scale += 1;
                    extra += 1;
                }
                let q = num / den;
                if scale < 0 {
                    let mut k = (-scale) as u32;
                    let mut coeff = q;
                    while k > 0 {
                        coeff = match coeff.checked_mul(10) {
                            Some(c) => c,
                            None => return Err(overflow()),
                        };
                        k -= 1;
                    }
                    Ok(make(coeff, 0))
                } else {
                    Ok(make(q, scale as u32))
                }
            }
            FloorDiv | Mod => {
                if y.0 == 0 {
                    return Err(zero(self));
                }
                let (x1, y1, s) = match decimal_align(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(overflow()),
                };
                let mut q = x1 / y1;
                let r = x1 % y1;
                if r != 0 && (r < 0) != (y1 < 0) {
                    q -= 1;
                }
                if matches!(op, FloorDiv) {
                    if s == 0 {
                        if q < i64::MIN as i128 || q > i64::MAX as i128 {
                            return Err(overflow());
                        }
                        return Ok(Value::Int(q as i64));
                    }
                    // 向下取整结果：floor(x/y)
                    let mut coeff = q;
                    let mut k = s;
                    while k > 0 {
                        coeff = match coeff.checked_mul(10) {
                            Some(c) => c,
                            None => return Err(overflow()),
                        };
                        k -= 1;
                    }
                    return Ok(make(coeff, s));
                }
                // 取模：x - floor(x/y) * y
                let rem = x1 - q * y1;
                Ok(make(rem, s))
            }
            Pow => {
                if y.1 != 0 {
                    return Err(self.runtime_error("TypeError", "十进制的乘方指数必须是整数"));
                }
                if y.0 < 0 {
                    return Err(self.runtime_error(
                        "TypeError",
                        "十进制的负指数乘方暂不支持",
                    ));
                }
                let mut acc: i128 = 1;
                let mut base = x.0;
                let mut scale = x.1 as i64;
                let mut k = y.0;
                while k > 0 {
                    if k & 1 == 1 {
                        match acc.checked_mul(base) {
                            Some(v) => acc = v,
                            None => return Err(overflow()),
                        }
                    }
                    match base.checked_mul(base) {
                        Some(v) => base = v,
                        None => return Err(overflow()),
                    }
                    scale = scale.saturating_mul(2);
                    k >>= 1;
                }
                if scale > u32::MAX as i64 {
                    return Err(overflow());
                }
                Ok(make(acc, scale as u32))
            }
            _ => Err(self.runtime_error("TypeError", "十进制不支持的运算")),
        }
    }

    /// 分数的四则运算与乘方。
    fn fraction_op(
        &mut self,
        op: BinOp,
        x: (i64, i64),
        y: (i64, i64),
    ) -> Result<Value, RuntimeError> {
        use BinOp::*;
        let overflow = || self.runtime_error("OverflowError", "分数运算结果超出 64 位整数范围");
        match op {
            Add => {
                let num = x.0 as i128 * y.1 as i128 + y.0 as i128 * x.1 as i128;
                let den = x.1 as i128 * y.1 as i128;
                match reduce_fraction(num, den) {
                    Some(f) => Ok(f),
                    None => Err(overflow()),
                }
            }
            Sub => {
                let num = x.0 as i128 * y.1 as i128 - y.0 as i128 * x.1 as i128;
                let den = x.1 as i128 * y.1 as i128;
                match reduce_fraction(num, den) {
                    Some(f) => Ok(f),
                    None => Err(overflow()),
                }
            }
            Mul => match reduce_fraction(x.0 as i128 * y.0 as i128, x.1 as i128 * y.1 as i128) {
                Some(f) => Ok(f),
                None => Err(overflow()),
            },
            Div => {
                if y.0 == 0 {
                    return Err(self.runtime_error("ZeroDivisionError", "分数除以零"));
                }
                match reduce_fraction(x.0 as i128 * y.1 as i128, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(overflow()),
                }
            }
            FloorDiv => {
                if y.0 == 0 {
                    return Err(self.runtime_error("ZeroDivisionError", "分数整除除数为零"));
                }
                // floor((xn/xd) / (yn/yd))
                let num = x.0 as i128 * y.1 as i128;
                let den = x.1 as i128 * y.0 as i128;
                let mut q = num / den;
                let r = num % den;
                if r != 0 && (r < 0) != (den < 0) {
                    q -= 1;
                }
                match i64::try_from(q) {
                    Ok(v) => Ok(Value::Int(v)),
                    Err(_) => Err(overflow()),
                }
            }
            Mod => {
                if y.0 == 0 {
                    return Err(self.runtime_error("ZeroDivisionError", "分数取模除数为零"));
                }
                let num = x.0 as i128 * y.1 as i128;
                let den = x.1 as i128 * y.0 as i128;
                let mut q = num / den;
                let r = num % den;
                if r != 0 && (r < 0) != (den < 0) {
                    q -= 1;
                }
                // x - floor(x/y) * y
                let fnum = num - q * den;
                match reduce_fraction(fnum, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(overflow()),
                }
            }
            Pow => {
                if y.1 != 1 {
                    return Err(self.runtime_error(
                        "TypeError",
                        "分数的乘方指数必须是整数",
                    ));
                }
                let mut n = y.0;
                if n < 0 {
                    if x.0 == 0 {
                        return Err(self.runtime_error("ZeroDivisionError", "零的负数次乘方"));
                    }
                    let inv = (x.1, x.0);
                    if inv.1 < 0 {
                        n = -n;
                        return self.fraction_op(Pow, (-inv.0, -inv.1), (n, 1));
                    }
                    return self.fraction_op(Pow, inv, (-n, 1));
                }
                if n > 64 {
                    return Err(self.runtime_error("OverflowError", "分数乘方指数过大"));
                }
                let mut acc = (1i128, 1i128);
                let mut base = (x.0 as i128, x.1 as i128);
                let mut k = n;
                while k > 0 {
                    if k & 1 == 1 {
                        acc = (acc.0 * base.0, acc.1 * base.1);
                    }
                    base = (base.0 * base.0, base.1 * base.1);
                    k >>= 1;
                    if acc.0.unsigned_abs() > i64::MAX as u128 || base.0.unsigned_abs() > i64::MAX as u128 {
                        return Err(overflow());
                    }
                }
                match reduce_fraction(acc.0, acc.1) {
                    Some(f) => Ok(f),
                    None => Err(overflow()),
                }
            }
            _ => Err(self.runtime_error("TypeError", "分数不支持的运算")),
        }
    }

    /// 复数的四则运算与乘方（`x`、`y` 为 `(实部, 虚部)`）。
    fn complex_op(
        &mut self,
        op: BinOp,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<Value, RuntimeError> {
        use BinOp::*;
        let make = |re: f64, im: f64| Value::Complex(re, im);
        match op {
            Add => Ok(make(x.0 + y.0, x.1 + y.1)),
            Sub => Ok(make(x.0 - y.0, x.1 - y.1)),
            Mul => Ok(make(
                x.0 * y.0 - x.1 * y.1,
                x.0 * y.1 + x.1 * y.0,
            )),
            Div => {
                let d = y.0 * y.0 + y.1 * y.1;
                if d == 0.0 {
                    return Err(self.runtime_error("ZeroDivisionError", "复数除以零"));
                }
                Ok(make(
                    (x.0 * y.0 + x.1 * y.1) / d,
                    (x.1 * y.0 - x.0 * y.1) / d,
                ))
            }
            Pow => {
                // 整数指数用重复乘法（结果精确），其余用极坐标 `exp(w ln z)`。
                if y.1 == 0.0 && y.0.fract() == 0.0 && y.0.abs() <= 64.0 {
                    let mut n = y.0.abs() as i64;
                    let mut base = x;
                    let mut acc = (1.0f64, 0.0f64);
                    while n > 0 {
                        if n & 1 == 1 {
                            acc = (
                                acc.0 * base.0 - acc.1 * base.1,
                                acc.0 * base.1 + acc.1 * base.0,
                            );
                        }
                        base = (
                            base.0 * base.0 - base.1 * base.1,
                            2.0 * base.0 * base.1,
                        );
                        n >>= 1;
                    }
                    if y.0 < 0.0 {
                        let d = acc.0 * acc.0 + acc.1 * acc.1;
                        if d == 0.0 {
                            return Err(self.runtime_error(
                                "ZeroDivisionError",
                                "复数的负数次乘方：底数为零",
                            ));
                        }
                        acc = (acc.0 / d, -acc.1 / d);
                    }
                    return Ok(make(acc.0, acc.1));
                }
                let r = (x.0 * x.0 + x.1 * x.1).sqrt();
                if r == 0.0 {
                    if y.0 > 0.0 {
                        return Ok(make(0.0, 0.0));
                    }
                    return Err(self.runtime_error("ZeroDivisionError", "零的负数次乘方"));
                }
                let th = x.1.atan2(x.0);
                let a = (y.0 * r.ln() - y.1 * th).exp();
                let b = y.0 * th + y.1 * r.ln();
                Ok(make(a * b.cos(), a * b.sin()))
            }
            _ => Err(self.runtime_error("TypeError", "复数不支持的运算")),
        }
    }

    pub fn unary_op(&mut self, op: UnOp, a: &Value) -> Result<Value, RuntimeError> {
        match op {
            UnOp::Not => Ok(Value::Bool(!self.is_truthy(a)?)),
            UnOp::UAdd => {
                if let Value::Decimal(v, s) = a {
                    return Ok(Value::Decimal(*v, *s));
                }
                if let Value::Fraction(num, den) = a {
                    return Ok(Value::Fraction(*num, *den));
                }
                if let Value::Complex(re, im) = a {
                    return Ok(Value::Complex(*re, *im));
                }
                if let Value::Big(b) = a {
                    return Ok(Value::Big(b.clone()));
                }
                if let Some(n) = a.as_number() {
                    return Ok(match n {
                        crate::value::Number::Int(i) => Value::Int(i),
                        crate::value::Number::Float(f) => Value::Float(f),
                    });
                }
                self.slot_unary(a, "__正数__", "__pos__")
            }
            UnOp::USub => {
                if let Value::Decimal(v, s) = a {
                    return Ok(Value::Decimal(-*v, *s));
                }
                if let Value::Fraction(num, den) = a {
                    return Ok(Value::Fraction(-*num, *den));
                }
                if let Value::Complex(re, im) = a {
                    return Ok(Value::Complex(-*re, -*im));
                }
                if let Value::Big(b) = a {
                    return Ok(Value::整数(b.取负()));
                }
                if let Some(n) = a.as_number() {
                    return Ok(match n {
                        crate::value::Number::Int(i) => Value::Int(-i),
                        crate::value::Number::Float(f) => Value::Float(-f),
                    });
                }
                self.slot_unary(a, "__负数__", "__neg__")
            }
            UnOp::Invert => {
                if let Value::Big(b) = a {
                    // 大整数的取反：`~x == -x - 1`。
                    let r = b.取负().减(&to_big(&Value::Int(1)));
                    return Ok(Value::整数(r));
                }
                if let Some(crate::value::Number::Int(i)) = a.as_number() {
                    return Ok(Value::Int(!i));
                }
                self.slot_unary(a, "__取反__", "__invert__")
            }
        }
    }

    fn slot_unary(&mut self, a: &Value, cn: &str, en: &str) -> Result<Value, RuntimeError> {
        let t = self.type_of(a);
        if let Some(f) = t.lookup_special(cn, en) {
            return self.call_value(&f, vec![a.clone()], vec![]);
        }
        Err(self.runtime_error(
            "TypeError",
            format!("{} 不支持这个一元运算", a.type_name()),
        ))
    }

    pub fn compare(&mut self, op: CmpOp, a: &Value, b: &Value) -> Result<Value, RuntimeError> {
        use CmpOp::*;
        match op {
            Is => return Ok(Value::Bool(value_identical(a, b))),
            IsNot => return Ok(Value::Bool(!value_identical(a, b))),
            In => return Ok(Value::Bool(self.contains(b, a)?)),
            NotIn => return Ok(Value::Bool(!self.contains(b, a)?)),
            _ => {}
        }
        // 自定义对象的比较走槽。
        if let Value::Instance(i) = a {
            let t = i.borrow().class.clone();
            let (cn, en) = match op {
                Eq => ("__等于__", "__eq__"),
                NotEq => ("__不等于__", "__ne__"),
                Lt => ("__小于__", "__lt__"),
                LtE => ("__小于等于__", "__le__"),
                Gt => ("__大于__", "__gt__"),
                GtE => ("__大于等于__", "__ge__"),
                _ => ("__等于__", "__eq__"),
            };
            if let Some(f) = t.lookup_special(cn, en) {
                let r = self.call_value(&f, vec![a.clone(), b.clone()], vec![])?;
                if !matches!(r, Value::NotImplemented) {
                    return Ok(Value::Bool(r.is_truthy()));
                }
            }
        }
        let result = match op {
            Eq => a == b,
            NotEq => a != b,
            Lt => self.compare_ordered(a, b)?.map(|o| o == std::cmp::Ordering::Less).unwrap_or(false),
            LtE => self.compare_ordered(a, b)?.map(|o| o != std::cmp::Ordering::Greater).unwrap_or(false),
            Gt => self.compare_ordered(a, b)?.map(|o| o == std::cmp::Ordering::Greater).unwrap_or(false),
            GtE => self.compare_ordered(a, b)?.map(|o| o != std::cmp::Ordering::Less).unwrap_or(false),
            _ => false,
        };
        Ok(Value::Bool(result))
    }

    fn compare_ordered(
        &self,
        a: &Value,
        b: &Value,
    ) -> Result<Option<std::cmp::Ordering>, RuntimeError> {
        if matches!(a, Value::Big(_)) || matches!(b, Value::Big(_)) {
            if let (Some(x), Some(y)) = (a.大整数值(), b.大整数值()) {
                return Ok(Some(x.cmp(&y)));
            }
            return Err(self.runtime_error(
                "TypeError",
                format!("无法比较 {} 和 {}", a.type_name(), b.type_name()),
            ));
        }
        if matches!(a, Value::Decimal(_, _)) || matches!(b, Value::Decimal(_, _)) {
            let (x, y) = match (as_decimal(a), as_decimal(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.runtime_error(
                        "TypeError",
                        "十进制只能与数字比较",
                    ))
                }
            };
            return Ok(decimal_cmp_parts(x.0, x.1, y.0, y.1));
        }
        if matches!(a, Value::Fraction(_, _)) || matches!(b, Value::Fraction(_, _)) {
            let (x, y) = match (as_fraction(a), as_fraction(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.runtime_error(
                        "TypeError",
                        "分数只能与数字比较",
                    ))
                }
            };
            let lhs = x.0 as i128 * y.1 as i128;
            let rhs = y.0 as i128 * x.1 as i128;
            return Ok(lhs.partial_cmp(&rhs));
        }
        if matches!(a, Value::Complex(_, _)) || matches!(b, Value::Complex(_, _)) {
            let (x, y) = match (as_complex(a), as_complex(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.runtime_error(
                        "TypeError",
                        "复数只能与数字比较",
                    ))
                }
            };
            if x.1 == 0.0 && y.1 == 0.0 {
                return Ok(x.0.partial_cmp(&y.0));
            }
            return Err(self.runtime_error(
                "TypeError",
                "复数之间不支持大小比较（只能比较是否相等）",
            ));
        }
        if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
            return Ok(x.as_f64().partial_cmp(&y.as_f64()));
        }
        if let (Value::Str(x), Value::Str(y)) = (a, b) {
            return Ok(Some(x.as_ref().cmp(y.as_ref())));
        }
        if let (Value::List(x), Value::List(y)) = (a, b) {
            let (x, y) = (x.borrow(), y.borrow());
            for (u, v) in x.iter().zip(y.iter()) {
                if u != v {
                    return Ok(if value_less(u, v) {
                        Some(std::cmp::Ordering::Less)
                    } else {
                        Some(std::cmp::Ordering::Greater)
                    });
                }
            }
            return Ok(Some(x.len().cmp(&y.len())));
        }
        Err(self.runtime_error(
            "TypeError",
            format!("无法比较 {} 和 {}", a.type_name(), b.type_name()),
        ))
    }

    /// `b` 是否包含 `a`。
    fn contains(&mut self, container: &Value, item: &Value) -> Result<bool, RuntimeError> {
        match container {
            // 惰性范围的成员判断用算术，不materialize。
            Value::Iterator(it) => {
                let borrowed = it.borrow();
                if let crate::value::IteratorSource::Range { current, end, step } = borrowed.source
                {
                    let Some(x) = item.大整数值().and_then(|b| b.到_i64()) else {
                        return Ok(false);
                    };
                    let inside = if step > 0 { x >= current && x < end } else { x <= current && x > end };
                    return Ok(inside && (x - current) % step == 0);
                }
                drop(borrowed);
                Ok(false)
            }
            Value::List(l) => Ok(l.borrow().contains(item)),
            Value::Tuple(t) => Ok(t.contains(item)),
            Value::Set(s) => Ok(s.borrow().contains(item)),
            Value::FrozenSet(s) => Ok(s.contains(item)),
            Value::Str(s) => match item {
                Value::Str(sub) => Ok(s.contains(sub.as_ref())),
                _ => Ok(false),
            },
            Value::Dict(d) => Ok(d.borrow().contains_key(item)),
            Value::DictView(d, kind) => {
                let items = crate::value::dict_view_items(d, *kind);
                Ok(items.iter().any(|x| x == item))
            }
            Value::MemoryView(m) => match item.as_int() {
                Some(x) => Ok((0..m.elem_count())
                    .filter_map(|i| m.decode(i))
                    .any(|v| v.as_int() == Some(x))),
                None => Ok(false),
            },
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                if let Some(f) = t.lookup_special("__包含__", "__contains__") {
                    let r = self.call_value(&f, vec![container.clone(), item.clone()], vec![])?;
                    return Ok(r.is_truthy());
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    // —— 调用 ——

    /// 调用一个可调用对象。
    pub fn call_value(
        &mut self,
        callable: &Value,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value, RuntimeError> {
        if self.frames.len() > self.max_depth {
            return Err(self.runtime_error(
                "RecursionError",
                "递归层数太多（也许忘了写终止条件）",
            ));
        }
        match callable {
            Value::Function(f) => {
                if f.code.flags & crate::code::flags::GENERATOR != 0 {
                    self.make_generator(f, args, kwargs)
                } else {
                    self.call_function(f, args, kwargs)
                }
            }
            Value::Builtin(b) => {
                let func = b.func;
                // 内建函数没有关键字形参，但 `类型.__新建__` 这类内建需要
                // 看到类关键字（转发给 `__初始化子类__`），先暂存起来。
                let saved = std::mem::replace(&mut self.pending_kwargs, kwargs);
                let r = func(self, args);
                self.pending_kwargs = saved;
                r
            }
            Value::BoundMethod(m) => {
                let mut all = Vec::with_capacity(args.len() + 1);
                all.push(m.self_obj.clone());
                all.extend(args);
                self.call_value(&m.func, all, kwargs)
            }
            Value::Partial(p) => {
                let mut all = Vec::with_capacity(p.args.len() + args.len());
                all.extend(p.args.iter().cloned());
                all.extend(args);
                self.call_value(&p.func, all, kwargs)
            }
            Value::Type(t) => {
                // 元类自己可以定义 `__调用__`，此时调用类对象走元类的
                // `__调用__`，而不是默认的实例化流程。
                let meta = self.type_of(callable);
                if !Rc::ptr_eq(&meta, &self.btypes.type_type) {
                    if let Some(f) = meta.lookup_special("__调用__", "__call__") {
                        let mut all = Vec::with_capacity(args.len() + 1);
                        all.push(callable.clone());
                        all.extend(args);
                        return self.call_value(&f, all, kwargs);
                    }
                }
                self.instantiate(t, args, kwargs)
            }
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                let f = t.lookup_special("__调用__", "__call__");
                match f {
                    Some(f) => {
                        let mut all = Vec::with_capacity(args.len() + 1);
                        all.push(callable.clone());
                        all.extend(args);
                        self.call_value(&f, all, kwargs)
                    }
                    None => Err(self.runtime_error(
                        "TypeError",
                        format!("{} 不是可调用对象", callable.type_name()),
                    )),
                }
            }
            other => Err(self.runtime_error(
                "TypeError",
                format!("{} 不是可调用对象", other.type_name()),
            )),
        }
    }

    /// 调用 Python 函数。
    pub fn call_function(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value, RuntimeError> {
        let code = f.code.clone();
        let mut frame = Frame::new(code.clone(), f.globals.clone(), f.closure.clone());
        self.bind_arguments(&code, &f.defaults, args, kwargs, &mut frame)?;
                let profile_started = if self.profile.is_some() { Some(std::time::Instant::now()) } else { None };
        let profile_key = format!("{}:{}", code.filename, code.name);
        let base = self.frames.len();
        self.frames.push(frame);
        // 函数断点：进入该函数时立刻停下（在跑第一行之前）。
        let hit_func = self
            .调试
            .as_ref()
            .map(|st| st.断点函数.iter().any(|n| n == &code.name))
            .unwrap_or(false);
        if hit_func {
            let host = code.filename.clone();
            let ln = code.firstlineno;
            let nm = code.name.clone();
            self.调试会话(&host, ln, &nm, base)?;
        }
        let r = self.run(base);
        if let (Some(t0), Some(p)) = (profile_started, self.profile.as_mut()) {
            *p.calls.entry(profile_key.clone()).or_insert(0) += 1;
            *p.cumulative_ns.entry(profile_key).or_insert(0) += t0.elapsed().as_nanos() as u64;
        }
        match r {
            Ok(v) => Ok(v),
            Err(mut e) => {
                self.frames.truncate(base);
                // 回溯按「每层活动调用一条」收集，这里补上调用者那一帧。
                if let Some(caller) = self.frames.last() {
                    let line = caller
                        .code
                        .instrs
                        .get(caller.pc.saturating_sub(1))
                        .map(|i| i.line)
                        .unwrap_or(caller.code.firstlineno);
                    let entry = crate::error::TraceEntry {
                        file: Rc::from(caller.code.filename.as_str()),
                        line,
                        func: Rc::from(caller.name.as_str()),
                    };
                    if e.traceback.last().map(|t| (t.file.clone(), t.line, t.func.clone()))
                        != Some((entry.file.clone(), entry.line, entry.func.clone()))
                    {
                        e.traceback.push(entry);
                    }
                }
                Err(e)
            }
        }
    }

    /// 把实参绑定到局部槽。
    fn bind_arguments(
        &self,
        code: &Rc<CodeObject>,
        defaults: &[Value],
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
        frame: &mut Frame,
    ) -> Result<(), RuntimeError> {
        // 形参不一定落在局部槽里：被内层函数捕获的形参会被符号表升级成闭包单元，
        // 那时它只出现在 `cellvars` 里，必须写进单元而不是 `locals`。
        enum Slot {
            Local(usize),
            Cell(usize),
        }
        fn slot_of(code: &CodeObject, name: &str) -> Option<Slot> {
            if let Some(i) = code.varnames.iter().position(|n| n == name) {
                return Some(Slot::Local(i));
            }
            if let Some(i) = code.cellvars.iter().position(|n| n == name) {
                return Some(Slot::Cell(i));
            }
            None
        }
        fn put(frame: &mut Frame, code: &CodeObject, name: &str, v: Value) -> bool {
            match slot_of(code, name) {
                Some(Slot::Local(i)) => {
                    frame.locals[i] = v;
                    true
                }
                Some(Slot::Cell(i)) => {
                    // 帧单元数组布局是 `[自由变量..., 闭包单元...]`，形参落单元时要跳过自由变量。
                    *frame.cells[code.freevars.len() + i].borrow_mut() = v;
                    true
                }
                None => false,
            }
        }

        let mut assigned: Vec<String> = Vec::new();
        let npos = code.argcount;
        if args.len() > npos && code.varargname.is_none() {
            return Err(self.runtime_error(
                "TypeError",
                format!(
                    "函数 “{}” 需要 {} 个位置参数，但给了 {} 个",
                    code.name,
                    npos,
                    args.len()
                ),
            ));
        }
        for i in 0..npos.min(args.len()) {
            let name = code.argnames[i].clone();
            if put(frame, code, &name, args[i].clone()) {
                assigned.push(name);
            }
        }
        // 多余的位置参数 → `*args`。
        if let Some(va) = code.varargname.clone() {
            let extra: Vec<Value> = if args.len() > npos {
                args[npos..].to_vec()
            } else {
                Vec::new()
            };
            if put(frame, code, &va, Value::Tuple(Rc::new(extra))) {
                assigned.push(va);
            }
        }
        // 关键字参数。
        let mut extra_kwargs: Vec<(String, Value)> = Vec::new();
        for (k, v) in kwargs {
            let mut hit = false;
            for (i, an) in code.argnames.iter().enumerate() {
                if an == &k && i < npos {
                    if put(frame, code, an, v.clone()) {
                        assigned.push(an.clone());
                    }
                    hit = true;
                    break;
                }
            }
            if hit {
                continue;
            }
            if let Some(i) = code.kwonlynames.iter().position(|n| n == &k) {
                let kn = code.kwonlynames[i].clone();
                if put(frame, code, &kn, v.clone()) {
                    assigned.push(kn);
                }
                continue;
            }
            if code.kwargname.is_some() {
                extra_kwargs.push((k, v));
                continue;
            }
            return Err(self.runtime_error(
                "TypeError",
                format!("函数 “{}” 没有名为 “{}” 的参数", code.name, k),
            ));
        }
        if let Some(ka) = code.kwargname.clone() {
            let mut d = PyDict::new();
            for (k, v) in extra_kwargs {
                d.insert(Value::Str(Rc::from(k.as_str())), v);
            }
            if put(frame, code, &ka, Value::new_dict(d)) {
                assigned.push(ka);
            }
        }
        // 仅关键字参数的默认值。
        for kn in &code.kwonlynames {
            if slot_of(code, kn).is_some() && !assigned.iter().any(|n| n == kn) {
                return Err(self.runtime_error(
                    "TypeError",
                    format!("函数 “{}” 缺少仅关键字参数 “{}”", code.name, kn),
                ));
            }
        }
        // 位置参数的默认值（从右往左）。
        let ndef = defaults.len();
        if ndef > 0 {
            for i in (npos - ndef)..npos {
                let name = code.argnames[i].clone();
                if slot_of(code, &name).is_some() && !assigned.iter().any(|n| n == &name) {
                    let v = defaults[i - (npos - ndef)].clone();
                    if put(frame, code, &name, v) {
                        assigned.push(name);
                    }
                }
            }
        }
        // 未赋值的参数（仅关键字）→ 用 None。
        for kn in &code.kwonlynames {
            let name = kn.clone();
            if slot_of(code, &name).is_some() && !assigned.iter().any(|n| n == &name) {
                put(frame, code, &name, Value::None);
            }
        }
        Ok(())
    }

    /// 实例化一个类。
    fn instantiate(
        &mut self,
        t: &Rc<crate::types::TypeObject>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value, RuntimeError> {
        // `类型(x)` 的单参数形式：返回 `x` 的类型。
        if Rc::ptr_eq(t, &self.btypes.type_type) && args.len() == 1 && kwargs.is_empty() {
            return Ok(Value::Type(self.type_of(&args[0])));
        }
        // 内建类型的实例化。
        let name = t.name.borrow().clone();
        // 描述符与 super：它们都是「带几个字段的实例」，不需要新的值变体。
        match name.as_str() {
            "属性" => {
                let mut d = HashMap::new();
                d.insert("取".to_string(), args.first().cloned().unwrap_or(Value::None));
                d.insert("设".to_string(), args.get(1).cloned().unwrap_or(Value::None));
                d.insert("删".to_string(), args.get(2).cloned().unwrap_or(Value::None));
                return Ok(Value::new_instance_with(t, d));
            }
            "类方法" | "静态方法" => {
                let mut d = HashMap::new();
                d.insert("函数".to_string(), args.first().cloned().unwrap_or(Value::None));
                return Ok(Value::new_instance_with(t, d));
            }
            "超级" => {
                let mut d = HashMap::new();
                d.insert("类".to_string(), args.first().cloned().unwrap_or(Value::None));
                d.insert("对象".to_string(), args.get(1).cloned().unwrap_or(Value::None));
                return Ok(Value::new_instance_with(t, d));
            }
            _ => {}
        }
        // 自定义对象先交给它的转换魔术方法（`__整数__`/`__字符串__` 等），
        // 这样 `整数(数(42))` 才会走 `__整数__` 而不是把对象当成 0。
        if let Some(v @ Value::Instance(_)) = args.first().cloned() {
            let class = match &v {
                Value::Instance(i) => i.borrow().class.clone(),
                _ => unreachable!(),
            };
            let slot = match name.as_str() {
                "整数" => class
                    .lookup_special("__整数__", "__int__")
                    .or_else(|| class.lookup_special("__索引__", "__index__")),
                "浮点数" => class.lookup_special("__浮点数__", "__float__"),
                "文本" => class.lookup_special("__字符串__", "__str__"),
                "布尔值" => class.lookup_special("__布尔__", "__bool__"),
                _ => None,
            };
            if let Some(f) = slot {
                return self.call_value(&f, vec![v], vec![]);
            }
        }
        match name.as_str() {
            "整数" => {
                let v = args.first().cloned().unwrap_or(Value::Int(0));
                let base = match args.get(1) {
                    Some(Value::Int(b)) => Some(*b),
                    Some(Value::None) => None,
                    Some(other) => {
                        return Err(self.runtime_error(
                            "TypeError",
                            format!("整数() 的进制参数必须是整数，收到「{}」", other.type_name()),
                        ))
                    }
                    None => None,
                };
                if let Value::Str(s) = &v {
                    let t = s.trim();
                    if let Some(b) = base {
                        if b != 0 && !(2..=36).contains(&b) {
                            return Err(self.runtime_error(
                                "ValueError",
                                "整数() 的进制必须在 2 到 36 之间（0 表示自动）",
                            ));
                        }
                        return match parse_int_text(t, b as u32) {
                            Some(n) => Ok(n),
                            None => Err(self.runtime_error(
                                "ValueError",
                                format!("无法把文本“{}”按进制 {} 转换成整数", t, b),
                            )),
                        };
                    }
                    return match parse_int_text(t, 0) {
                        Some(n) => Ok(n),
                        None => Err(self.runtime_error(
                            "ValueError",
                            format!("无法把文本“{}”转换成整数", t),
                        )),
                    };
                }
                if base.is_some() {
                    return Err(self.runtime_error(
                        "TypeError",
                        "整数() 带进制参数时只接受文本",
                    ));
                }
                if let Value::Big(b) = &v {
                    return Ok(Value::Big(b.clone()));
                }
                return Ok(match v.as_number() {
                    Some(crate::value::Number::Int(i)) => Value::Int(i),
                    Some(crate::value::Number::Float(f)) => Value::Int(f as i64),
                    None => Value::Int(0),
                });
            }
            "浮点数" => {
                let v = args.first().cloned().unwrap_or(Value::Float(0.0));
                if let Value::Str(s) = &v {
                    let t = s.trim();
                    return match t.parse::<f64>() {
                        Ok(x) => Ok(Value::Float(x)),
                        Err(_) => Err(self.runtime_error(
                            "ValueError",
                            format!("无法把文本“{}”转换成浮点数", t),
                        )),
                    };
                }
                if let Value::Big(b) = &v {
                    return Ok(Value::Float(b.到_f64()));
                }
                return Ok(Value::Float(v.as_number().map(|n| n.as_f64()).unwrap_or(0.0)));
            }
            "复数" => {
                if args.len() >= 2 {
                    let (re, im) = (args[0].clone(), args[1].clone());
                    let re = self.float_from_value(&re)?;
                    let im = self.float_from_value(&im)?;
                    return Ok(Value::Complex(re, im));
                }
                let v = args.first().cloned().unwrap_or(Value::Complex(0.0, 0.0));
                if let Value::Complex(re, im) = v {
                    return Ok(Value::Complex(re, im));
                }
                if let Value::Str(s) = &v {
                    return match parse_complex_text(s) {
                        Some((re, im)) => Ok(Value::Complex(re, im)),
                        None => Err(self.runtime_error(
                            "ValueError",
                            format!("无法把文本“{}”转换成复数", s),
                        )),
                    };
                }
                return Ok(match as_complex(&v) {
                    Some((re, im)) => Value::Complex(re, im),
                    None => Value::Complex(0.0, 0.0),
                });
            }
            "内存视图" => {
                let v = match args.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.runtime_error(
                            "TypeError",
                            "内存视图() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    Value::MemoryView(m) => Ok(Value::MemoryView(m.clone())),
                    Value::Bytes(b) => Ok(Value::MemoryView(Rc::new(
                        crate::value::MemoryViewObj::new(
                            Rc::new(RefCell::new(b.as_ref().clone())),
                            0,
                            b.len(),
                        ),
                    ))),
                    Value::ByteArray(b) => {
                        let len = b.borrow().len();
                        Ok(Value::MemoryView(Rc::new(
                            crate::value::MemoryViewObj::new(b.clone(), 0, len),
                        )))
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("无法把 {} 转换成内存视图", other.type_name()),
                    )),
                };
            }
            "十进制" => {
                let v = match args.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.runtime_error(
                            "TypeError",
                            "十进制() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    Value::Decimal(n, s) => Ok(Value::Decimal(*n, *s)),
                    Value::Int(i) => Ok(Value::Decimal(*i as i128, 0)),
                    Value::Bool(b) => Ok(Value::Decimal(*b as i128, 0)),
                    Value::Str(s) => match decimal_parse(s) {
                        Some((n, sc)) => Ok(Value::Decimal(n, sc)),
                        None => Err(self.runtime_error(
                            "ValueError",
                            format!("无法把文本“{}”转换成十进制", s),
                        )),
                    },
                    Value::Float(f) => {
                        // 用 f64 的最短往返文本作为十进制值（与 CPython 的二进制展开不同，
                        // 这是刻意的简化）。
                        let text = f.to_string();
                        match decimal_parse(&text) {
                            Some((n, sc)) => Ok(Value::Decimal(n, sc)),
                            None => Err(self.runtime_error(
                                "ValueError",
                                "无法把浮点数转换成十进制",
                            )),
                        }
                    }
                    other => Err(self.runtime_error(
                        "TypeError",
                        format!("无法把 {} 转换成十进制", other.type_name()),
                    )),
                };
            }
            "分数" => {
                // 分数(): 0/1；分数(整数|分数|浮点数|文本)；
                // 分数(分子, 分母)。
                if args.len() >= 2 {
                    let num = match &args[0] {
                        Value::Int(i) => *i,
                        Value::Bool(b) => *b as i64,
                        Value::Fraction(n, _) => *n,
                        _ => {
                            return Err(self.runtime_error(
                                "TypeError",
                                "分数的分子必须是整数",
                            ))
                        }
                    };
                    let den = match &args[1] {
                        Value::Int(i) => *i,
                        Value::Bool(b) => *b as i64,
                        Value::Fraction(_, d) => *d,
                        _ => {
                            return Err(self.runtime_error(
                                "TypeError",
                                "分数的分母必须是整数",
                            ))
                        }
                    };
                    if den == 0 {
                        return Err(self.runtime_error(
                            "ZeroDivisionError",
                            "分数的分母不能为零",
                        ));
                    }
                    return match reduce_fraction(num as i128, den as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.runtime_error(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    };
                }
                let v = args.first().cloned().unwrap_or(Value::Int(0));
                let pair = match &v {
                    Value::Int(i) => Some((*i, 1)),
                    Value::Bool(b) => Some((*b as i64, 1)),
                    Value::Fraction(n, d) => Some((*n, *d)),
                    Value::Float(f) => float_to_fraction(*f, 1_000_000),
                    Value::Str(s) => match parse_fraction_text(s) {
                        Some(p) => Some(p),
                        None => {
                            return Err(self.runtime_error(
                                "ValueError",
                                format!("无法把文本“{}”转换成分数", s),
                            ))
                        }
                    },
                    _ => None,
                };
                return match pair {
                    Some((n, d)) => match reduce_fraction(n as i128, d as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.runtime_error(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    },
                    None => Err(self.runtime_error(
                        "TypeError",
                        format!("无法把 {} 转换成分数", v.type_name()),
                    )),
                };
            }
            "布尔值" => {
                let v = args.first().cloned().unwrap_or(Value::Bool(false));
                return Ok(Value::Bool(self.is_truthy(&v)?));
            }
            "文本" => {
                let v = args.first().cloned().unwrap_or(Value::Str(Rc::from("")));
                return Ok(Value::Str(Rc::from(self.to_str(&v)?.as_str())));
            }
            "字节串" => {
                let mut out: Vec<u8> = Vec::new();
                match args.first().cloned() {
                    None => {}
                    Some(Value::Bytes(b)) => out = b.as_ref().clone(),
                    Some(Value::ByteArray(b)) => out = b.borrow().clone(),
                    Some(Value::Str(s)) => out = s.as_bytes().to_vec(),
                    Some(other) => {
                        let items = self.iterate_to_vec(&other)?;
                        for it in items {
                            out.push(self.byte_from_value(&it)?);
                        }
                    }
                }
                return Ok(Value::Bytes(Rc::new(out)));
            }
            "字节数组" => {
                let mut out: Vec<u8> = Vec::new();
                match args.first().cloned() {
                    None => {}
                    Some(Value::Int(n)) => {
                        if n < 0 {
                            return Err(self.runtime_error("ValueError", "negative count"));
                        }
                        if n > 100_000_000 {
                            return Err(self.runtime_error("MemoryError", "字节数组过大"));
                        }
                        out = vec![0u8; n as usize];
                    }
                    Some(v) => match &v {
                        Value::ByteArray(b) => out = b.borrow().clone(),
                        Value::Bytes(b) => out = b.as_ref().clone(),
                        Value::Str(s) => out = s.as_bytes().to_vec(),
                        other => {
                            let items = self.iterate_to_vec(other)?;
                            for it in items {
                                out.push(self.byte_from_value(&it)?);
                            }
                        }
                    },
                }
                return Ok(Value::ByteArray(Rc::new(RefCell::new(out))));
            }
            "列表" => {
                let v = args.first().cloned().unwrap_or(Value::new_list(Vec::new()));
                let items = match v {
                    Value::List(l) => l.borrow().clone(),
                    other => self.iterate_to_vec(&other)?,
                };
                return Ok(Value::new_list(items));
            }
            "元组" => {
                let v = args.first().cloned().unwrap_or(Value::Tuple(Rc::new(Vec::new())));
                let items = match v {
                    Value::Tuple(t) => t.as_ref().clone(),
                    other => self.iterate_to_vec(&other)?,
                };
                return Ok(Value::Tuple(Rc::new(items)));
            }
            "字典" => {
                let mut d = PyDict::new();
                if let Some(v) = args.first() {
                    if let Value::Dict(src) = v {
                        for (k, val) in src.borrow().items() {
                            d.insert(k, val);
                        }
                    }
                }
                return Ok(Value::new_dict(d));
            }
            "集合" => {
                let mut set: Vec<Value> = Vec::new();
                if let Some(v) = args.first() {
                    for it in self.iterate_to_vec(v)? {
                        if !set.contains(&it) {
                            set.push(it);
                        }
                    }
                }
                return Ok(Value::new_set(set));
            }
            "冻结集合" => {
                let mut set: Vec<Value> = Vec::new();
                if let Some(v) = args.first() {
                    for it in self.iterate_to_vec(v)? {
                        if !set.contains(&it) {
                            set.push(it);
                        }
                    }
                }
                return Ok(Value::FrozenSet(Rc::new(set)));
            }
            _ => {}
        }
        // 异常类型：直接带上消息与参数元组。
        if t.is_exception {
            let argv = Value::Tuple(Rc::new(args.clone()));
            let message = match args.len() {
                0 => Value::Str(Rc::from("")),
                1 => args[0].clone(),
                _ => {
                    let mut parts = Vec::new();
                    for a in &args {
                        parts.push(self.repr_of(a)?);
                    }
                    Value::Str(Rc::from(format!("({})", parts.join(", ")).as_str()))
                }
            };
            let mut dict = HashMap::new();
            dict.insert("__消息__".to_string(), message);
            dict.insert("实参".to_string(), argv);
            // 异常组：`异常组("消息", [子异常, ...])` 的第二个参数就是子异常列表。
            // CPython 里这是 `ExceptionGroup.__new__` 的语义，这里按形状识别。
            if args.len() == 2 && t.name.borrow().as_str() == "异常组" {
                if let Some(items) = match &args[1] {
                    Value::List(l) => Some(l.borrow().clone()),
                    Value::Tuple(ts) => Some(ts.as_ref().clone()),
                    _ => None,
                } {
                    // CPython：`ExceptionGroup("x", [])` 直接报错，要求非空序列。
                    if items.is_empty() {
                        return Err(self.runtime_error(
                            "ValueError",
                            "second argument (exceptions) must be a non-empty sequence",
                        ));
                    }
                    dict.insert("异常".to_string(), Value::new_list(items));
                    // CPython 的 `ExceptionGroup.message` 是原始消息文本。
                    if let Some(Value::Str(_)) = dict.get("__消息__") {
                        dict.insert("消息".to_string(), args[0].clone());
                    }
                }
            }
            return Ok(Value::new_instance(Instance {
                class: t.clone(),
                dict: RefCell::new(dict),
                payload: RefCell::new(None),
            }));
        }
        // 元类实例化：`类型("名", (基类,), 命名空间)` 或用户元类被调用。
        // 这里既创建类，又跑元类的 `__初始化__`。
        if self.is_metaclass(t) {
            let newf = t.lookup_special("__新建__", "__new__");
            let value = match newf {
                // 默认实现（`类型.__新建__`）直接由 VM 建类，才能拿到
                // 类关键字去调用 `__初始化子类__`。
                None => self.create_class_value(t, &args, &kwargs)?,
                Some(f) if self.is_default_class_new(&f) => {
                    self.create_class_value(t, &args, &kwargs)?
                }
                Some(f) => {
                    let mut all = vec![Value::Type(t.clone())];
                    all.extend(args.iter().cloned());
                    let v = self.call_value(&f, all, kwargs.clone())?;
                    if !self.value_is_instance_of(&v, t) {
                        return Ok(v);
                    }
                    v
                }
            };
            if let Some(initf) = t.lookup_special("__初始化__", "__init__") {
                let mut all = vec![value.clone()];
                all.extend(args);
                self.call_value(&initf, all, kwargs)?;
            }
            return Ok(value);
        }
        // 普通类：`__新建__` 走类自己的 MRO（`对象.__新建__` 提供默认实现），
        // 成功后调用类自己的 `__初始化__`。
        let value = match t.lookup_special("__新建__", "__new__") {
            Some(f) => {
                let mut all = vec![Value::Type(t.clone())];
                all.extend(args.iter().cloned());
                let v = self.call_value(&f, all, kwargs.clone())?;
                if !self.value_is_instance_of(&v, t) {
                    return Ok(v);
                }
                v
            }
            None => Value::new_instance(Instance {
                class: t.clone(),
                dict: RefCell::new(HashMap::new()),
                payload: RefCell::new(None),
            }),
        };
        if let Some(initf) = t.lookup_special("__初始化__", "__init__") {
            let mut all = vec![value.clone()];
            all.extend(args);
            self.call_value(&initf, all, kwargs)?;
        }
        Ok(value)
    }

    /// `t` 是不是元类（`类型` 或它的子类）。
    fn is_metaclass(&self, t: &Rc<crate::types::TypeObject>) -> bool {
        if Rc::ptr_eq(t, &self.btypes.type_type) {
            return true;
        }
        let type_t = &self.btypes.type_type;
        t.mro.borrow().iter().any(|b| Rc::ptr_eq(b, type_t))
    }

    /// 找到的 `__新建__` 是不是 `类型.__新建__` 这个默认实现。
    fn is_default_class_new(&self, v: &Value) -> bool {
        let type_t = &self.btypes.type_type;
        match (v, type_t.dict.borrow().get("__新建__")) {
            (Value::Builtin(a), Some(Value::Builtin(b))) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// `v` 是不是类型 `t` 的实例——包含「类对象是元类实例」这一层。
    fn value_is_instance_of(&self, v: &Value, t: &Rc<crate::types::TypeObject>) -> bool {
        match v {
            Value::Type(tt) => {
                let meta = tt
                    .metaclass
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.btypes.type_type.clone());
                let hit = meta.mro.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                hit
            }
            other => {
                let ot = self.type_of(other);
                let hit = ot.mro.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                hit
            }
        }
    }

    /// 造一个类对象：解析参数、建类型、跑 `__设置名称__` 与 `__初始化子类__`。
    ///
    /// `args` 为 `[名字, 基类元组, 命名空间]`。类关键字（`元类=` 与
    /// `__初始化子类__` 的额外参数）从参数里传进来，`元类` 本身由调用方剔除。
    pub fn create_class_value(
        &mut self,
        meta: &Rc<crate::types::TypeObject>,
        args: &[Value],
        kwargs: &[(String, Value)],
    ) -> Result<Value, RuntimeError> {
        if args.len() != 3 {
            return Err(self.runtime_error(
                "TypeError",
                format!(
                    "建类需要 3 个参数：名字、基类、命名空间，实际给了 {} 个",
                    args.len()
                ),
            ));
        }
        let cname = match &args[0] {
            Value::Str(s) => s.to_string(),
            other => {
                return Err(self.runtime_error(
                    "TypeError",
                    format!("类名必须是文本，得到的是{}", other.type_name()),
                ))
            }
        };
        let mut base_types = match &args[1] {
            Value::Tuple(items) => {
                let mut out = Vec::new();
                for it in items.iter() {
                    match it {
                        Value::Type(t) => out.push(t.clone()),
                        other => {
                            return Err(self.runtime_error(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", other.type_name()),
                            ))
                        }
                    }
                }
                out
            }
            other => {
                return Err(self.runtime_error(
                    "TypeError",
                    format!("基类必须是元组，得到的是{}", other.type_name()),
                ))
            }
        };
        // 没有基类时隐式继承 `对象`，与 CPython 一致（`对象` 自己显式传空）。
        if base_types.is_empty() {
            base_types.push(self.btypes.object_type.clone());
        }
        // 命名空间：字典直接取；自定义映射用类体执行时记录下来的有序表。
        let (mut dict, entries) = match &args[2] {
            Value::Dict(d) => {
                let mut map = HashMap::new();
                let mut entries = Vec::new();
                for (k, v) in d.borrow().items() {
                    if let Value::Str(s) = &k {
                        map.insert(s.to_string(), v.clone());
                        entries.push((s.to_string(), v.clone()));
                    }
                }
                (map, entries)
            }
            _ => (HashMap::new(), Vec::new()),
        };
        let entries = self.pending_class_entries.take().unwrap_or(entries);
        // 自定义映射（`__准备__` 返回的实例）没法直接读出键值，用类体执行时
        // 记下的有序表补进类字典。
        for (k, v) in &entries {
            dict.insert(k.clone(), v.clone());
        }
        let module = self
            .globals
            .borrow()
            .get("__名称__")
            .cloned()
            .unwrap_or_else(|| Value::Str(Rc::from("内建")));
        dict.insert("__名称__".to_string(), Value::Str(Rc::from(cname.as_str())));
        dict.insert("__限定名__".to_string(), Value::Str(Rc::from(cname.as_str())));
        dict.entry("__模块__".to_string()).or_insert(module);
        let t = crate::types::type_new(
            &cname,
            &base_types,
            dict,
            crate::types::TypeKind::Object,
            true,
        )?;
        *t.metaclass.borrow_mut() = Some(meta.clone());
        // 1) `__设置名称__`：按类体里名字出现的顺序，对描述符挨个调用。
        for (name, value) in &entries {
            let vt = self.type_of(value);
            if let Some(setter) = vt.lookup_special("__设置名称__", "__set_name__") {
                self.call_value(
                    &setter,
                    vec![
                        value.clone(),
                        Value::Type(t.clone()),
                        Value::Str(Rc::from(name.as_str())),
                    ],
                    vec![],
                )?;
            }
        }
        // 2) `__初始化子类__`：沿 MRO 找最近的一个实现，只调一次。
        let mut sub_hook = None;
        for base in t.mro.borrow().iter().skip(1) {
            if let Some(f) = base.lookup_special("__初始化子类__", "__init_subclass__") {
                sub_hook = Some(f);
                break;
            }
        }
        if let Some(f) = sub_hook {
            let all = vec![Value::Type(t.clone())];
            let kw_pairs: Vec<(String, Value)> = kwargs
                .iter()
                .filter(|(k, _)| k != "元类" && k != "metaclass")
                .cloned()
                .collect();
            self.call_value(&f, all, kw_pairs)?;
        }
        Ok(Value::Type(t))
    }

    /// 执行类体，把名字写进 `ns`（`__准备__` 返回的映射或新字典），
    /// 返回 `(命名空间, 按执行顺序记录的名字表格)`。
    fn exec_class_body(
        &mut self,
        code: &Rc<CodeObject>,
        ns: Value,
    ) -> Result<(Value, Vec<(String, Value)>), RuntimeError> {
        let globals = self
            .frames
            .last()
            .map(|f| f.globals.clone())
            .unwrap_or_else(|| self.globals.clone());
        let mut frame = Frame::new(code.clone(), globals, Vec::new());
        frame.class_ns = Some(ns.clone());
        let base = self.frames.len();
        self.frames.push(frame);
        let keep_before = self.keep_finished;
        self.keep_finished = true;
        let r = self.run(base);
        self.keep_finished = keep_before;
        self.frames.truncate(base);
        r?;
        // `run` 会把结束的帧放进 `finished`。
        let finished = self.finished.take();
        let entries = match finished {
            Some(f) => f.class_entries,
            None => Vec::new(),
        };
        // 命名空间可能被 `__准备__` 换成了别的映射，直接用帧里记的那个。
        Ok((ns, entries))
    }

    // —— 异常辅助 ——

    /// 把异常值转成运行时错误。
    fn exception_value_to_error(&mut self, v: &Value) -> Result<RuntimeError, RuntimeError> {
        match v {
            Value::Instance(inst) => {
                let t = inst.borrow().class.clone();
                let exc_type = self.exceptions.english_name(&t.name.borrow());
                let message = inst
                    .borrow()
                    .dict
                    .borrow()
                    .get("__消息__")
                    .map(|m| self.to_str(m).unwrap_or_default())
                    .unwrap_or_default();
                let mut e = RuntimeError::new(&exc_type, message);
                e.payload = Some(v.clone());
                // 异常链与回溯对象：从实例的 `__原因__`/`__上下文__`/`__回溯__` 转成 Rust 结构。
                let (cause, context, suppress, tb) = {
                    let i = inst.borrow();
                    let d = i.dict.borrow();
                    (
                        d.get("__原因__").cloned(),
                        d.get("__上下文__").cloned(),
                        matches!(d.get("__抑制上下文__"), Some(Value::Bool(true))),
                        d.get("__回溯__").cloned(),
                    )
                };
                e.suppress_context = suppress;
                let tb_entries = self.entries_of(tb.as_ref());
                if !tb_entries.is_empty() {
                    e.traceback = tb_entries;
                }
                if let Some(c) = cause {
                    if !matches!(c, Value::None) {
                        e.cause = Some(Box::new(self.instance_failure(&c, 0)));
                    }
                }
                if let Some(c) = context {
                    if !matches!(c, Value::None) {
                        e.context = Some(Box::new(self.instance_failure(&c, 0)));
                    }
                }
                Ok(e)
            }
            Value::Type(t) => {
                let name = t.name.borrow().clone();
                let mut e = self.runtime_error(&name, "");
                e.payload = Some(v.clone());
                Ok(e)
            }
            other => Err(self.runtime_error(
                "TypeError",
                format!("抛出异常时必须给出异常类或实例，得到的是{}", other.type_name()),
            )),
        }
    }

    /// 把异常实例转成 `RuntimeError`（含原因/上下文/回溯），递归深度设上限。
    fn instance_failure(&mut self, v: &Value, depth: usize) -> RuntimeError {
        if depth > 32 {
            return RuntimeError::new("RecursionError", "异常链过深");
        }
        let Value::Instance(inst) = v else {
            return RuntimeError::new("Exception", self.to_str(v).unwrap_or_default());
        };
        let t = inst.borrow().class.clone();
        let name = t.name.borrow().clone();
        let message = {
            let i = inst.borrow();
            let d = i.dict.borrow();
            d.get("__消息__").cloned()
        }
        .map(|m| self.to_str(&m).unwrap_or_default())
        .unwrap_or_default();
        let mut e = RuntimeError::new(&name, message);
        e.payload = Some(v.clone());
        let (cause, context, suppress, tb) = {
            let i = inst.borrow();
            let d = i.dict.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(Value::Bool(true))),
                d.get("__回溯__").cloned(),
            )
        };
        e.suppress_context = suppress;
        e.traceback = self.entries_of(tb.as_ref());
        if let Some(c) = cause {
            if !matches!(c, Value::None) {
                e.cause = Some(Box::new(self.instance_failure(&c, depth + 1)));
            }
        }
        if let Some(c) = context {
            if !matches!(c, Value::None) {
                e.context = Some(Box::new(self.instance_failure(&c, depth + 1)));
            }
        }
        e
    }

    /// 把实例上已有的 `__原因__`/`__上下文__` 同步进 `RuntimeError`（抛出时补挂后调用）。
    fn sync_chain_from_instance(&mut self, err: &mut RuntimeError, exc: &Value) {
        let Value::Instance(i) = exc else {
            return;
        };
        let (cause, context, suppress) = {
            let inst = i.borrow();
            let d = inst.dict.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(Value::Bool(true))),
            )
        };
        if err.cause.is_none() {
            if let Some(c) = cause {
                if !matches!(c, Value::None) {
                    err.cause = Some(Box::new(self.instance_failure(&c, 0)));
                }
            }
        }
        if err.context.is_none() {
            if let Some(c) = context {
                if !matches!(c, Value::None) {
                    err.context = Some(Box::new(self.instance_failure(&c, 0)));
                }
            }
        }
        err.suppress_context = err.suppress_context || suppress;
    }

    /// 把 `__回溯__` 实例链转成帧列表（最内层在前）。
    fn entries_of(&self, tb: Option<&Value>) -> Vec<TraceEntry> {
        let mut out = Vec::new();
        let mut cur = tb.cloned();
        let mut depth = 0;
        while let Some(Value::Instance(i)) = cur {
            if depth > 64 {
                break;
            }
            let (file, line, func, next) = {
                let inst = i.borrow();
                let d = inst.dict.borrow();
                (
                    d.get("文件名").cloned(),
                    d.get("行号").cloned(),
                    d.get("函数名").cloned(),
                    d.get("下一层").cloned(),
                )
            };
            let file_s: Rc<str> = match file {
                Some(Value::Str(s)) => s,
                _ => Rc::from("<未知>"),
            };
            let line_n = match line {
                Some(Value::Int(n)) => n.max(0) as u32,
                _ => 0,
            };
            let func_s: Rc<str> = match func {
                Some(Value::Str(s)) => s,
                _ => Rc::from("?"),
            };
            out.push(TraceEntry { file: file_s, line: line_n, func: func_s });
            cur = next;
            depth += 1;
        }
        out
    }

    /// 给异常实例挂上隐式上下文（`__上下文__`）：正在处理别的异常时又抛出新的，
    /// CPython 会记住前一个。显式的 `从` 原因由 `RaiseFrom` 另写入 `__原因__`。
    fn attach_implicit_context(&mut self, err: &mut RuntimeError) {
        let victim = match err.payload.as_ref() {
            Some(v @ Value::Instance(_)) => v.clone(),
            _ => return,
        };
        let cur = match self.frames.last().and_then(|f| f.handled_exc.last()) {
            Some(v @ Value::Instance(_)) => v.clone(),
            _ => return,
        };
        let same = match (&victim, &cur) {
            (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return;
        }
        if let Value::Instance(i) = &victim {
            let inst = i.borrow();
            let mut d = inst.dict.borrow_mut();
            if !d.contains_key("__上下文__") && !d.contains_key("__context__") {
                d.insert("__上下文__".to_string(), cur.clone());
                d.insert("__context__".to_string(), cur);
            }
        }
    }

    /// 异常实例是否匹配给定的类型。
    fn exception_matches(&mut self, exc: &Value, typ: &Value) -> Result<bool, RuntimeError> {
        match typ {
            Value::Type(t) => {
                if let Value::Instance(i) = exc {
                    let cls = i.borrow().class.clone();
                    for m in cls.mro.borrow().iter() {
                        if Rc::ptr_eq(m, t) {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            Value::Tuple(items) => {
                for it in items.iter() {
                    if self.exception_matches(exc, it)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    // —— 文本化 ——

    /// `str(x)` 的结果。
    pub fn to_str(&mut self, v: &Value) -> Result<String, RuntimeError> {
        match v {
            Value::Str(s) => Ok(s.to_string()),
            Value::Fraction(num, den) => Ok(if *den == 1 {
                num.to_string()
            } else {
                format!("{}/{}", num, den)
            }),
            Value::Decimal(v, s) => Ok(decimal_to_string(*v, *s)),
            Value::Bytes(b) => Ok(bytes_repr(b)),
            Value::DictView(d, kind) => {
                let items = crate::value::dict_view_items(d, *kind);
                let mut parts = Vec::new();
                for it in items {
                    parts.push(self.repr_of(&it)?);
                }
                let name = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", name, parts.join(", ")))
            }
            Value::ByteArray(b) => Ok(bytearray_repr(&b.borrow())),
            _ => {
                if let Value::Instance(i) = v {
                    let t = i.borrow().class.clone();
                    if t.is_exception {
                        let msg = self.exception_message(v)?;
                        return self.to_str(&msg);
                    }
                    if let Some(f) = t.lookup_special("__字符串__", "__str__") {
                        let r = self.call_value(&f, vec![v.clone()], vec![])?;
                        return self.to_str(&r);
                    }
                    if let Some(f) = t.lookup_special("__表示__", "__repr__") {
                        let r = self.call_value(&f, vec![v.clone()], vec![])?;
                        return self.to_str(&r);
                    }
                }
                Ok(self.repr_of(v)?)
            }
        }
    }

    /// 异常实例携带的消息文本。
    pub fn exception_message(&mut self, v: &Value) -> Result<Value, RuntimeError> {
        if let Value::Instance(i) = v {
            let stored = i.borrow().dict.borrow().get("__消息__").cloned();
            if let Some(m) = stored {
                return Ok(m);
            }
        }
        Ok(Value::Str(Rc::from("")))
    }

    /// 类型的中文显示名（异常类型按其中文名显示）。
    pub fn display_type_name(&self, t: &Rc<crate::types::TypeObject>) -> String {
        let en = t.name.borrow().clone();
        if t.is_exception {
            if let Some(cn) = crate::spec::exception_chinese(&en) {
                return cn.to_string();
            }
        }
        en
    }

    /// `repr(x)` 的结果。
    pub fn repr_of(&mut self, v: &Value) -> Result<String, RuntimeError> {
        match v {
            Value::Future(f) => Ok(if f.borrow().is_pending() {
                "<未来（等待中）>".to_string()
            } else {
                "<未来（已完成）>".to_string()
            }),
            Value::None => Ok("空".into()),
            Value::NotImplemented => Ok("未实现".into()),
            Value::Bool(b) => Ok(if *b { "真".into() } else { "假".into() }),
            Value::Int(i) => Ok(i.to_string()),
            Value::Big(b) => Ok(b.到文本()),
            Value::Float(f) => Ok(float_repr(*f)),
            Value::Complex(re, im) => Ok(complex_repr(*re, *im)),
            Value::Fraction(num, den) => Ok(fraction_repr(*num, *den)),
            Value::Decimal(v, s) => Ok(format!("十进制('{}')", decimal_to_string(*v, *s))),
            Value::MemoryView(m) => Ok(format!(
                "<内存视图 格式={} 长度={} 偏移={}>",
                m.format,
                m.len(),
                m.off
            )),

              Value::Partial(p) => {
                  let target = self.repr_of(&p.func)?;
                  let mut parts = Vec::new();
                  for a in p.args.iter() {
                      parts.push(self.repr_of(a)?);
                  }
                  Ok(format!("部分({}, [{}])", target, parts.join(", ")))
              }            Value::Str(s) => Ok(str_repr(s)),
            Value::Bytes(b) => Ok(bytes_repr(b)),
            Value::ByteArray(b) => Ok(bytearray_repr(&b.borrow())),
            Value::List(l) => {
                let items = l.borrow().clone();
                let mut parts = Vec::new();
                for it in items {
                    parts.push(self.repr_of(&it)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Value::Tuple(t) => {
                let mut parts = Vec::new();
                for it in t.iter() {
                    parts.push(self.repr_of(it)?);
                }
                // CPython 的单元素元组带尾逗号：`(1,)`。
                if parts.len() == 1 {
                    Ok(format!("({},)", parts[0]))
                } else {
                    Ok(format!("({})", parts.join(", ")))
                }
            }
            Value::Iterator(it) => {
                let borrowed = it.borrow();
                if let crate::value::IteratorSource::Range { current, end, step } = borrowed.source
                {
                    return Ok(format!("范围({}, {}, {})", current, end, step));
                }
                drop(borrowed);
                Ok(format!("<迭代器>"))
            }
            Value::Dict(d) => {
                let items = d.borrow().items();
                let mut parts = Vec::new();
                for (k, val) in items {
                    // 文本键用双引号（CPython 用单引号，这是刻意的显示差异）。
                    let ks = match &k {
                        Value::Str(t) => format!("\"{}\"", t),
                        other => self.repr_of(other)?,
                    };
                    parts.push(format!("{}: {}", ks, self.repr_of(&val)?));
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            Value::Set(s) => {
                let items = s.borrow().to_vec();
                let mut parts = Vec::new();
                for it in items {
                    parts.push(self.repr_of(&it)?);
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            Value::FrozenSet(s) => {
                let mut parts = Vec::new();
                for it in s.iter() {
                    parts.push(self.repr_of(it)?);
                }
                if parts.is_empty() {
                    Ok("冻结集合()".into())
                } else {
                    Ok(format!("冻结集合({{{}}})", parts.join(", ")))
                }
            }
            Value::Instance(i) => {
                let t = i.borrow().class.clone();
                if let Some(f) = t.lookup_special("__表示__", "__repr__") {
                    let r = self.call_value(&f, vec![v.clone()], vec![])?;
                    return self.to_str(&r);
                }
                if t.is_exception {
                    let cn = crate::spec::exception_chinese(&t.name.borrow())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| t.name.borrow().clone());
                    let msg = self.exception_message(v)?;
                    let shown = self.to_str(&msg)?;
                    return Ok(if shown.is_empty() {
                        format!("{}()", cn)
                    } else {
                        format!("{}({})", cn, self.repr_of(&msg)?)
                    });
                }
                Ok(format!("<{} 对象>", self.display_type_name(&t)))
            }
            Value::Type(t) => Ok(format!("<类型 {}>", self.display_type_name(&t))),
            Value::DictView(d, kind) => {
                let items = crate::value::dict_view_items(d, *kind);
                let mut parts = Vec::new();
                for it in items {
                    parts.push(self.repr_of(&it)?);
                }
                let name = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", name, parts.join(", ")))
            }
            Value::Function(f) => Ok(format!("<函数 {}>", f.name)),
            Value::Builtin(f) => Ok(format!("<内建函数 {}>", f.name)),
            Value::BoundMethod(_) => Ok("<绑定方法>".into()),
            Value::Module(m) => Ok(format!("<模块 {}>", m.borrow().name)),
            Value::Generator(g) => {
                let b = g.borrow();
                if b.done {
                    Ok(format!("<生成器 {}（已结束）>", b.name))
                } else if b.frame.is_some() {
                    Ok(format!("<生成器 {}（运行中）>", b.name))
                } else {
                    Ok(format!("<生成器 {}>", b.name))
                }
            }
            Value::Slice { .. } => Ok("<切片>".into()),
        }
    }

    // —— 模块 ——

    /// 导入模块。
    /// 导入模块（`导入 X`）。
    ///
    /// 与 CPython 一致的三条行为：
    /// 1. **先登记再生效**：模块对象在跑它的模块体之前就进了 `modules`，
    ///    于是循环导入拿到的是「跑到一半的模块」，而不是无限递归。
    /// 2. **导入子模块会先导入父包**，并把子模块挂成父包的属性。
    /// 3. 模块自己的命名空间里放 `__名称__` / `__文件__` / `__包名__`。
    pub fn import_module(&mut self, name: &str) -> Result<Value, RuntimeError> {
        let name = name.trim_end_matches('.').to_string();
        if name.is_empty() {
            return Err(self.runtime_error("ImportError", "导入的模块名是空的"));
        }
        if let Some(v) = self.modules.borrow().get(&name) {
            return Ok(v.clone());
        }

        // 父包先就位（`导入 包.子` 之前，`包` 必须已经执行过）。
        let parent = split_parent(&name);
        if let Some((pkg, _)) = &parent {
            if !pkg.is_empty() && !self.modules.borrow().contains_key(pkg) {
                self.import_module(pkg)?;
            }
        }

        let (path, is_package) = match self.find_module_file(&name) {
            Some(p) => p,
            None => {
                return Err(self.runtime_error(
                    "ModuleNotFoundError",
                    format!(
                        "没有找到模块 “{}”{}（找过：{}）",
                        name,
                        match crate::spec::module_chinese_hint(&name) {
                            Some(cn) => format!("（中文名是 “{}”）", cn),
                            None => String::new(),
                        },
                        self.script_dirs
                            .iter()
                            .map(|d| d.display().to_string())
                            .collect::<Vec<_>>()
                            .join("；")
                    ),
                ))
            }
        };
        let src = std::fs::read_to_string(&path).map_err(|e| {
            self.runtime_error(
                "ImportError",
                format!("无法读取模块 “{}”（{}）：{}", name, path.display(), e),
            )
        })?;
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src).to_string();
        let shown = path.display().to_string();
        let module_ast = crate::parser::parse_source(&src, &shown).map_err(|e| {
            self.runtime_error("SyntaxError", format!("模块 “{}” 有语法错误：{}", name, e))
        })?;
        let table = crate::symtable::build(&module_ast);
        let code = crate::compiler::Compiler::new(table, &shown)
            .compile(&module_ast)
            .map_err(|e| {
                self.runtime_error("SyntaxError", format!("模块 “{}” 编译失败：{}", name, e))
            })?;

        // 先登记空壳，跑完再填内容。
        let module = Module {
            name: name.clone(),
            dict: RefCell::new(HashMap::new()),
        };
        let value = Value::Module(Rc::new(RefCell::new(module)));
        self.modules.borrow_mut().insert(name.clone(), value.clone());
        self.module_is_package.insert(name.clone(), is_package);

        // 在**独立的全局命名空间**里执行模块体。
        let module_globals: Rc<RefCell<HashMap<String, Value>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let package = match &parent {
            Some((pkg, _)) if is_package => name.clone(),
            _ => parent.clone().map(|(p, _)| p).unwrap_or_default(),
        };
        {
            let mut g = module_globals.borrow_mut();
            g.insert("__名称__".to_string(), Value::Str(Rc::from(name.as_str())));
            g.insert("__文件__".to_string(), Value::Str(Rc::from(shown.as_str())));
            g.insert("__包名__".to_string(), Value::Str(Rc::from(package.as_str())));
        }
        let saved = std::mem::replace(&mut self.globals, module_globals.clone());
        self.import_stack.push(name.clone());
        let result = self.run_code(code);
        self.import_stack.pop();
        self.globals = saved;

        // 无论成败，都把已经跑出来的名字收进模块字典（循环导入能看到部分内容）。
        if let Value::Module(mm) = &value {
            let map: HashMap<String, Value> = module_globals.borrow().clone();
            *mm.borrow().dict.borrow_mut() = map;
        }
        // 挂成父包的属性。
        if let Some((pkg, child)) = &parent {
            if let Some(Value::Module(p)) = self.modules.borrow().get(pkg).cloned() {
                p.borrow()
                    .dict
                    .borrow_mut()
                    .insert(child.clone(), value.clone());
            }
        }
        result?;
        Ok(value)
    }

    /// 执行一个用源语言写的内建模块，并把结果登记成模块对象。
    ///
    /// 与 [`Vm::import_module`] 的区别：源码已经嵌在可执行文件里（`include_str!`），
    /// 不落磁盘；模块在独立的全局命名空间里执行，执行完把名字收进模块字典。
    pub fn install_source_module(&mut self, name: &str, src: &str) -> Result<(), RuntimeError> {
        let shown = format!("<内置模块 {}>", name);
        let ast = crate::parser::parse_source(src, &shown).map_err(|e| {
            self.runtime_error("SyntaxError", format!("内置模块 “{}” 有语法错误：{}", name, e))
        })?;
        let table = crate::symtable::build(&ast);
        let code = crate::compiler::Compiler::new(table, &shown)
            .compile(&ast)
            .map_err(|e| {
                self.runtime_error(
                    "SyntaxError",
                    format!("内置模块 “{}” 编译失败：{}", name, e),
                )
            })?;

        let module_globals: Rc<RefCell<HashMap<String, Value>>> =
            Rc::new(RefCell::new(HashMap::new()));
        {
            let mut g = module_globals.borrow_mut();
            g.insert("__名称__".to_string(), Value::Str(Rc::from(name)));
            g.insert("__文件__".to_string(), Value::Str(Rc::from(shown.as_str())));
            g.insert("__包名__".to_string(), Value::Str(Rc::from("")));
        }
        let saved = std::mem::replace(&mut self.globals, module_globals.clone());
        let result = self.run_code(code);
        self.globals = saved;

        let map: HashMap<String, Value> = module_globals.borrow().clone();
        let module = Module {
            name: name.to_string(),
            dict: RefCell::new(map),
        };
        self.modules
            .borrow_mut()
            .insert(name.to_string(), Value::Module(Rc::new(RefCell::new(module))));
        result.map(|_| ())
    }

    /// 调用 `异常组` 模块里的一个函数（`剥`/`拆开`/`成组`/`重抛`）。
    ///
    /// `捕获*` 的拆分逻辑用源语言写在 `src/异常组.y` 里，启动时执行成
    /// 模块对象；虚拟机按名字取函数调用，避免在 Rust 侧重复实现一遍。
    fn excgroup_call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, RuntimeError> {
        let module = self.modules.borrow().get("异常组").cloned();
        let func = match module {
            Some(Value::Module(m)) => m.borrow().dict.borrow().get(name).cloned(),
            _ => None,
        };
        match func {
            Some(f) => self.call_value(&f, args, vec![]),
            None => Err(self.runtime_error(
                "SystemError",
                format!("异常组模块缺少 “{}”", name),
            )),
        }
    }

    /// 把 `level` 个点的相对导入换算成绝对模块名。
    ///
    /// `level` 为 0 是绝对导入，原样返回；大于 0 时从当前模块所在的包开始上溯。
    pub fn resolve_import_name(
        &self,
        module: &str,
        level: usize,
    ) -> Result<String, RuntimeError> {
        if level == 0 {
            return Ok(module.to_string());
        }
        let mut base = self.current_package().unwrap_or_default();
        let mut climbed = 1;
        while climbed < level {
            base = match base.rfind('.') {
                Some(i) => base[..i].to_string(),
                None => String::new(),
            };
            climbed += 1;
        }
        if base.is_empty() {
            return Err(RuntimeError::new(
                "ImportError",
                format!(
                    "相对导入（{} 个点）超出了顶层包：最多只能上溯到顶层",
                    level
                ),
            ));
        }
        if module.is_empty() {
            Ok(base)
        } else {
            Ok(format!("{}.{}", base, module))
        }
    }

    /// 当前模块所属的包名（用于相对导入）。主程序没有包，返回 `None`。
    fn current_package(&self) -> Option<String> {
        let cur = self.import_stack.last()?;
        if self.module_is_package.get(cur).copied().unwrap_or(false) {
            return Some(cur.clone());
        }
        match cur.rfind('.') {
            Some(i) => Some(cur[..i].to_string()),
            None => None,
        }
    }

    /// `从 模块 导入 名字`：先当属性找，找不到再当子模块导入。
    pub fn import_member(
        &mut self,
        module: &str,
        attr: &str,
    ) -> Result<Value, RuntimeError> {
        let m = self.import_module(module)?;
        if let Value::Module(mm) = &m {
            if let Some(v) = mm.borrow().dict.borrow().get(attr).cloned() {
                return Ok(v);
            }
        }
        // 不是属性，那可能是子模块：`从 包 导入 子`。
        let full = if module.is_empty() {
            attr.to_string()
        } else {
            format!("{}.{}", module, attr)
        };
        match self.import_module(&full) {
            Ok(v) => Ok(v),
            Err(_) => Err(RuntimeError::new(
                "ImportError",
                format!(
                "模块 “{}” 既没有属性 “{}”，也不是它的子模块{}",
                module,
                attr,
                crate::spec::hint_suffix(attr)
            ),
            )),
        }
    }

    /// 在 `script_dirs` 里找 `<名字>.y` 或 `<名字>/__初始化__.y`（兼容旧名 `__init__.y`）。
    fn find_module_file(&self, name: &str) -> Option<(std::path::PathBuf, bool)> {
        let rel = name.replace('.', "/");
        for dir in &self.script_dirs {
            let flat = dir.join(format!("{}.y", rel));
            if flat.is_file() {
                return Some((flat, false));
            }
            let pkg = dir.join(&rel).join("__初始化__.y");
            if pkg.is_file() {
                return Some((pkg, true));
            }
            let pkg_old = dir.join(&rel).join("__init__.y");
            if pkg_old.is_file() {
                return Some((pkg_old, true));
            }
        }
        None
    }

    /// 注册一个模块。
    pub fn add_module(&mut self, name: &str, dict: HashMap<String, Value>) {
        let m = Module {
            name: name.to_string(),
            dict: RefCell::new(dict),
        };
        self.modules
            .borrow_mut()
            .insert(name.to_string(), Value::Module(Rc::new(RefCell::new(m))));
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 造_vm() -> Vm {
        Vm::new().expect("建不出虚拟机")
    }

    #[test]
    fn 相对导入按点数上溯() {
        let mut vm = 造_vm();
        vm.import_stack.push("外.内.深".to_string());
        // 深.y 所在包是 外.内
        assert_eq!(vm.resolve_import_name("", 1).unwrap(), "外.内");
        assert_eq!(vm.resolve_import_name("兄弟", 1).unwrap(), "外.内.兄弟");
        assert_eq!(vm.resolve_import_name("", 2).unwrap(), "外");
        assert_eq!(vm.resolve_import_name("甲", 2).unwrap(), "外.甲");
        // 再上溯就越过顶层了
        assert!(vm.resolve_import_name("", 3).is_err());
    }

    #[test]
    fn 包自身的基准是它自己() {
        let mut vm = 造_vm();
        vm.import_stack.push("外.内".to_string());
        vm.module_is_package.insert("外.内".to_string(), true);
        assert_eq!(vm.resolve_import_name("子", 1).unwrap(), "外.内.子");
        assert_eq!(vm.resolve_import_name("外.内", 0).unwrap(), "外.内");
    }

    #[test]
    fn 主程序没有包() {
        let mut vm = 造_vm();
        vm.import_stack.push("主程序".to_string());
        assert!(vm.resolve_import_name("工具", 1).is_err());
        assert_eq!(vm.resolve_import_name("工具", 0).unwrap(), "工具");
    }

    #[test]
    fn 拆分父包() {
        assert_eq!(split_parent("包.子"), Some(("包".into(), "子".into())));
        assert_eq!(split_parent("工具"), None);
        assert_eq!(
            split_parent("外.内.深"),
            Some(("外.内".into(), "深".into()))
        );
    }
}

/// 把 `包.子` 拆成 `("包", "子")`；没有点的名字返回 `None`。
fn split_parent(name: &str) -> Option<(String, String)> {
    name.rfind('.').map(|i| {
        (name[..i].to_string(), name[i + 1..].to_string())
    })
}

/// 二元运算的槽名。
fn binop_slot(op: BinOp) -> (&'static str, &'static str) {
    use BinOp::*;
    match op {
        Add => ("__加法__", "__add__"),
        Sub => ("__减法__", "__sub__"),
        Mul => ("__乘法__", "__mul__"),
        MatMul => ("__矩阵乘法__", "__matmul__"),
        Div => ("__真除法__", "__truediv__"),
        FloorDiv => ("__整除__", "__floordiv__"),
        Mod => ("__取模__", "__mod__"),
        Pow => ("__乘方__", "__pow__"),
        LShift => ("__左移__", "__lshift__"),
        RShift => ("__右移__", "__rshift__"),
        BitOr => ("__按位或__", "__or__"),
        BitXor => ("__按位异或__", "__xor__"),
        BitAnd => ("__按位与__", "__and__"),
    }
}

/// 二元运算的反向槽名。
fn binop_reflected(op: BinOp) -> Option<(&'static str, &'static str)> {
    use BinOp::*;
    Some(match op {
        Add => ("__反向加法__", "__radd__"),
        Sub => ("__反向减法__", "__rsub__"),
        Mul => ("__反向乘法__", "__rmul__"),
        MatMul => ("__反向矩阵乘法__", "__rmatmul__"),
        Div => ("__反向真除法__", "__rtruediv__"),
        FloorDiv => ("__反向整除__", "__rfloordiv__"),
        Mod => ("__反向取模__", "__rmod__"),
        Pow => ("__反向乘方__", "__rpow__"),
        LShift => ("__反向左移__", "__rlshift__"),
        RShift => ("__反向右移__", "__rrshift__"),
        BitOr => ("__反向按位或__", "__ror__"),
        BitXor => ("__反向按位异或__", "__rxor__"),
        BitAnd => ("__反向按位与__", "__rand__"),
    })
}

/// Python 的整数除法语义：商**向下取整**（向负无穷），余数与除数同号。
///
/// 不能直接用 `div_euclid`/`rem_euclid` —— 那是欧几里得除法，
/// 余数恒非负，除数为负时与 Python 不一致（`7 // -2` 在 Python 里是 `-4`）。
/// 取任意精度整数形式；不是整数时返回零（内部使用，调用方已保证类型）。
fn to_big(v: &Value) -> crate::bigint::大整数 {
    v.大整数值().unwrap_or_else(crate::bigint::大整数::零)
}

fn py_divmod(a: i64, b: i64) -> (i64, i64) {
    // `i64::MIN / -1` 会溢出，单独处理。
    if b == -1 {
        return (a.wrapping_neg(), 0);
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        (q - 1, r + b)
    } else {
        (q, r)
    }
}

/// 两个值的「小于」比较（`Value` 没实现 `Ord`，只能手写）。
fn value_less(a: &Value, b: &Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(x), Some(y)) => x.as_f64() < y.as_f64(),
        _ => match (a, b) {
            (Value::Str(x), Value::Str(y)) => x.as_ref() < y.as_ref(),
            _ => false,
        },
    }
}

/// 身份比较（对应 CPython 的 `is`）。
pub fn value_identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::None, Value::None) => true,
        (Value::NotImplemented, Value::NotImplemented) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => Rc::ptr_eq(x, y),
        (Value::Bytes(x), Value::Bytes(y)) => Rc::ptr_eq(x, y),
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Tuple(x), Value::Tuple(y)) => Rc::ptr_eq(x, y),
        (Value::Dict(x), Value::Dict(y)) => Rc::ptr_eq(x, y),
        (Value::Set(x), Value::Set(y)) => Rc::ptr_eq(x, y),
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        (Value::Type(x), Value::Type(y)) => Rc::ptr_eq(x, y),
        (Value::Function(x), Value::Function(y)) => Rc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => Rc::ptr_eq(x, y),
        (Value::BoundMethod(x), Value::BoundMethod(y)) => Rc::ptr_eq(x, y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        (Value::Iterator(x), Value::Iterator(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// 自由函数形式的调用（供 `types.rs` 的描述符协议使用）。
///
/// 只在**没有虚拟机上下文**时可用；需要回调用户代码的场景请用
/// `Vm::call_value`。
pub fn call_callable(
    callable: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value, RuntimeError> {
    match callable {
        Value::Builtin(b) => {
            let func = b.func;
            let mut vm = Vm::new()?;
            func(&mut vm, args)
        }
        Value::Function(f) => {
            let mut vm = Vm::new()?;
            vm.call_function(f, args, kwargs)
        }
        other => Err(RuntimeError::new(
            "TypeError",
            format!("{} 不是可调用对象", other.type_name()),
        )),
    }
}

/// 把一帧里所有可能持有堆对象的地方收集成根。
impl crate::vm::Generator {
    /// 把这个（挂起的）生成器帧里持有的值都倒出来，供垃圾回收器追踪可达性。
    ///
    /// 挂起的生成器帧不在 `Vm.frames` 里 —— 它被搬进了生成器对象，
    /// 所以必须从生成器这边补上，否则帧里的局部变量会被当成垃圾清掉。
    pub fn trace_children(&self, out: &mut Vec<Value>) {
        if let Some(f) = self.frame.as_ref() {
            out.extend(f.stack.iter().cloned());
            out.extend(f.locals.iter().cloned());
            for c in f.cells.iter() {
                out.push(c.borrow().clone());
            }
            for h in f.handlers.iter() {
                if let Some(d) = h.data.as_ref() {
                    out.push(d.clone());
                }
            }
        }
        if let Some(v) = self.return_value.as_ref() {
            out.push(v.clone());
        }
    }
}

fn push_frame_roots(f: &Frame, out: &mut Vec<Value>) {
    out.extend(f.stack.iter().cloned());
    out.extend(f.locals.iter().cloned());
    for c in f.cells.iter() {
        out.push(c.borrow().clone());
    }
    for h in f.handlers.iter() {
        if let Some(d) = h.data.as_ref() {
            out.push(d.clone());
        }
    }
}

/// 收集一个类型（沿 MRO）声明的 `__槽__`；没有任何类型声明过就返回 `None`。
fn slots_of(t: &Rc<crate::types::TypeObject>) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut found = false;
    for ty in t.mro.borrow().iter() {
        let v = ty.dict.borrow().get("__槽__").cloned().or_else(|| ty.dict.borrow().get("__槽位__").cloned());
        if let Some(v) = v {
            found = true;
            match v {
                Value::Str(s) => {
                    for part in s.split(|c| c == ',' || c == ' ') {
                        if !part.is_empty() {
                            out.push(part.to_string());
                        }
                    }
                }
                Value::List(l) => {
                    for it in l.borrow().iter() {
                        if let Value::Str(s) = it {
                            out.push(s.to_string());
                        }
                    }
                }
                Value::Tuple(l) => {
                    for it in l.iter() {
                        if let Value::Str(s) = it {
                            out.push(s.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if found { Some(out) } else { None }
}

/// `float` 的显示形式（与 CPython 一致：整数值带 `.0`，无穷/NaN 用
/// `inf`/`nan`）。
fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    let s = f.to_string();
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        // Rust 的 `to_string` 会把 `1.0` 打成 `"1"`，补上 `.0`。
        format!("{}.0", s)
    }
}

/// 选一个定界符并把内容转义好。
///
/// 规则与 CPython 的 `repr` 相同，只是把「首选」从单引号换成了双引号：
/// - 默认用双引号；
/// - 内容里有双引号、但没有单引号时，改用单引号（少一次转义）；
/// - 两种引号都有时，用双引号并把双引号转义。
///
/// 这样源语言和 CPython 在**同一套规则**下产生输出，期望文件可以直接
/// 逐字符比对，不需要任何「把单引号换成双引号」的后处理。
fn quote_text(s: &str, quote: char) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// 文本值的显示形式（`repr`）：按上面的规则选定界符。
fn str_repr(s: &str) -> String {
    let quote = if s.contains('"') && !s.contains('\'') {
        '\''
    } else {
        '"'
    };
    quote_text(s, quote)
}

/// `bytearray(b'...')` 的显示形式（字节里的可打印字符原样，其余用 `\xNN`）。
fn bytearray_repr(bytes: &[u8]) -> String {
    let mut out = String::from("bytearray(");
    out.push_str(&bytes_repr(bytes));
    out.push(')');
    out
}

/// `b'...'` 的显示形式（定界符规则与文本一致）。
fn bytes_repr(bytes: &[u8]) -> String {
    // 字节串里若含双引号字节（0x22）而无单引号字节（0x27），用单引号。
    let has_dq = bytes.contains(&0x22);
    let has_sq = bytes.contains(&0x27);
    let quote = if has_dq && !has_sq { b'\'' } else { b'"' };
    let mut out = String::from("b");
    out.push(quote as char);
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b if b == quote => {
                out.push('\\');
                out.push(b as char);
            }
            32..=126 => out.push(b as char),
            _ => out.push_str(&format!("\\x{:02x}", b)),
        }
    }
    out.push(quote as char);
    out
}

/// 取复数的 `(实部, 虚部)`；整数/浮点/布尔/大整数按虚部为零的复数看待。
fn as_complex(v: &Value) -> Option<(f64, f64)> {
    match v {
        Value::Complex(re, im) => Some((*re, *im)),
        Value::Float(f) => Some((*f, 0.0)),
        Value::Int(i) => Some((*i as f64, 0.0)),
        Value::Bool(b) => Some((*b as i64 as f64, 0.0)),
        Value::Big(b) => Some((b.到_f64(), 0.0)),
        _ => None,
    }
}

/// 复数的表示：`(1+2j)`、`1j`、`-1.5j`。
fn complex_repr(re: f64, im: f64) -> String {
    if re == 0.0 {
        return format!("{}j", im);
    }
    let sign = if im.is_sign_negative() { "-" } else { "+" };
    format!("({}{}{}j)", re, sign, im.abs())
}

/// 解析形如 `"1+2j"`、`"(1+2j)"`、`"2j"`、`"-1.5"` 的复数字符串。
fn parse_complex_text(s: &str) -> Option<(f64, f64)> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let body = if let Some(rest) = t.strip_suffix('j').or_else(|| t.strip_suffix('J')) {
        rest.strip_prefix('(').and_then(|x| x.strip_suffix(')')).unwrap_or(rest)
    } else {
        return t
            .strip_prefix('(')
            .and_then(|x| x.strip_suffix(')'))
            .unwrap_or(&t)
            .parse::<f64>()
            .ok()
            .map(|re| (re, 0.0));
    };
    if let Ok(im) = body.parse::<f64>() {
        return Some((0.0, im));
    }
    let chars: Vec<char> = body.chars().collect();
    for i in (1..chars.len()).rev() {
        let c = chars[i];
        if (c == '+' || c == '-') && chars[i - 1] != 'e' && chars[i - 1] != 'E' {
            let re: String = chars[..i].iter().collect();
            let im_part = &body[i..];
            if let (Ok(re), Ok(im)) = (re.parse::<f64>(), im_part.parse::<f64>()) {
                return Some((re, im));
            }
            return None;
        }
    }
    None
}

/// 任意数值的 f64 形式（分数/复数取近似）。
fn as_f64_any(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::Bool(b) => Some(*b as i64 as f64),
        Value::Big(b) => Some(b.到_f64()),
        Value::Fraction(n, d) => Some(*n as f64 / *d as f64),
        Value::Complex(re, im) => {
            if *im == 0.0 {
                Some(*re)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 取分数的 `(分子, 分母)`；整数按分母 1 处理。
fn as_fraction(v: &Value) -> Option<(i64, i64)> {
    match v {
        Value::Fraction(n, d) => Some((*n, *d)),
        Value::Int(i) => Some((*i, 1)),
        Value::Bool(b) => Some(((*b as i64), 1)),
        _ => None,
    }
}

/// 约分并规范化（`den > 0`）；溢出或除零返回 `None`。
fn reduce_fraction(num: i128, den: i128) -> Option<Value> {
    if den == 0 {
        return None;
    }
    let (mut num, mut den) = if den < 0 { (-num, -den) } else { (num, den) };
    if num == 0 {
        return Some(Value::Fraction(0, 1));
    }
    let mut a = num.unsigned_abs();
    let mut b = den.unsigned_abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let g = a as i128;
    num /= g;
    den /= g;
    let n = i64::try_from(num).ok()?;
    let d = i64::try_from(den).ok()?;
    Some(Value::Fraction(n, d))
}

/// 分数的 `repr`：`分数(3, 4)`。
fn fraction_repr(num: i64, den: i64) -> String {
    format!("分数({}, {})", num, den)
}

/// 解析 `"3/4"`、`"3"`、`"0.75"` 三种形式的分数文本。
fn parse_fraction_text(s: &str) -> Option<(i64, i64)> {
    let t: String = s.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if let Some((a, b)) = t.split_once('/') {
        let num: i64 = a.parse().ok()?;
        let den: i64 = b.parse().ok()?;
        if den == 0 {
            return None;
        }
        return Some((num, den));
    }
    if t.contains('.') {
        let f: f64 = t.parse().ok()?;
        return float_to_fraction(f, 1_000_000);
    }
    t.parse::<i64>().ok().map(|i| (i, 1))
}

/// 用连分数把浮点数逼近成分数（限最大分母）。
fn float_to_fraction(x: f64, max_den: i64) -> Option<(i64, i64)> {
    if !x.is_finite() {
        return None;
    }
    let sign = if x < 0.0 { -1i64 } else { 1 };
    let mut x = x.abs();
    let mut h0 = 0i64;
    let mut h1 = 1i64;
    let mut k0 = 1i64;
    let mut k1 = 0i64;
    for _ in 0..64 {
        let a = x.floor();
        if a > max_den as f64 {
            break;
        }
        let a = a as i64;
        let h2 = a.checked_mul(h1)?.checked_add(h0)?;
        let k2 = a.checked_mul(k1)?.checked_add(k0)?;
        if k2 > max_den {
            break;
        }
        (h0, h1) = (h1, h2);
        (k0, k1) = (k1, k2);
        let frac = x - a as f64;
        if frac.abs() < 1e-15 {
            break;
        }
        x = 1.0 / frac;
    }
    if k1 == 0 {
        return None;
    }
    Some((sign * h1, k1))
}

/// 取十进制的 `(系数, 小数位数)`；整数按 0 位处理。
fn as_decimal(v: &Value) -> Option<(i128, u32)> {
    match v {
        Value::Decimal(n, s) => Some((*n, *s)),
        Value::Int(i) => Some((*i as i128, 0)),
        Value::Bool(b) => Some((*b as i128, 0)),
        _ => None,
    }
}

/// 把「集合类」值取成元素列表：集合、冻结集合、字典视图。
fn set_like_items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Set(s) => Some(s.borrow().to_vec()),
        Value::FrozenSet(s) => Some(s.as_ref().clone()),
        Value::DictView(d, k) => Some(crate::value::dict_view_items(d, *k)),
        _ => None,
    }
}

/// 按进制解析整数文本；`base == 0` 时按 `0x/0o/0b` 前缀推断（默认十进制）。
fn parse_int_text(text: &str, base: u32) -> Option<Value> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let (neg, rest) = if let Some(r) = lower.strip_prefix('-') {
        (true, r.to_string())
    } else if let Some(r) = lower.strip_prefix('+') {
        (false, r.to_string())
    } else {
        (false, lower.clone())
    };
    let rest_clean: String = rest.chars().filter(|c| *c != '_').collect();
    let (b, digits) = if base == 0 {
        if let Some(r) = rest_clean.strip_prefix("0x") {
            (16u32, r.to_string())
        } else if let Some(r) = rest_clean.strip_prefix("0o") {
            (8u32, r.to_string())
        } else if let Some(r) = rest_clean.strip_prefix("0b") {
            (2u32, r.to_string())
        } else {
            (10u32, rest_clean.clone())
        }
    } else {
        let (b, digits) = if base == 16 {
            match rest_clean.strip_prefix("0x") {
                Some(r) => (16u32, r.to_string()),
                None => (16u32, rest_clean.clone()),
            }
        } else if base == 8 {
            match rest_clean.strip_prefix("0o") {
                Some(r) => (8u32, r.to_string()),
                None => (8u32, rest_clean.clone()),
            }
        } else if base == 2 {
            match rest_clean.strip_prefix("0b") {
                Some(r) => (2u32, r.to_string()),
                None => (2u32, rest_clean.clone()),
            }
        } else {
            (base, rest_clean.clone())
        };
        (b, digits)
    };
    if digits.is_empty() {
        return None;
    }
    if let Ok(n) = i64::from_str_radix(&digits, b) {
        return Some(Value::Int(if neg { -n } else { n }));
    }
    let big = crate::bigint::大整数::从文本基数(&digits, b)?;
    Some(Value::整数(if neg { big.取负() } else { big }))
}

/// `%` 格式化里按宽度/标志补齐。
fn pad_text(body: String, width: usize, left: bool, zero: bool, plus: bool, space: bool) -> String {
    let negative = body.starts_with('-');
    let sign = if negative {
        ""
    } else if plus {
        "+"
    } else if space {
        " "
    } else {
        ""
    };
    let len = body.chars().count() + sign.chars().count();
    if len >= width {
        return format!("{}{}", sign, body);
    }
    let pad = width - len;
    if left {
        return format!("{}{}{}", sign, body, " ".repeat(pad));
    }
    if !zero {
        return format!("{}{}{}", sign, " ".repeat(pad), body);
    }
    if let Some(rest) = body.strip_prefix('-') {
        format!("-{}{}", "0".repeat(pad), rest)
    } else {
        format!("{}{}{}", sign, "0".repeat(pad), body)
    }
}

/// `%g` 的近似实现。
fn format_g(x: f64, p: usize, upper: bool) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let exp = x.abs().log10().floor() as i32;
    let s = if exp < -4 || exp >= p as i32 {
        let mant = format!("{:.*e}", p.saturating_sub(1), x);
        let (m, e) = mant.split_once('e').unwrap_or((mant.as_str(), "0"));
        let mut m = m.to_string();
        if m.contains('.') {
            m = m.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        let e: i32 = e.parse().unwrap_or(0);
        format!("{}e{}{:02}", m, if e < 0 { '-' } else { '+' }, e.abs())
    } else {
        let decimals = (p as i32 - 1 - exp).max(0) as usize;
        let s = format!("{:.*}", decimals, x);
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    if upper {
        s.to_uppercase()
    } else {
        s
    }
}
