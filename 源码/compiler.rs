//! 编译器 —— 对应 CPython 的 `Python/compile.c`。
//!
//! 把 AST 翻译成栈式字节码。整体流程与 CPython 一致：
//!
//! ```text
//! Mod ──► 符号表 ──► 单元(Unit) ──► 指令序列 ──► CodeObject
//! ```
//!
//! ## 单元与帧的对应
//!
//! 一个 **单元（Unit）** 对应一个 **帧（Frame）**：
//!
//! - 单元的 `varnames` 与符号表的 `varnames` **逐项一致**（下标即槽位），
//!   所以运行时绑定形参时可以按名字查槽位；
//! - 帧的单元（闭包变量）数组布局是 `[自由变量..., 闭包单元...]`，
//!   三个操作码 `LoadCell/LoadFree/StoreCell/StoreFree/DeleteFree` 统一按
//!   **帧单元下标**寻址，由编译器算好。
//!
//! ## 中文
//!
//! 编译器**完全不认识**中文——中文只影响词法与运行期的槽查找。
//! 这里生成的名字下标都是英文标识符，与 CPython 字节码一一对应。

use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::*;
use crate::code::{flags, CodeObject, HandlerKind, Instr, Op};
use crate::error::CompileError;
use crate::symtable::{ScopeKind, SymTable, SymbolKind};
use crate::value::Value;

/// 名字在当前作用域里的位置。
#[derive(Clone, Copy, Debug)]
/// 名字的存放位置。`Name` 是「按名字查命名空间」的兜底分支（预留给将来的动态作用域）。
#[allow(dead_code)]
enum NameLoc {
    /// 本地变量槽位下标。
    Local(usize),
    /// 本作用域定义的闭包单元下标（帧下标 = 自由变量数 + 该下标）。
    Cell(usize),
    /// 来自外层的自由变量下标（帧下标）。
    Free(usize),
    /// 全局变量（全局命名空间 → 内建命名空间）。
    Global,
    /// 普通名字（命名空间字典）。
    Name,
}

/// 一个待编译的 `try…finally` 块。
#[derive(Clone)]
struct FinallyInfo {
    /// `finally` 子句的语句列表（要复制多份：正常副本、异常副本、内联副本）。
    body: Vec<Stmt>,
}

/// 一个 `with` 块的上下文。
#[derive(Clone, Copy)]
struct WithCtx {
    /// 退出可调用对象所在的局部槽位。
    exit_slot: usize,
    /// 是否是 `异步 使用`（退出返回值要驱动完）。
    is_async: bool,
}

/// 循环上下文。
#[allow(dead_code)]
struct LoopCtx {    /// `跳出` 的待回填跳转。
    break_jumps: Vec<usize>,
    /// `继续` 的待回填跳转。
    continue_jumps: Vec<usize>,
    /// 循环体所在位置的栈深（`跳出` 时要弹回到这里）。
    target_depth: i32,
    /// 进入循环时的处理器栈深。
    base_hd: usize,
    /// 进入循环时的 `finally` 栈深。
    base_fin: usize,
    /// `继续` 的跳转目标。
    cont_target: usize,
}

/// 一个编译单元。
struct Unit {
    /// 对应的符号表作用域下标。
    scope: usize,
    /// 代码名。
    name: String,
    /// 限定名。
    qualname: String,
    /// 起始行号。
    firstlineno: u32,
    /// 常量池。
    consts: Vec<Value>,
    /// 名字池。
    names: Vec<String>,
    /// 局部变量名（下标即槽位，与符号表一致）。
    varnames: Vec<String>,
    /// 闭包单元名（本作用域定义、被内层捕获）。
    cellvars: Vec<String>,
    /// 自由变量名（来自外层）。
    freevars: Vec<String>,
    /// 指令序列。
    instrs: Vec<Instr>,
    /// 嵌套代码对象池。
    children: Vec<Rc<CodeObject>>,
    /// 编译期栈深。
    depth: i32,
    /// 运行期处理器栈深（编译期记账）。
    handler_depth: usize,
    /// 当前活跃的 `finally` 块（最内层在末尾）。
    finally_stack: Vec<FinallyInfo>,
    /// 当前活跃的 `with` 块（最内层在末尾）：退出可调用对象所在的槽位。
    ///
    /// `跳出` / `继续` 离开 `with` 块时，要先调用 `__退出__` 再跳转。
    with_stack: Vec<WithCtx>,
    /// 隐藏局部变量计数（生成不重名的内部名字）。
    hidden: usize,
    /// 名字覆盖层（推导式用），最内层在末尾。
    overlays: Vec<HashMap<String, usize>>,
    /// 本单元是否出现过 `让出`（决定是否打上生成器标志）。
    has_yield: bool,
    /// 循环上下文栈。
    loops: Vec<LoopCtx>,
    // —— 形参信息（函数单元用）——
    /// 位置形参名（位置或关键字均可）。
    argnames: Vec<String>,
    /// 仅关键字形参名。
    kwonlynames: Vec<String>,
    /// 带默认值的仅关键字形参名（顺序即 `MakeFunction` 压栈顺序）。
    kwdefault_names: Vec<String>,
    /// `*args` 的名字。
    varargname: Option<String>,
    /// `**kwargs` 的名字。
    kwargname: Option<String>,
    /// 位置形参数。
    argcount: usize,
    /// 仅位置形参数。
    posonlyargcount: usize,
    /// 仅关键字形参数。
    kwonlyargcount: usize,
    /// 标志位。
    flags: u32,
}

impl Unit {
    /// 帧单元数组的长度（自由变量 + 闭包单元）。
    fn n_cells(&self) -> usize {
        self.freevars.len() + self.cellvars.len()
    }
}

/// 退出动作。
enum Transfer {
    /// `返回`。
    Return,
    /// `跳出`。
    Break,
    /// `继续`。
    Continue,
}

/// 编译器。
pub struct Compiler {
    /// 符号表。
    sym: SymTable,
    /// 单元栈。
    units: Vec<Unit>,
    /// 文件名。
    filename: String,
}

impl Compiler {
    /// 新建编译器。
    pub fn new(sym: SymTable, filename: &str) -> Self {
        Compiler {
            sym,
            units: Vec::new(),
            filename: filename.to_string(),
        }
    }

    /// 编译模块，返回顶层代码对象。
    pub fn compile(mut self, mod_ast: &Mod) -> Result<Rc<CodeObject>, CompileError> {
        let unit = self.new_unit(0, "<模块>", "<模块>", 1);
        self.units.push(unit);
        self.compile_stmts(&mod_ast.body)?;
        // 模块结束：返回空值。
        let c = self.intern_const(Value::None);
        self.emit(Op::LoadConst(c), Pos::default());
        self.emit(Op::Return, Pos::default());
        self.finish_unit()
    }

    // —— 单元管理 ——

    fn new_unit(&self, scope: usize, name: &str, qualname: &str, firstlineno: u32) -> Unit {
        let sc = self.sym.scope(scope);
        Unit {
            scope,
            name: name.to_string(),
            qualname: qualname.to_string(),
            firstlineno,
            consts: Vec::new(),
            names: Vec::new(),
            // 局部变量顺序必须与符号表完全一致（运行时按名字查槽位）。
            varnames: sc.varnames.clone(),
            cellvars: sc.cellvars.clone(),
            freevars: sc.freevars.clone(),
            instrs: Vec::new(),
            children: Vec::new(),
            depth: 0,
            handler_depth: 0,
            finally_stack: Vec::new(),
            with_stack: Vec::new(),
            hidden: 0,
            overlays: Vec::new(),
            has_yield: false,
            loops: Vec::new(),
            argnames: Vec::new(),
            kwonlynames: Vec::new(),
            kwdefault_names: Vec::new(),
            varargname: None,
            kwargname: None,
            argcount: 0,
            posonlyargcount: 0,
            kwonlyargcount: 0,
            flags: 0,
        }
    }

    /// 结束当前单元并返回代码对象（不挂到父单元）。
    fn finish_unit(&mut self) -> Result<Rc<CodeObject>, CompileError> {
        self.build_unit_code()
    }

    /// 结束当前单元，把代码对象挂到父单元的 `children` 上，返回其下标。
    fn pop_unit(&mut self) -> Result<usize, CompileError> {
        let code = self.build_unit_code()?;
        let parent = self.units.last_mut().expect("父单元缺失");
        parent.children.push(code);
        Ok(parent.children.len() - 1)
    }

    fn build_unit_code(&mut self) -> Result<Rc<CodeObject>, CompileError> {
        let u = self.units.pop().expect("单元栈为空");
        let code = Rc::new(CodeObject {
            defining_class: std::cell::RefCell::new(None),
            name: u.name,
            qualname: u.qualname,
            filename: self.filename.clone(),
            firstlineno: u.firstlineno,
            consts: u.consts,
            codes: u.children,
            names: u.names,
            varnames: u.varnames,
            cellvars: u.cellvars,
            freevars: u.freevars,
            instrs: u.instrs,
            argcount: u.argcount,
            posonlyargcount: u.posonlyargcount,
            kwonlyargcount: u.kwonlyargcount,
            argnames: u.argnames,
            kwonlynames: u.kwonlynames,
            kwdefault_names: u.kwdefault_names,
            varargname: u.varargname,
            kwargname: u.kwargname,
            flags: if u.has_yield { u.flags | crate::code::flags::GENERATOR } else { u.flags },
        });
        Ok(code)
    }

    fn unit(&self) -> &Unit {
        self.units.last().expect("单元栈为空")
    }

    fn unit_mut(&mut self) -> &mut Unit {
        self.units.last_mut().expect("单元栈为空")
    }

    // —— 常量与名字池 ——

    fn intern_name(&mut self, name: &str) -> usize {
        let u = self.unit_mut();
        if let Some(i) = u.names.iter().position(|n| n == name) {
            return i;
        }
        u.names.push(name.to_string());
        u.names.len() - 1
    }

    fn intern_const(&mut self, v: Value) -> usize {
        let u = self.unit_mut();
        if let Some(i) = u.consts.iter().position(|c| const_same(c, &v)) {
            return i;
        }
        u.consts.push(v);
        u.consts.len() - 1
    }

    /// 追加一个**不复用**的常量（用于关键字名元组等）。
    fn fresh_const(&mut self, v: Value) -> usize {
        let u = self.unit_mut();
        u.consts.push(v);
        u.consts.len() - 1
    }

    /// 申请一个隐藏局部变量槽位。
    fn new_hidden(&mut self, tag: &str) -> usize {
        let u = self.unit_mut();
        u.hidden += 1;
        let name = format!("<{}·{}>", tag, u.hidden);
        u.varnames.push(name);
        u.varnames.len() - 1
    }

    // —— 指令发射 ——

