//! 代码对象与指令集 —— 对应 CPython 的 `Objects/codeobject.c`、
//! `Python/bytecodes.c`、`Include/internal/pycore_opcode.h`。
//!
//! 指令集参照 CPython 的栈式结构，但为中文类型系统做了两处裁剪：
//! 1. 没有 `LOAD_GLOBAL` 之外的 `LOAD_NAME` 快路径区分——统一用名字表，
//!    由 VM 在运行期决定查局部、闭包还是全局。
//! 2. 异常处理沿用 CPython 3.10 的「块栈」模型（`SETUP_FINALLY` /
//!    `POP_BLOCK`），而不是 3.11 的零成本异常表——实现更直接，语义等价。

use std::rc::Rc;

use crate::ast::{BinOp, CmpOp, UnOp};
use crate::value::Value;

/// 代码对象标志位 —— 对应 CPython 的 `CO_VARARGS` 等。
pub mod flags {
    /// 含有 `*args`。
    pub const VARARGS: u32 = 0x01;
    /// 含有 `**kwargs`。
    pub const VARKEYWORDS: u32 = 0x02;
    /// 生成器函数（含 `yield`）。
    pub const GENERATOR: u32 = 0x04;
    /// 异步函数：调用它得到协程对象而不是直接执行。
    pub const COROUTINE: u32 = 0x08;
}

/// 处理器种类 —— 对应 CPython 的块类型。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HandlerKind {
    /// `except` 处理器。
    Except,
    /// `finally` 处理器。
    Finally,
    /// `with` 上下文退出处理器。
    With,
    /// `async with` 上下文退出处理器：退出可调用对象返回的等待对象也要驱动完。
    WithAsync,
}

/// 一条处理器记录。
#[derive(Clone, Debug)]
pub struct Handler {
    /// 跳转到哪继续执行。
    pub target: usize,
    /// 处理器种类。
    pub kind: HandlerKind,
    /// `with` 处理器保存 `__退出__` 可调用对象。
    pub data: Option<Value>,
}

/// 一条指令。
#[derive(Clone, Debug)]
pub struct Instr {
    /// 操作码。
    pub op: Op,
    /// 源码行号（用于回溯）。
    pub line: u32,
    /// 源码列号。
    pub col: u32,
}

impl Instr {
    pub fn new(op: Op, line: u32, col: u32) -> Self {
        Instr { op, line, col }
    }
}

