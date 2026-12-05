//! 静态类型检查器 —— 对应 CPython 没有的那一层（CPython 只有运行期类型）。
//!
//! 设计原则：**渐进式（progressive）**。
//!
//! - 没有注解的地方一律是 [`类型项::Any`]，`Any` 与任何类型都相容，永不报错；
//! - 只有**两边都具体**且确实不相容时才报诊断；
//! - 默认关闭，`--类型=警告` / `--类型=错误` 才生效。
//!
//! 这样现有的 25 个动态测试在打开检查时也不会冒出一堆误报，而真正写了注解的
//! 代码能得到实实在在的检查。
//!
//! 位置在流水线上是：`parser → symtable → **typeck** → compiler → vm`。

use std::collections::HashMap;
use std::fmt;

use crate::语法树::{self, BinOp, CompKind, Expr, Mod, Stmt, StmtNode, UnOp};
use crate::错误::CompileError;

/// 类型检查的三种模式。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum 模式 {
    /// 不检查（默认）。
    #[default]
    Off,
    /// 检查但只打印警告，照常运行。
    Warn,
    /// 有诊断就拒绝编译。
    Error,
}

impl 模式 {
    /// 从命令行字符串解析：`关闭`/`警告`/`错误`（也接受英文）。
    pub fn parse(s: &str) -> Option<模式> {
        match s {
            "关闭" | "off" | "none" | "0" => Some(模式::Off),
            "警告" | "warn" | "warning" | "1" => Some(模式::Warn),
            "错误" | "error" | "strict" | "2" => Some(模式::Error),
            _ => None,
        }
    }
}

/// 静态类型。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum 类型项 {
    /// 未知/未注解 —— 与任何类型相容。
    Any,
    /// 空值类型（`空`）。
    NoneType,
    /// 布尔值。
    Bool,
    /// 整数（64 位有符号）。
    Int,
    /// 浮点数。
    Float,
    /// 文本。
    Str,
    /// 字节串。
    Bytes,
    /// 列表。
    List(Box<类型项>),
    /// 字典。
    Dict(Box<类型项>, Box<类型项>),
    /// 集合。
    Set(Box<类型项>),
    /// 元组（固定长度、逐位类型）。
    Tuple(Vec<类型项>),
    /// 可空类型 `可空[T]`。
    Optional(Box<类型项>),
    /// 联合类型 `A | B`。
    Union(Vec<类型项>),
    /// 用户类实例。
    实例(String),
    /// 函数。
    Func(Vec<类型项>, Box<类型项>),
    /// 协程。
    Coro(Box<类型项>),
    /// 生成器。
    Gen(Box<类型项>),
}

impl 类型项 {
    pub fn is_any(&self) -> bool {
        matches!(self, 类型项::Any)
    }

    fn is_numeric(&self) -> bool {
        matches!(self, 类型项::Int | 类型项::Float | 类型项::Bool)
    }

    /// 把 `Bool` 当成整数处理（布尔是整数的子类，与 Python 一致）。
    fn widen_numeric(&self) -> 类型项 {
        match self {
            类型项::Bool => 类型项::Int,
            other => other.clone(),
        }
    }
}

impl fmt::Display for 类型项 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            类型项::Any => write!(f, "任意"),
            类型项::NoneType => write!(f, "空"),
            类型项::Bool => write!(f, "布尔值"),
            类型项::Int => write!(f, "整数"),
            类型项::Float => write!(f, "浮点数"),
            类型项::Str => write!(f, "文本"),
            类型项::Bytes => write!(f, "字节串"),
            类型项::List(t) => write!(f, "列表[{}]", t),
            类型项::Dict(k, v) => write!(f, "字典[{}, {}]", k, v),
            类型项::Set(t) => write!(f, "集合[{}]", t),
            类型项::Tuple(ts) => {
                write!(f, "元组[")?;
                for (i, t) in ts.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", t)?;
                }
                write!(f, "]")
            }
            类型项::Optional(t) => write!(f, "可空[{}]", t),
            类型项::Union(ts) => {
                for (i, t) in ts.iter().enumerate() {
                    if i > 0 {
                        write!(f, " | ")?;
                    }
                    write!(f, "{}", t)?;
                }
                Ok(())
            }
            类型项::实例(n) => write!(f, "{}", n),
            类型项::Func(ps, r) => {
                write!(f, "函数[[")?;
                for (i, p) in ps.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", p)?;
                }
                write!(f, "], {}]", r)
            }
            类型项::Coro(t) => write!(f, "协程[{}]", t),
            类型项::Gen(t) => write!(f, "生成器[{}]", t),
        }
    }
}

/// 一条类型诊断。
#[derive(Clone, Debug)]
pub struct 诊断 {
    pub filename: String,
    pub pos: 语法树::位置,
    pub message: String,
}

impl 诊断 {
    /// 转成编译器认识的错误格式（带文件/行/列）。
    pub fn to_compile_error(&self) -> CompileError {
        CompileError {
            message: self.message.clone(),
            file: std::rc::Rc::from(self.filename.as_str()),
            line: self.pos.line,
            col: self.pos.col,
        }
    }
}