    fn emit(&mut self, op: Op, pos: Pos) {
        let (pops, pushes) = stack_effect(&op);
        let u = self.unit_mut();
        u.depth -= pops;
        u.depth += pushes;
        u.instrs.push(Instr {
            op,
            line: pos.line,
            col: pos.col,
        });
    }

    fn here(&self) -> usize {
        self.unit().instrs.len()
    }

    /// 发射一条跳转指令，返回它的下标（待回填）。
    fn emit_jump(&mut self, op: Op, pos: Pos) -> usize {
        self.emit(op, pos);
        self.here() - 1
    }

    /// 回填跳转目标。
    fn patch(&mut self, idx: usize, target: usize) {
        let u = self.unit_mut();
        match &mut u.instrs[idx].op {
            Op::Jump(t)
            | Op::PopJumpIfFalse(t)
            | Op::PopJumpIfTrue(t)
            | Op::ForIter(t)
            | Op::AsyncForIter(t) => *t = target,
            Op::CheckExcept { target: t, .. } | Op::CatchAll { target: t, .. } => *t = target,
            Op::CheckStar { target: t, .. } => *t = target,
            _ => panic!("不是跳转指令"),
        }
    }

    /// 回填 `CheckExcept` 的「不匹配」目标。
    fn patch_check_fail(&mut self, idx: usize, target: usize) {
        let u = self.unit_mut();
        match &mut u.instrs[idx].op {
            Op::CheckExcept { fail, .. } => *fail = target,
            Op::CheckStar { fail, .. } => *fail = target,
            _ => panic!("不是异常匹配指令"),
        }
    }

    /// 回填 `PushHandler` 的目标地址。
    fn patch_handler(&mut self, idx: usize, target: usize) {
        let u = self.unit_mut();
        match &mut u.instrs[idx].op {
            Op::PushHandler { target: t, .. } => *t = target,
            _ => panic!("不是处理器指令"),
        }
    }

    fn emit_push_handler(&mut self, target: usize, kind: HandlerKind, slot: Option<usize>, pos: Pos) {
        self.emit(Op::PushHandler { target, kind, slot }, pos);
        self.unit_mut().handler_depth += 1;
    }

    fn emit_pop_handler(&mut self, pos: Pos) {
        self.emit(Op::PopHandler, pos);
        let u = self.unit_mut();
        // `return`/`break`/`continue` 已经自己弹过处理器，之后那段是死代码，
        // 这里再弹一次只会把计数压到负数 —— 用饱和减法。
        u.handler_depth = u.handler_depth.saturating_sub(1);
    }

    // —— 名字查找 ——

    /// 名字在帧里的位置。
    fn lookup_name(&self, name: &str) -> NameLoc {
        let u = self.unit();
        // 推导式等局部作用域的名字覆盖层优先。
        for layer in u.overlays.iter().rev() {
            if let Some(&idx) = layer.get(name) {
                return NameLoc::Local(idx);
            }
        }
        let scope = u.scope;
        let is_class = self.sym.scope(scope).kind == ScopeKind::Class;
        match self.sym.symbol_kind(scope, name) {
            // 类体的名字走**类命名空间**（`LOAD_NAME` / `STORE_NAME`），
            // 与函数作用域的快速局部槽不同：类体可以直接使用 `__准备__`
            // 预置的名字，赋值也按执行顺序进入命名空间映射。
            SymbolKind::Local if is_class => NameLoc::Name,
            SymbolKind::Local => NameLoc::Local(
                self.sym
                    .varname_index(scope, name)
                    .expect("局部变量缺少槽位"),
            ),
            SymbolKind::Cell => {
                let idx = self
                    .sym
                    .cellvar_index(scope, name)
                    .expect("闭包单元缺失");
                // 帧单元数组：自由变量在前，闭包单元在后。
                NameLoc::Cell(u.n_cells() - self.sym.scope(scope).cellvars.len() + idx)
            }
            SymbolKind::Free => NameLoc::Free(
                self.sym
                    .freevar_index(scope, name)
                    .expect("自由变量缺失"),
            ),
            SymbolKind::Global => NameLoc::Global,
        }
    }

    fn compile_load(&mut self, name: &str, pos: Pos) {
        match self.lookup_name(name) {
            NameLoc::Local(i) => self.emit(Op::LoadFast(i), pos),
            NameLoc::Cell(i) => self.emit(Op::LoadCell(i), pos),
            NameLoc::Free(i) => self.emit(Op::LoadFree(i), pos),
            NameLoc::Global => {
                let n = self.intern_name(name);
                self.emit(Op::LoadGlobal(n), pos);
            }
            NameLoc::Name => {
                let n = self.intern_name(name);
                self.emit(Op::LoadName(n), pos);
            }
        }
    }

    fn compile_store(&mut self, name: &str, pos: Pos) {
        match self.lookup_name(name) {
            NameLoc::Local(i) => self.emit(Op::StoreFast(i), pos),
            NameLoc::Cell(i) => self.emit(Op::StoreCell(i), pos),
            NameLoc::Free(i) => self.emit(Op::StoreFree(i), pos),
            NameLoc::Global => {
                let n = self.intern_name(name);
                self.emit(Op::StoreGlobal(n), pos);
            }
            NameLoc::Name => {
                let n = self.intern_name(name);
                self.emit(Op::StoreName(n), pos);
            }
        }
    }

    fn compile_delete(&mut self, name: &str, pos: Pos) {
        match self.lookup_name(name) {
            NameLoc::Local(i) => self.emit(Op::DeleteFast(i), pos),
            // 单元与自由变量的删除都走 `DeleteFree`。
            NameLoc::Cell(i) | NameLoc::Free(i) => self.emit(Op::DeleteFree(i), pos),
            NameLoc::Global => {
                let n = self.intern_name(name);
                self.emit(Op::DeleteGlobal(n), pos);
            }
            NameLoc::Name => {
                let n = self.intern_name(name);
                self.emit(Op::DeleteName(n), pos);
            }
        }
    }

    /// 编译一个赋值目标（值已在栈上）。
    fn compile_store_target(&mut self, target: &Expr, pos: Pos) -> Result<(), CompileError> {
        match target {
            Expr::Name(n) => {
                self.compile_store(n, pos);
                Ok(())
            }
            Expr::Tuple(elts) | Expr::List(elts) => {
                let star = elts.iter().position(|e| matches!(e, Expr::Starred(_)));
                let count = elts.len();
                self.emit(Op::Unpack { count, star }, pos);
                // 单元把首个元素压在栈顶，因此按源码顺序依次存储。
                for e in elts {
                    match e {
                        Expr::Starred(inner) => {
                            // 星号位置上是「剩余元素组成的列表」。
                            self.compile_store_target(inner, pos)?;
                        }
                        other => self.compile_store_target(other, pos)?,
                    }
                }
                Ok(())
            }
            Expr::Attribute { value, attr } => {
                // 栈：[值] → 编译对象 → [值, 对象] → Swap → [对象, 值]
                self.compile_expr(value, pos)?;
                self.emit(Op::Swap, pos);
                let n = self.intern_name(attr);
                self.emit(Op::StoreAttr(n), pos);
                Ok(())
            }
            Expr::Subscript { value, index } => {
                // 栈：[值] → [值, 对象, 下标] → Rotate3 → [对象, 下标, 值]
                self.compile_expr(value, pos)?;
                self.compile_expr(index, pos)?;
                self.emit(Op::Rotate3, pos);
                self.emit(Op::SetItem, pos);
                Ok(())
            }
            _ => Err(self.err_at(pos, "这里不能作为赋值目标".into())),
        }
    }

    // —— 语句 ——