/// 操作码集合。
#[derive(Clone, Debug)]
pub enum Op {
    /// 压入常量。
    LoadConst(usize),
    /// 按名字查找（VM 决定作用域）。
    LoadName(usize),
    /// 按名字赋值。
    StoreName(usize),
    /// 按名字删除。
    DeleteName(usize),
    /// 查全局命名空间。
    LoadGlobal(usize),
    /// 写全局命名空间。
    StoreGlobal(usize),
    /// 删全局名字。
    DeleteGlobal(usize),
    /// 读局部变量。
    LoadFast(usize),
    /// 写局部变量。
    StoreFast(usize),
    /// 删局部变量。
    DeleteFast(usize),
    /// 读闭包单元（本作用域定义）。
    LoadCell(usize),
    /// 写闭包单元。
    StoreCell(usize),
    /// 读自由变量（来自外层作用域的单元）。
    LoadFree(usize),
    /// 写自由变量。
    StoreFree(usize),
    /// 删自由变量。
    DeleteFree(usize),
    /// 丢弃栈顶。
    Pop,
    /// 复制栈顶（用于 `a = b = 值` 这类多目标赋值）。
    Dup,
    /// 取属性。
    LoadAttr(usize),
    /// 设属性。
    StoreAttr(usize),
    /// 删属性。
    DeleteAttr(usize),
    /// 调用可调用对象（参数已在栈上）。
    Call(usize),
    /// 方法调用：`CallMethod(名字下标, 位置参数个数)`。
    CallMethod(usize, usize),
    /// 方法调用（带关键字）：`CallMethodKw(名字下标, 位置参数个数, 关键字名元组常量下标)`。
    CallMethodKw(usize, usize, usize),
    /// 二元运算。
    BinaryOp(BinOp),
    /// 一元运算。
    UnaryOp(UnOp),
    /// 比较，压入布尔值。
    Compare(CmpOp),
    /// 构造列表。
    BuildList(usize),
    /// 构造元组。
    BuildTuple(usize),
    /// 构造集合。
    BuildSet(usize),
    /// 构造字典。
    BuildDict(usize),
    /// 拼接字符串（栈顶 n 项）。
    BuildString(usize),
    /// 把一个值按格式规格渲染成字符串：栈 `[值, 规格]` → `[字符串]`。
    /// 参数是转换符：0 无、1 `!s`、2 `!r`、3 `!a`。
    FormatValue(u8),
    /// 构造切片。
    BuildSlice,
    /// 取迭代器。
    GetIter,
    /// 迭代：栈顶为迭代器；耗尽时跳转到目标并弹出迭代器，否则压入下一个值。
    ForIter(usize),
    /// 取异步迭代器：调用 `__异步迭代器__`（`__aiter__`）。
    GetAsyncIter,
    /// 异步迭代：调用 `__等待下一个__`（`__anext__`）并驱动等待对象；
    /// 抛 `StopAsyncIteration` 时跳转到目标并弹出迭代器，否则压入下一个值。
    AsyncForIter(usize),
    /// 无条件跳转。
    Jump(usize),
    /// 假则跳转（弹栈）。
    PopJumpIfFalse(usize),
    /// 真则跳转（弹栈）。
    PopJumpIfTrue(usize),
    /// 返回。
    Return,
    /// 等待一个协程跑完，把它的返回值压栈：栈 `[协程]` → `[返回值]`。
    AwaitValue,
    /// 让出（生成器）。
    Yield,
    /// `让出自`：栈 `[可迭代对象]` → 委托它，逐个让出。
    ///
    /// 委托目标是生成器时，`发送`/`抛入`/`关闭` 都会被转发过去，
    /// 委托结束时把子生成器的返回值压栈；普通迭代器只逐个让出、结束压 `空`。
    YieldFrom,
    /// 压入处理器。
    /// `slot` 仅对 `HandlerKind::With` 有意义：保存「退出可调用对象」的隐藏局部变量下标。
    PushHandler {
        target: usize,
        kind: HandlerKind,
        slot: Option<usize>,
    },
    /// 弹出处理器。
    PopHandler,
    /// 弹出当前异常值。
    PopException,
    /// `finally` 块结束点：若有待返回值则返回，若有待传播异常则继续传播。
    FinallyEnd {
        /// 「待返回值」隐藏局部变量的下标。
        pending_ret: usize,
        /// 「有待返回值」标志隐藏局部变量的下标。
        pending_has_ret: usize,
        /// 「待跳转目标」隐藏局部变量的下标（0 表示无）。
        pending_jump: usize,
        /// 外层 `finally` 块的地址；`None` 表示已是最外层。
        next_finally: Option<usize>,
    },
    /// 抛出栈顶的异常值。
    Raise,
    /// 抛出异常并显式指定原因：栈 `[原因, 异常]` → 立即抛出。
    ///
    /// 与 `Raise` 的区别是会写入 `__原因__` 并置 `__抑制上下文__`，
    /// 对应 CPython 的 `raise ... from ...`。
    RaiseFrom,
    /// `import` 模块：`Import(名字下标)`，压入模块对象。
    Import(usize),
    /// `from X import Y`：`ImportFrom { module: 常量下标, name: 常量下标, level }`。
    ///
    /// `level` 是相对导入的点数（`从 . 导入 x` 为 1），0 表示绝对导入。
    ImportFrom { module: usize, name: usize, level: usize },
    /// `assert`：`Assert(消息常量下标)`。
    Assert(Option<usize>),
    /// `assert` 失败且带自定义消息：栈顶是消息字符串。
    AssertFail,
    /// 异常匹配：栈布局 `[异常, 类型]`（类型在栈顶）。若异常是该类型的实例，
    /// 则弹出类型、可选绑定到局部并跳到 `target`；否则只弹出类型、跳到
    /// `fail`（下一个 `except` 的类型判断，全部不匹配时是 `Raise`）。
    CheckExcept {
        /// 匹配后的跳转目标。
        target: usize,
        /// 绑定到的局部变量下标。
        bind: Option<usize>,
        /// 不匹配时的跳转目标。
        fail: usize,
    },
    /// 裸 `except`：无条件匹配栈顶异常。
    CatchAll {
        /// 匹配后的跳转目标。
        target: usize,
        /// 绑定到的局部变量下标。
        bind: Option<usize>,
    },
    /// `捕获*` 的匹配：弹出类型，按异常组拆分栈顶异常值。
    ///
    /// 把本分支认领到的子异常（单个或包成组）写进 `bind` 槽，
    /// 把剩余子异常写进 `rest` 槽；一个都没认领到就跳 `fail`。
    /// 异常值本身留在栈上，后续分支还要继续拆。
    CheckStar {
        /// 匹配后的跳转目标（分支体）。
        target: usize,
        /// 不匹配时的跳转目标（下一个分支的类型判断）。
        fail: usize,
        /// 本分支绑定值的局部变量下标。
        bind: usize,
        /// 剩余子异常列表的局部变量下标（`空` 表示还没初始化）。
        rest: usize,
    },
    /// `捕获*` 收尾：弹出异常值；`rest` 里还有没人认领的子异常就重新抛出。
    StarEnd {
        /// 剩余子异常列表的局部变量下标。
        rest: usize,
    },
    /// 进入 `with` 上下文：栈顶是上下文管理器，替换为 `__进入__` 的结果。
    SetupWith,
    /// 进入 `async with` 上下文：调用 `__进入异步__` 并驱动它返回的等待对象。
    SetupWithAsync,
    /// 离开 `with` 上下文（正常路径）：调用 `__退出__(None, None, None)`。
    EndWith {
        /// 保存「退出可调用对象」的隐藏局部变量下标。
        exit_slot: usize,
    },
    /// 离开 `async with` 上下文（正常路径）：调用 `__退出异步__(None, None, None)`
    /// 并驱动它返回的等待对象。
    EndWithAsync {
        /// 保存「退出可调用对象」的隐藏局部变量下标。
        exit_slot: usize,
    },
    /// `from X import *`：`ImportStar { module: 模块名常量下标, level }`。
    ImportStar { module: usize, level: usize },
    /// 创建函数：`MakeFunction { code, ndefaults, nkwdefaults, flags, closure }`。
    MakeFunction {
        /// 嵌套代码对象池下标。
        code: usize,
        /// 位置参数默认值个数（默认值在栈上）。
        ndefaults: usize,
        /// 仅关键字参数默认值个数（默认值在栈上）。
        nkwdefaults: usize,
        /// 标志位。
        flags: u32,
        /// 捕获的单元下标列表（相对于**外层帧**的单元数组）。
        closure: Vec<usize>,
    },
    /// 调用：栈 `[可调用, *位置参数, *关键字值]` → `[结果]`。
    ///
    /// 关键字值的顺序由 `names` 池里的元组常量给出。
    CallKw {
        /// 位置参数个数。
        nargs: usize,
        /// 关键字参数个数。
        nkw: usize,
        /// 关键字名元组在常量池里的下标。
        kwnames: usize,
    },
    /// 带 `*` / `**` 展开的调用：栈 `[可调用, 位置参数元组, 关键字参数字典]` → `[结果]`。
    CallArgs,
    /// 把栈顶的可迭代对象转成元组：`[可迭代]` → `[元组]`。
    IterToTuple,
    /// 把栈顶的元组转成列表：`[元组]` → `[列表]`。
    TupleToList,
    /// 把栈顶的元组转成集合：`[元组]` → `[集合]`。
    TupleToSet,
    /// 把栈顶的可迭代对象转成字典：`[可迭代]` → `[字典]`。
    ToDict,
    /// 合并字典：栈 `[字典A, 字典B]` → `[合并结果]`。
    DictMerge,
    /// 把栈顶 `count` 个元组拼接成一个元组。
    ConcatTuples {
        /// 元组个数。
        count: usize,
    },
    /// 交换栈顶两个值。
    Swap,
    /// 把栈顶三个值轮转：`[a, b, c]` → `[b, c, a]`。
    Rotate3,
    /// 拆包：把栈顶的可迭代对象拆成 `count` 个值，**逆序**压栈（首个元素在栈顶）。
    ///
    /// `star` 给出星号目标的位置（`None` 表示没有星号）。有星号时，
    /// 星号位置得到一个列表，其余位置按位置对应。
    Unpack {
        /// 期望的元素个数。
        count: usize,
        /// 星号目标的位置。
        star: Option<usize>,
    },
    /// 创建类：`MakeClass(代码常量下标, 基类数量, 名字常量下标)`。
    ///
    /// 栈布局：`[基类..., 关键字值...]`；`kwnames` 是关键字名在名字池里的下标。
    MakeClass {
        code: usize,
        nbases: usize,
        name: usize,
        kwnames: Vec<usize>,
    },
    /// 推导式专用：压入推导结果。
    ListCompPush,
    /// 下标读取：栈 `[对象, 下标]` → `[值]`。
    GetItem,
    /// 取长度（序列/映射模式匹配用）。
    Len,
    /// 下标赋值：栈 `[对象, 下标, 值]` → `[空]`。
    SetItem,
    /// 下标删除：栈 `[对象, 下标]` → `[空]`。
    DelItem,
    /// 把栈顶的异常值收进「待传播异常」槽（栈 → `[空]`）。
    SetPendingExc,
    /// 重新抛出当前正在处理的异常。
    Reraise,
    /// 把栈顶的值追加到隐藏局部变量里的列表：`[值]` → `[空]`。
    ListAppend(usize),
    /// 把栈顶的可迭代对象展开后追加到隐藏局部变量里的列表：`[可迭代]` → `[空]`。
    ListExtend(usize),
    /// 把栈顶的值加入隐藏局部变量里的集合：`[值]` → `[空]`。
    SetAdd(usize),
    /// 写入隐藏局部变量里的字典：`[键, 值]` → `[空]`。
    DictSetItem(usize),
    /// 把栈顶的字典合并进隐藏局部变量里的字典：`[字典]` → `[空]`。
    DictUpdate(usize),
    /// 把栈顶的列表转成元组：`[列表]` → `[元组]`。
    ListToTuple,
}

