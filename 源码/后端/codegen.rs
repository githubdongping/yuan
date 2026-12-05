//! 类型化 AST → x86-64 机器码。
//!
//! 这是「自写后端」的第三层（`Java/compile.c` 对位物），但目标不是字节码，
//! 而是可以直接执行的机器码。
//!
//! ## 为什么先只吃整数子集
//!
//! 整数的语义边界最干净：没有引用计数、没有异常传播、没有属性查找。
//! 先把「函数调用、局部变量、分支、循环、取整除法、比较」这些**控制流**跑对，
//! 后面往里加文本、列表、字典时，出错的地方就只可能是新加的那部分。
//!
//! 每个能被原生编译的函数都满足：形参与返回值都是 `整数`、无默认值、
//! 无 `*args`/`**kwargs`、无装饰器、非异步。其余函数**原样跳过**，
//! 继续由解释器执行 —— 所以「原生编译」是增量的，不是全有或全无。
//!
//! ## 调用约定
//!
//! Windows x64：前四个整数实参走 `RCX/RDX/R8/R9`，返回值在 `RAX`，
//! 调用者负责影子空间（这里函数体不调用系统 API，只互相调用，省略）。
//!
//! ## 跨函数调用怎么定位
//!
//! 本模块把所有函数编进**一块连续缓冲区**，跨函数调用编成
//! `mov r10, <绝对地址>; call r10`，地址处留下**待回填点**。
//! [`crate::backend::jit::JitModule`] 拿到缓冲区基址后一次性回填。
//! 这套回填机制正是 M6c 写 PE 时要复用的东西。

use std::collections::HashMap;

use crate::ast::{BinOp, BoolOp, CmpOp, Expr, FunctionDef, Mod, StmtNode, UnOp};
use crate::backend::x64::{Asm, Cond, Reg};

/// 一处待回填的跨函数调用。
#[derive(Debug, Clone)]
pub struct CallFixup {
    /// `mov r10, imm64` 里 imm64 的字节偏移。
    pub pos: usize,
    /// 被调用函数名。
    pub target: String,
    /// 实参个数（装载时校验，防止签名对不上时静默出错）。
    pub argc: usize,
}

/// 一个编译好的原生函数。
#[derive(Debug)]
pub struct NativeFn {
    pub name: String,
    pub arity: usize,
    pub code: Vec<u8>,
    pub fixups: Vec<CallFixup>,
}

/// 一个模块里所有原生函数的集合。
#[derive(Debug, Default)]
pub struct NativeModule {
    pub funcs: Vec<NativeFn>,
}

impl NativeModule {
    pub fn get(&self, name: &str) -> Option<&NativeFn> {
        self.funcs.iter().find(|f| f.name == name)
    }
}

/// 编译整个模块里所有「整数函数」。
///
/// 返回 `(成功的, 跳过的及原因)`。跳过不是错误 —— 那些函数照旧由解释器跑。
pub fn compile_module(module: &Mod) -> (NativeModule, Vec<(String, String)>) {
    let mut out = NativeModule::default();
    let mut skipped = Vec::new();
    for stmt in &module.body {
        if let StmtNode::FunctionDef(f) = &stmt.node {
            match compile_function(f) {
                Ok(nf) => out.funcs.push(nf),
                Err(why) => skipped.push((f.name.clone(), why)),
            }
        }
    }
    (out, skipped)
}

fn int_annotation(e: &Option<Expr>) -> bool {
    matches!(e, Some(Expr::Name(n)) if n == "整数")
}

fn compile_function(f: &FunctionDef) -> Result<NativeFn, String> {
    if f.is_async {
        return Err("异步函数暂不原生编译".to_string());
    }
    if !f.decorators.is_empty() {
        return Err("带装饰器的函数暂不原生编译".to_string());
    }
    if f.args.vararg.is_some() || f.args.kwarg.is_some() {
        return Err("`*args`/`**kwargs` 暂不原生编译".to_string());
    }
    if !f.args.kwonly.is_empty() || !f.args.defaults.is_empty() || !f.args.kw_defaults.is_empty() {
        return Err("默认值/仅关键字参数暂不原生编译".to_string());
    }
    if !int_annotation(&f.returns) {
        return Err("返回类型没标成 `整数`".to_string());
    }
    let mut ann: HashMap<&str, bool> = HashMap::new();
    for (n, e) in &f.args.annotations {
        ann.insert(n.as_str(), int_annotation(&Some(e.clone())));
    }
    for p in f.args.posonly.iter().chain(f.args.args.iter()) {
        if ann.get(p.as_str()) != Some(&true) {
            return Err(format!("参数 `{}` 没标成 `整数`", p));
        }
    }

    let mut c = FnCompiler::new(f);
    c.emit_frame()?;
    Ok(c.finish())
}