    fn compile_stmts(&mut self, stmts: &[Stmt]) -> Result<(), CompileError> {
        for s in stmts {
            self.compile_stmt(s)?;
        }
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        let pos = stmt.pos;
        match &stmt.node {
            StmtNode::Expr(e) => {
                self.compile_expr(e, pos)?;
                self.emit(Op::Pop, pos);
            }
            StmtNode::Assign { targets, value } => {
                self.compile_expr(value, pos)?;
                if targets.len() == 1 {
                    self.compile_store_target(&targets[0], pos)?;
                } else {
                    // 多目标赋值：复制值。
                    for _ in 1..targets.len() {
                        self.emit(Op::Dup, pos);
                    }
                    for t in targets {
                        self.compile_store_target(t, pos)?;
                    }
                }
            }
            StmtNode::AugAssign { target, op, value } => {
                match target {
                    Expr::Name(n) => {
                        self.compile_load(n, pos);
                        self.compile_expr(value, pos)?;
                        self.emit(Op::BinaryOp(*op), pos);
                        self.compile_store(n, pos);
                    }
                    Expr::Attribute { value: obj, attr } => {
                        let o = self.new_hidden("对象");
                        let t = self.new_hidden("结果");
                        self.compile_expr(obj, pos)?;
                        self.emit(Op::StoreFast(o), pos);
                        self.emit(Op::LoadFast(o), pos);
                        self.emit(Op::LoadFast(o), pos);
                        let n = self.intern_name(attr);
                        self.emit(Op::LoadAttr(n), pos);
                        self.compile_expr(value, pos)?;
                        self.emit(Op::BinaryOp(*op), pos);
                        self.emit(Op::StoreFast(t), pos);
                        self.emit(Op::LoadFast(o), pos);
                        self.emit(Op::LoadFast(t), pos);
                        self.emit(Op::StoreAttr(n), pos);
                    }
                    Expr::Subscript { value: obj, index } => {
                        let o = self.new_hidden("对象");
                        let i = self.new_hidden("下标");
                        let t = self.new_hidden("结果");
                        self.compile_expr(obj, pos)?;
                        self.emit(Op::StoreFast(o), pos);
                        self.compile_expr(index, pos)?;
                        self.emit(Op::StoreFast(i), pos);
                        self.emit(Op::LoadFast(o), pos);
                        self.emit(Op::LoadFast(i), pos);
                        self.emit(Op::GetItem, pos);
                        self.compile_expr(value, pos)?;
                        self.emit(Op::BinaryOp(*op), pos);
                        self.emit(Op::StoreFast(t), pos);
                        self.emit(Op::LoadFast(o), pos);
                        self.emit(Op::LoadFast(i), pos);
                        self.emit(Op::LoadFast(t), pos);
                        self.emit(Op::SetItem, pos);
                    }
                    other => {
                        return Err(self.err_at(
                            pos,
                            format!("不支持对{}做增强赋值", expr_kind(other)),
                        ))
                    }
                }
            }
            StmtNode::AnnAssign {
                target,
                annotation: _,
                value,
            } => {
                if let Some(v) = value {
                    self.compile_expr(v, pos)?;
                    self.compile_store_target(target, pos)?;
                }
            }
            StmtNode::Return(value) => {
                // 返回值先存进隐藏槽：`exit_transfer` 会把栈一路弹回函数起始深度，
                // 直接留在栈上会被一起弹掉。
                let slot = self.new_hidden("返回值");
                match value {
                    Some(v) => {
                        self.compile_expr(v, pos)?;
                        self.emit(Op::StoreFast(slot), pos);
                    }
                    None => {
                        let c = self.intern_const(Value::None);
                        self.emit(Op::LoadConst(c), pos);
                        self.emit(Op::StoreFast(slot), pos);
                    }
                }
                self.exit_transfer(Transfer::Return, pos)?;
                self.emit(Op::LoadFast(slot), pos);
                self.emit(Op::Return, pos);
            }
            StmtNode::Delete(targets) => {
                for t in targets {
                    match t {
                        Expr::Name(n) => self.compile_delete(n, pos),
                        Expr::Attribute { value, attr } => {
                            self.compile_expr(value, pos)?;
                            let n = self.intern_name(attr);
                            self.emit(Op::DeleteAttr(n), pos);
                        }
                        Expr::Subscript { value, index } => {
                            self.compile_expr(value, pos)?;
                            self.compile_expr(index, pos)?;
                            self.emit(Op::DelItem, pos);
                        }
                        other => {
                            return Err(self.err_at(pos, format!("不能删除{}", expr_kind(other))))
                        }
                    }
                }
            }
            StmtNode::Pass => {}
            StmtNode::Break => {
                self.exit_transfer(Transfer::Break, pos)?;
                let idx = self.emit_jump(Op::Jump(0), pos);
                let has = self
                    .unit_mut()
                    .loops
                    .last_mut()
                    .map(|l| l.break_jumps.push(idx))
                    .is_some();
                if !has {
                    return Err(self.err_at(pos, "「跳出」不在循环里".into()));
                }
            }
            StmtNode::Continue => {
                self.exit_transfer(Transfer::Continue, pos)?;
                let idx = self.emit_jump(Op::Jump(0), pos);
                let has = self
                    .unit_mut()
                    .loops
                    .last_mut()
                    .map(|l| l.continue_jumps.push(idx))
                    .is_some();
                if !has {
                    return Err(self.err_at(pos, "「继续」不在循环里".into()));
                }
            }
            StmtNode::If { test, body, orelse } => {
                self.compile_expr(test, pos)?;
                let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
                self.compile_stmts(body)?;
                if !orelse.is_empty() {
                    let j2 = self.emit_jump(Op::Jump(0), pos);
                    let else_start = self.here();
                    self.patch(j, else_start);
                    self.compile_stmts(orelse)?;
                    let end = self.here();
                    self.patch(j2, end);
                } else {
                    let end = self.here();
                    self.patch(j, end);
                }
            }
            StmtNode::While { test, body, orelse } => {
                let cont_target = self.here();
                self.compile_expr(test, pos)?;
                let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
                let base_hd = self.unit().handler_depth;
                let base_fin = self.unit().finally_stack.len();
                let target_depth = self.unit().depth;
                self.unit_mut().loops.push(LoopCtx {
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                    target_depth,
                    base_hd,
                    base_fin,
                    cont_target,
                });
                self.compile_stmts(body)?;
                let loop_ctx = self.unit_mut().loops.pop().unwrap();
                for cj in &loop_ctx.continue_jumps {
                    self.patch(*cj, cont_target);
                }
                let back = self.emit_jump(Op::Jump(0), pos);
                self.patch(back, cont_target);
                let else_start = self.here();
                self.patch(j, else_start);
                self.compile_stmts(orelse)?;
                let end = self.here();
                for bj in &loop_ctx.break_jumps {
                    self.patch(*bj, end);
                }
            }
            StmtNode::For {
                target,
                iter,
                body,
                orelse,
                is_async,
            } => {
                self.compile_expr(iter, pos)?;
                if *is_async {
                    self.emit(Op::GetAsyncIter, pos);
                } else {
                    self.emit(Op::GetIter, pos);
                }
                let iter_depth = self.unit().depth;
                let cont_target = self.here();
                let for_iter = if *is_async {
                    self.emit_jump(Op::AsyncForIter(0), pos)
                } else {
                    self.emit_jump(Op::ForIter(0), pos)
                };
                self.compile_store_target(target, pos)?;
                let base_hd = self.unit().handler_depth;
                let base_fin = self.unit().finally_stack.len();
                self.unit_mut().loops.push(LoopCtx {
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                    target_depth: iter_depth - 1,
                    base_hd,
                    base_fin,
                    cont_target,
                });
                self.compile_stmts(body)?;
                let loop_ctx = self.unit_mut().loops.pop().unwrap();
                for cj in &loop_ctx.continue_jumps {
                    self.patch(*cj, cont_target);
                }
                let back = self.emit_jump(Op::Jump(0), pos);
                self.patch(back, cont_target);
                let end = self.here();
                self.patch(for_iter, end);
                self.compile_stmts(orelse)?;
                let after = self.here();
                for bj in &loop_ctx.break_jumps {
                    self.patch(*bj, after);
                }
            }
            StmtNode::FunctionDef(f) => {
                let child = self
                    .sym
                    .scope_of_node(stmt as *const Stmt as *const ())
                    .ok_or_else(|| self.err_at(pos, "找不到函数体的作用域".into()))?;
                self.compile_function_def(f, child, pos)?;
            }
            StmtNode::ClassDef(c) => {
                let child = self
                    .sym
                    .scope_of_node(stmt as *const Stmt as *const ())
                    .ok_or_else(|| self.err_at(pos, "找不到类体的作用域".into()))?;
                self.compile_class_def(c, child, pos)?;
            }
            StmtNode::Import { names } => {
                for alias in names {
                    let n = self.intern_name(&alias.name);
                    self.emit(Op::Import(n), pos);
                    let bind = alias.asname.clone().unwrap_or_else(|| {
                        alias.name.split('.').next().unwrap_or("").to_string()
                    });
                    self.compile_store(&bind, pos);
                }
            }
            StmtNode::ImportFrom {
                module,
                names,
                level,
            } => {
                let m = self.intern_const(Value::Str(module.as_str().into()));
                for alias in names {
                    if alias.name == "*" {
                        self.emit(Op::ImportStar { module: m, level: *level }, pos);
                        continue;
                    }
                    let n = self.intern_const(Value::Str(alias.name.as_str().into()));
                    self.emit(
                        Op::ImportFrom {
                            module: m,
                            name: n,
                            level: *level,
                        },
                        pos,
                    );
                    let bind = alias.asname.clone().unwrap_or_else(|| alias.name.clone());
                    self.compile_store(&bind, pos);
                }
            }
            // `全局`/`外层` 只是**声明**：名字归属在符号表阶段已定，运行时什么都不做。
            StmtNode::Global(_) => {}
            StmtNode::Nonlocal(_) => {}
            StmtNode::Try {
                body,
                handlers,
                orelse,
                finalbody,
            } => {
                self.compile_try(body, handlers, orelse, finalbody, pos)?;
            }
            StmtNode::Raise { exc, cause } => {
                match exc {
                    Some(e) => {
                        match cause {
                            Some(c) => {
                                // `抛出 异常 从 原因`：栈上先放原因，再放异常。
                                self.compile_expr(c, pos)?;
                                self.compile_expr(e, pos)?;
                                self.emit(Op::RaiseFrom, pos);
                            }
                            None => {
                                self.compile_expr(e, pos)?;
                                self.emit(Op::Raise, pos);
                            }
                        }
                    }
                    None => {
                        self.emit(Op::Reraise, pos);
                    }
                }
            }
            StmtNode::Assert { test, msg } => {
                self.compile_expr(test, pos)?;
                let j = self.emit_jump(Op::PopJumpIfTrue(0), pos);
                match msg {
                    Some(m) => {
                        self.compile_expr(m, pos)?;
                        self.emit(Op::AssertFail, pos);
                    }
                    None => {
                        self.emit(Op::Assert(None), pos);
                    }
                }
                let end = self.here();
                self.patch(j, end);
            }
            StmtNode::With {
                items,
                body,
                is_async,
            } => {
                self.compile_with(items, body, pos, *is_async)?;
            }
            StmtNode::Match { subject, cases } => {
                self.compile_match(subject, cases, pos)?;
            }
        }
        Ok(())
    }

    /// 处理 `跳出` / `继续` / `返回` 的收尾：
    /// 弹栈、弹处理器、把途经的 `finally` 体就地执行一遍。
    fn exit_transfer(&mut self, action: Transfer, pos: Pos) -> Result<(), CompileError> {
        let (base_depth, base_hd, base_fin) = match action {
            Transfer::Return => (0, 0, 0),
            Transfer::Break | Transfer::Continue => {
                let l = match self.unit().loops.last() {
                    Some(l) => l,
                    None => return Err(self.err_at(pos, "不在循环里".into())),
                };
                (l.target_depth, l.base_hd, l.base_fin)
            }
        };

        // 1. 弹掉循环/函数栈上的残留值。
        let d = self.unit().depth - base_depth;
        for _ in 0..d {
            self.emit(Op::Pop, pos);
        }
        self.unit_mut().depth = base_depth;

        // 2. 途经的 `with` 块要调用 `__退出__`（CPython：离开 `with` 块
        //    一定会调用上下文管理器的 `__退出__`）。
        //    先取最内层的 `with`，逐个收尾。
        while self.unit().with_stack.len() > 0 {
            let ctx = self.unit_mut().with_stack.pop().unwrap();
            if ctx.is_async {
                self.emit(Op::EndWithAsync { exit_slot: ctx.exit_slot }, pos);
            } else {
                self.emit(Op::EndWith { exit_slot: ctx.exit_slot }, pos);
            }
        }

        // 3. 弹掉途经的所有运行时处理器。
        let pops = self.unit().handler_depth - base_hd;
        for _ in 0..pops {
            self.emit_pop_handler(pos);
        }

        // 4. 就地执行途经的 `finally` 体（从最内层到最外层）。
        while self.unit().finally_stack.len() > base_fin {
            let info = self.unit_mut().finally_stack.pop().unwrap();
            self.compile_stmts(&info.body)?;
        }
        Ok(())
    }