/// 代码对象 —— 对应 CPython 的 `PyCodeObject`。
pub struct CodeObject {
    /// 代码名（函数名 / `<模块>`）。
    pub name: String,
    /// 限定名。
    pub qualname: String,
    /// 源文件名。
    pub filename: String,
    /// 起始行号。
    pub firstlineno: u32,
    /// 定义它的类（只有直接写在 `类` 体里的函数才有，供零参 `超级()` 使用）。
    pub defining_class: std::cell::RefCell<Option<Rc<crate::types::TypeObject>>>,
    /// 常量池。
    pub consts: Vec<Value>,
    /// 嵌套代码对象池（函数体、类体）。
    pub codes: Vec<Rc<CodeObject>>,
    /// 名字池。
    pub names: Vec<String>,
    /// 局部变量名（按索引）。
    pub varnames: Vec<String>,
    /// 闭包单元名（本作用域定义、被内层捕获）。
    pub cellvars: Vec<String>,
    /// 自由变量名（来自外层作用域）。
    pub freevars: Vec<String>,
    /// 指令序列。
    pub instrs: Vec<Instr>,
    /// 位置参数个数。
    pub argcount: usize,
    /// 仅位置参数个数。
    pub posonlyargcount: usize,
    /// 仅关键字参数个数。
    pub kwonlyargcount: usize,
    /// 位置参数名（仅位置 + 位置或关键字，按顺序）。
    pub argnames: Vec<String>,
    /// 仅关键字参数名（按顺序）。
    pub kwonlynames: Vec<String>,
    /// 带默认值的仅关键字参数名（按 `MakeFunction` 默认值压栈顺序）。
    pub kwdefault_names: Vec<String>,
    /// `*args` 的名字。
    pub varargname: Option<String>,
    /// `**kwargs` 的名字。
    pub kwargname: Option<String>,
    /// 标志位。
    pub flags: u32,
}