impl fmt::Display for 诊断 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "文件 \"{}\", 第 {} 行, 第 {} 列\n{}",
            self.filename, self.pos.line, self.pos.col, self.message
        )
    }
}

// ---------------------------------------------------------------------------
// 函数签名与类信息
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct FuncSig {
    /// 形参（名字 + 类型），不含 `*args` / `**kwargs`。
    params: Vec<(String, 类型项)>,
    /// 带默认值的形参个数（从尾部算）。
    defaults: usize,
    /// 是否有 `*args`。
    vararg: bool,
    /// 是否有 `**kwargs`。
    kwarg: bool,
    /// 返回类型。
    ret: 类型项,
}

#[derive(Clone, Debug, Default)]
struct ClassInfo {
    /// 类体里注解过的属性：`名字 → 类型`。
    members: HashMap<String, 类型项>,
    /// 方法：`名字 → 签名`。
    methods: HashMap<String, FuncSig>,
}

/// 检查入口：返回全部诊断（空 = 通过）。
pub fn check(module: &Mod, filename: &str) -> Vec<诊断> {
    let mut c = Checker {
        filename: filename.to_string(),
        diags: Vec::new(),
        classes: HashMap::new(),
        funcs: HashMap::new(),
        scopes: vec![HashMap::new()],
        returns: Vec::new(),
        loops: 0,
        cur_pos: 语法树::位置 { line: 1, col: 1 },
    };
    c.collect(module);
    for stmt in &module.body {
        c.stmt(stmt);
    }
    c.diags
}

struct Checker {
    filename: String,
    diags: Vec<诊断>,
    classes: HashMap<String, ClassInfo>,
    funcs: HashMap<String, FuncSig>,
    scopes: Vec<HashMap<String, 类型项>>,
    /// 正在检查的函数声明的返回类型（栈）。
    returns: Vec<类型项>,
    /// 循环嵌套深度（用于 `跳出`/`继续` 的粗检查）。
    loops: usize,
    /// 当前正在检查的语句位置。
    ///
    /// AST 只给**语句**带了 `位置`，表达式没有；所以表达式级的诊断统一落到
    /// 所在语句的行列上 —— 粒度粗一点，但至少指对了地方。
    cur_pos: 语法树::位置,
}

impl Checker {
    // ---- 诊断 ----------------------------------------------------------

    fn err(&mut self, pos: 语法树::位置, msg: impl Into<String>) {
        self.diags.push(诊断 {
            filename: self.filename.clone(),
            pos,
            message: format!("类型错误: {}", msg.into()),
        });
    }

    fn err_at(&mut self, pos: 语法树::位置, expected: &类型项, actual: &类型项) {
        self.err(pos, format!("期望 {}，得到 {}", expected, actual));
    }

    fn pos(&self) -> 语法树::位置 {
        self.cur_pos
    }