struct LoopCtx {
    continue_to: usize,
    breaks: Vec<usize>,
}

struct FnCompiler<'a> {
    f: &'a FunctionDef,
    a: Asm,
    /// 变量名 → 栈槽编号（0 起，槽 i 位于 `rbp - 8*(i+1)`）。
    slots: HashMap<String, usize>,
    nslots: usize,
    arity: usize,
    epilogue_jumps: Vec<usize>,
    fixups: Vec<CallFixup>,
    loops: Vec<LoopCtx>,
    /// `sub rsp, imm32` 里那个 imm32 的偏移，函数体编完才知道帧多大。
    frame_patch: usize,
}

impl<'a> FnCompiler<'a> {
    fn new(f: &'a FunctionDef) -> FnCompiler<'a> {
        let mut slots = HashMap::new();
        let mut arity = 0;
        for p in f.args.posonly.iter().chain(f.args.args.iter()) {
            slots.insert(p.clone(), arity);
            arity += 1;
        }
        FnCompiler {
            f,
            a: Asm::new(),
            slots,
            nslots: arity,
            arity,
            epilogue_jumps: Vec::new(),
            fixups: Vec::new(),
            loops: Vec::new(),
            frame_patch: 0,
        }
    }

    /// 序言 + 把实参落进栈槽。
    fn emit_frame(&mut self) -> Result<(), String> {
        if self.arity > 4 {
            return Err("超过 4 个参数暂不原生编译".to_string());
        }
        self.a.push(Reg::Rbp);
        self.a.mov_reg(Reg::Rbp, Reg::Rsp);
        // `sub rsp, imm32` 固定 7 字节（48 81 EC + imm32），先占位、后回填。
        self.frame_patch = self.a.here() + 3;
        self.a.sub_imm(Reg::Rsp, 0);
        for i in 0..self.arity {
            let r = Reg::arg(i).ok_or_else(|| "参数寄存器不足".to_string())?;
            self.a.store_rbp(-(8 * (i as i32 + 1)), r);
        }
        let body: Vec<_> = self.f.body.clone();
        for s in &body {
            self.stmt(&s.node)?;
        }
        // 函数体自然结束：整数函数必须有返回值，这里兜个 0。
        self.a.zero(Reg::Rax);
        Ok(())
    }

    fn finish(mut self) -> NativeFn {
        let epilogue = self.a.here();
        for at in std::mem::take(&mut self.epilogue_jumps) {
            self.a.patch_to(at, epilogue);
        }
        self.a.mov_reg(Reg::Rsp, Reg::Rbp);
        self.a.pop(Reg::Rbp);
        self.a.ret();
        // 回填帧大小（16 字节对齐）。
        let frame = (8 * self.nslots + 15) & !15;
        let mut bytes = self.a.into_bytes();
        bytes[self.frame_patch..self.frame_patch + 4].copy_from_slice(&(frame as i32).to_le_bytes());
        NativeFn {
            name: self.f.name.clone(),
            arity: self.arity,
            code: bytes,
            fixups: std::mem::take(&mut self.fixups),
        }
    }

    fn slot_read(&self, name: &str) -> Result<usize, String> {
        self.slots
            .get(name)
            .copied()
            .ok_or_else(|| format!("变量 `{}` 在赋值前被读取", name))
    }

    fn slot_write(&mut self, name: &str) -> usize {
        if let Some(i) = self.slots.get(name) {
            return *i;
        }
        let i = self.nslots;
        self.nslots += 1;
        self.slots.insert(name.to_string(), i);
        i
    }

    fn stmt(&mut self, s: &StmtNode) -> Result<(), String> {
        match s {
            StmtNode::Return(v) => {
                let v = v.as_ref().ok_or_else(|| "整数函数必须 `返回` 一个值".to_string())?;
                self.expr(v)?;
                let j = self.a.jmp_placeholder();
                self.epilogue_jumps.push(j);
                Ok(())
            }
            StmtNode::Pass => Ok(()),
            StmtNode::Expr(e) => {
                self.expr(e)?;
                Ok(())
            }
            StmtNode::If { test, body, orelse } => {
                self.cond_jump_if_false(test)?;
                let to_else = self.a.jcc_placeholder(Cond::Equal);
                self.loop_body(body)?;
                if orelse.is_empty() {
                    self.a.patch_here(to_else);
                } else {
                    let to_end = self.a.jmp_placeholder();
                    self.a.patch_here(to_else);
                    self.loop_body(orelse)?;
                    self.a.patch_here(to_end);
                }
                Ok(())
            }
            StmtNode::While { test, body, orelse } => {
                if !orelse.is_empty() {
                    // `当 … 否则` 的「正常结束才执行」语义要额外维护一个标志位，
                    // 第一版先不接，免得编出「跳出也执行」的错误行为。
                    return Err("`当 … 否则` 暂不原生编译".to_string());
                }
                let top = self.a.here();
                self.cond_jump_if_false(test)?;
                let to_end = self.a.jcc_placeholder(Cond::Equal);
                self.loops.push(LoopCtx { continue_to: top, breaks: Vec::new() });
                self.loop_body(body)?;
                let ctx = self.loops.pop().unwrap();
                let to_top = self.a.jmp_placeholder();
                self.a.patch_to(to_top, ctx.continue_to);
                self.a.patch_here(to_end);
                for b in ctx.breaks {
                    self.a.patch_here(b);
                }
                Ok(())
            }
            StmtNode::Break => {
                let ctx = self
                    .loops
                    .last_mut()
                    .ok_or_else(|| "`跳出` 只能出现在循环里".to_string())?;
                let j = self.a.jmp_placeholder();
                ctx.breaks.push(j);
                Ok(())
            }
            StmtNode::Continue => {
                let ctx = self
                    .loops
                    .last()
                    .ok_or_else(|| "`继续` 只能出现在循环里".to_string())?;
                let to = ctx.continue_to;
                let j = self.a.jmp_placeholder();
                self.a.patch_to(j, to);
                Ok(())
            }
            StmtNode::Assign { targets, value } => {
                if targets.len() != 1 {
                    return Err("多目标赋值暂不原生编译".to_string());
                }
                self.expr(value)?;
                self.store_target(&targets[0])?;
                Ok(())
            }
            StmtNode::AnnAssign { target, value, .. } => {
                let v = value.as_ref().ok_or_else(|| "只有注解没有值的赋值".to_string())?;
                self.expr(v)?;
                self.store_target(target)?;
                Ok(())
            }
            StmtNode::AugAssign { target, op, value } => {
                let name = match target {
                    Expr::Name(n) => n.clone(),
                    _ => return Err("增强赋值的目标必须是变量".to_string()),
                };
                let slot = self.slot_read(&name)?;
                self.a.load_rbp(Reg::Rax, -(8 * (slot as i32 + 1)));
                self.a.push(Reg::Rax);
                self.expr(value)?;
                self.a.mov_reg(Reg::Rcx, Reg::Rax);
                self.a.pop(Reg::Rax);
                self.arith(*op)?;
                self.a.store_rbp(-(8 * (slot as i32 + 1)), Reg::Rax);
                Ok(())
            }
            other => Err(format!("暂不原生编译的语句：{}", stmt_name(other))),
        }
    }

    /// 循环体/分支体：体内可以再嵌套分支，所以直接复用 `stmt`。
    fn loop_body(&mut self, body: &[crate::ast::Stmt]) -> Result<(), String> {
        for s in body {
            self.stmt(&s.node)?;
        }
        Ok(())
    }

    fn store_target(&mut self, t: &Expr) -> Result<(), String> {
        match t {
            Expr::Name(n) => {
                let slot = self.slot_write(n);
                self.a.store_rbp(-(8 * (slot as i32 + 1)), Reg::Rax);
                Ok(())
            }
            _ => Err("赋值目标只能是变量".to_string()),
        }
    }

    /// 求值条件并把 `0` 与「非零」分开：结果留在标志位上，随后用 `jcc`。
    fn cond_jump_if_false(&mut self, e: &Expr) -> Result<(), String> {
        self.expr(e)?;
        self.a.test(Reg::Rax, Reg::Rax);
        Ok(())
    }

    /// `rax = a op b`，其中 `a` 在 `rax`、`b` 在 `rcx`。
    fn arith(&mut self, op: BinOp) -> Result<(), String> {
        match op {
            BinOp::Add => {
                self.a.add(Reg::Rax, Reg::Rcx);
                Ok(())
            }
            BinOp::Sub => {
                self.a.sub(Reg::Rax, Reg::Rcx);
                Ok(())
            }
            BinOp::Mul => {
                self.a.imul(Reg::Rax, Reg::Rcx);
                Ok(())
            }
            BinOp::FloorDiv => {
                self.emit_floor_div();
                Ok(())
            }
            BinOp::Mod => {
                // `a % b` 等价于 `a - (a // b) * b`，直接借道取整除法，
                // 这样负数的符号规则自动与 Python 一致（结果与除数同号）。
                self.a.push(Reg::Rax);
                self.emit_floor_div();
                self.a.imul(Reg::Rax, Reg::Rcx);
                self.a.mov_reg(Reg::R11, Reg::Rax);
                self.a.pop(Reg::Rax);
                self.a.sub(Reg::Rax, Reg::R11);
                Ok(())
            }
            other => Err(format!("暂不原生编译的运算：{:?}", other)),
        }
    }

    /// `rax = rax // rcx`，按 Python 的**向下取整**（x86 `idiv` 是向零取整）。
    fn emit_floor_div(&mut self) {
        self.a.cqo();
        self.a.idiv(Reg::Rcx);
        // `idiv` 之后标志位是**未定义**的，必须自己 `test rdx, rdx`。
        self.a.test(Reg::Rdx, Reg::Rdx);
        // 余数非零且与除数异号 ⇒ 商要再减一。
        let skip_a = self.a.jcc_placeholder(Cond::Equal); // rdx == 0 → 已整除
        self.a.mov_reg(Reg::R11, Reg::Rdx);
        self.a.xor(Reg::R11, Reg::Rcx);
        self.a.test(Reg::R11, Reg::R11);
        let skip_b = self.a.jcc_placeholder(Cond::NotSign); // 同号 → 不用调
        self.a.sub_imm(Reg::Rax, 1);
        self.a.patch_here(skip_a);
        self.a.patch_here(skip_b);
    }

    fn expr(&mut self, e: &Expr) -> Result<(), String> {
        match e {
            Expr::Int(i) => {
                self.a.mov_imm64(Reg::Rax, *i);
                Ok(())
            }
            Expr::Bool(b) => {
                self.a.mov_imm64(Reg::Rax, *b as i64);
                Ok(())
            }
            Expr::Name(n) => {
                let slot = self.slot_read(n)?;
                self.a.load_rbp(Reg::Rax, -(8 * (slot as i32 + 1)));
                Ok(())
            }
            Expr::BinOp { left, op, right } => {
                self.expr(left)?;
                self.a.push(Reg::Rax);
                self.expr(right)?;
                self.a.mov_reg(Reg::Rcx, Reg::Rax);
                self.a.pop(Reg::Rax);
                self.arith(*op)
            }
            Expr::UnaryOp { op, operand } => {
                self.expr(operand)?;
                match op {
                    UnOp::USub => self.a.neg(Reg::Rax),
                    UnOp::UAdd => {}
                    UnOp::Not => self.emit_bool_from_cond(Cond::Equal),
                    UnOp::Invert => self.a.not(Reg::Rax),
                }
                Ok(())
            }
            Expr::Compare { left, ops, comparators } => {
                if ops.len() != 1 || comparators.len() != 1 {
                    return Err("链式比较暂不原生编译".to_string());
                }
                let cond = match ops[0] {
                    CmpOp::Eq => Cond::Equal,
                    CmpOp::NotEq => Cond::NotEqual,
                    CmpOp::Lt => Cond::Less,
                    CmpOp::LtE => Cond::LessEqual,
                    CmpOp::Gt => Cond::Greater,
                    CmpOp::GtE => Cond::GreaterEqual,
                    other => return Err(format!("暂不原生编译的比较：{:?}", other)),
                };
                self.expr(left)?;
                self.a.push(Reg::Rax);
                self.expr(&comparators[0])?;
                self.a.mov_reg(Reg::Rcx, Reg::Rax);
                self.a.pop(Reg::Rax);
                self.a.cmp(Reg::Rax, Reg::Rcx);
                self.emit_bool_from_cond(cond);
                Ok(())
            }
            Expr::BoolOp { op, values } => {
                if values.len() != 2 {
                    return Err("多于两项的与/或暂不原生编译".to_string());
                }
                let short = match op {
                    BoolOp::And => Cond::Equal,
                    BoolOp::Or => Cond::NotEqual,
                };
                // `与`：第一项为假就假；`或`：第一项为真就真。
                self.expr(&values[0])?;
                self.a.test(Reg::Rax, Reg::Rax);
                let to_short = self.a.jcc_placeholder(short);
                self.expr(&values[1])?;
                self.a.test(Reg::Rax, Reg::Rax);
                let from_b = self.a.jcc_placeholder(short);
                self.a.mov_imm64(Reg::Rax, 1);
                let done = self.a.jmp_placeholder();
                self.a.patch_here(to_short);
                self.a.patch_here(from_b);
                self.a.mov_imm64(Reg::Rax, 0);
                self.a.patch_here(done);
                Ok(())
            }
            Expr::IfExp { test, body, orelse } => {
                self.cond_jump_if_false(test)?;
                let to_else = self.a.jcc_placeholder(Cond::Equal);
                self.expr(body)?;
                let to_end = self.a.jmp_placeholder();
                self.a.patch_here(to_else);
                self.expr(orelse)?;
                self.a.patch_here(to_end);
                Ok(())
            }
            Expr::Call { func, args, keywords } => {
                let name = match func.as_ref() {
                    Expr::Name(n) => n.clone(),
                    _ => return Err("只支持调用具名函数".to_string()),
                };
                if !keywords.is_empty() {
                    return Err("关键字实参暂不原生编译".to_string());
                }
                if args.iter().any(|a| a.name.is_some()) {
                    return Err("实参解包暂不原生编译".to_string());
                }
                if args.len() > 4 {
                    return Err("超过 4 个实参暂不原生编译".to_string());
                }
                // 逐个求值并压栈，再倒序弹进参数寄存器。
                for a in args {
                    self.expr(&a.value)?;
                    self.a.push(Reg::Rax);
                }
                for i in (0..args.len()).rev() {
                    let r = Reg::arg(i).ok_or_else(|| "参数寄存器不足".to_string())?;
                    self.a.pop(r);
                }
                let pos = self.a.here() + 2;
                self.a.mov_imm64(Reg::R10, 0);
                self.a.call_reg(Reg::R10);
                self.fixups.push(CallFixup { pos, target: name, argc: args.len() });
                Ok(())
            }
            other => Err(format!("暂不原生编译的表达式：{}", expr_name(other))),
        }
    }

    /// 标志位已由 `cmp`/`test` 设好，把结果变成 `rax` 里的 0/1。
    ///
    /// `mov` 不影响标志位，所以先清 `rax` 再 `setcc`，天然把高 56 位清零。
    fn emit_bool_from_cond(&mut self, cond: Cond) {
        self.a.mov_imm32(Reg::Rax, 0);
        self.a.setcc(cond, Reg::Rax);
    }
}

fn stmt_name(s: &StmtNode) -> &'static str {
    match s {
        StmtNode::Expr(_) => "表达式语句",
        StmtNode::Assign { .. } => "赋值",
        StmtNode::AugAssign { .. } => "增强赋值",
        StmtNode::AnnAssign { .. } => "注解赋值",
        StmtNode::Return(_) => "返回",
        StmtNode::Delete(_) => "删除",
        StmtNode::Pass => "无操作",
        StmtNode::Break => "跳出",
        StmtNode::Continue => "继续",
        StmtNode::If { .. } => "如果",
        StmtNode::While { .. } => "当",
        StmtNode::For { .. } => "循环",
        StmtNode::FunctionDef(_) => "函数定义",
        StmtNode::ClassDef(_) => "类定义",
        StmtNode::Import { .. } => "导入",
        StmtNode::ImportFrom { .. } => "从…导入",
        StmtNode::Global(_) => "全局",
        StmtNode::Nonlocal(_) => "外层",
        StmtNode::Try { .. } => "尝试",
        StmtNode::Raise { .. } => "抛出",
        StmtNode::Assert { .. } => "断言",
        StmtNode::With { .. } => "使用",
        StmtNode::Match { .. } => "匹配",
    }
}