impl CodeObject {
    /// 是否为生成器函数。
    pub fn is_generator(&self) -> bool {
        self.flags & flags::GENERATOR != 0
    }

    /// 是否含 `**kwargs`。
    pub fn has_varkw(&self) -> bool {
        self.flags & flags::VARKEYWORDS != 0
    }

    /// 是否含 `*args`。
    pub fn has_varargs(&self) -> bool {
        self.flags & flags::VARARGS != 0
    }

    /// 反汇编（用于调试与教学）。
    pub fn dis(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "代码对象 {} ({})\n",
            self.qualname, self.filename
        ));
        if !self.varnames.is_empty() || !self.cellvars.is_empty() || !self.freevars.is_empty() {
            out.push_str(&format!(
                "      局部={:?} 单元={:?} 自由={:?}\n",
                self.varnames, self.cellvars, self.freevars
            ));
        }
        for (i, ins) in self.instrs.iter().enumerate() {
            out.push_str(&format!(
                "{:>4} L{:<4} {}\n",
                i,
                ins.line,
                describe_op(&ins.op, &self.consts, &self.names)
            ));
        }
        for c in &self.codes {
            out.push_str(&c.dis());
        }
        out
    }
}

/// 把操作码渲染成可读文本。
pub fn describe_op(op: &Op, consts: &[Value], names: &[String]) -> String {
    let name_of = |i: usize| names.get(i).cloned().unwrap_or_else(|| "?".into());
    let const_of = |i: usize| match consts.get(i) {
        Some(Value::Str(s)) => format!("{:?}", s),
        Some(v) => format!("{:?}", v),
        None => "?".into(),
    };
    match op {
        Op::LoadConst(i) => format!("加载常量 {}", const_of(*i)),
        Op::LoadName(i) => format!("加载名字 {}", name_of(*i)),
        Op::StoreName(i) => format!("存储名字 {}", name_of(*i)),
        Op::DeleteName(i) => format!("删除名字 {}", name_of(*i)),
        Op::LoadGlobal(i) => format!("加载全局 {}", name_of(*i)),
        Op::StoreGlobal(i) => format!("存储全局 {}", name_of(*i)),
        Op::DeleteGlobal(i) => format!("删除全局 {}", name_of(*i)),
        Op::LoadFast(i) => format!("加载局部 {}", i),
        Op::StoreFast(i) => format!("存储局部 {}", i),
        Op::DeleteFast(i) => format!("删除局部 {}", i),
        Op::LoadCell(i) => format!("加载单元 {}", i),
        Op::StoreCell(i) => format!("存储单元 {}", i),
        Op::LoadFree(i) => format!("加载自由变量 {}", i),
        Op::StoreFree(i) => format!("存储自由变量 {}", i),
        Op::DeleteFree(i) => format!("删除自由变量 {}", i),
        Op::Pop => "丢弃栈顶".into(),
        Op::Dup => "复制栈顶".into(),
        Op::LoadAttr(i) => format!("加载属性 {}", name_of(*i)),
        Op::StoreAttr(i) => format!("存储属性 {}", name_of(*i)),
        Op::DeleteAttr(i) => format!("删除属性 {}", name_of(*i)),
        Op::Call(n) => format!("调用 {}", n),
        Op::CallKw { nargs, nkw, .. } => format!("调用 位置{}个 关键字{}个", nargs, nkw),
        Op::CallMethod(n, a) => format!("调用方法 {} {}", name_of(*n), a),
        Op::CallMethodKw(n, a, _) => format!("调用方法关键字 {} {}", name_of(*n), a),
        Op::BinaryOp(o) => format!("二元运算 {}", o.symbol()),
        Op::UnaryOp(o) => format!("一元运算 {:?}", o),
        Op::Compare(o) => format!("比较 {:?}", o),
        Op::BuildList(n) => format!("构造列表 {}", n),
        Op::BuildTuple(n) => format!("构造元组 {}", n),
        Op::BuildSet(n) => format!("构造集合 {}", n),
        Op::BuildDict(n) => format!("构造字典 {}", n),
        Op::BuildString(n) => format!("拼接字符串 {}", n),
        Op::FormatValue(c) => match c {
            1 => "格式化（!s）".to_string(),
            2 => "格式化（!r）".to_string(),
            3 => "格式化（!a）".to_string(),
            _ => "格式化".to_string(),
        },
        Op::BuildSlice => "构造切片".into(),
        Op::GetIter => "取迭代器".into(),
        Op::ForIter(t) => format!("迭代跳转 {}", t),
        Op::GetAsyncIter => "取异步迭代器".into(),
        Op::AsyncForIter(t) => format!("异步迭代跳转 {}", t),
        Op::Jump(t) => format!("跳转 {}", t),
        Op::PopJumpIfFalse(t) => format!("假跳转 {}", t),
        Op::PopJumpIfTrue(t) => format!("真跳转 {}", t),
        Op::Return => "返回".into(),
        Op::Yield => "让出".into(),
        Op::YieldFrom => "委托让出".into(),
        Op::AwaitValue => "等待".into(),
        Op::PushHandler { target, kind, .. } => format!("压入处理器 {:?} -> {}", kind, target),
        Op::PopHandler => "弹出处理器".into(),
        Op::PopException => "弹出异常".into(),
        Op::FinallyEnd { pending_ret, pending_jump, next_finally, .. } => {
            format!(
                "结束 finally 待返回={} 待跳转={} 外层finally={:?}",
                pending_ret, pending_jump, next_finally
            )
        }
        Op::Raise => "抛出".into(),
        Op::RaiseFrom => "抛出（带原因）".into(),
        Op::Import(i) => format!("导入 {}", name_of(*i)),
        Op::ImportFrom { module, name, level } => {
            let dots = ".".repeat(*level);
            format!("从 {}{} 导入 {}", dots, const_of(*module), const_of(*name))
        }
        Op::Assert(i) => match i {
            Some(i) => format!("断言 {}", const_of(*i)),
            None => "断言".into(),
        },
        Op::AssertFail => "断言失败".into(),
        Op::CheckExcept { target, fail, .. } => {
            format!("匹配异常 -> {} 否则 -> {}", target, fail)
        }
        Op::CatchAll { target, .. } => format!("捕获所有异常 -> {}", target),
        Op::CheckStar { target, fail, .. } => {
            format!("匹配异常组 -> {} 否则 -> {}", target, fail)
        }
        Op::StarEnd { rest } => format!("异常组收尾 {}", rest),
        Op::SetupWith => "进入上下文".into(),
        Op::EndWith { exit_slot } => format!("离开上下文 {}", exit_slot),
        Op::SetupWithAsync => "进入异步上下文".into(),
        Op::EndWithAsync { exit_slot } => format!("离开异步上下文 {}", exit_slot),
        Op::ImportStar { module, level } => format!("导入全部 {}{}", ".".repeat(*level), const_of(*module)),
        Op::MakeFunction { code, ndefaults, flags, .. } => {
            format!("创建函数 代码={} 默认值={} 标志={}", code, ndefaults, flags)
        }
        Op::MakeClass { code, nbases, name, kwnames } => {
            format!(
                "创建类 代码={} 基类数={} 名字={} 关键字={}",
                code,
                nbases,
                const_of(*name),
                kwnames.len()
            )
        }
        Op::ListAppend(_) => "追加列表".into(),
        Op::ListCompPush => "压入推导结果".into(),
        Op::GetItem => "下标读取".into(),
        Op::Len => "取长度".into(),
        Op::SetItem => "下标赋值".into(),
        Op::DelItem => "下标删除".into(),
        Op::SetPendingExc => "记录待传播异常".into(),
        Op::Reraise => "重新抛出异常".into(),
        Op::ListExtend(s) => format!("展开追加列表 {}", s),
        Op::SetAdd(s) => format!("加入集合 {}", s),
        Op::DictSetItem(s) => format!("写入字典 {}", s),
        Op::DictUpdate(s) => format!("合并字典 {}", s),
        Op::ListToTuple => "列表转元组".into(),
        other => format!("{:?}", other),
    }
}

/// 便捷别名：代码对象的共享引用。
pub type Code = Rc<CodeObject>;

impl std::fmt::Debug for CodeObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<代码 {}>", self.qualname)
    }
}