    fn compile_try(
        &mut self,
        body: &[Stmt],
        handlers: &[ExceptHandler],
        orelse: &[Stmt],
        finalbody: &[Stmt],
        pos: Pos,
    ) -> Result<(), CompileError> {
        let has_finally = !finalbody.is_empty();
        let has_except = !handlers.is_empty();
        let base_hd = self.unit().handler_depth;
        let base_depth = self.unit().depth;
        let fin_stack_base = self.unit().finally_stack.len();

        // `finally` 体要复制多份，先登记。
        if has_finally {
            self.unit_mut().finally_stack.push(FinallyInfo {
                body: finalbody.to_vec(),
            });
        }

        // 运行时处理器：`finally` 在下、`except` 在上。
        let mut finally_handler_idx = 0usize;
        if has_finally {
            finally_handler_idx = self.here();
            self.emit_push_handler(0, HandlerKind::Finally, None, pos);
        }
        let mut dispatch_target = 0usize;
        if has_except {
            dispatch_target = self.here();
            self.emit_push_handler(dispatch_target, HandlerKind::Except, None, pos);
        }

        // —— 正常路径 ——
        let mut handler_end_jumps = Vec::new();
        self.compile_stmts(body)?;
        if has_except {
            self.emit_pop_handler(pos);
        }
        self.compile_stmts(orelse)?;
        if has_finally {
            self.emit_pop_handler(pos);
        }
        let to_finally = if has_finally {
            Some(self.emit_jump(Op::Jump(0), pos))
        } else {
            // 没有 `finally` 时也要跳过下面的异常分派块，否则正常走完的
            // `尝试` 会直接掉进 `捕获` 的匹配代码里。
            handler_end_jumps.push(self.emit_jump(Op::Jump(0), pos));
            None
        };

        // —— 异常分派块 ——
        if has_except {
            let dispatch_addr = self.here();
            self.patch_handler(dispatch_target, dispatch_addr);
            // 运行时栈：[异常值]
            self.unit_mut().handler_depth = base_hd + if has_finally { 1 } else { 0 } + 1;
            self.unit_mut().depth = base_depth + 1;
            if handlers.iter().any(|h| h.is_group) {
                // `捕获*`：不「先匹配先赢」，而是每个分支都拆一遍异常组。
                self.compile_star_dispatch(
                    handlers,
                    base_hd,
                    base_depth,
                    has_finally,
                    pos,
                    &mut handler_end_jumps,
                )?;
            } else {
                // 每个处理器：类型判断 → 不匹配跳到下一个判断 → 匹配则执行体。
                // 最后一个判断不匹配时跳到统一的 `Raise`。
                let mut pending_fail: Vec<usize> = Vec::new();
                for h in handlers {
                // 上一个判断不匹配时，跳到本次判断的起点。
                let check_addr = self.here();
                for idx in pending_fail.drain(..) {
                    self.patch_check_fail(idx, check_addr);
                }
                let bind_slot = self.new_hidden("异常");
                let jump = match &h.typ {
                    Some(t) => {
                        self.compile_expr(t, pos)?;
                        let idx = self.emit_jump(
                            Op::CheckExcept {
                                target: 0,
                                bind: Some(bind_slot),
                                fail: 0,
                            },
                            pos,
                        );
                        // 只有带类型的 `except` 会「不匹配」，裸 `except` 必定匹配。
                        pending_fail.push(idx);
                        idx
                    }
                    None => self.emit_jump(
                        Op::CatchAll {
                            target: 0,
                            bind: Some(bind_slot),
                        },
                        pos,
                    ),
                };
                // 处理器体
                let body_start = self.here();
                self.patch(jump, body_start);
                // 匹配成功后 VM 已经弹掉 `except` 处理器，这里对齐编译期的深度记账。
                self.unit_mut().handler_depth = base_hd + if has_finally { 1 } else { 0 };
                // 栈上还留着一个异常值，先丢掉。
                self.emit(Op::Pop, pos);
                self.unit_mut().depth -= 1;
                if let Some(name) = &h.name {
                    self.emit(Op::LoadFast(bind_slot), pos);
                    self.compile_store(name, pos);
                }
                self.compile_stmts(&h.body)?;
                // 处理器体正常结束：退出「正在处理」状态，让后续抛出的异常
                // 不再把这里捕获的异常当成 `__上下文__`。
                self.emit(Op::PopException, pos);
                // `except` 处理器已被弹出；若有 `finally` 再弹一层。
                if has_finally {
                    self.emit_pop_handler(pos);
                }
                handler_end_jumps.push(self.emit_jump(Op::Jump(0), pos));
            }
            // 全部不匹配：`except` 处理器已被弹出，原样抛出。
            let raise_addr = self.here();
            for idx in pending_fail.drain(..) {
                self.patch_check_fail(idx, raise_addr);
            }
            self.emit(Op::Raise, pos);
            } // 非 `捕获*` 的分派
        }

        // —— `finally` 的正常副本 ——
        if has_finally {
            self.unit_mut().finally_stack.truncate(fin_stack_base);
            self.unit_mut().handler_depth = base_hd;
            self.unit_mut().depth = base_depth;
            self.patch(to_finally.unwrap(), self.here());
            self.compile_stmts(finalbody)?;
            let j = self.emit_jump(Op::Jump(0), pos);
            handler_end_jumps.push(j);

            // —— `finally` 的异常副本（运行期异常的落点）——
            self.unit_mut().depth = base_depth + 1;
            let exc_start = self.here();
            self.patch_handler(finally_handler_idx, exc_start);
            self.compile_stmts(finalbody)?;
            self.emit(Op::Raise, pos);
            self.unit_mut().depth = base_depth;
        } else {
            self.unit_mut().finally_stack.truncate(fin_stack_base);
        }

        // 收尾：所有跳转都落到这里。
        let after_all = self.here();
        for j in handler_end_jumps {
            self.patch(j, after_all);
        }
        self.unit_mut().handler_depth = base_hd;
        self.unit_mut().depth = base_depth;
        Ok(())
    }

    /// 生成 `捕获*` 的分派块。
    ///
    /// 结构：每个分支一条 `CheckStar`（把认领到的子异常写进绑定槽、
    /// 把剩余的写进共享的「剩余」槽）；分支体结束后跳到下一个分支的
    /// 判断，而不是像普通 `except` 那样直接跳出——这样同一组里的
    /// 其它子异常还能被后面的分支认领。最后用 `StarEnd` 统一收尾：
    /// 还有没人认领的子异常就重新抛出。
    fn compile_star_dispatch(
        &mut self,
        handlers: &[crate::ast::ExceptHandler],
        base_hd: usize,
        base_depth: i32,
        has_finally: bool,
        pos: Pos,
        handler_end_jumps: &mut Vec<usize>,
    ) -> Result<(), CompileError> {
        let rest_slot = self.new_hidden("剩余异常");
        let mut pending_fail: Vec<usize> = Vec::new();
        let mut pending_body: Vec<usize> = Vec::new();
        for h in handlers {
            // 上一个分支不匹配、或上一个分支体执行完，都到这里继续拆。
            let check_addr = self.here();
            for idx in pending_fail.drain(..) {
                self.patch_check_fail(idx, check_addr);
            }
            for idx in pending_body.drain(..) {
                self.patch(idx, check_addr);
            }
            let bind_slot = self.new_hidden("异常组");
            match &h.typ {
                Some(t) => {
                    self.compile_expr(t, pos)?;
                    let idx = self.emit_jump(
                        Op::CheckStar {
                            target: 0,
                            fail: 0,
                            bind: bind_slot,
                            rest: rest_slot,
                        },
                        pos,
                    );
                    pending_fail.push(idx);
                    let body_start = self.here();
                    self.patch(idx, body_start);
                }
                None => {
                    // CPython 不允许 `捕获*:` 不带类别；这里退化成「全部匹配」。
                    let idx = self.emit_jump(
                        Op::CatchAll {
                            target: 0,
                            bind: Some(bind_slot),
                        },
                        pos,
                    );
                    let body_start = self.here();
                    self.patch(idx, body_start);
                }
            }
            self.unit_mut().handler_depth = base_hd + if has_finally { 1 } else { 0 };
            // 注意：异常值**留在栈上**，后面分支还要继续拆，分支体不弹它。
            if let Some(name) = &h.name {
                self.emit(Op::LoadFast(bind_slot), pos);
                self.compile_store(name, pos);
            }
            self.compile_stmts(&h.body)?;
            self.emit(Op::PopException, pos);
            if has_finally {
                self.emit_pop_handler(pos);
            }
            pending_body.push(self.emit_jump(Op::Jump(0), pos));
        }
        // 所有分支都不认领：落到收尾，由 `StarEnd` 决定是否重抛。
        let star_end = self.here();
        for idx in pending_fail.drain(..) {
            self.patch_check_fail(idx, star_end);
        }
        for idx in pending_body.drain(..) {
            self.patch(idx, star_end);
        }
        self.emit(Op::StarEnd { rest: rest_slot }, pos);
        self.unit_mut().depth = base_depth;
        handler_end_jumps.push(self.emit_jump(Op::Jump(0), pos));
        Ok(())
    }

    fn compile_function_def(        &mut self,
        f: &FunctionDef,
        scope: usize,
        pos: Pos,
    ) -> Result<(), CompileError> {
        // 1. 函数体（编译期生成子单元）。
        let qualname = f.name.clone();
        let code_idx = self.compile_function_body(f, scope, &qualname, pos)?;
        let closure = self.closure_for(scope);

        // 2. 装饰器表达式（源码顺序求值）。
        let mut dec_slots = Vec::new();
        for d in &f.decorators {
            let slot = self.new_hidden("装饰器");
            self.compile_expr(d, pos)?;
            self.emit(Op::StoreFast(slot), pos);
            dec_slots.push(slot);
        }

        // 3. 默认值（运行时求值，压在栈上）。
        for d in &f.args.defaults {
            self.compile_expr(d, pos)?;
        }
        let mut nkwdefaults = 0usize;
        for d in &f.args.kw_defaults {
            if let Some(d) = d {
                self.compile_expr(d, pos)?;
                nkwdefaults += 1;
            }
        }

        // 4. 创建函数。
        let mut fl = 0u32;
        if f.args.vararg.is_some() {
            fl |= flags::VARARGS;
        }
        if f.args.kwarg.is_some() {
            fl |= flags::VARKEYWORDS;
        }
        self.emit(
            Op::MakeFunction {
                code: code_idx,
                ndefaults: f.args.defaults.len(),
                nkwdefaults,
                flags: fl,
                closure,
            },
            pos,
        );
        let fslot = self.new_hidden("函数");
        self.emit(Op::StoreFast(fslot), pos);

        // 5. 装饰器逆序应用。
        for slot in dec_slots.into_iter().rev() {
            self.emit(Op::LoadFast(slot), pos);
            self.emit(Op::LoadFast(fslot), pos);
            self.emit(Op::Call(1), pos);
            self.emit(Op::StoreFast(fslot), pos);
        }

        // 6. 绑定到名字。
        self.emit(Op::LoadFast(fslot), pos);
        self.compile_store(&f.name, pos);
        Ok(())
    }