fn expr_name(e: &Expr) -> &'static str {
    match e {
        Expr::Bool(_) => "布尔",
        Expr::None => "空",
        Expr::Int(_) => "整数",
        Expr::Float(_) => "浮点数",
        Expr::Str(_) => "文本",
        Expr::FStr(_) => "f-string",
        Expr::Name(_) => "名字",
        Expr::Attribute { .. } => "属性",
        Expr::Call { .. } => "调用",
        Expr::Subscript { .. } => "下标",
        Expr::Tuple(_) => "元组",
        Expr::List(_) => "列表",
        Expr::Dict(_) => "字典",
        Expr::Set(_) => "集合",
        Expr::Slice { .. } => "切片",
        Expr::BinOp { .. } => "二元运算",
        Expr::UnaryOp { .. } => "一元运算",
        Expr::BoolOp { .. } => "与/或",
        Expr::Compare { .. } => "比较",
        Expr::IfExp { .. } => "条件表达式",
        Expr::Lambda { .. } => "lambda",
        Expr::Comprehension { .. } => "推导式",
        Expr::Starred(_) => "星号",
        Expr::Yield(_) => "让出",
        Expr::YieldFrom(_) => "让出自",
        Expr::Await(_) => "等待",
        Expr::NamedExpr { .. } => "海象",
    }
}