    // ---- 作用域 --------------------------------------------------------

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, ty: 类型项) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<类型项> {
        for scope in self.scopes.iter().rev() {
            if let Some(t) = scope.get(name) {
                return Some(t.clone());
            }
        }
        None
    }

    fn rebind(&mut self, name: &str, ty: 类型项) {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), ty);
                return;
            }
        }
        self.declare(name, ty);
    }

    // ---- 第一遍：收集签名 ----------------------------------------------

    fn collect(&mut self, module: &Mod) {
        for stmt in &module.body {
            match &stmt.node {
                StmtNode::FunctionDef(f) => {
                    let sig = signature(&f.args, f.returns.as_ref(), f.is_async);
                    self.funcs.insert(f.name.clone(), sig.clone());
                    // 函数名本身也是「函数类型」值。
                    let tys: Vec<类型项> = sig.params.iter().map(|(_, t)| t.clone()).collect();
                    self.declare(&f.name, 类型项::Func(tys, Box::new(sig.ret.clone())));
                }
                StmtNode::ClassDef(cd) => {
                    let mut info = ClassInfo::default();
                    for s in &cd.body {
                        match &s.node {
                            StmtNode::AnnAssign { target, annotation, .. } => {
                                if let Expr::Name(n) = target {
                                    info.members.insert(n.clone(), parse_ty(annotation));
                                }
                            }
                            StmtNode::FunctionDef(f) => {
                                let mut sig = signature(&f.args, f.returns.as_ref(), f.is_async);
                                // 方法签名里去掉 `self`。
                                if !sig.params.is_empty() {
                                    sig.params.remove(0);
                                }
                                info.methods.insert(f.name.clone(), sig);
                            }
                            _ => {}
                        }
                    }
                    self.classes.insert(cd.name.clone(), info);
                    self.declare(&cd.name, 类型项::实例(cd.name.clone()));
                }
                StmtNode::Assign { targets, value } => {
                    let ty = self.expr(value);
                    for t in targets {
                        if let Expr::Name(n) = t {
                            self.declare(n, ty.clone());
                        }
                    }
                }
                StmtNode::AnnAssign { target, annotation, value } => {
                    let ty = parse_ty(annotation);
                    if let Expr::Name(n) = target {
                        self.declare(n, ty);
                    }
                    if let Some(v) = value {
                        let vt = self.expr(v);
                        let et = parse_ty(annotation);
                        if !accepts(&et, &vt) {
                            let pos = self.pos();
                            self.err_at(pos, &et, &vt);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // ---- 语句 ----------------------------------------------------------

    fn body(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        let pos = stmt.pos;
        self.cur_pos = pos;
        match &stmt.node {
            StmtNode::Expr(e) => {
                self.expr(e);
            }
            StmtNode::Assign { targets, value } => {
                let vt = self.expr(value);
                for t in targets {
                    self.assign_target(t, &vt);
                }
            }
            StmtNode::AugAssign { target, op, value } => {
                let lt = self.expr(target);
                let rt = self.expr(value);
                if let Err(msg) = binop_ty(op, &lt, &rt) {
                    self.err(pos, msg);
                }
                // `x += 1` 之后 `x` 的类型可能变宽（整数 → 浮点数）。
                if let Expr::Name(n) = target {
                    if let Ok(t) = binop_ty(op, &lt, &rt) {
                        self.rebind(n, t);
                    }
                }
            }
            StmtNode::AnnAssign { target, annotation, value } => {
                let declared = parse_ty(annotation);
                if let Some(v) = value {
                    let vt = self.expr(v);
                    if !accepts(&declared, &vt) {
                        let p = self.pos();
                        self.err_at(p, &declared, &vt);
                    }
                }
                if let Expr::Name(n) = target {
                    self.rebind(n, declared);
                } else {
                    self.assign_target(target, &declared);
                }
            }
            StmtNode::Return(value) => {
                let expect = self.returns.last().cloned().unwrap_or(类型项::Any);
                match value {
                    Some(v) => {
                        let vt = self.expr(v);
                        if !accepts(&expect, &vt) {
                            let p = self.pos();
                            self.err_at(p, &expect, &vt);
                        }
                    }
                    None => {
                        if !accepts(&expect, &类型项::NoneType) && !expect.is_any() {
                            self.err(pos, format!("函数声明返回 {}，却直接返回空", expect));
                        }
                    }
                }
            }
            StmtNode::Delete(targets) => {
                for t in targets {
                    self.expr(t);
                }
            }
            StmtNode::Pass => {}
            StmtNode::Break | StmtNode::Continue => {
                if self.loops == 0 {
                    self.err(pos, "「跳出」/「继续」只能出现在循环里");
                }
            }
            StmtNode::If { test, body, orelse } => {
                self.condition(test);
                self.push_scope();
                self.body(body);
                self.pop_scope();
                self.push_scope();
                self.body(orelse);
                self.pop_scope();
            }
            StmtNode::While { test, body, orelse } => {
                self.condition(test);
                self.loops += 1;
                self.push_scope();
                self.body(body);
                self.pop_scope();
                self.loops -= 1;
                self.push_scope();
                self.body(orelse);
                self.pop_scope();
            }
            StmtNode::For { target, iter, body, orelse, .. } => {
                let it = self.expr(iter);
                let elem = element_ty(&it);
                self.assign_target(target, &elem);
                self.loops += 1;
                self.push_scope();
                self.body(body);
                self.pop_scope();
                self.loops -= 1;
                self.push_scope();
                self.body(orelse);
                self.pop_scope();
            }
            StmtNode::FunctionDef(f) => {
                let sig = signature(&f.args, f.returns.as_ref(), f.is_async);
                let tys: Vec<类型项> = sig.params.iter().map(|(_, t)| t.clone()).collect();
                self.declare(&f.name, 类型项::Func(tys, Box::new(sig.ret.clone())));
                self.push_scope();
                for (n, t) in &sig.params {
                    self.declare(n, t.clone());
                }
                if f.args.vararg.is_some() {
                    self.declare(f.args.vararg.as_ref().unwrap(), 类型项::Any);
                }
                if f.args.kwarg.is_some() {
                    self.declare(f.args.kwarg.as_ref().unwrap(), 类型项::Any);
                }
                self.returns.push(value_return_ty(&sig.ret));
                let saved_loops = self.loops;
                self.loops = 0;
                self.body(&f.body);
                self.loops = saved_loops;
                self.returns.pop();
                self.pop_scope();
            }
            StmtNode::ClassDef(cd) => {
                for b in &cd.bases {
                    self.expr(b);
                }
                self.push_scope();
                self.body(&cd.body);
                self.pop_scope();
            }
            StmtNode::Import { .. } | StmtNode::ImportFrom { .. } => {}
            StmtNode::Global(_) | StmtNode::Nonlocal(_) => {}
            StmtNode::Try { body, handlers, orelse, finalbody } => {
                self.push_scope();
                self.body(body);
                self.pop_scope();
                for h in handlers {
                    if let Some(t) = &h.typ {
                        self.expr(t);
                    }
                    self.push_scope();
                    if let Some(n) = &h.name {
                        self.declare(n, 类型项::实例("异常".to_string()));
                    }
                    self.body(&h.body);
                    self.pop_scope();
                }
                self.push_scope();
                self.body(orelse);
                self.pop_scope();
                self.push_scope();
                self.body(finalbody);
                self.pop_scope();
            }
            StmtNode::Raise { exc, cause } => {
                if let Some(e) = exc {
                    self.expr(e);
                }
                if let Some(e) = cause {
                    self.expr(e);
                }
            }
            StmtNode::Assert { test, msg } => {
                self.condition(test);
                if let Some(m) = msg {
                    self.expr(m);
                }
            }
            StmtNode::With { items, body, .. } => {
                for it in items {
                    let ctx = self.expr(&it.context);
                    let inner = match &ctx {
                        类型项::实例(_) => 类型项::Any,
                        _ => 类型项::Any,
                    };
                    if let Some(t) = &it.optional_vars {
                        self.assign_target(t, &inner);
                    }
                }
                self.push_scope();
                self.body(body);
                self.pop_scope();
            }
            StmtNode::Match { subject, cases } => {
                self.expr(subject);
                for c in cases {
                    self.push_scope();
                    if let Some(g) = &c.guard {
                        self.condition(g);
                    }
                    self.body(&c.body);
                    self.pop_scope();
                }
            }
        }
    }

    /// 条件位置：只要求「不是明确的具体非布尔值」。
    fn condition(&mut self, e: &Expr) {
        let t = self.expr(e);
        // 动态语言里 `如果 3:` 是合法的（非零即真），所以这里不报错。
        let _ = t;
    }

    fn assign_target(&mut self, target: &Expr, ty: &类型项) {
        match target {
            Expr::Name(n) => self.rebind(n, ty.clone()),
            Expr::Attribute { value, .. } => {
                self.expr(value);
            }
            Expr::Subscript { value, index } => {
                let vt = self.expr(value);
                let it = self.expr(index);
                match &vt {
                    类型项::List(elem) => {
                        if !accepts(&类型项::Int, &it) && !it.is_any() {
                            self.err(self.pos(), format!("列表下标必须是 整数，得到 {}", it));
                        }
                        if !accepts(elem, ty) && !elem.is_any() {
                            self.err(self.pos(), format!("列表元素应是 {}，得到 {}", elem, ty));
                        }
                    }
                    类型项::Dict(k, v) => {
                        if !accepts(k, &it) && !k.is_any() && !it.is_any() {
                            let p = self.pos();
                            self.err_at(p, k, &it);
                        }
                        if !accepts(v, ty) && !v.is_any() {
                            self.err(self.pos(), format!("字典值应是 {}，得到 {}", v, ty));
                        }
                    }
                    _ => {}
                }
            }
            Expr::Tuple(items) | Expr::List(items) => {
                let elems: Vec<类型项> = match ty {
                    类型项::Tuple(ts) => ts.clone(),
                    类型项::List(t) => vec![(**t).clone(); items.len()],
                    _ => vec![类型项::Any; items.len()],
                };
                for (i, t) in items.iter().enumerate() {
                    let et = elems.get(i).cloned().unwrap_or(类型项::Any);
                    self.assign_target(t, &et);
                }
            }
            Expr::Starred(inner) => self.assign_target(inner, ty),
            _ => {
                self.expr(target);
            }
        }
    }

    // ---- 表达式 --------------------------------------------------------

    fn expr(&mut self, e: &Expr) -> 类型项 {
        match e {
            Expr::Bool(_) => 类型项::Bool,
            Expr::None => 类型项::NoneType,
            Expr::Int(_) => 类型项::Int,
            Expr::Float(_) => 类型项::Float,
            Expr::Str(_) => 类型项::Str,
            Expr::FStr(parts) => {
                for p in parts {
                    match p {
                        语法树::FStrPart::Expr(x) => {
                            self.expr(x);
                        }
                        语法树::FStrPart::ExprConv(x, _) => {
                            self.expr(x);
                        }
                        语法树::FStrPart::ExprFormat(x, _) => {
                            self.expr(x);
                        }
                        语法树::FStrPart::Lit(_) => {}
                    }
                }
                类型项::Str
            }
            Expr::Name(n) => self.lookup(n).unwrap_or(类型项::Any),
            Expr::Attribute { value, attr } => {
                let vt = self.expr(value);
                self.member_ty(&vt, attr)
            }
            Expr::Call { func, args, keywords } => self.call(func, args, keywords),
            Expr::Subscript { value, index } => {
                let vt = self.expr(value);
                let it = self.expr(index);
                match &vt {
                    类型项::List(t) | 类型项::Set(t) => {
                        if !accepts(&类型项::Int, &it) && !it.is_any() {
                            let p = self.pos();
                            self.err_at(p, &类型项::Int, &it);
                            类型项::Any
                        } else {
                            (**t).clone()
                        }
                    }
                    类型项::Tuple(ts) => {
                        if let Expr::Int(i) = &**index {
                            ts.get(*i as usize).cloned().unwrap_or(类型项::Any)
                        } else {
                            类型项::Any
                        }
                    }
                    类型项::Dict(k, v) => {
                        if !accepts(k, &it) && !k.is_any() && !it.is_any() {
                            let p = self.pos();
                            let kk = (**k).clone();
                            self.err_at(p, &kk, &it);
                        }
                        (**v).clone()
                    }
                    类型项::Str | 类型项::Bytes => {
                        if !accepts(&类型项::Int, &it) && !it.is_any() {
                            let p = self.pos();
                            self.err_at(p, &类型项::Int, &it);
                        }
                        vt.clone()
                    }
                    _ => 类型项::Any,
                }
            }
            Expr::Slice { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    let t = self.expr(x);
                    if !accepts(&类型项::Int, &t) && !t.is_any() {
                        let p = self.pos();
                        self.err_at(p, &类型项::Int, &t);
                    }
                }
                类型项::Any
            }
            Expr::BinOp { left, op, right } => {
                let lt = self.expr(left);
                let rt = self.expr(right);
                match binop_ty(op, &lt, &rt) {
                    Ok(t) => t,
                    Err(msg) => {
                        self.err(self.pos(), msg);
                        类型项::Any
                    }
                }
            }
            Expr::UnaryOp { op, operand } => {
                let t = self.expr(operand);
                match op {
                    UnOp::Not => 类型项::Bool,
                    UnOp::UAdd | UnOp::USub => {
                        let w = t.widen_numeric();
                        if !w.is_numeric() && !w.is_any() {
                            self.err(self.pos(), format!("不能对 {} 取正负号", w));
                            类型项::Any
                        } else {
                            w
                        }
                    }
                    UnOp::Invert => {
                        let w = t.widen_numeric();
                        if !w.is_numeric() && !w.is_any() {
                            self.err(self.pos(), format!("不能对 {} 取反", w));
                            类型项::Any
                        } else {
                            类型项::Int
                        }
                    }
                }
            }
            Expr::BoolOp { values, .. } => {
                let mut acc = 类型项::Any;
                for v in values {
                    let t = self.expr(v);
                    acc = unify(&acc, &t);
                }
                acc
            }
            Expr::Compare { left, ops, comparators } => {
                let mut prev = self.expr(left);
                for (op, c) in ops.iter().zip(comparators.iter()) {
                    let ct = self.expr(c);
                    if needs_order(op) {
                        let a = prev.clone();
                        if !comparable(&a, &ct) {
                            let p = self.pos();
                            self.err(p, format!("不能比较 {} 和 {}", a, ct));
                        }
                    }
                    prev = ct;
                }
                类型项::Bool
            }
            Expr::IfExp { test, body, orelse } => {
                self.condition(test);
                let a = self.expr(body);
                let b = self.expr(orelse);
                unify(&a, &b)
            }
            Expr::Lambda { args, body } => {
                let ps: Vec<类型项> = args
                    .args
                    .iter()
                    .map(|n| {
                        args.annotations
                            .iter()
                            .find(|(x, _)| x == n)
                            .map(|(_, a)| parse_ty(a))
                            .unwrap_or(类型项::Any)
                    })
                    .collect();
                self.push_scope();
                for (n, t) in args.args.iter().zip(ps.iter()) {
                    self.declare(n, t.clone());
                }
                let r = self.expr(body);
                self.pop_scope();
                类型项::Func(ps, Box::new(r))
            }
            Expr::Comprehension { kind, elt, value, generators } => {
                self.push_scope();
                for g in generators {
                    let it = self.expr(&g.iter);
                    let elem = element_ty(&it);
                    self.assign_target(&g.target, &elem);
                    for cond in &g.ifs {
                        self.condition(cond);
                    }
                }
                let et = self.expr(elt);
                if let Some(v) = value {
                    self.expr(v);
                }
                self.pop_scope();
                match kind {
                    CompKind::List => 类型项::List(Box::new(et)),
                    CompKind::Set => 类型项::Set(Box::new(et)),
                    CompKind::Dict => 类型项::Dict(Box::new(et), Box::new(类型项::Any)),
                    CompKind::生成器对象 => 类型项::Gen(Box::new(et)),
                }
            }
            Expr::Starred(inner) => {
                self.expr(inner);
                类型项::Any
            }
            Expr::Yield(v) => {
                if let Some(x) = v {
                    self.expr(x);
                }
                类型项::Any
            }
            // `让出自 生成器` —— 委托给另一个迭代器，元素类型应当一致。
            Expr::YieldFrom(inner) => {
                let t = self.expr(inner);
                match t {
                    类型项::Gen(e) => 类型项::Gen(e),
                    _ => 类型项::Any,
                }
            }
            Expr::Await(inner) => {
                let t = self.expr(inner);
                match t {
                    类型项::Coro(inner) => (*inner).clone(),
                    _ => 类型项::Any,
                }
            }
            Expr::NamedExpr { target, value } => {
                let vt = self.expr(value);
                self.assign_target(target, &vt);
                vt
            }
            Expr::Tuple(items) => 类型项::Tuple(items.iter().map(|x| self.expr(x)).collect()),
            Expr::List(items) => {
                let mut elem = 类型项::Any;
                for x in items {
                    let t = self.expr(x);
                    elem = unify(&elem, &t);
                }
                类型项::List(Box::new(elem))
            }
            Expr::Set(items) => {
                let mut elem = 类型项::Any;
                for x in items {
                    let t = self.expr(x);
                    elem = unify(&elem, &t);
                }
                类型项::Set(Box::new(elem))
            }
            Expr::Dict(pairs) => {
                let mut kt = 类型项::Any;
                let mut vt = 类型项::Any;
                for (k, v) in pairs {
                    if let Some(k) = k {
                        let t = self.expr(k);
                        kt = unify(&kt, &t);
                    }
                    let t = self.expr(v);
                    vt = unify(&vt, &t);
                }
                类型项::Dict(Box::new(kt), Box::new(vt))
            }
        }
    }

    /// `值.属性` 的类型。
    fn member_ty(&mut self, recv: &类型项, attr: &str) -> 类型项 {
        match recv {
            类型项::实例(cls) => {
                if let Some(info) = self.classes.get(cls) {
                    if let Some(t) = info.members.get(attr) {
                        return t.clone();
                    }
                    if info.methods.contains_key(attr) {
                        return 类型项::Any;
                    }
                }
                类型项::Any
            }
            类型项::Str => match attr {
                "大写" | "小写" | "首字母大写" | "标题化" | "去除空白" | "去左空白"
                | "去右空白" | "交换大小写" | "大小写折叠" | "编码" => 类型项::Any,
                _ => 类型项::Any,
            },
            _ => 类型项::Any,
        }
    }

    /// 调用表达式的类型。
    fn call(&mut self, func: &Expr, args: &[语法树::Arg], keywords: &[语法树::Keyword]) -> 类型项 {
        // 构造一个本模块的类：`点(3, 4)` 实际调 `__初始化__`，而 `self` 不占实参，
        // 按普通函数签名去数参数必然错位（`属性(取, 设)` 这类内建类型同理）。
        // 构造调用只检查实参表达式本身的错误，不做元数/类型比对。
        // `类.方法(...)` 同理：方法名可能在类体里被 `类方法(...)`/`静态方法(...)` 重新绑定，
        // 静态表里记的签名不一定对得上，元数比对只会产生误报。
        if let Expr::Attribute { value, .. } = func {
            if let Expr::Name(n) = value.as_ref() {
                if self.classes.contains_key(n) {
                    for a in args {
                        self.expr(&a.value);
                    }
                    for k in keywords {
                        self.expr(&k.value);
                    }
                    return 类型项::Any;
                }
            }
        }

        if let Expr::Name(n) = func {
            if self.classes.contains_key(n) {
                for a in args {
                    self.expr(&a.value);
                }
                for k in keywords {
                    self.expr(&k.value);
                }
                return 类型项::实例(n.clone());
            }
        }

        let sig = match func {
            Expr::Name(n) if self.funcs.contains_key(n) => self.funcs.get(n).cloned(),
            Expr::Attribute { value, attr } => {
                let recv = self.expr(value);
                match &recv {
                    类型项::实例(cls) => self
                        .classes
                        .get(cls)
                        .and_then(|i| i.methods.get(attr))
                        .cloned(),
                    _ => None,
                }
            }
            _ => None,
        };

        // 参数表达式的类型无论如何都要检查（嵌套调用可能有自己的错误）。
        let mut arg_tys: Vec<(Option<String>, 类型项, 语法树::位置)> = Vec::new();
        for a in args {
            let t = self.expr(&a.value);
            arg_tys.push((a.name.clone(), t, self.pos()));
        }
        for k in keywords {
            let t = self.expr(&k.value);
            arg_tys.push((Some(k.name.clone()), t, self.pos()));
        }

        let Some(sig) = sig else {
            return 类型项::Any;
        };

        // 参数个数。
        let positional = arg_tys.iter().filter(|(n, _, _)| n.is_none() || is_star(n)).count();
        let named: Vec<&String> = keywords.iter().map(|k| &k.name).collect();
        if !sig.vararg && positional > sig.params.len() {
            let p = arg_tys.first().map(|(_, _, p)| *p).unwrap_or(语法树::位置 { line: 1, col: 1 });
            self.err(
                p,
                format!(
                    "函数最多接受 {} 个位置参数，却给了 {} 个",
                    sig.params.len(),
                    positional
                ),
            );
        } else {
            let required = sig.params.len().saturating_sub(sig.defaults);
            if positional + named.len() < required && !sig.vararg && !sig.kwarg {
                let p = arg_tys.first().map(|(_, _, p)| *p).unwrap_or(语法树::位置 { line: 1, col: 1 });
                self.err(
                    p,
                    format!("函数至少需要 {} 个参数，却只给了 {}", required, positional + named.len()),
                );
            }
        }

        // 逐个位置参数比对类型。
        let mut pi = 0usize;
        for (name, t, pos) in &arg_tys {
            if let Some(n) = name {
                if n == "**" || is_star(&Some(n.clone())) {
                    pi += 1;
                    continue;
                }
                if let Some((_, expect)) = sig.params.iter().find(|(p, _)| p == n) {
                    if !accepts(expect, t) {
                        self.err_at(*pos, expect, t);
                    }
                }
                continue;
            }
            if pi < sig.params.len() {
                let expect = &sig.params[pi].1;
                if !accepts(expect, t) {
                    self.err_at(*pos, expect, t);
                }
            }
            pi += 1;
        }

        sig.ret.clone()
    }
}

fn is_star(name: &Option<String>) -> bool {
    matches!(name, Some(n) if n == "**")
}

fn needs_order(op: &语法树::CmpOp) -> bool {
    matches!(op, 语法树::CmpOp::Lt | 语法树::CmpOp::LtE | 语法树::CmpOp::Gt | 语法树::CmpOp::GtE)
}

fn comparable(a: &类型项, b: &类型项) -> bool {
    if a.is_any() || b.is_any() {
        return true;
    }
    if a.is_numeric() && b.is_numeric() {
        return true;
    }
    if matches!(a, 类型项::Str | 类型项::Bytes) && a == b {
        return true;
    }
    if matches!(a, 类型项::List(_) | 类型项::Tuple(_)) && a == b {
        return true;
    }
    a == b
}

/// 二元运算的结果类型。
fn binop_ty(op: &BinOp, l: &类型项, r: &类型项) -> Result<类型项, String> {
    // 自定义类型可以重载运算符（`__加法__` 等），静态表里没有这些信息，
    // 一律当作 `任意`，避免把 `向量 + 向量` 这类合法代码报成「不能做加法」。
    if matches!(l, 类型项::实例(_)) || matches!(r, 类型项::实例(_)) {
        return Ok(类型项::Any);
    }

    if l.is_any() || r.is_any() {
        return Ok(类型项::Any);
    }
    let (a, b) = (l.widen_numeric(), r.widen_numeric());

    // 文本 / 列表 的特例。
    match op {
        BinOp::Add => {
            if a == 类型项::Str && b == 类型项::Str {
                return Ok(类型项::Str);
            }
            if let (类型项::List(x), 类型项::List(y)) = (&a, &b) {
                return Ok(类型项::List(Box::new(unify(x, y))));
            }
            if let (类型项::Tuple(x), 类型项::Tuple(y)) = (&a, &b) {
                let mut ts = x.clone();
                ts.extend(y.clone());
                return Ok(类型项::Tuple(ts));
            }
            if a == 类型项::Bytes && b == 类型项::Bytes {
                return Ok(类型项::Bytes);
            }
        }
        BinOp::Mul => {
            if a == 类型项::Str && b == 类型项::Int {
                return Ok(类型项::Str);
            }
            if a == 类型项::Int && b == 类型项::Str {
                return Ok(类型项::Str);
            }
            if let 类型项::List(x) = &a {
                if b == 类型项::Int {
                    return Ok(类型项::List(x.clone()));
                }
            }
        }
        BinOp::Mod => {
            if a == 类型项::Str && b == 类型项::Str {
                return Ok(类型项::Str);
            }
        }
        _ => {}
    }

    if a.is_numeric() && b.is_numeric() {
        let both_int = a == 类型项::Int && b == 类型项::Int;
        return Ok(match op {
            BinOp::Div => 类型项::Float,
            BinOp::Pow => 类型项::Float,
            _ => {
                if both_int {
                    类型项::Int
                } else {
                    类型项::Float
                }
            }
        });
    }

    Err(format!("不能对 {} 和 {} 做「{}」运算", a, b, binop_name(op)))
}

fn binop_name(op: &BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::MatMul => "@",
        BinOp::Div => "/",
        BinOp::FloorDiv => "//",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::LShift => "<<",
        BinOp::RShift => ">>",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::BitAnd => "&",
    }
}

/// 迭代这个类型能得到什么元素。
fn element_ty(t: &类型项) -> 类型项 {
    match t {
        类型项::List(e) | 类型项::Set(e) | 类型项::Gen(e) => (**e).clone(),
        类型项::Tuple(ts) => {
            if ts.is_empty() {
                类型项::Any
            } else {
                let mut acc = 类型项::Any;
                for t in ts {
                    acc = unify(&acc, t);
                }
                acc
            }
        }
        类型项::Dict(k, _) => (**k).clone(),
        类型项::Str | 类型项::Bytes => 类型项::Str,
        _ => 类型项::Any,
    }
}

/// 两个类型的公共上界。
pub fn unify(a: &类型项, b: &类型项) -> 类型项 {
    if a.is_any() {
        return b.clone();
    }
    if b.is_any() {
        return a.clone();
    }
    if a == b {
        return a.clone();
    }
    if a.is_numeric() && b.is_numeric() {
        return 类型项::Float;
    }
    if *a == 类型项::NoneType {
        return 类型项::Optional(Box::new(b.clone()));
    }
    if *b == 类型项::NoneType {
        return 类型项::Optional(Box::new(a.clone()));
    }
    if let 类型项::Optional(inner) = a {
        if **inner == *b {
            return a.clone();
        }
    }
    if let 类型项::Optional(inner) = b {
        if **inner == *a {
            return b.clone();
        }
    }
    // 合并成联合类型。
    let mut parts: Vec<类型项> = Vec::new();
    for t in [a, b] {
        match t {
            类型项::Union(ts) => {
                for x in ts {
                    if !parts.contains(x) {
                        parts.push(x.clone());
                    }
                }
            }
            other => {
                if !parts.contains(other) {
                    parts.push(other.clone());
                }
            }
        }
    }
    类型项::Union(parts)
}

/// `actual` 能否当作 `expected` 用。
pub fn accepts(expected: &类型项, actual: &类型项) -> bool {
    if expected.is_any() || actual.is_any() {
        return true;
    }
    if expected == actual {
        return true;
    }
    // 布尔是整数的子类；整数可以当浮点数用。
    if *actual == 类型项::Bool && matches!(expected, 类型项::Int | 类型项::Float) {
        return true;
    }
    if *actual == 类型项::Int && *expected == 类型项::Float {
        return true;
    }
    match expected {
        类型项::Optional(inner) => *actual == 类型项::NoneType || accepts(inner, actual),
        类型项::Union(ts) => ts.iter().any(|t| accepts(t, actual)),
        类型项::Float => matches!(actual, 类型项::Int | 类型项::Bool),
        类型项::List(e) => matches!(actual, 类型项::List(a) if accepts(e, a)),
        类型项::Set(e) => matches!(actual, 类型项::Set(a) if accepts(e, a)),
        类型项::Dict(k, v) => matches!(actual, 类型项::Dict(ak, av) if accepts(k, ak) && accepts(v, av)),
        _ => false,
    }
}

/// 注解表达式 → 类型。
pub fn parse_ty(e: &Expr) -> 类型项 {
    match e {
        Expr::Name(n) => match n.as_str() {
            "任意" | "any" | "Any" | "对象" => 类型项::Any,
            "空" | "None" | "NoneType" => 类型项::NoneType,
            "布尔值" | "布尔" | "bool" | "Bool" => 类型项::Bool,
            "整数" | "int" | "Int" => 类型项::Int,
            "浮点数" | "float" | "Float" => 类型项::Float,
            "文本" | "字符串" | "str" | "Str" => 类型项::Str,
            "字节串" | "bytes" | "Bytes" => 类型项::Bytes,
            _ => 类型项::实例(n.clone()),
        },
        Expr::Str(s) => match s.as_str() {
            "整数" | "int" => 类型项::Int,
            "浮点数" | "float" => 类型项::Float,
            "文本" | "str" => 类型项::Str,
            "布尔值" | "bool" => 类型项::Bool,
            _ => 类型项::Any,
        },
        Expr::Subscript { value, index } => {
            let head = match &**value {
                Expr::Name(n) => n.as_str(),
                _ => return 类型项::Any,
            };
            match head {
                "列表" | "list" | "List" => 类型项::List(Box::new(parse_ty(index))),
                "集合" | "set" | "Set" => 类型项::Set(Box::new(parse_ty(index))),
                "可空" | "Optional" | "optional" => 类型项::Optional(Box::new(parse_ty(index))),
                "生成器" | "生成器对象" => 类型项::Gen(Box::new(parse_ty(index))),
                "协程" | "Coroutine" => 类型项::Coro(Box::new(parse_ty(index))),
                "字典" | "dict" | "Dict" => match &**index {
                    Expr::Tuple(ts) if ts.len() == 2 => {
                        类型项::Dict(Box::new(parse_ty(&ts[0])), Box::new(parse_ty(&ts[1])))
                    }
                    other => 类型项::Dict(Box::new(parse_ty(other)), Box::new(类型项::Any)),
                },
                "元组" | "tuple" | "Tuple" => match &**index {
                    Expr::Tuple(ts) => 类型项::Tuple(ts.iter().map(parse_ty).collect()),
                    other => 类型项::Tuple(vec![parse_ty(other)]),
                },
                _ => 类型项::Any,
            }
        }
        Expr::BinOp { op: BinOp::BitOr, left, right } => {
            let a = parse_ty(left);
            let b = parse_ty(right);
            let mut parts = Vec::new();
            for t in [a, b] {
                match t {
                    类型项::Union(ts) => parts.extend(ts),
                    other => parts.push(other),
                }
            }
            类型项::Union(parts)
        }
        Expr::Tuple(ts) => 类型项::Tuple(ts.iter().map(parse_ty).collect()),
        _ => 类型项::Any,
    }
}


/// 从形参表构造签名。
fn signature(args: &语法树::Arguments, returns: Option<&Expr>, is_async: bool) -> FuncSig {
    let mut params: Vec<(String, 类型项)> = Vec::new();
    for n in &args.posonly {
        params.push((n.clone(), ann_of(args, n)));
    }
    for n in &args.args {
        params.push((n.clone(), ann_of(args, n)));
    }
    for n in &args.kwonly {
        params.push((n.clone(), ann_of(args, n)));
    }
    let ret = match returns {
        Some(e) => parse_ty(e),
        None => 类型项::Any,
    };
    let ret = if is_async { 类型项::Coro(Box::new(ret)) } else { ret };
    FuncSig {
        params,
        defaults: args.defaults.len(),
        vararg: args.vararg.is_some(),
        kwarg: args.kwarg.is_some(),
        ret,
    }
}

/// `返回 x` 里 `x` 应当满足的类型。
///
/// 异步函数的签名对外是 `协程[T]`，但函数体里的 `返回` 交出去的只是 `T`
/// —— 不剥掉这一层，每个异步函数的 `返回` 都会被误报成类型不符。
fn value_return_ty(ret: &类型项) -> 类型项 {
    match ret {
        类型项::Coro(inner) => (**inner).clone(),
        other => other.clone(),
    }
}

fn ann_of(args: &语法树::Arguments, name: &str) -> 类型项 {
    args.annotations
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, a)| parse_ty(a))
        .unwrap_or(类型项::Any)
}