    /// 编译函数体为一个子单元，返回它在父单元 `children` 里的下标。
    fn compile_function_body(
        &mut self,
        f: &FunctionDef,
        scope: usize,
        qualname: &str,
        pos: Pos,
    ) -> Result<usize, CompileError> {
        let mut unit = self.new_unit(scope, &f.name, qualname, pos.line);
        // 形参信息要在指令生成前写好。
        let mut argnames: Vec<String> = Vec::new();
        argnames.extend(f.args.posonly.iter().cloned());
        argnames.extend(f.args.args.iter().cloned());
        let kwonlynames: Vec<String> = f.args.kwonly.clone();
        let varargname = f.args.vararg.clone();
        let kwargname = f.args.kwarg.clone();
        let argcount = argnames.len();
        let posonlyargcount = f.args.posonly.len();
        let kwonlyargcount = kwonlynames.len();
        let mut fl = if f.is_async {
            // 协程在实现上就是生成器：既能被 等待 驱动，也能被 循环 迭代。
            crate::code::flags::COROUTINE | crate::code::flags::GENERATOR
        } else {
            0u32
        };
        if varargname.is_some() {
            fl |= flags::VARARGS;
        }
        if kwargname.is_some() {
            fl |= flags::VARKEYWORDS;
        }
        unit.argnames = argnames;
        unit.kwonlynames = kwonlynames;
        unit.varargname = varargname;
        unit.kwargname = kwargname;
        unit.argcount = argcount;
        unit.posonlyargcount = posonlyargcount;
        unit.kwonlyargcount = kwonlyargcount;
        unit.flags = fl;

        self.units.push(unit);
        self.compile_stmts(&f.body)?;
        // 隐式返回空值。
        { let c = self.intern_const(Value::None); self.emit(Op::LoadConst(c), pos); }
        self.emit(Op::Return, pos);
        self.pop_unit()
    }

    /// 计算子作用域需要的闭包单元在外层帧里的下标。
    fn closure_for(&self, scope: usize) -> Vec<usize> {
        let child = self.sym.scope(scope);
        let parent_idx = match child.parent {
            Some(p) => p,
            None => return Vec::new(),
        };
        let parent = self.sym.scope(parent_idx);
        let mut out = Vec::new();
        for name in &child.freevars {
            let idx = if let Some(p) = parent.freevars.iter().position(|n| n == name) {
                p
            } else if let Some(p) = parent.cellvars.iter().position(|n| n == name) {
                parent.freevars.len() + p
            } else {
                // 理论上不会发生：符号表保证父作用域持有该名字。
                0
            };
            out.push(idx);
        }
        out
    }

    fn compile_class_def(
        &mut self,
        c: &ClassDef,
        scope: usize,
        pos: Pos,
    ) -> Result<(), CompileError> {
        // 1. 类体（编译期生成子单元）。
        let code_idx = self.compile_class_body(c, scope, &c.name, pos)?;

        // 2. 基类（运行时求值，压在栈上）。
        for b in &c.bases {
            self.compile_expr(b, pos)?;
        }
        // 2b. 类关键字（`元类=...`、`__初始化子类__` 的额外参数）。
        for kw in &c.keywords {
            self.compile_expr(&kw.value, pos)?;
        }
        let kw_names: Vec<usize> = c
            .keywords
            .iter()
            .map(|kw| self.intern_name(&kw.name))
            .collect();
        let name_idx = self.intern_const(Value::Str(c.name.as_str().into()));

        // 3. 装饰器。
        let mut dec_slots = Vec::new();
        for d in &c.decorators {
            let slot = self.new_hidden("装饰器");
            self.compile_expr(d, pos)?;
            self.emit(Op::StoreFast(slot), pos);
            dec_slots.push(slot);
        }

        // 4. 创建类。
        self.emit(
            Op::MakeClass {
                code: code_idx,
                nbases: c.bases.len(),
                name: name_idx,
                kwnames: kw_names,
            },
            pos,
        );
        let cslot = self.new_hidden("类");
        self.emit(Op::StoreFast(cslot), pos);

        for slot in dec_slots.into_iter().rev() {
            self.emit(Op::LoadFast(slot), pos);
            self.emit(Op::LoadFast(cslot), pos);
            self.emit(Op::Call(1), pos);
            self.emit(Op::StoreFast(cslot), pos);
        }
        self.emit(Op::LoadFast(cslot), pos);
        self.compile_store(&c.name, pos);
        Ok(())
    }

    fn compile_class_body(
        &mut self,
        c: &ClassDef,
        scope: usize,
        qualname: &str,
        pos: Pos,
    ) -> Result<usize, CompileError> {
        let unit = self.new_unit(scope, &c.name, qualname, pos.line);
        self.units.push(unit);
        self.compile_stmts(&c.body)?;
        { let c = self.intern_const(Value::None); self.emit(Op::LoadConst(c), pos); }
        self.emit(Op::Return, pos);
        self.pop_unit()
    }

    fn compile_with(
        &mut self,
        items: &[WithItem],
        body: &[Stmt],
        pos: Pos,
        is_async: bool,
    ) -> Result<(), CompileError> {
        if items.is_empty() {
            return self.compile_stmts(body);
        }
        // 多个 `with` 项按 Python 语义嵌套。
        let item = &items[0];
        self.compile_expr(&item.context, pos)?;
        if is_async {
            self.emit(Op::SetupWithAsync, pos);
        } else {
            self.emit(Op::SetupWith, pos);
        }
        // 栈：[退出可调用, 进入结果]
        let exit_slot = self.new_hidden("退出");
        self.emit(Op::StoreFast(exit_slot), pos);
        match &item.optional_vars {
            Some(v) => self.compile_store_target(v, pos)?,
            None => {
                self.emit(Op::Pop, pos);
            }
        }
        let kind = if is_async {
            HandlerKind::WithAsync
        } else {
            HandlerKind::With
        };
        // 处理器先登记，目标地址等 `with` 体编译完再回填——异常被
        // `__退出__` 抑制时应跳到 `with` 之后的代码，而不是 `with` 开头。
        let handler_idx = self.here();
        self.emit_push_handler(0, kind, Some(exit_slot), pos);
        // 登记 `with` 上下文：`跳出`/`继续` 离开时要先调用 `__退出__`。
        self.unit_mut().with_stack.push(WithCtx {
            exit_slot,
            is_async,
        });
        if items.len() > 1 {
            self.compile_with(&items[1..], body, pos, is_async)?;
        } else {
            self.compile_stmts(body)?;
        }
        // 正常路径：弹出处理器并调用 `__退出__`。
        self.emit_pop_handler(pos);
        if is_async {
            self.emit(Op::EndWithAsync { exit_slot }, pos);
        } else {
            self.emit(Op::EndWith { exit_slot }, pos);
        }
        self.unit_mut().with_stack.pop();
        let after = self.here();
        self.patch_handler(handler_idx, after);
        // 异常路径：虚拟机已经调用过 `__退出__`，直接落到这里。
        Ok(())
    }

    fn compile_match(
        &mut self,
        subject: &Expr,
        cases: &[MatchCase],
        pos: Pos,
    ) -> Result<(), CompileError> {
        let subj_slot = self.new_hidden("匹配对象");
        self.compile_expr(subject, pos)?;
        self.emit(Op::StoreFast(subj_slot), pos);

        let mut end_jumps = Vec::new();
        for case in cases {
            self.compile_pattern_test(&case.pattern, subj_slot, pos)?;
            let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
            let mut guard_fail = None;
            if let Some(g) = &case.guard {
                self.compile_expr(g, pos)?;
                guard_fail = Some(self.emit_jump(Op::PopJumpIfFalse(0), pos));
            }
            self.compile_stmts(&case.body)?;
            let end_j = self.emit_jump(Op::Jump(0), pos);
            end_jumps.push(end_j);
            // 本分支不成立 → 下一个分支。
            let next_case = self.here();
            self.patch(j, next_case);
            if let Some(g) = guard_fail {
                self.patch(g, next_case);
            }
        }
        // 没有任何分支匹配。
        let end = self.here();
        for j in end_jumps {
            self.patch(j, end);
        }
        Ok(())
    }