// ---- 装载与调用 --------------------------------------------------------

/// 装载好的原生模块：一块可执行内存 + 「函数名 → 入口地址」。
///
/// 跨函数调用在编译期留的是「`mov r10, imm64` 里那个 0」，
/// 这里拿到缓冲区实际地址后一次性回填成 `基址 + 目标函数偏移`。
pub struct JitModule {
    buf: crate::backend::jit::ExecutableBuffer,
    addrs: HashMap<String, usize>,
}


/// 把整个模块摊平成一块连续的机器码。
///
/// JIT 与 PE 写出走的是同一条路：先把函数排好、记下回填点，
/// 再按「基址 + 偏移」填地址。区别只是基址来自 `VirtualAlloc`
/// 还是来自 PE 的 `ImageBase`。
pub struct Layout {
    /// 所有函数的机器码首尾相接。
    pub blob: Vec<u8>,
    /// 每个函数在 `blob` 里的起始偏移。
    pub offsets: Vec<usize>,
    /// `(blob 内的回填位置, 目标函数下标)`。
    pub fixups: Vec<(usize, usize)>,
}

/// 排布模块，并校验跨函数调用的目标与实参个数。
pub fn layout(m: &NativeModule) -> Result<Layout, String> {
    let mut offsets = Vec::with_capacity(m.funcs.len());
    let mut total = 0usize;
    for f in &m.funcs {
        offsets.push(total);
        total += f.code.len();
    }
    if total == 0 {
        return Err("没有可原生编译的函数".to_string());
    }
    let mut blob = vec![0u8; total];
    for (i, f) in m.funcs.iter().enumerate() {
        blob[offsets[i]..offsets[i] + f.code.len()].copy_from_slice(&f.code);
    }
    let mut fixups = Vec::new();
    for (i, f) in m.funcs.iter().enumerate() {
        for fx in &f.fixups {
            let ti = m
                .funcs
                .iter()
                .position(|g| g.name == fx.target)
                .ok_or_else(|| format!("函数 `{}` 调用了未编译的 `{}`", f.name, fx.target))?;
            if m.funcs[ti].arity != fx.argc {
                return Err(format!(
                    "函数 `{}` 调用 `{}` 时给了 {} 个实参，但后者需要 {} 个",
                    f.name, fx.target, fx.argc, m.funcs[ti].arity
                ));
            }
            fixups.push((offsets[i] + fx.pos, ti));
        }
    }
    Ok(Layout { blob, offsets, fixups })
}