    /// 编译模式测试，结束时栈上留一个布尔值。
    fn compile_pattern_test(
        &mut self,
        pat: &Pattern,
        subj_slot: usize,
        pos: Pos,
    ) -> Result<(), CompileError> {
        match pat {
            Pattern::Wildcard => {
                { let c = self.intern_const(Value::Bool(true)); self.emit(Op::LoadConst(c), pos); }
            }
            Pattern::Value(e) => {
                self.emit(Op::LoadFast(subj_slot), pos);
                self.compile_expr(e, pos)?;
                self.emit(Op::Compare(CmpOp::Eq), pos);
            }
            Pattern::Capture(name) => {
                self.emit(Op::LoadFast(subj_slot), pos);
                self.compile_store(name, pos);
                { let c = self.intern_const(Value::Bool(true)); self.emit(Op::LoadConst(c), pos); }
            }
            Pattern::Or(ps) => {
                let mut end = Vec::new();
                for (i, p) in ps.iter().enumerate() {
                    self.compile_pattern_test(p, subj_slot, pos)?;
                    let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
                    // 成功：留下真并跳出。
                    {
                        let c = self.intern_const(Value::Bool(true));
                        self.emit(Op::LoadConst(c), pos);
                    }
                    end.push(self.emit_jump(Op::Jump(0), pos));
                    let next = self.here();
                    self.patch(j, next);
                    if i + 1 == ps.len() {
                        let c = self.intern_const(Value::Bool(false));
                        self.emit(Op::LoadConst(c), pos);
                    }
                }
                let fin = self.here();
                for j in end {
                    self.patch(j, fin);
                }
            }
            Pattern::Sequence(ps) => {
                // 星号捕获只允许出现在最后一个位置。
                let star_at = ps.iter().position(|p| {
                    matches!(p, Pattern::Capture(n) if n.starts_with('*'))
                });
                if let Some(i) = star_at {
                    if i + 1 != ps.len() {
                        return Err(self.err_at(pos, "星号捕获只能出现在序列模式的最后".into()));
                    }
                }
                // 先比长度（有星号时只要求不短于固定元素数），再逐个匹配元素；任一失败 → 假。
                let mut fails = Vec::new();
                self.emit(Op::LoadFast(subj_slot), pos);
                self.emit(Op::Len, pos);
                let need = star_at.map(|i| i).unwrap_or(ps.len());
                {
                    let c = self.intern_const(Value::Int(need as i64));
                    self.emit(Op::LoadConst(c), pos);
                }
                let cmp = if star_at.is_some() { CmpOp::GtE } else { CmpOp::Eq };
                self.emit(Op::Compare(cmp), pos);
                fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                let tmp = self.new_hidden("元素");
                for (i, p) in ps.iter().enumerate() {
                    if let Pattern::Capture(name) = p {
                        if let Some(rest) = name.strip_prefix('*') {
                            // 绑定剩余元素：对象[起始:长度]
                            self.emit(Op::LoadFast(subj_slot), pos);
                            {
                                let c = self.intern_const(Value::Int(i as i64));
                                self.emit(Op::LoadConst(c), pos);
                            }
                            self.emit(Op::LoadFast(subj_slot), pos);
                            self.emit(Op::Len, pos);
                            {
                                let c = self.intern_const(Value::Int(1));
                                self.emit(Op::LoadConst(c), pos);
                            }
                            self.emit(Op::BuildSlice, pos);
                            self.emit(Op::GetItem, pos);
                            self.compile_store(rest, pos);
                            continue;
                        }
                    }
                    self.emit(Op::LoadFast(subj_slot), pos);
                    {
                        let c = self.intern_const(Value::Int(i as i64));
                        self.emit(Op::LoadConst(c), pos);
                    }
                    self.emit(Op::GetItem, pos);
                    self.emit(Op::StoreFast(tmp), pos);
                    self.compile_pattern_test(p, tmp, pos)?;
                    fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                }
                {
                    let c = self.intern_const(Value::Bool(true));
                    self.emit(Op::LoadConst(c), pos);
                }
                let ok_end = self.emit_jump(Op::Jump(0), pos);
                let fail_label = self.here();
                for j in fails {
                    self.patch(j, fail_label);
                }
                let c = self.intern_const(Value::Bool(false));
                self.emit(Op::LoadConst(c), pos);
                let fin = self.here();
                self.patch(ok_end, fin);
            }
            Pattern::Mapping(pairs, rest) => {
                // 键必须存在且值匹配；`**名字` 暂时捕获整份字典拷贝（近似）。
                let mut fails = Vec::new();
                let tmp = self.new_hidden("映射值");
                for (key, val) in pairs {
                    // `键 在 对象` 的求值顺序：先键后对象（Compare(In) 取 [键, 对象]）。
                    self.compile_expr(key, pos)?;
                    self.emit(Op::LoadFast(subj_slot), pos);
                    self.emit(Op::Compare(CmpOp::In), pos);
                    fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                    self.emit(Op::LoadFast(subj_slot), pos);
                    self.compile_expr(key, pos)?;
                    self.emit(Op::GetItem, pos);
                    self.emit(Op::StoreFast(tmp), pos);
                    self.compile_pattern_test(val, tmp, pos)?;
                    fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                }
                if let Some(rest_pat) = rest {
                    self.emit(Op::LoadFast(subj_slot), pos);
                    match rest_pat.as_ref() {
                        Pattern::Wildcard => {
                            self.emit(Op::Pop, pos);
                        }
                        Pattern::Capture(name) => {
                            self.compile_store(name, pos);
                        }
                        _ => {
                            self.emit(Op::Pop, pos);
                        }
                    }
                }
                {
                    let c = self.intern_const(Value::Bool(true));
                    self.emit(Op::LoadConst(c), pos);
                }
                let ok_end = self.emit_jump(Op::Jump(0), pos);
                let fail_label = self.here();
                for j in fails {
                    self.patch(j, fail_label);
                }
                let c = self.intern_const(Value::Bool(false));
                self.emit(Op::LoadConst(c), pos);
                let fin = self.here();
                self.patch(ok_end, fin);
            }
            Pattern::Class { cls, args, kwd_attrs } => {
                if !args.is_empty() {
                    return Err(self.err_at(
                        pos,
                        "类模式的按位置参数暂不支持（请用 属性=模式 的形式）".into(),
                    ));
                }
                let mut fails = Vec::new();
                // 是否实例(对象, 类)
                let isinst = Expr::Name("是否实例".to_string());
                self.compile_expr(&isinst, pos)?;
                self.emit(Op::LoadFast(subj_slot), pos);
                self.compile_expr(cls, pos)?;
                self.emit(Op::Call(2), pos);
                fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                let tmp = self.new_hidden("属性");
                for (attr, pat) in kwd_attrs {
                    self.emit(Op::LoadFast(subj_slot), pos);
                    let n = self.intern_name(attr);
                    self.emit(Op::LoadAttr(n), pos);
                    self.emit(Op::StoreFast(tmp), pos);
                    self.compile_pattern_test(pat, tmp, pos)?;
                    fails.push(self.emit_jump(Op::PopJumpIfFalse(0), pos));
                }
                {
                    let c = self.intern_const(Value::Bool(true));
                    self.emit(Op::LoadConst(c), pos);
                }
                let ok_end = self.emit_jump(Op::Jump(0), pos);
                let fail_label = self.here();
                for j in fails {
                    self.patch(j, fail_label);
                }
                let c = self.intern_const(Value::Bool(false));
                self.emit(Op::LoadConst(c), pos);
                let fin = self.here();
                self.patch(ok_end, fin);
            }
            Pattern::Mapping(_, _) | Pattern::Class { .. } => {
                return Err(self.err_at(pos, "暂不支持这种匹配模式".into()));
            }
        }
        Ok(())
    }

    // —— 表达式 ——

    fn compile_expr(&mut self, e: &Expr, pos: Pos) -> Result<(), CompileError> {
        match e {
            Expr::Bool(b) => {
                let c = self.intern_const(Value::Bool(*b));
                self.emit(Op::LoadConst(c), pos);
            }
            Expr::None => {
                let c = self.intern_const(Value::None);
                self.emit(Op::LoadConst(c), pos);
            }
            Expr::Int(i) => {
                let c = self.intern_const(Value::Int(*i));
                self.emit(Op::LoadConst(c), pos);
            }
            Expr::Float(f) => {
                let c = self.intern_const(Value::Float(*f));
                self.emit(Op::LoadConst(c), pos);
            }
            Expr::Str(s) => {
                let c = self.intern_const(Value::Str(s.as_str().into()));
                self.emit(Op::LoadConst(c), pos);
            }
            Expr::FStr(parts) => {
                for p in parts {
                    match p {
                        FStrPart::Lit(s) => {
                            let c = self.intern_const(Value::Str(s.as_str().into()));
                            self.emit(Op::LoadConst(c), pos);
                        }
                        FStrPart::Expr(x) => {
                            self.compile_expr(x, pos)?;
                            let s = self.intern_const(Value::Str(Rc::from("")));
                            self.emit(Op::LoadConst(s), pos);
                            self.emit(Op::FormatValue(0), pos);
                        }
                        FStrPart::ExprConv(x, ch) => {
                            self.compile_expr(x, pos)?;
                            let s = self.intern_const(Value::Str(Rc::from("")));
                            self.emit(Op::LoadConst(s), pos);
                            let code = match ch {
                                'r' => 2u8,
                                'a' => 3u8,
                                _ => 1u8,
                            };
                            self.emit(Op::FormatValue(code), pos);
                        }
                        FStrPart::ExprFormat(x, spec) => {
                            self.compile_expr(x, pos)?;
                            let s = self.intern_const(Value::Str(Rc::from(spec.as_str())));
                            self.emit(Op::LoadConst(s), pos);
                            self.emit(Op::FormatValue(0), pos);
                        }
                    }
                }
                self.emit(Op::BuildString(parts.len()), pos);
            }
            Expr::Name(n) => self.compile_load(n, pos),
            Expr::Attribute { value, attr } => {
                self.compile_expr(value, pos)?;
                let n = self.intern_name(attr);
                self.emit(Op::LoadAttr(n), pos);
            }
            Expr::Call {
                func,
                args,
                keywords,
            } => self.compile_call(func, args, keywords, pos)?,
            Expr::Subscript { value, index } => {
                self.compile_expr(value, pos)?;
                self.compile_expr(index, pos)?;
                self.emit(Op::GetItem, pos);
            }
            Expr::Tuple(elts) => {
                if elts.iter().any(|e| matches!(e, Expr::Starred(_))) {
                    self.compile_display_with_star(elts, true, pos)?;
                } else {
                    for e in elts {
                        self.compile_expr(e, pos)?;
                    }
                    self.emit(Op::BuildTuple(elts.len()), pos);
                }
            }
            Expr::List(elts) => {
                if elts.iter().any(|e| matches!(e, Expr::Starred(_))) {
                    self.compile_display_with_star(elts, false, pos)?;
                } else {
                    for e in elts {
                        self.compile_expr(e, pos)?;
                    }
                    self.emit(Op::BuildList(elts.len()), pos);
                }
            }
            Expr::Set(elts) => {
                for e in elts {
                    self.compile_expr(e, pos)?;
                }
                self.emit(Op::BuildSet(elts.len()), pos);
            }
            Expr::Dict(items) => {
                // 用隐藏局部变量累积：既支持普通键值对，也支持 `**` 解包（可交错出现）。
                let slot = self.new_hidden("字典");
                self.emit(Op::BuildDict(0), pos);
                self.emit(Op::StoreFast(slot), pos);
                for (k, v) in items {
                    match k {
                        Some(k) => {
                            self.compile_expr(k, pos)?;
                            self.compile_expr(v, pos)?;
                            self.emit(Op::DictSetItem(slot), pos);
                        }
                        None => {
                            self.compile_expr(v, pos)?;
                            self.emit(Op::DictUpdate(slot), pos);
                        }
                    }
                }
                self.emit(Op::LoadFast(slot), pos);
            }
            Expr::Slice { lower, upper, step } => {
                for part in [lower, upper, step] {
                    match part {
                        Some(x) => self.compile_expr(x, pos)?,
                        None => {
                            let c = self.intern_const(Value::None);
                            self.emit(Op::LoadConst(c), pos);
                        }
                    }
                }
                self.emit(Op::BuildSlice, pos);
            }
            Expr::BinOp { left, op, right } => {
                self.compile_expr(left, pos)?;
                self.compile_expr(right, pos)?;
                self.emit(Op::BinaryOp(*op), pos);
            }
            Expr::UnaryOp { op, operand } => {
                self.compile_expr(operand, pos)?;
                self.emit(Op::UnaryOp(*op), pos);
            }
            Expr::BoolOp { op, values } => self.compile_bool_op(*op, values, pos)?,
            Expr::Compare {
                left,
                ops,
                comparators,
            } => self.compile_compare(left, ops, comparators, pos)?,
            Expr::IfExp { test, body, orelse } => {
                self.compile_expr(test, pos)?;
                let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
                self.compile_expr(body, pos)?;
                let j2 = self.emit_jump(Op::Jump(0), pos);
                let else_start = self.here();
                self.patch(j, else_start);
                self.compile_expr(orelse, pos)?;
                let end = self.here();
                self.patch(j2, end);
            }
            Expr::Lambda { args, body } => {
                let scope = self
                    .sym
                    .scope_of_node(e as *const Expr as *const ())
                    .ok_or_else(|| self.err_at(pos, "找不到匿名函数的作用域".into()))?;
                self.compile_lambda(args, body, scope, pos)?;
            }
            Expr::Comprehension {
                kind,
                elt,
                value,
                generators,
            } => self.compile_comprehension(
                *kind,
                elt,
                value,
                generators,
                e as *const Expr as *const (),
                pos,
            )?,
            Expr::Starred(v) => self.compile_expr(v, pos)?,
            Expr::YieldFrom(inner) => {
                // `让出自 e`：把 `e` 的每个元素依次让出，并把子生成器的
                // 返回值（以及 `发送`/`抛入`）转发出去。运行时由
                // `Op::YieldFrom` 接管（生成器委托，普通迭代器也能用）。
                self.compile_expr(inner, pos)?;
                self.unit_mut().has_yield = true;
                self.emit(Op::YieldFrom, pos);
            }
            Expr::Yield(v) => {
                match v {
                    Some(v) => self.compile_expr(v, pos)?,
                    None => {
                        let c = self.intern_const(Value::None);
                        self.emit(Op::LoadConst(c), pos);
                    }
                }
                self.unit_mut().has_yield = true;
                self.emit(Op::Yield, pos);
                // `让出` 表达式的值由**恢复生成器时**压栈：`发送(x)` 送进来的
                // `x`，普通的 `下一个()` 送进来的 `空`。这里不额外压常量。
            }
            Expr::Await(v) => {
                self.compile_expr(v, pos)?;
                self.emit(Op::AwaitValue, pos);
            }
            Expr::NamedExpr { target, value } => {
                self.compile_expr(value, pos)?;
                self.emit(Op::Dup, pos);
                self.compile_store_target(target, pos)?;
            }
        }
        Ok(())
    }