impl JitModule {
    pub fn load(m: &NativeModule) -> Result<JitModule, String> {
        let l = layout(m)?;
        let buf = crate::backend::jit::ExecutableBuffer::new(&l.blob)?;
        let base = buf.entry() as usize;
        for &(pos, ti) in &l.fixups {
            let addr = (base + l.offsets[ti]) as u64;
            let at = buf.entry().wrapping_add(pos) as *mut u64;
            unsafe {
                std::ptr::write_unaligned(at, addr);
            }
        }
        let mut addrs = HashMap::new();
        for (i, f) in m.funcs.iter().enumerate() {
            addrs.insert(f.name.clone(), base + l.offsets[i]);
        }
        Ok(JitModule { buf, addrs })
    }

    pub fn addr(&self, name: &str) -> Option<usize> {
        self.addrs.get(name).copied()
    }

    pub fn names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.addrs.keys().map(|s| s.as_str()).collect();
        v.sort_unstable();
        v
    }

    /// 调用一个原生函数。参数最多 4 个，不足的补 0。
    ///
    /// # 安全性
    ///
    /// 调用前必须确认该函数确实按 `整数 × 4 → 整数` 的约定编译过
    /// （本模块的 [`compile_function`] 保证了这一点）；函数名不存在时返回错误。
    pub unsafe fn call(&self, name: &str, args: &[i64]) -> Result<i64, String> {
        if args.len() > 4 {
            return Err("原生调用最多 4 个实参".to_string());
        }
        let addr = self.addr(name).ok_or_else(|| format!("没有编译过函数 `{}`", name))?;
        type F = extern "system" fn(i64, i64, i64, i64) -> i64;
        let f: F = std::mem::transmute(addr);
        let a = |i: usize| args.get(i).copied().unwrap_or(0);
        Ok(f(a(0), a(1), a(2), a(3)))
    }

    /// 缓冲区字节数（测试与诊断用）。
    pub fn code_len(&self) -> usize {
        self.buf.allocated()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用解释器算一遍同一个函数，作为对拍基准。
    fn 解释(src: &str, name: &str, args: &[i64]) -> i64 {
        let module = crate::parser::parse_source(src, "测试").expect("解析失败");
        let table = crate::symtable::build(&module);
        let code = crate::compiler::Compiler::new(table, "测试")
            .compile(&module)
            .expect("编译失败");
        let mut vm = crate::vm::Vm::new().expect("初始化失败");
        vm.run_code(code).expect("解释失败");
        let f = vm
            .globals
            .borrow()
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("全局里没有 `{}`", name));
        let vals: Vec<crate::value::Value> =
            args.iter().map(|x| crate::value::Value::Int(*x)).collect();
        match vm.call_value(&f, vals, Vec::new()).expect("调用失败") {
            crate::value::Value::Int(i) => i,
            // 比较运算在解释器里产出的是 `布尔值`，原生侧是 0/1 —— 统一成整数再比。
            crate::value::Value::Bool(b) => b as i64,
            other => panic!("期望整数，得到 {:?}", other),
        }
    }

    fn 原生(src: &str, name: &str, args: &[i64]) -> i64 {
        let module = crate::parser::parse_source(src, "测试").expect("解析失败");
        let (m, skipped) = compile_module(&module);
        assert!(skipped.is_empty(), "有函数没能原生编译：{:?}", skipped);
        let jit = JitModule::load(&m).expect("装载失败");
        unsafe { jit.call(name, args).expect("调用失败") }
    }

    fn 对拍(src: &str, name: &str, cases: &[&[i64]]) {
        for case in cases {
            let want = 解释(src, name, case);
            let got = 原生(src, name, case);
            assert_eq!(got, want, "`{}` 在实参 {:?} 上不一致", name, case);
        }
    }

    #[test]
    fn 常量与算术() {
        let src = "定义 加(甲: 整数, 乙: 整数) -> 整数:\n    返回 甲 + 乙\n";
        对拍(src, "加", &[&[1, 2], &[-5, 3], &[0, 0]]);
        let src = "定义 算(甲: 整数, 乙: 整数) -> 整数:\n    返回 (甲 + 乙) * 2 - 甲\n";
        对拍(src, "算", &[&[3, 4], &[10, -2]]);
    }

    #[test]
    fn 取整除法与取模的负数语义() {
        let src = "定义 商(甲: 整数, 乙: 整数) -> 整数:\n    返回 甲 // 乙\n";
        对拍(src, "商", &[&[7, 2], &[-7, 2], &[7, -2], &[-7, -2], &[6, 3], &[-6, 3]]);
        let src = "定义 余(甲: 整数, 乙: 整数) -> 整数:\n    返回 甲 % 乙\n";
        对拍(src, "余", &[&[7, 2], &[-7, 2], &[7, -2], &[-7, -2]]);
    }

    #[test]
    fn 比较与布尔() {
        let src = "定义 比(甲: 整数, 乙: 整数) -> 整数:\n    返回 甲 > 乙\n";
        对拍(src, "比", &[&[2, 1], &[1, 2], &[1, 1]]);
        let src = "定义 且(甲: 整数, 乙: 整数) -> 整数:\n    返回 甲 > 0 与 乙 > 0\n";
        对拍(src, "且", &[&[1, 1], &[1, 0], &[0, 1]]);
    }

    #[test]
    fn 分支与循环() {
        let src = "\
定义 绝对值(甲: 整数) -> 整数:
    如果 甲 < 0:
        返回 0 - 甲
    返回 甲
";
        对拍(src, "绝对值", &[&[5], &[-5], &[0]]);

        let src = "\
定义 累加(到: 整数) -> 整数:
    和: 整数 = 0
    当 和 < 到:
        和 = 和 + 1
    返回 和
";
        对拍(src, "累加", &[&[5], &[0], &[100]]);
    }

    #[test]
    fn 跳出与继续() {
        let src = "\
定义 找(限: 整数) -> 整数:
    当 真:
        限 = 限 + 1
        如果 限 > 10:
            跳出
    返回 限
";
        对拍(src, "找", &[&[0], &[20]]);

        let src = "\
定义 偶数和(到: 整数) -> 整数:
    和: 整数 = 0
    数: 整数 = 0
    当 数 < 到:
        数 = 数 + 1
        如果 数 % 2 == 1:
            继续
        和 = 和 + 数
    返回 和
";
        对拍(src, "偶数和", &[&[10], &[1]]);
    }

    #[test]
    fn 递归与跨函数调用() {
        let src = "\
定义 阶乘(甲: 整数) -> 整数:
    如果 甲 <= 1:
        返回 1
    返回 甲 * 阶乘(甲 - 1)
";
        对拍(src, "阶乘", &[&[1], &[5], &[10]]);
    }

    #[test]
    fn 三个函数互相调用() {
        let src = "\
定义 甲(数: 整数) -> 整数:
    返回 数 + 1

定义 乙(数: 整数) -> 整数:
    返回 甲(数) * 2

定义 丙(数: 整数) -> 整数:
    返回 乙(数) + 甲(数)
";
        对拍(src, "丙", &[&[1], &[10]]);
    }

    #[test]
    fn 条件表达式() {
        let src = "\
定义 选(甲: 整数) -> 整数:
    返回 1 如果 甲 > 0 否则 0
";
        对拍(src, "选", &[&[5], &[-5]]);
    }

    #[test]
    fn 非整数函数被跳过() {
        let src = "\
定义 文本函数(名: 文本) -> 文本:
    返回 名

定义 整数函数(数: 整数) -> 整数:
    返回 数 * 3
";
        let module = crate::parser::parse_source(src, "测试").expect("解析失败");
        let (m, skipped) = compile_module(&module);
        assert_eq!(m.funcs.len(), 1, "应当只编出一个函数");
        assert_eq!(m.funcs[0].name, "整数函数");
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].0, "文本函数");
        let jit = JitModule::load(&m).expect("装载失败");
        assert_eq!(unsafe { jit.call("整数函数", &[7]).unwrap() }, 21);
    }
}