    /// 含 `*` 的元组/列表字面量：用「隐藏列表 + 追加/扩展」拼出来。
    fn compile_display_with_star(
        &mut self,
        elts: &[Expr],
        as_tuple: bool,
        pos: Pos,
    ) -> Result<(), CompileError> {
        let slot = self.new_hidden("展开");
        self.emit(Op::BuildList(0), pos);
        self.emit(Op::StoreFast(slot), pos);
        for e in elts {
            match e {
                Expr::Starred(inner) => {
                    self.compile_expr(inner, pos)?;
                    self.emit(Op::ListExtend(slot), pos);
                }
                other => {
                    self.compile_expr(other, pos)?;
                    self.emit(Op::ListAppend(slot), pos);
                }
            }
        }
        self.emit(Op::LoadFast(slot), pos);
        if as_tuple {
            self.emit(Op::ListToTuple, pos);
        }
        Ok(())
    }

    /// 布尔运算：结果保留**真实的操作数**（Python 语义）。
    fn compile_bool_op(
        &mut self,
        op: BoolOp,
        values: &[Expr],
        pos: Pos,
    ) -> Result<(), CompileError> {
        if values.is_empty() {
            let c = self.intern_const(Value::Bool(true));
            self.emit(Op::LoadConst(c), pos);
            return Ok(());
        }
        self.compile_expr(&values[0], pos)?;
        for v in &values[1..] {
            self.emit(Op::Dup, pos);
            let j = match op {
                BoolOp::And => self.emit_jump(Op::PopJumpIfFalse(0), pos),
                BoolOp::Or => self.emit_jump(Op::PopJumpIfTrue(0), pos),
            };
            self.emit(Op::Pop, pos);
            self.compile_expr(v, pos)?;
            let end = self.here();
            self.patch(j, end);
        }
        Ok(())
    }

    /// 比较链：`a < b < c`。
    fn compile_compare(
        &mut self,
        left: &Expr,
        ops: &[CmpOp],
        comparators: &[Expr],
        pos: Pos,
    ) -> Result<(), CompileError> {
        if ops.len() == 1 {
            self.compile_expr(left, pos)?;
            self.compile_expr(&comparators[0], pos)?;
            self.emit(Op::Compare(ops[0]), pos);
            return Ok(());
        }
        let a = self.new_hidden("比较左");
        let b = self.new_hidden("比较右");
        let r = self.new_hidden("比较结果");
        self.compile_expr(left, pos)?;
        self.emit(Op::StoreFast(a), pos);
        for (i, op) in ops.iter().enumerate() {
            self.compile_expr(&comparators[i], pos)?;
            self.emit(Op::StoreFast(b), pos);
            self.emit(Op::LoadFast(a), pos);
            self.emit(Op::LoadFast(b), pos);
            self.emit(Op::Compare(*op), pos);
            self.emit(Op::StoreFast(r), pos);
            self.emit(Op::LoadFast(r), pos);
            let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
            self.emit(Op::LoadFast(b), pos);
            self.emit(Op::StoreFast(a), pos);
            let end = self.here();
            self.patch(j, end);
        }
        self.emit(Op::LoadFast(r), pos);
        Ok(())
    }

    fn compile_call(
        &mut self,
        func: &Expr,
        args: &[Arg],
        keywords: &[Keyword],
        pos: Pos,
    ) -> Result<(), CompileError> {
        let has_star = args
            .iter()
            .any(|a| matches!(a.value, crate::ast::Expr::Starred(_)));
        let has_dstar = keywords.iter().any(|k| k.name == "**");

        self.compile_expr(func, pos)?;

        if !has_star && !has_dstar {
            // —— 快路径 ——
            for a in args {
                self.compile_expr(&a.value, pos)?;
            }
            if keywords.is_empty() {
                self.emit(Op::Call(args.len()), pos);
            } else {
                for k in keywords {
                    self.compile_expr(&k.value, pos)?;
                }
                let names: Vec<Value> = keywords
                    .iter()
                    .map(|k| Value::Str(k.name.as_str().into()))
                    .collect();
                let kwnames = self.fresh_const(Value::Tuple(Rc::new(names)));
                self.emit(
                    Op::CallKw {
                        nargs: args.len(),
                        nkw: keywords.len(),
                        kwnames,
                    },
                    pos,
                );
            }
            return Ok(());
        }

        // —— 慢路径：先拼出位置参数元组与关键字参数字典 ——
        let list_slot = self.new_hidden("位置参数");
        self.emit(Op::BuildList(0), pos);
        self.emit(Op::StoreFast(list_slot), pos);
        for a in args {
            match &a.value {
                crate::ast::Expr::Starred(inner) => {
                    // `*x`
                    self.compile_expr(inner, pos)?;
                    self.emit(Op::ListExtend(list_slot), pos);
                }
                other => {
                    self.compile_expr(other, pos)?;
                    self.emit(Op::ListAppend(list_slot), pos);
                }
            }
        }
        self.emit(Op::LoadFast(list_slot), pos);
        self.emit(Op::ListToTuple, pos);

        let dict_slot = self.new_hidden("关键字参数");
        self.emit(Op::BuildDict(0), pos);
        self.emit(Op::StoreFast(dict_slot), pos);
        for k in keywords {
            if k.name == "**" {
                self.compile_expr(&k.value, pos)?;
                self.emit(Op::DictUpdate(dict_slot), pos);
            } else {
                let c = self.intern_const(Value::Str(k.name.as_str().into()));
                self.emit(Op::LoadConst(c), pos);
                self.compile_expr(&k.value, pos)?;
                self.emit(Op::DictSetItem(dict_slot), pos);
            }
        }
        self.emit(Op::LoadFast(dict_slot), pos);
        self.emit(Op::CallArgs, pos);
        Ok(())
    }

    fn compile_lambda(
        &mut self,
        args: &Arguments,
        body: &Expr,
        scope: usize,
        pos: Pos,
    ) -> Result<(), CompileError> {
        // 默认值在定义处（外层作用域）求值。
        for d in &args.defaults {
            self.compile_expr(d, pos)?;
        }
        let mut nkwdefaults = 0usize;
        for d in &args.kw_defaults {
            if let Some(d) = d {
                self.compile_expr(d, pos)?;
                nkwdefaults += 1;
            }
        }

        // 函数体。
        let mut unit = self.new_unit(scope, "<匿名函数>", "<匿名函数>", pos.line);
        let mut argnames: Vec<String> = Vec::new();
        argnames.extend(args.posonly.iter().cloned());
        argnames.extend(args.args.iter().cloned());
        let kwonlynames = args.kwonly.clone();
        let varargname = args.vararg.clone();
        let kwargname = args.kwarg.clone();
        let argcount = argnames.len();
        let posonlyargcount = args.posonly.len();
        let kwonlyargcount = kwonlynames.len();
        let mut fl = 0u32;
        if varargname.is_some() {
            fl |= flags::VARARGS;
        }
        if kwargname.is_some() {
            fl |= flags::VARKEYWORDS;
        }
        unit.argnames = argnames;
        unit.kwonlynames = kwonlynames;
        unit.varargname = varargname;
        unit.kwargname = kwargname;
        unit.argcount = argcount;
        unit.posonlyargcount = posonlyargcount;
        unit.kwonlyargcount = kwonlyargcount;
        unit.flags = fl;
        self.units.push(unit);
        self.compile_expr(body, pos)?;
        self.emit(Op::Return, pos);
        let code_idx = self.pop_unit()?;

        let closure = self.closure_for(scope);
        self.emit(
            Op::MakeFunction {
                code: code_idx,
                ndefaults: args.defaults.len(),
                nkwdefaults,
                flags: fl,
                closure,
            },
            pos,
        );
        Ok(())
    }

    fn compile_comprehension(
        &mut self,
        kind: CompKind,
        elt: &Expr,
        value: &Option<Box<Expr>>,
        generators: &[Comprehension],
        node: *const (),
        pos: Pos,
    ) -> Result<(), CompileError> {
        if kind == CompKind::Generator {
            return self.compile_generator_expression(node, elt, generators, pos);
        }
        if generators.is_empty() {
            return Err(self.err_at(pos, "推导式缺少循环子句".into()));
        }

        // 结果容器。
        let res_slot = self.new_hidden("推导结果");
        match kind {
            CompKind::List => self.emit(Op::BuildList(0), pos),
            CompKind::Set => self.emit(Op::BuildSet(0), pos),
            CompKind::Dict => self.emit(Op::BuildDict(0), pos),
            CompKind::Generator => unreachable!(),
        }
        self.emit(Op::StoreFast(res_slot), pos);

        // 名字覆盖层：推导式的循环变量不会污染外层同名变量。
        self.unit_mut().overlays.push(HashMap::new());

        let result =
            self.compile_comprehension_outer(generators, 0, res_slot, kind, elt, value, pos);

        self.unit_mut().overlays.pop();

        result?;
        self.emit(Op::LoadFast(res_slot), pos);
        Ok(())
    }

    /// 编译生成器表达式 `(项 循环 ...)`。
    ///
    /// 对应 CPython 的「隐式生成器函数」：整段推导式编译成一个独立的代码对象，
    /// **第一个可迭代表达式在外层求值**，再作为唯一实参传给这个隐式函数。
    fn compile_generator_expression(
        &mut self,
        node: *const (),
        elt: &Expr,
        generators: &[Comprehension],
        pos: Pos,
    ) -> Result<(), CompileError> {
        if generators.is_empty() {
            return Err(self.err_at(pos, "推导式缺少循环子句".into()));
        }
        let scope = match self.sym.scope_of_node(node) {
            Some(s) => s,
            None => return Err(self.err_at(pos, "生成器表达式缺少作用域信息".into())),
        };
        let closure = self.closure_for(scope);

        // 隐式生成器函数：一个形参接住外层求好的第一个可迭代对象。
        let mut unit = self.new_unit(scope, "<生成器表达式>", "<生成器表达式>", pos.line);
        unit.argcount = 1;
        unit.has_yield = true;
        self.units.push(unit);
        let param = self.new_hidden("迭代对象");
        let pname = self.unit().varnames[param].clone();
        self.unit_mut().argnames = vec![pname];

        self.emit(Op::LoadFast(param), pos);
        self.emit(Op::GetIter, pos);
        self.compile_genexp_loop(generators, 0, elt, pos)?;
        {
            let c = self.intern_const(Value::None);
            self.emit(Op::LoadConst(c), pos);
        }
        self.emit(Op::Return, pos);
        let code_idx = self.pop_unit()?;

        // 外层：先造函数，再求第一个可迭代对象，最后调用一次拿到生成器。
        self.emit(
            Op::MakeFunction {
                code: code_idx,
                ndefaults: 0,
                nkwdefaults: 0,
                flags: flags::GENERATOR,
                closure,
            },
            pos,
        );
        self.compile_expr(&generators[0].iter, pos)?;
        self.emit(Op::Call(1), pos);
        Ok(())
    }

    /// 生成器表达式内部的循环骨架：每轮把一个元素 `让出` 出去。
    fn compile_genexp_loop(
        &mut self,
        generators: &[Comprehension],
        index: usize,
        elt: &Expr,
        pos: Pos,
    ) -> Result<(), CompileError> {
        if index >= generators.len() {
            self.compile_expr(elt, pos)?;
            self.unit_mut().has_yield = true;
            self.emit(Op::Yield, pos);
            // 恢复时压进来的是「送进来的值」，这里是语句，丢掉。
            self.emit(Op::Pop, pos);
            return Ok(());
        }
        let g = &generators[index];
        if index > 0 {
            self.compile_expr(&g.iter, pos)?;
            self.emit(Op::GetIter, pos);
        }
        let cont = self.here();
        let for_iter = self.emit_jump(Op::ForIter(0), pos);
        let slot = self.new_hidden("推导变量");
        self.bind_overlay(&g.target, slot);
        self.compile_store_target(&g.target, pos)?;
        let mut filter_jumps = Vec::new();
        for cond in &g.ifs {
            self.compile_expr(cond, pos)?;
            let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
            filter_jumps.push(j);
        }
        self.compile_genexp_loop(generators, index + 1, elt, pos)?;
        let next = self.here();
        for j in filter_jumps {
            self.patch(j, next);
        }
        let back = self.emit_jump(Op::Jump(0), pos);
        self.patch(back, cont);
        let end = self.here();
        self.patch(for_iter, end);
        Ok(())
    }

    fn compile_comprehension_outer(
        &mut self,
        generators: &[Comprehension],
        index: usize,
        res_slot: usize,
        kind: CompKind,
        elt: &Expr,
        value: &Option<Box<Expr>>,
        pos: Pos,
    ) -> Result<(), CompileError> {
        if index >= generators.len() {
            // 最内层：产生元素。
            match kind {
                CompKind::Dict => {
                    self.compile_expr(elt, pos)?;
                    if let Some(v) = value {
                        self.compile_expr(v, pos)?;
                    } else {
                        let c = self.intern_const(Value::None);
                        self.emit(Op::LoadConst(c), pos);
                    }
                    self.emit(Op::DictSetItem(res_slot), pos);
                }
                CompKind::Set => {
                    self.compile_expr(elt, pos)?;
                    self.emit(Op::SetAdd(res_slot), pos);
                }
                _ => {
                    self.compile_expr(elt, pos)?;
                    self.emit(Op::ListAppend(res_slot), pos);
                }
            }
            return Ok(());
        }

        let g = &generators[index];
        self.compile_expr(&g.iter, pos)?;
        self.emit(Op::GetIter, pos);
        let cont = self.here();
        let for_iter = self.emit_jump(Op::ForIter(0), pos);

        // 循环变量放进覆盖层。
        let slot = self.new_hidden("推导变量");
        self.bind_overlay(&g.target, slot);
        self.compile_store_target(&g.target, pos)?;

        // 过滤条件。
        let mut filter_jumps = Vec::new();
        for cond in &g.ifs {
            self.compile_expr(cond, pos)?;
            let j = self.emit_jump(Op::PopJumpIfFalse(0), pos);
            filter_jumps.push(j);
        }

        self.compile_comprehension_outer(generators, index + 1, res_slot, kind, elt, value, pos)?;

        // 过滤不通过 → 下一轮。
        let next = self.here();
        for j in filter_jumps {
            self.patch(j, next);
        }
        let back = self.emit_jump(Op::Jump(0), pos);
        self.patch(back, cont);
        let end = self.here();
        self.patch(for_iter, end);
        Ok(())
    }

    /// 把一个赋值目标登记到当前的名字覆盖层。
    fn bind_overlay(&mut self, target: &Expr, slot: usize) {
        match target {
            Expr::Name(n) => {
                if let Some(layer) = self.unit_mut().overlays.last_mut() {
                    layer.insert(n.clone(), slot);
                }
            }
            Expr::Tuple(elts) | Expr::List(elts) => {
                for e in elts {
                    let s = self.new_hidden("推导变量");
                    self.bind_overlay(e, s);
                }
            }
            _ => {}
        }
    }

    fn err_at(&self, pos: Pos, message: String) -> CompileError {
        CompileError {
            message,
            file: self.filename.clone().into(),
            line: pos.line,
            col: pos.col,
        }
    }
}

/// 表达式种类（用于报错信息）。
fn expr_kind(e: &Expr) -> &'static str {
    match e {
        Expr::Name(_) => "名字",
        Expr::Attribute { .. } => "属性",
        Expr::Subscript { .. } => "下标",
        Expr::Call { .. } => "调用",
        Expr::Tuple(_) => "元组",
        Expr::List(_) => "列表",
        _ => "表达式",
    }
}

/// 常量是否完全相同。
///
/// 不能直接用 `Value: PartialEq` —— 它实现了数值塔，`真 == 1` 与 `1.0 == 1` 都成立，
/// 会让 `真` 复用 `1` 的常量槽，打印出 `1` 而不是 `真`。
fn const_same(a: &Value, b: &Value) -> bool {
    if std::mem::discriminant(a) != std::mem::discriminant(b) {
        return false;
    }
    a == b
}

/// 每条指令对栈的影响：(弹出数, 压入数)。
pub fn stack_effect(op: &Op) -> (i32, i32) {
    match op {
        Op::LoadConst(_)
        | Op::LoadName(_)
        | Op::LoadGlobal(_)
        | Op::LoadFast(_)
        | Op::LoadCell(_)
        | Op::LoadFree(_)
        | Op::LoadAttr(_)
        | Op::Dup
        | Op::GetIter => (0, 1),
        Op::StoreAttr(_) => (1, 0),

        Op::StoreName(_)
        | Op::StoreGlobal(_)
        | Op::StoreFast(_)
        | Op::StoreCell(_)
        | Op::StoreFree(_)
        | Op::DeleteName(_)
        | Op::DeleteGlobal(_)
        | Op::DeleteFast(_)
        | Op::DeleteFree(_)
        | Op::DeleteAttr(_)
        | Op::Pop => (1, 0),

        Op::Call(n) => (-(*n as i32 + 1), 1),
        Op::CallKw { nargs, nkw, .. } => (-(*nargs as i32 + *nkw as i32 + 1), 1),
        Op::CallMethod(_, n) => (-(*n as i32 + 1), 1),
        Op::CallMethodKw(_, n, _) => (-(*n as i32 + 1), 1),
        Op::CallArgs => (-3, 1),
        Op::BinaryOp(_) => (-2, 1),
        Op::UnaryOp(_) => (-1, 1),
        Op::Compare(_) => (-2, 1),
        Op::BuildList(n) | Op::BuildTuple(n) | Op::BuildSet(n) | Op::BuildString(n) => {
            (-(*n as i32), 1)
        }
        Op::FormatValue(_) => (-2, 1),
        Op::BuildDict(n) => (-(2 * *n as i32), 1),
        Op::BuildSlice => (-3, 1),
        Op::GetItem => (-2, 1),
        Op::Len => (-1, 1),
        Op::SetItem => (-3, 0),
        Op::DelItem => (-2, 0),
        Op::ForIter(_) | Op::AsyncForIter(_) => (0, 1),
        Op::GetAsyncIter => (0, 1),
        Op::Jump(_) => (0, 0),
        Op::PopJumpIfFalse(_) | Op::PopJumpIfTrue(_) => (-1, 0),
        Op::Return => (-1, 0),
        Op::Yield => (-1, 1),
        Op::YieldFrom => (-1, 1),
        Op::AwaitValue => (-1, 1),
        Op::PushHandler { .. } | Op::PopHandler | Op::FinallyEnd { .. } => (0, 0),
        Op::PopException => (0, 0),
        Op::Raise => (-1, 0),
        Op::RaiseFrom => (-2, 0),
        Op::Reraise => (0, 0),
        Op::SetPendingExc => (-1, 0),
        Op::Import(_) | Op::ImportFrom { .. } => (0, 1),
        Op::ImportStar { .. } => (0, 0),
        Op::Assert(_) => (0, 0),
        Op::AssertFail => (-1, 0),
        Op::CheckExcept { .. } => (-1, 0),
        Op::CheckStar { .. } => (-1, 0),
        Op::StarEnd { .. } => (-1, 0),
        Op::CatchAll { .. } => (0, 0),
        Op::SetupWith | Op::SetupWithAsync => (-1, 2),
        Op::EndWith { .. } | Op::EndWithAsync { .. } => (0, 0),
        Op::MakeFunction {
            ndefaults,
            nkwdefaults,
            ..
        } => (-(*ndefaults as i32 + *nkwdefaults as i32), 1),
        Op::MakeClass { nbases, .. } => (-(*nbases as i32), 1),
        Op::IterToTuple | Op::TupleToList | Op::TupleToSet | Op::ToDict | Op::ListToTuple => (1, 1),
        Op::DictMerge => (-2, 1),
        Op::ConcatTuples { count } => (-(*count as i32), 1),
        Op::Unpack { count, .. } => (-1, *count as i32),
        Op::Swap | Op::Rotate3 => (0, 0),
        Op::ListAppend(_) | Op::ListExtend(_) | Op::SetAdd(_) => (-1, 0),
        Op::DictSetItem(_) => (-2, 0),
        Op::DictUpdate(_) => (-1, 0),
        Op::ListCompPush => (0, 1),
    }
}
