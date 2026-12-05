//! 编译器 —— 对应 CPython 的 `Python/编译源码.c`。
//!
//! 把 AST 翻译成栈式字节码。整体流程与 CPython 一致：
//!
//! ```文本错误
//! 模块节点 ──► 符号表 ──► 单元(单元) ──► 指令序列 ──► 代码对象
//! ```
//!
//! ## 单元与帧的对应
//!
//! 一个 **单元（单元）** 对应一个 **帧（帧）**：
//!
//! - 单元的 `varnames` 与符号表的 `varnames` **逐项一致**（下标即槽位），
//!   所以运行时绑定形参时可以按名字查槽位；
//! - 帧的单元（闭包变量）数组布局是 `[自由变量..., 闭包单元...]`，
//!   三个操作码 `装载单元/装载自由/存储单元/存储自由/删除自由` 统一按
//!   **帧单元下标**寻址，由编译器算好。
//!
//! ## 中文
//!
//! 编译器**完全不认识**中文——中文只影响词法与运行期的槽查找。
//! 这里生成的名字下标都是英文标识符，与 CPython 字节码一一对应。

use std::collections::HashMap;
use std::rc::Rc;

use crate::语法树::*;
use crate::字节码::{flags, 代码对象, 处理器种类, 指令, 操作};
use crate::错误::编译错误;
use crate::符号表::{作用域种类, 符号表对象, 符号种类};
use crate::值模块::值;

/// 名字在当前作用域里的位置。
#[derive(Clone, Copy, Debug)]
/// 名字的存放位置。`Name` 是「按名字查命名空间」的兜底分支（预留给将来的动态作用域）。
#[allow(dead_code)]
enum 名字位置 {
    /// 本地变量槽位下标。
    Local(usize),
    /// 本作用域定义的闭包单元下标（帧下标 = 自由变量数 + 该下标）。
    Cell(usize),
    /// 来自外层的自由变量下标（帧下标）。
    Free(usize),
    /// 全局变量（全局命名空间 → 内建命名空间）。
    全局,
    /// 普通名字（命名空间字典）。
    名字,
}

/// 一个待编译的 `try…finally` 块。
#[derive(Clone)]
struct 最终信息 {
    /// `finally` 子句的语句列表（要复制多份：正常副本、异常副本、内联副本）。
    函数体: Vec<Stmt>,
}

/// 一个 `with` 块的上下文。
#[derive(Clone, Copy)]
struct 使用上下文 {
    /// 退出可调用对象所在的局部槽位。
    exit_slot: usize,
    /// 是否是 `异步 使用`（退出返回值要驱动完）。
    是异步: bool,
}

/// 循环上下文。
#[allow(dead_code)]
struct 循环上下文 {    /// `跳出` 的待回填跳转。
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
struct 单元 {
    /// 对应的符号表作用域下标。
    scope: usize,
    /// 代码名。
    名称: String,
    /// 限定名。
    限定名: String,
    /// 起始行号。
    首行号: u32,
    /// 常量池。
    常量表: Vec<值>,
    /// 名字池。
    名称表: Vec<String>,
    /// 局部变量名（下标即槽位，与符号表一致）。
    变量名表: Vec<String>,
    /// 闭包单元名（本作用域定义、被内层捕获）。
    单元变量表: Vec<String>,
    /// 自由变量名（来自外层）。
    自由变量表: Vec<String>,
    /// 指令序列。
    指令表: Vec<指令>,
    /// 嵌套代码对象池。
    children: Vec<Rc<代码对象>>,
    /// 编译期栈深。
    depth: i32,
    /// 运行期处理器栈深（编译期记账）。
    handler_depth: usize,
    /// 当前活跃的 `finally` 块（最内层在末尾）。
    finally_stack: Vec<最终信息>,
    /// 当前活跃的 `with` 块（最内层在末尾）：退出可调用对象所在的槽位。
    ///
    /// `跳出` / `继续` 离开 `with` 块时，要先调用 `__退出__` 再跳转。
    with_stack: Vec<使用上下文>,
    /// 隐藏局部变量计数（生成不重名的内部名字）。
    hidden: usize,
    /// 名字覆盖层（推导式用），最内层在末尾。
    overlays: Vec<HashMap<String, usize>>,
    /// 本单元是否出现过 `让出`（决定是否打上生成器标志）。
    has_yield: bool,
    /// 循环上下文栈。
    loops: Vec<循环上下文>,
    // —— 形参信息（函数单元用）——
    /// 位置形参名（位置或关键字均可）。
    参数名表: Vec<String>,
    /// 仅关键字形参名。
    仅关键字参数名表: Vec<String>,
    /// 带默认值的仅关键字形参名（顺序即 `创建函数` 压栈顺序）。
    关键字默认名表: Vec<String>,
    /// `*args` 的名字。
    可变参数名: Option<String>,
    /// `**kwargs` 的名字。
    可变关键字参数名: Option<String>,
    /// 位置形参数。
    参数个数: usize,
    /// 仅位置形参数。
    位置参数个数: usize,
    /// 仅关键字形参数。
    仅关键字参数个数: usize,
    /// 标志位。
    标志: u32,
}

impl 单元 {
    /// 帧单元数组的长度（自由变量 + 闭包单元）。
    fn 单元数(&self) -> usize {
        self.自由变量表.len() + self.单元变量表.len()
    }
}

/// 退出动作。
enum 转移 {
    /// `返回`。
    返回,
    /// `跳出`。
    跳出,
    /// `继续`。
    继续,
}

/// 编译器。
pub struct 编译器对象 {
    /// 符号表。
    sym: 符号表对象,
    /// 单元栈。
    单元s: Vec<单元>,
    /// 文件名。
    文件名: String,
}

impl 编译器对象 {
    /// 新建编译器。
    pub fn 新建(sym: 符号表对象, filename: &str) -> Self {
        编译器对象 {
            sym,
            单元s: Vec::new(),
            文件名: filename.to_string(),
        }
    }

    /// 编译模块，返回顶层代码对象。
    pub fn 编译源码(mut self, mod_ast: &模块节点) -> Result<Rc<代码对象>, 编译错误> {
        let 单元 = self.新建单元(0, "<模块>", "<模块>", 1);
        self.单元s.push(单元);
        self.编译语句列表(&mod_ast.函数体)?;
        // 模块结束：返回空值。
        let c = self.驻留常量(值::空);
        self.发射(操作::装载常量(c), 位置::default());
        self.发射(操作::返回, 位置::default());
        self.完成单元()
    }

    // —— 单元管理 ——

    fn 新建单元(&self, scope: usize, 名称: &str, qualname: &str, firstlineno: u32) -> 单元 {
        let sc = self.sym.作用域(scope);
        单元 {
            scope,
            名称: 名称.to_string(),
            限定名: qualname.to_string(),
            首行号: firstlineno,
            常量表: Vec::new(),
            名称表: Vec::new(),
            // 局部变量顺序必须与符号表完全一致（运行时按名字查槽位）。
            变量名表: sc.变量名表.clone(),
            单元变量表: sc.单元变量表.clone(),
            自由变量表: sc.自由变量表.clone(),
            指令表: Vec::new(),
            children: Vec::new(),
            depth: 0,
            handler_depth: 0,
            finally_stack: Vec::new(),
            with_stack: Vec::new(),
            hidden: 0,
            overlays: Vec::new(),
            has_yield: false,
            loops: Vec::new(),
            参数名表: Vec::new(),
            仅关键字参数名表: Vec::new(),
            关键字默认名表: Vec::new(),
            可变参数名: None,
            可变关键字参数名: None,
            参数个数: 0,
            位置参数个数: 0,
            仅关键字参数个数: 0,
            标志: 0,
        }
    }

    /// 结束当前单元并返回代码对象（不挂到父单元）。
    fn 完成单元(&mut self) -> Result<Rc<代码对象>, 编译错误> {
        self.build_单元_code()
    }

    /// 结束当前单元，把代码对象挂到父单元的 `children` 上，返回其下标。
    fn 弹出单元(&mut self) -> Result<usize, 编译错误> {
        let code = self.build_单元_code()?;
        let parent = self.单元s.last_mut().expect("父单元缺失");
        parent.children.push(code);
        Ok(parent.children.len() - 1)
    }

    fn build_单元_code(&mut self) -> Result<Rc<代码对象>, 编译错误> {
        let u = self.单元s.pop().expect("单元栈为空");
        let code = Rc::new(代码对象 {
            所属类: std::cell::RefCell::new(None),
            名称: u.名称,
            限定名: u.限定名,
            文件名: self.文件名.clone(),
            首行号: u.首行号,
            常量表: u.常量表,
            codes: u.children,
            名称表: u.名称表,
            变量名表: u.变量名表,
            单元变量表: u.单元变量表,
            自由变量表: u.自由变量表,
            指令表: u.指令表,
            参数个数: u.参数个数,
            位置参数个数: u.位置参数个数,
            仅关键字参数个数: u.仅关键字参数个数,
            参数名表: u.参数名表,
            仅关键字参数名表: u.仅关键字参数名表,
            关键字默认名表: u.关键字默认名表,
            可变参数名: u.可变参数名,
            可变关键字参数名: u.可变关键字参数名,
            标志: if u.has_yield { u.标志 | crate::字节码::flags::生成器标志 } else { u.标志 },
        });
        Ok(code)
    }

    fn 单元(&self) -> &单元 {
        self.单元s.last().expect("单元栈为空")
    }

    fn 单元可变(&mut self) -> &mut 单元 {
        self.单元s.last_mut().expect("单元栈为空")
    }

    // —— 常量与名字池 ——

    fn 驻留名称(&mut self, 名称: &str) -> usize {
        let u = self.单元可变();
        if let Some(i) = u.名称表.iter().position(|n| n == 名称) {
            return i;
        }
        u.名称表.push(名称.to_string());
        u.名称表.len() - 1
    }

    fn 驻留常量(&mut self, v: 值) -> usize {
        let u = self.单元可变();
        if let Some(i) = u.常量表.iter().position(|c| 常量相等(c, &v)) {
            return i;
        }
        u.常量表.push(v);
        u.常量表.len() - 1
    }

    /// 追加一个**不复用**的常量（用于关键字名元组等）。
    fn 新常量(&mut self, v: 值) -> usize {
        let u = self.单元可变();
        u.常量表.push(v);
        u.常量表.len() - 1
    }

    /// 申请一个隐藏局部变量槽位。
    fn 新建隐藏(&mut self, tag: &str) -> usize {
        let u = self.单元可变();
        u.hidden += 1;
        let 名称 = format!("<{}·{}>", tag, u.hidden);
        u.变量名表.push(名称);
        u.变量名表.len() - 1
    }

    // —— 指令发射 ——

    fn 发射(&mut self, op: 操作, 位置: 位置) {
        let (pops, pushes) = 栈效应(&op);
        let u = self.单元可变();
        u.depth -= pops;
        u.depth += pushes;
        u.指令表.push(指令 {
            操作码: op,
            行: 位置.行,
            列: 位置.列,
        });
    }

    fn 此处(&self) -> usize {
        self.单元().指令表.len()
    }

    /// 发射一条跳转指令，返回它的下标（待回填）。
    fn 发射跳转(&mut self, op: 操作, 位置: 位置) -> usize {
        self.发射(op, 位置);
        self.此处() - 1
    }

    /// 回填跳转目标。
    fn 补丁(&mut self, idx: usize, target: usize) {
        let u = self.单元可变();
        match &mut u.指令表[idx].操作码 {
            操作::跳转(t)
            | 操作::弹出并假跳转(t)
            | 操作::弹出并真跳转(t)
            | 操作::循环迭代(t)
            | 操作::异步循环迭代(t) => *t = target,
            操作::检查异常 { 目标: t, .. } | 操作::捕获全部 { 目标: t, .. } => *t = target,
            操作::检查星号 { 目标: t, .. } => *t = target,
            _ => panic!("不是跳转指令"),
        }
    }

    /// 回填 `检查异常` 的「不匹配」目标。
    fn 补丁检查失败(&mut self, idx: usize, target: usize) {
        let u = self.单元可变();
        match &mut u.指令表[idx].操作码 {
            操作::检查异常 { 失败目标, .. } => *失败目标 = target,
            操作::检查星号 { 失败目标, .. } => *失败目标 = target,
            _ => panic!("不是异常匹配指令"),
        }
    }

    /// 回填 `压入处理器` 的目标地址。
    fn 补丁处理器(&mut self, idx: usize, target: usize) {
        let u = self.单元可变();
        match &mut u.指令表[idx].操作码 {
            操作::压入处理器 { 目标: t, .. } => *t = target,
            _ => panic!("不是处理器指令"),
        }
    }

    fn 发射压入处理器(&mut self, target: usize, kind: 处理器种类, slot: Option<usize>, 位置: 位置) {
        self.发射(操作::压入处理器 { 目标: target, 种类: kind, 槽位: slot }, 位置);
        self.单元可变().handler_depth += 1;
    }

    fn 发射弹出处理器(&mut self, 位置: 位置) {
        self.发射(操作::弹出处理器, 位置);
        let u = self.单元可变();
        // `return`/`break`/`continue` 已经自己弹过处理器，之后那段是死代码，
        // 这里再弹一次只会把计数压到负数 —— 用饱和减法。
        u.handler_depth = u.handler_depth.saturating_sub(1);
    }

    // —— 名字查找 ——

    /// 名字在帧里的位置。
    fn 查找名称(&self, 名称: &str) -> 名字位置 {
        let u = self.单元();
        // 推导式等局部作用域的名字覆盖层优先。
        for layer in u.overlays.iter().rev() {
            if let Some(&idx) = layer.get(名称) {
                return 名字位置::Local(idx);
            }
        }
        let scope = u.scope;
        let is_class = self.sym.作用域(scope).种类 == 作用域种类::类;
        match self.sym.符号种类(scope, 名称) {
            // 类体的名字走**类命名空间**（`LOAD_NAME` / `STORE_NAME`），
            // 与函数作用域的快速局部槽不同：类体可以直接使用 `__准备__`
            // 预置的名字，赋值也按执行顺序进入命名空间映射。
            符号种类::局部 if is_class => 名字位置::名字,
            符号种类::局部 => 名字位置::Local(
                self.sym
                    .变量名下标(scope, 名称)
                    .expect("局部变量缺少槽位"),
            ),
            符号种类::单元 => {
                let idx = self
                    .sym
                    .单元变量下标(scope, 名称)
                    .expect("闭包单元缺失");
                // 帧单元数组：自由变量在前，闭包单元在后。
                名字位置::Cell(u.单元数() - self.sym.作用域(scope).单元变量表.len() + idx)
            }
            符号种类::自由 => 名字位置::Free(
                self.sym
                    .自由变量下标(scope, 名称)
                    .expect("自由变量缺失"),
            ),
            符号种类::全局 => 名字位置::全局,
        }
    }

    fn 编译加载(&mut self, 名称: &str, 位置: 位置) {
        match self.查找名称(名称) {
            名字位置::Local(i) => self.发射(操作::装载局部(i), 位置),
            名字位置::Cell(i) => self.发射(操作::装载单元(i), 位置),
            名字位置::Free(i) => self.发射(操作::装载自由(i), 位置),
            名字位置::全局 => {
                let n = self.驻留名称(名称);
                self.发射(操作::装载全局(n), 位置);
            }
            名字位置::名字 => {
                let n = self.驻留名称(名称);
                self.发射(操作::装载名称(n), 位置);
            }
        }
    }

    fn 编译存储(&mut self, 名称: &str, 位置: 位置) {
        match self.查找名称(名称) {
            名字位置::Local(i) => self.发射(操作::存储局部(i), 位置),
            名字位置::Cell(i) => self.发射(操作::存储单元(i), 位置),
            名字位置::Free(i) => self.发射(操作::存储自由(i), 位置),
            名字位置::全局 => {
                let n = self.驻留名称(名称);
                self.发射(操作::存储全局(n), 位置);
            }
            名字位置::名字 => {
                let n = self.驻留名称(名称);
                self.发射(操作::存储名称(n), 位置);
            }
        }
    }

    fn 编译删除(&mut self, 名称: &str, 位置: 位置) {
        match self.查找名称(名称) {
            名字位置::Local(i) => self.发射(操作::删除局部(i), 位置),
            // 单元与自由变量的删除都走 `删除自由`。
            名字位置::Cell(i) | 名字位置::Free(i) => self.发射(操作::删除自由(i), 位置),
            名字位置::全局 => {
                let n = self.驻留名称(名称);
                self.发射(操作::删除全局(n), 位置);
            }
            名字位置::名字 => {
                let n = self.驻留名称(名称);
                self.发射(操作::删除名称(n), 位置);
            }
        }
    }

    /// 编译一个赋值目标（值已在栈上）。
    fn 编译存储目标(&mut self, target: &表达式, 位置: 位置) -> Result<(), 编译错误> {
        match target {
            表达式::名字(n) => {
                self.编译存储(n, 位置);
                Ok(())
            }
            表达式::元组(elts) | 表达式::列表(elts) => {
                let star = elts.iter().position(|e| matches!(e, 表达式::星号(_)));
                let count = elts.len();
                self.发射(操作::解包 { 个数: count, 星号位置: star }, 位置);
                // 单元把首个元素压在栈顶，因此按源码顺序依次存储。
                for e in elts {
                    match e {
                        表达式::星号(inner) => {
                            // 星号位置上是「剩余元素组成的列表」。
                            self.编译存储目标(inner, 位置)?;
                        }
                        其他 => self.编译存储目标(其他, 位置)?,
                    }
                }
                Ok(())
            }
            表达式::属性 { 值, attr } => {
                // 栈：[值] → 编译对象 → [值, 对象] → 交换 → [对象, 值]
                self.编译表达式(值, 位置)?;
                self.发射(操作::交换, 位置);
                let n = self.驻留名称(attr);
                self.发射(操作::存储属性(n), 位置);
                Ok(())
            }
            表达式::下标形式 { 值, index } => {
                // 栈：[值] → [值, 对象, 下标] → 旋转三 → [对象, 下标, 值]
                self.编译表达式(值, 位置)?;
                self.编译表达式(index, 位置)?;
                self.发射(操作::旋转三, 位置);
                self.发射(操作::设项, 位置);
                Ok(())
            }
            _ => Err(self.在位置错误(位置, "这里不能作为赋值目标".into())),
        }
    }

    // —— 语句 ——

    fn 编译语句列表(&mut self, stmts: &[Stmt]) -> Result<(), 编译错误> {
        for s in stmts {
            self.编译语句(s)?;
        }
        Ok(())
    }

    fn 编译语句(&mut self, stmt: &Stmt) -> Result<(), 编译错误> {
        let 位置 = stmt.位置;
        match &stmt.node {
            语句::表达式(e) => {
                self.编译表达式(e, 位置)?;
                self.发射(操作::弹出值, 位置);
            }
            语句::赋值 { targets, 值 } => {
                self.编译表达式(值, 位置)?;
                if targets.len() == 1 {
                    self.编译存储目标(&targets[0], 位置)?;
                } else {
                    // 多目标赋值：复制值。
                    for _ in 1..targets.len() {
                        self.发射(操作::复制栈顶, 位置);
                    }
                    for t in targets {
                        self.编译存储目标(t, 位置)?;
                    }
                }
            }
            语句::增强赋值 { 目标, op, 值 } => {
                match 目标 {
                    表达式::名字(n) => {
                        self.编译加载(n, 位置);
                        self.编译表达式(值, 位置)?;
                        self.发射(操作::二元运算(*op), 位置);
                        self.编译存储(n, 位置);
                    }
                    表达式::属性 { 值: 对象, attr } => {
                        let o = self.新建隐藏("对象");
                        let t = self.新建隐藏("结果");
                        self.编译表达式(对象, 位置)?;
                        self.发射(操作::存储局部(o), 位置);
                        self.发射(操作::装载局部(o), 位置);
                        self.发射(操作::装载局部(o), 位置);
                        let n = self.驻留名称(attr);
                        self.发射(操作::装载属性(n), 位置);
                        self.编译表达式(值, 位置)?;
                        self.发射(操作::二元运算(*op), 位置);
                        self.发射(操作::存储局部(t), 位置);
                        self.发射(操作::装载局部(o), 位置);
                        self.发射(操作::装载局部(t), 位置);
                        self.发射(操作::存储属性(n), 位置);
                    }
                    表达式::下标形式 { 值: 对象, index } => {
                        let o = self.新建隐藏("对象");
                        let i = self.新建隐藏("下标");
                        let t = self.新建隐藏("结果");
                        self.编译表达式(对象, 位置)?;
                        self.发射(操作::存储局部(o), 位置);
                        self.编译表达式(index, 位置)?;
                        self.发射(操作::存储局部(i), 位置);
                        self.发射(操作::装载局部(o), 位置);
                        self.发射(操作::装载局部(i), 位置);
                        self.发射(操作::取项, 位置);
                        self.编译表达式(值, 位置)?;
                        self.发射(操作::二元运算(*op), 位置);
                        self.发射(操作::存储局部(t), 位置);
                        self.发射(操作::装载局部(o), 位置);
                        self.发射(操作::装载局部(i), 位置);
                        self.发射(操作::装载局部(t), 位置);
                        self.发射(操作::设项, 位置);
                    }
                    其他 => {
                        return Err(self.在位置错误(
                            位置,
                            format!("不支持对{}做增强赋值", 表达式种类(其他)),
                        ))
                    }
                }
            }
            语句::注解赋值 {
                目标,
                annotation: _,
                值,
            } => {
                if let Some(v) = 值 {
                    self.编译表达式(v, 位置)?;
                    self.编译存储目标(目标, 位置)?;
                }
            }
            语句::返回(值) => {
                // 返回值先存进隐藏槽：`退出转移` 会把栈一路弹回函数起始深度，
                // 直接留在栈上会被一起弹掉。
                let slot = self.新建隐藏("返回值");
                match 值 {
                    Some(v) => {
                        self.编译表达式(v, 位置)?;
                        self.发射(操作::存储局部(slot), 位置);
                    }
                    None => {
                        let c = self.驻留常量(值::空);
                        self.发射(操作::装载常量(c), 位置);
                        self.发射(操作::存储局部(slot), 位置);
                    }
                }
                self.退出转移(转移::返回, 位置)?;
                self.发射(操作::装载局部(slot), 位置);
                self.发射(操作::返回, 位置);
            }
            语句::删除(targets) => {
                for t in targets {
                    match t {
                        表达式::名字(n) => self.编译删除(n, 位置),
                        表达式::属性 { 值, attr } => {
                            self.编译表达式(值, 位置)?;
                            let n = self.驻留名称(attr);
                            self.发射(操作::删除属性(n), 位置);
                        }
                        表达式::下标形式 { 值, index } => {
                            self.编译表达式(值, 位置)?;
                            self.编译表达式(index, 位置)?;
                            self.发射(操作::删除项, 位置);
                        }
                        其他 => {
                            return Err(self.在位置错误(位置, format!("不能删除{}", 表达式种类(其他))))
                        }
                    }
                }
            }
            语句::空语句 => {}
            语句::跳出 => {
                self.退出转移(转移::跳出, 位置)?;
                let idx = self.发射跳转(操作::跳转(0), 位置);
                let has = self
                    .单元可变()
                    .loops
                    .last_mut()
                    .map(|l| l.break_jumps.push(idx))
                    .is_some();
                if !has {
                    return Err(self.在位置错误(位置, "「跳出」不在循环里".into()));
                }
            }
            语句::继续 => {
                self.退出转移(转移::继续, 位置)?;
                let idx = self.发射跳转(操作::跳转(0), 位置);
                let has = self
                    .单元可变()
                    .loops
                    .last_mut()
                    .map(|l| l.continue_jumps.push(idx))
                    .is_some();
                if !has {
                    return Err(self.在位置错误(位置, "「继续」不在循环里".into()));
                }
            }
            语句::如果 { test, body, orelse } => {
                self.编译表达式(test, 位置)?;
                let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
                self.编译语句列表(body)?;
                if !orelse.is_empty() {
                    let j2 = self.发射跳转(操作::跳转(0), 位置);
                    let else_start = self.此处();
                    self.补丁(j, else_start);
                    self.编译语句列表(orelse)?;
                    let end = self.此处();
                    self.补丁(j2, end);
                } else {
                    let end = self.此处();
                    self.补丁(j, end);
                }
            }
            语句::当 { test, body, orelse } => {
                let cont_target = self.此处();
                self.编译表达式(test, 位置)?;
                let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
                let base_hd = self.单元().handler_depth;
                let base_fin = self.单元().finally_stack.len();
                let target_depth = self.单元().depth;
                self.单元可变().loops.push(循环上下文 {
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                    target_depth,
                    base_hd,
                    base_fin,
                    cont_target,
                });
                self.编译语句列表(body)?;
                let loop_ctx = self.单元可变().loops.pop().unwrap();
                for cj in &loop_ctx.continue_jumps {
                    self.补丁(*cj, cont_target);
                }
                let back = self.发射跳转(操作::跳转(0), 位置);
                self.补丁(back, cont_target);
                let else_start = self.此处();
                self.补丁(j, else_start);
                self.编译语句列表(orelse)?;
                let end = self.此处();
                for bj in &loop_ctx.break_jumps {
                    self.补丁(*bj, end);
                }
            }
            语句::循环 {
                目标,
                iter,
                body,
                orelse,
                is_async,
            } => {
                self.编译表达式(iter, 位置)?;
                if *is_async {
                    self.发射(操作::取异步迭代器, 位置);
                } else {
                    self.发射(操作::取迭代器, 位置);
                }
                let iter_depth = self.单元().depth;
                let cont_target = self.此处();
                let for_iter = if *is_async {
                    self.发射跳转(操作::异步循环迭代(0), 位置)
                } else {
                    self.发射跳转(操作::循环迭代(0), 位置)
                };
                self.编译存储目标(目标, 位置)?;
                let base_hd = self.单元().handler_depth;
                let base_fin = self.单元().finally_stack.len();
                self.单元可变().loops.push(循环上下文 {
                    break_jumps: Vec::new(),
                    continue_jumps: Vec::new(),
                    target_depth: iter_depth - 1,
                    base_hd,
                    base_fin,
                    cont_target,
                });
                self.编译语句列表(body)?;
                let loop_ctx = self.单元可变().loops.pop().unwrap();
                for cj in &loop_ctx.continue_jumps {
                    self.补丁(*cj, cont_target);
                }
                let back = self.发射跳转(操作::跳转(0), 位置);
                self.补丁(back, cont_target);
                let end = self.此处();
                self.补丁(for_iter, end);
                self.编译语句列表(orelse)?;
                let after = self.此处();
                for bj in &loop_ctx.break_jumps {
                    self.补丁(*bj, after);
                }
            }
            语句::函数定义(f) => {
                let child = self
                    .sym
                    .节点作用域(stmt as *const Stmt as *const ())
                    .ok_or_else(|| self.在位置错误(位置, "找不到函数体的作用域".into()))?;
                self.编译函数定义(f, child, 位置)?;
            }
            语句::类定义(c) => {
                let child = self
                    .sym
                    .节点作用域(stmt as *const Stmt as *const ())
                    .ok_or_else(|| self.在位置错误(位置, "找不到类体的作用域".into()))?;
                self.编译类定义(c, child, 位置)?;
            }
            语句::导入 { names } => {
                for alias in names {
                    let n = self.驻留名称(&alias.名称);
                    self.发射(操作::导入(n), 位置);
                    let bind = alias.asname.clone().unwrap_or_else(|| {
                        alias.名称.split('.').next().unwrap_or("").to_string()
                    });
                    self.编译存储(&bind, 位置);
                }
            }
            语句::从导入 {
                module,
                names,
                level,
            } => {
                let m = self.驻留常量(值::文本(module.as_str().into()));
                for alias in names {
                    if alias.名称 == "*" {
                        self.发射(操作::导入星号 { module: m, level: *level }, 位置);
                        continue;
                    }
                    let n = self.驻留常量(值::文本(alias.名称.as_str().into()));
                    self.发射(
                        操作::从导入 {
                            module: m,
                            名称: n,
                            level: *level,
                        },
                        位置,
                    );
                    let bind = alias.asname.clone().unwrap_or_else(|| alias.名称.clone());
                    self.编译存储(&bind, 位置);
                }
            }
            // `全局`/`外层` 只是**声明**：名字归属在符号表阶段已定，运行时什么都不做。
            语句::全局(_) => {}
            语句::非局部(_) => {}
            语句::尝试 {
                body,
                handlers,
                orelse,
                finalbody,
            } => {
                self.编译尝试(body, handlers, orelse, finalbody, 位置)?;
            }
            语句::抛出 { exc, cause } => {
                match exc {
                    Some(e) => {
                        match cause {
                            Some(c) => {
                                // `抛出 异常 从 原因`：栈上先放原因，再放异常。
                                self.编译表达式(c, 位置)?;
                                self.编译表达式(e, 位置)?;
                                self.发射(操作::抛出源于, 位置);
                            }
                            None => {
                                self.编译表达式(e, 位置)?;
                                self.发射(操作::抛出, 位置);
                            }
                        }
                    }
                    None => {
                        self.发射(操作::重新抛出, 位置);
                    }
                }
            }
            语句::断言 { test, msg } => {
                self.编译表达式(test, 位置)?;
                let j = self.发射跳转(操作::弹出并真跳转(0), 位置);
                match msg {
                    Some(m) => {
                        self.编译表达式(m, 位置)?;
                        self.发射(操作::断言失败, 位置);
                    }
                    None => {
                        self.发射(操作::断言(None), 位置);
                    }
                }
                let end = self.此处();
                self.补丁(j, end);
            }
            语句::使用 {
                项目,
                body,
                is_async,
            } => {
                self.编译使用(项目, body, 位置, *is_async)?;
            }
            语句::匹配 { subject, cases } => {
                self.编译匹配(subject, cases, 位置)?;
            }
        }
        Ok(())
    }

    /// 处理 `跳出` / `继续` / `返回` 的收尾：
    /// 弹栈、弹处理器、把途经的 `finally` 体就地执行一遍。
    fn 退出转移(&mut self, action: 转移, 位置: 位置) -> Result<(), 编译错误> {
        let (base_depth, base_hd, base_fin) = match action {
            转移::返回 => (0, 0, 0),
            转移::跳出 | 转移::继续 => {
                let l = match self.单元().loops.last() {
                    Some(l) => l,
                    None => return Err(self.在位置错误(位置, "不在循环里".into())),
                };
                (l.target_depth, l.base_hd, l.base_fin)
            }
        };

        // 1. 弹掉循环/函数栈上的残留值。
        let d = self.单元().depth - base_depth;
        for _ in 0..d {
            self.发射(操作::弹出值, 位置);
        }
        self.单元可变().depth = base_depth;

        // 2. 途经的 `with` 块要调用 `__退出__`（CPython：离开 `with` 块
        //    一定会调用上下文管理器的 `__退出__`）。
        //    先取最内层的 `with`，逐个收尾。
        while self.单元().with_stack.len() > 0 {
            let ctx = self.单元可变().with_stack.pop().unwrap();
            if ctx.是异步 {
                self.发射(操作::结束异步使用 { 退出槽: ctx.exit_slot }, 位置);
            } else {
                self.发射(操作::结束使用 { 退出槽: ctx.exit_slot }, 位置);
            }
        }

        // 3. 弹掉途经的所有运行时处理器。
        let pops = self.单元().handler_depth - base_hd;
        for _ in 0..pops {
            self.发射弹出处理器(位置);
        }

        // 4. 就地执行途经的 `finally` 体（从最内层到最外层）。
        while self.单元().finally_stack.len() > base_fin {
            let info = self.单元可变().finally_stack.pop().unwrap();
            self.编译语句列表(&info.函数体)?;
        }
        Ok(())
    }

    fn 编译尝试(
        &mut self,
        body: &[Stmt],
        handlers: &[捕获处理器],
        orelse: &[Stmt],
        finalbody: &[Stmt],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        let has_finally = !finalbody.is_empty();
        let has_except = !handlers.is_empty();
        let base_hd = self.单元().handler_depth;
        let base_depth = self.单元().depth;
        let fin_stack_base = self.单元().finally_stack.len();

        // `finally` 体要复制多份，先登记。
        if has_finally {
            self.单元可变().finally_stack.push(最终信息 {
                函数体: finalbody.to_vec(),
            });
        }

        // 运行时处理器：`finally` 在下、`except` 在上。
        let mut finally_handler_idx = 0usize;
        if has_finally {
            finally_handler_idx = self.此处();
            self.发射压入处理器(0, 处理器种类::最终, None, 位置);
        }
        let mut dis补丁_target = 0usize;
        if has_except {
            dis补丁_target = self.此处();
            self.发射压入处理器(dis补丁_target, 处理器种类::捕获, None, 位置);
        }

        // —— 正常路径 ——
        let mut handler_end_jumps = Vec::new();
        self.编译语句列表(body)?;
        if has_except {
            self.发射弹出处理器(位置);
        }
        self.编译语句列表(orelse)?;
        if has_finally {
            self.发射弹出处理器(位置);
        }
        let to_finally = if has_finally {
            Some(self.发射跳转(操作::跳转(0), 位置))
        } else {
            // 没有 `finally` 时也要跳过下面的异常分派块，否则正常走完的
            // `尝试` 会直接掉进 `捕获` 的匹配代码里。
            handler_end_jumps.push(self.发射跳转(操作::跳转(0), 位置));
            None
        };

        // —— 异常分派块 ——
        if has_except {
            let dis补丁_addr = self.此处();
            self.补丁处理器(dis补丁_target, dis补丁_addr);
            // 运行时栈：[异常值]
            self.单元可变().handler_depth = base_hd + if has_finally { 1 } else { 0 } + 1;
            self.单元可变().depth = base_depth + 1;
            if handlers.iter().any(|h| h.is_group) {
                // `捕获*`：不「先匹配先赢」，而是每个分支都拆一遍异常组。
                self.编译星号分派(
                    handlers,
                    base_hd,
                    base_depth,
                    has_finally,
                    位置,
                    &mut handler_end_jumps,
                )?;
            } else {
                // 每个处理器：类型判断 → 不匹配跳到下一个判断 → 匹配则执行体。
                // 最后一个判断不匹配时跳到统一的 `Raise`。
                let mut pending_fail: Vec<usize> = Vec::new();
                for h in handlers {
                // 上一个判断不匹配时，跳到本次判断的起点。
                let check_addr = self.此处();
                for idx in pending_fail.drain(..) {
                    self.补丁检查失败(idx, check_addr);
                }
                let bind_slot = self.新建隐藏("异常");
                let jump = match &h.typ {
                    Some(t) => {
                        self.编译表达式(t, 位置)?;
                        let idx = self.发射跳转(
                            操作::检查异常 {
                                目标: 0,
                                绑定: Some(bind_slot),
                                失败目标: 0,
                            },
                            位置,
                        );
                        // 只有带类型的 `except` 会「不匹配」，裸 `except` 必定匹配。
                        pending_fail.push(idx);
                        idx
                    }
                    None => self.发射跳转(
                        操作::捕获全部 {
                            目标: 0,
                            绑定: Some(bind_slot),
                        },
                        位置,
                    ),
                };
                // 处理器体
                let body_start = self.此处();
                self.补丁(jump, body_start);
                // 匹配成功后 VM 已经弹掉 `except` 处理器，这里对齐编译期的深度记账。
                self.单元可变().handler_depth = base_hd + if has_finally { 1 } else { 0 };
                // 栈上还留着一个异常值，先丢掉。
                self.发射(操作::弹出值, 位置);
                self.单元可变().depth -= 1;
                if let Some(名称) = &h.名称 {
                    self.发射(操作::装载局部(bind_slot), 位置);
                    self.编译存储(名称, 位置);
                }
                self.编译语句列表(&h.函数体)?;
                // 处理器体正常结束：退出「正在处理」状态，让后续抛出的异常
                // 不再把这里捕获的异常当成 `__上下文__`。
                self.发射(操作::弹出异常, 位置);
                // `except` 处理器已被弹出；若有 `finally` 再弹一层。
                if has_finally {
                    self.发射弹出处理器(位置);
                }
                handler_end_jumps.push(self.发射跳转(操作::跳转(0), 位置));
            }
            // 全部不匹配：`except` 处理器已被弹出，原样抛出。
            let raise_addr = self.此处();
            for idx in pending_fail.drain(..) {
                self.补丁检查失败(idx, raise_addr);
            }
            self.发射(操作::抛出, 位置);
            } // 非 `捕获*` 的分派
        }

        // —— `finally` 的正常副本 ——
        if has_finally {
            self.单元可变().finally_stack.truncate(fin_stack_base);
            self.单元可变().handler_depth = base_hd;
            self.单元可变().depth = base_depth;
            self.补丁(to_finally.unwrap(), self.此处());
            self.编译语句列表(finalbody)?;
            let j = self.发射跳转(操作::跳转(0), 位置);
            handler_end_jumps.push(j);

            // —— `finally` 的异常副本（运行期异常的落点）——
            self.单元可变().depth = base_depth + 1;
            let exc_start = self.此处();
            self.补丁处理器(finally_handler_idx, exc_start);
            self.编译语句列表(finalbody)?;
            self.发射(操作::抛出, 位置);
            self.单元可变().depth = base_depth;
        } else {
            self.单元可变().finally_stack.truncate(fin_stack_base);
        }

        // 收尾：所有跳转都落到这里。
        let after_all = self.此处();
        for j in handler_end_jumps {
            self.补丁(j, after_all);
        }
        self.单元可变().handler_depth = base_hd;
        self.单元可变().depth = base_depth;
        Ok(())
    }

    /// 生成 `捕获*` 的分派块。
    ///
    /// 结构：每个分支一条 `检查星号`（把认领到的子异常写进绑定槽、
    /// 把剩余的写进共享的「剩余」槽）；分支体结束后跳到下一个分支的
    /// 判断，而不是像普通 `except` 那样直接跳出——这样同一组里的
    /// 其它子异常还能被后面的分支认领。最后用 `星号结束` 统一收尾：
    /// 还有没人认领的子异常就重新抛出。
    fn 编译星号分派(
        &mut self,
        handlers: &[crate::语法树::捕获处理器],
        base_hd: usize,
        base_depth: i32,
        has_finally: bool,
        位置: 位置,
        handler_end_jumps: &mut Vec<usize>,
    ) -> Result<(), 编译错误> {
        let rest_slot = self.新建隐藏("剩余异常");
        let mut pending_fail: Vec<usize> = Vec::new();
        let mut pending_body: Vec<usize> = Vec::new();
        for h in handlers {
            // 上一个分支不匹配、或上一个分支体执行完，都到这里继续拆。
            let check_addr = self.此处();
            for idx in pending_fail.drain(..) {
                self.补丁检查失败(idx, check_addr);
            }
            for idx in pending_body.drain(..) {
                self.补丁(idx, check_addr);
            }
            let bind_slot = self.新建隐藏("异常组");
            match &h.typ {
                Some(t) => {
                    self.编译表达式(t, 位置)?;
                    let idx = self.发射跳转(
                        操作::检查星号 {
                            目标: 0,
                            失败目标: 0,
                            绑定: bind_slot,
                            剩余: rest_slot,
                        },
                        位置,
                    );
                    pending_fail.push(idx);
                    let body_start = self.此处();
                    self.补丁(idx, body_start);
                }
                None => {
                    // CPython 不允许 `捕获*:` 不带类别；这里退化成「全部匹配」。
                    let idx = self.发射跳转(
                        操作::捕获全部 {
                            目标: 0,
                            绑定: Some(bind_slot),
                        },
                        位置,
                    );
                    let body_start = self.此处();
                    self.补丁(idx, body_start);
                }
            }
            self.单元可变().handler_depth = base_hd + if has_finally { 1 } else { 0 };
            // 注意：异常值**留在栈上**，后面分支还要继续拆，分支体不弹它。
            if let Some(名称) = &h.名称 {
                self.发射(操作::装载局部(bind_slot), 位置);
                self.编译存储(名称, 位置);
            }
            self.编译语句列表(&h.函数体)?;
            self.发射(操作::弹出异常, 位置);
            if has_finally {
                self.发射弹出处理器(位置);
            }
            pending_body.push(self.发射跳转(操作::跳转(0), 位置));
        }
        // 所有分支都不认领：落到收尾，由 `星号结束` 决定是否重抛。
        let star_end = self.此处();
        for idx in pending_fail.drain(..) {
            self.补丁检查失败(idx, star_end);
        }
        for idx in pending_body.drain(..) {
            self.补丁(idx, star_end);
        }
        self.发射(操作::星号结束 { 剩余: rest_slot }, 位置);
        self.单元可变().depth = base_depth;
        handler_end_jumps.push(self.发射跳转(操作::跳转(0), 位置));
        Ok(())
    }

    fn 编译函数定义(        &mut self,
        f: &函数定义,
        scope: usize,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        // 1. 函数体（编译期生成子单元）。
        let qualname = f.名称.clone();
        let code_idx = self.编译函数体(f, scope, &qualname, 位置)?;
        let closure = self.闭包(scope);

        // 2. 装饰器表达式（源码顺序求值）。
        let mut dec_slots = Vec::new();
        for d in &f.装饰器 {
            let slot = self.新建隐藏("装饰器");
            self.编译表达式(d, 位置)?;
            self.发射(操作::存储局部(slot), 位置);
            dec_slots.push(slot);
        }

        // 3. 默认值（运行时求值，压在栈上）。
        for d in &f.实参.默认值 {
            self.编译表达式(d, 位置)?;
        }
        let mut nkwdefaults = 0usize;
        for d in &f.实参.kw_defaults {
            if let Some(d) = d {
                self.编译表达式(d, 位置)?;
                nkwdefaults += 1;
            }
        }

        // 4. 创建函数。
        let mut fl = 0u32;
        if f.实参.vararg.is_some() {
            fl |= flags::可变参数标志;
        }
        if f.实参.kwarg.is_some() {
            fl |= flags::可变关键字参数标志;
        }
        self.发射(
            操作::创建函数 {
                代码: code_idx,
                默认值个数: f.实参.默认值.len(),
                仅关键字默认值个数: nkwdefaults,
                标志: fl,
                闭包: closure,
            },
            位置,
        );
        let fslot = self.新建隐藏("函数");
        self.发射(操作::存储局部(fslot), 位置);

        // 5. 装饰器逆序应用。
        for slot in dec_slots.into_iter().rev() {
            self.发射(操作::装载局部(slot), 位置);
            self.发射(操作::装载局部(fslot), 位置);
            self.发射(操作::调用(1), 位置);
            self.发射(操作::存储局部(fslot), 位置);
        }

        // 6. 绑定到名字。
        self.发射(操作::装载局部(fslot), 位置);
        self.编译存储(&f.名称, 位置);
        Ok(())
    }

    /// 编译函数体为一个子单元，返回它在父单元 `children` 里的下标。
    fn 编译函数体(
        &mut self,
        f: &函数定义,
        scope: usize,
        qualname: &str,
        位置: 位置,
    ) -> Result<usize, 编译错误> {
        let mut 单元 = self.新建单元(scope, &f.名称, qualname, 位置.行);
        // 形参信息要在指令生成前写好。
        let mut argnames: Vec<String> = Vec::new();
        argnames.extend(f.实参.posonly.iter().cloned());
        argnames.extend(f.实参.实参.iter().cloned());
        let kwonlynames: Vec<String> = f.实参.kwonly.clone();
        let varargname = f.实参.vararg.clone();
        let kwargname = f.实参.kwarg.clone();
        let argcount = argnames.len();
        let posonlyargcount = f.实参.posonly.len();
        let kwonlyargcount = kwonlynames.len();
        let mut fl = if f.是异步 {
            // 协程在实现上就是生成器：既能被 等待 驱动，也能被 循环 迭代。
            crate::字节码::flags::协程标志 | crate::字节码::flags::生成器标志
        } else {
            0u32
        };
        if varargname.is_some() {
            fl |= flags::可变参数标志;
        }
        if kwargname.is_some() {
            fl |= flags::可变关键字参数标志;
        }
        单元.参数名表 = argnames;
        单元.仅关键字参数名表 = kwonlynames;
        单元.可变参数名 = varargname;
        单元.可变关键字参数名 = kwargname;
        单元.参数个数 = argcount;
        单元.位置参数个数 = posonlyargcount;
        单元.仅关键字参数个数 = kwonlyargcount;
        单元.标志 = fl;

        self.单元s.push(单元);
        self.编译语句列表(&f.函数体)?;
        // 隐式返回空值。
        { let c = self.驻留常量(值::空); self.发射(操作::装载常量(c), 位置); }
        self.发射(操作::返回, 位置);
        self.弹出单元()
    }

    /// 计算子作用域需要的闭包单元在外层帧里的下标。
    fn 闭包(&self, scope: usize) -> Vec<usize> {
        let child = self.sym.作用域(scope);
        let parent_idx = match child.parent {
            Some(p) => p,
            None => return Vec::new(),
        };
        let parent = self.sym.作用域(parent_idx);
        let mut 输出 = Vec::new();
        for 名称 in &child.自由变量表 {
            let idx = if let Some(p) = parent.自由变量表.iter().position(|n| n == 名称) {
                p
            } else if let Some(p) = parent.单元变量表.iter().position(|n| n == 名称) {
                parent.自由变量表.len() + p
            } else {
                // 理论上不会发生：符号表保证父作用域持有该名字。
                0
            };
            输出.push(idx);
        }
        输出
    }

    fn 编译类定义(
        &mut self,
        c: &类定义,
        scope: usize,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        // 1. 类体（编译期生成子单元）。
        let code_idx = self.编译类体(c, scope, &c.名称, 位置)?;

        // 2. 基类（运行时求值，压在栈上）。
        for b in &c.基类 {
            self.编译表达式(b, 位置)?;
        }
        // 2b. 类关键字（`元类=...`、`__初始化子类__` 的额外参数）。
        for kw in &c.keywords {
            self.编译表达式(&kw.值项, 位置)?;
        }
        let kw_names: Vec<usize> = c
            .keywords
            .iter()
            .map(|kw| self.驻留名称(&kw.名称))
            .collect();
        let name_idx = self.驻留常量(值::文本(c.名称.as_str().into()));

        // 3. 装饰器。
        let mut dec_slots = Vec::new();
        for d in &c.装饰器 {
            let slot = self.新建隐藏("装饰器");
            self.编译表达式(d, 位置)?;
            self.发射(操作::存储局部(slot), 位置);
            dec_slots.push(slot);
        }

        // 4. 创建类。
        self.发射(
            操作::创建类 {
                代码: code_idx,
                基类个数: c.基类.len(),
                名称: name_idx,
                关键字名: kw_names,
            },
            位置,
        );
        let cslot = self.新建隐藏("类");
        self.发射(操作::存储局部(cslot), 位置);

        for slot in dec_slots.into_iter().rev() {
            self.发射(操作::装载局部(slot), 位置);
            self.发射(操作::装载局部(cslot), 位置);
            self.发射(操作::调用(1), 位置);
            self.发射(操作::存储局部(cslot), 位置);
        }
        self.发射(操作::装载局部(cslot), 位置);
        self.编译存储(&c.名称, 位置);
        Ok(())
    }

    fn 编译类体(
        &mut self,
        c: &类定义,
        scope: usize,
        qualname: &str,
        位置: 位置,
    ) -> Result<usize, 编译错误> {
        let 单元 = self.新建单元(scope, &c.名称, qualname, 位置.行);
        self.单元s.push(单元);
        self.编译语句列表(&c.函数体)?;
        { let c = self.驻留常量(值::空); self.发射(操作::装载常量(c), 位置); }
        self.发射(操作::返回, 位置);
        self.弹出单元()
    }

    fn 编译使用(
        &mut self,
        项目: &[使用项],
        body: &[Stmt],
        位置: 位置,
        is_async: bool,
    ) -> Result<(), 编译错误> {
        if 项目.is_empty() {
            return self.编译语句列表(body);
        }
        // 多个 `with` 项按 Python 语义嵌套。
        let item = &项目[0];
        self.编译表达式(&item.上下文, 位置)?;
        if is_async {
            self.发射(操作::建立异步使用, 位置);
        } else {
            self.发射(操作::建立使用, 位置);
        }
        // 栈：[退出可调用, 进入结果]
        let exit_slot = self.新建隐藏("退出");
        self.发射(操作::存储局部(exit_slot), 位置);
        match &item.optional_vars {
            Some(v) => self.编译存储目标(v, 位置)?,
            None => {
                self.发射(操作::弹出值, 位置);
            }
        }
        let kind = if is_async {
            处理器种类::异步使用
        } else {
            处理器种类::使用
        };
        // 处理器先登记，目标地址等 `with` 体编译完再回填——异常被
        // `__退出__` 抑制时应跳到 `with` 之后的代码，而不是 `with` 开头。
        let handler_idx = self.此处();
        self.发射压入处理器(0, kind, Some(exit_slot), 位置);
        // 登记 `with` 上下文：`跳出`/`继续` 离开时要先调用 `__退出__`。
        self.单元可变().with_stack.push(使用上下文 {
            exit_slot,
            是异步: is_async,
        });
        if 项目.len() > 1 {
            self.编译使用(&项目[1..], body, 位置, is_async)?;
        } else {
            self.编译语句列表(body)?;
        }
        // 正常路径：弹出处理器并调用 `__退出__`。
        self.发射弹出处理器(位置);
        if is_async {
            self.发射(操作::结束异步使用 { 退出槽: exit_slot }, 位置);
        } else {
            self.发射(操作::结束使用 { 退出槽: exit_slot }, 位置);
        }
        self.单元可变().with_stack.pop();
        let after = self.此处();
        self.补丁处理器(handler_idx, after);
        // 异常路径：虚拟机已经调用过 `__退出__`，直接落到这里。
        Ok(())
    }

    fn 编译匹配(
        &mut self,
        subject: &表达式,
        cases: &[匹配分支],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        let subj_slot = self.新建隐藏("匹配对象");
        self.编译表达式(subject, 位置)?;
        self.发射(操作::存储局部(subj_slot), 位置);

        let mut end_jumps = Vec::new();
        for case in cases {
            self.编译模式测试(&case.pattern, subj_slot, 位置)?;
            let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
            let mut guard_fail = None;
            if let Some(g) = &case.guard {
                self.编译表达式(g, 位置)?;
                guard_fail = Some(self.发射跳转(操作::弹出并假跳转(0), 位置));
            }
            self.编译语句列表(&case.函数体)?;
            let end_j = self.发射跳转(操作::跳转(0), 位置);
            end_jumps.push(end_j);
            // 本分支不成立 → 下一个分支。
            let next_case = self.此处();
            self.补丁(j, next_case);
            if let Some(g) = guard_fail {
                self.补丁(g, next_case);
            }
        }
        // 没有任何分支匹配。
        let end = self.此处();
        for j in end_jumps {
            self.补丁(j, end);
        }
        Ok(())
    }

    /// 编译模式测试，结束时栈上留一个布尔值。
    fn 编译模式测试(
        &mut self,
        pat: &模式节点,
        subj_slot: usize,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        match pat {
            模式节点::通配 => {
                { let c = self.驻留常量(值::布尔(true)); self.发射(操作::装载常量(c), 位置); }
            }
            模式节点::值(e) => {
                self.发射(操作::装载局部(subj_slot), 位置);
                self.编译表达式(e, 位置)?;
                self.发射(操作::比较(比较运算::相等), 位置);
            }
            模式节点::捕获(名称) => {
                self.发射(操作::装载局部(subj_slot), 位置);
                self.编译存储(名称, 位置);
                { let c = self.驻留常量(值::布尔(true)); self.发射(操作::装载常量(c), 位置); }
            }
            模式节点::或(ps) => {
                let mut end = Vec::new();
                for (i, p) in ps.iter().enumerate() {
                    self.编译模式测试(p, subj_slot, 位置)?;
                    let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
                    // 成功：留下真并跳出。
                    {
                        let c = self.驻留常量(值::布尔(true));
                        self.发射(操作::装载常量(c), 位置);
                    }
                    end.push(self.发射跳转(操作::跳转(0), 位置));
                    let next = self.此处();
                    self.补丁(j, next);
                    if i + 1 == ps.len() {
                        let c = self.驻留常量(值::布尔(false));
                        self.发射(操作::装载常量(c), 位置);
                    }
                }
                let fin = self.此处();
                for j in end {
                    self.补丁(j, fin);
                }
            }
            模式节点::序列(ps) => {
                // 星号捕获只允许出现在最后一个位置。
                let star_at = ps.iter().position(|p| {
                    matches!(p, 模式节点::捕获(n) if n.starts_with('*'))
                });
                if let Some(i) = star_at {
                    if i + 1 != ps.len() {
                        return Err(self.在位置错误(位置, "星号捕获只能出现在序列模式的最后".into()));
                    }
                }
                // 先比长度（有星号时只要求不短于固定元素数），再逐个匹配元素；任一失败 → 假。
                let mut fails = Vec::new();
                self.发射(操作::装载局部(subj_slot), 位置);
                self.发射(操作::取长度, 位置);
                let need = star_at.map(|i| i).unwrap_or(ps.len());
                {
                    let c = self.驻留常量(值::整数(need as i64));
                    self.发射(操作::装载常量(c), 位置);
                }
                let cmp = if star_at.is_some() { 比较运算::大于等于 } else { 比较运算::相等 };
                self.发射(操作::比较(cmp), 位置);
                fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                let tmp = self.新建隐藏("元素");
                for (i, p) in ps.iter().enumerate() {
                    if let 模式节点::捕获(名称) = p {
                        if let Some(rest) = 名称.strip_prefix('*') {
                            // 绑定剩余元素：对象[起始:长度]
                            self.发射(操作::装载局部(subj_slot), 位置);
                            {
                                let c = self.驻留常量(值::整数(i as i64));
                                self.发射(操作::装载常量(c), 位置);
                            }
                            self.发射(操作::装载局部(subj_slot), 位置);
                            self.发射(操作::取长度, 位置);
                            {
                                let c = self.驻留常量(值::整数(1));
                                self.发射(操作::装载常量(c), 位置);
                            }
                            self.发射(操作::构建切片, 位置);
                            self.发射(操作::取项, 位置);
                            self.编译存储(rest, 位置);
                            continue;
                        }
                    }
                    self.发射(操作::装载局部(subj_slot), 位置);
                    {
                        let c = self.驻留常量(值::整数(i as i64));
                        self.发射(操作::装载常量(c), 位置);
                    }
                    self.发射(操作::取项, 位置);
                    self.发射(操作::存储局部(tmp), 位置);
                    self.编译模式测试(p, tmp, 位置)?;
                    fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                }
                {
                    let c = self.驻留常量(值::布尔(true));
                    self.发射(操作::装载常量(c), 位置);
                }
                let ok_end = self.发射跳转(操作::跳转(0), 位置);
                let fail_label = self.此处();
                for j in fails {
                    self.补丁(j, fail_label);
                }
                let c = self.驻留常量(值::布尔(false));
                self.发射(操作::装载常量(c), 位置);
                let fin = self.此处();
                self.补丁(ok_end, fin);
            }
            模式节点::映射(pairs, rest) => {
                // 键必须存在且值匹配；`**名字` 暂时捕获整份字典拷贝（近似）。
                let mut fails = Vec::new();
                let tmp = self.新建隐藏("映射值");
                for (key, val) in pairs {
                    // `键 在 对象` 的求值顺序：先键后对象（Compare(In) 取 [键, 对象]）。
                    self.编译表达式(key, 位置)?;
                    self.发射(操作::装载局部(subj_slot), 位置);
                    self.发射(操作::比较(比较运算::在), 位置);
                    fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                    self.发射(操作::装载局部(subj_slot), 位置);
                    self.编译表达式(key, 位置)?;
                    self.发射(操作::取项, 位置);
                    self.发射(操作::存储局部(tmp), 位置);
                    self.编译模式测试(val, tmp, 位置)?;
                    fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                }
                if let Some(rest_pat) = rest {
                    self.发射(操作::装载局部(subj_slot), 位置);
                    match rest_pat.as_ref() {
                        模式节点::通配 => {
                            self.发射(操作::弹出值, 位置);
                        }
                        模式节点::捕获(名称) => {
                            self.编译存储(名称, 位置);
                        }
                        _ => {
                            self.发射(操作::弹出值, 位置);
                        }
                    }
                }
                {
                    let c = self.驻留常量(值::布尔(true));
                    self.发射(操作::装载常量(c), 位置);
                }
                let ok_end = self.发射跳转(操作::跳转(0), 位置);
                let fail_label = self.此处();
                for j in fails {
                    self.补丁(j, fail_label);
                }
                let c = self.驻留常量(值::布尔(false));
                self.发射(操作::装载常量(c), 位置);
                let fin = self.此处();
                self.补丁(ok_end, fin);
            }
            模式节点::类 { 类, 实参, kwd_attrs } => {
                if !实参.is_empty() {
                    return Err(self.在位置错误(
                        位置,
                        "类模式的按位置参数暂不支持（请用 属性=模式 的形式）".into(),
                    ));
                }
                let mut fails = Vec::new();
                // 是否实例(对象, 类)
                let isinst = 表达式::名字("是否实例".to_string());
                self.编译表达式(&isinst, 位置)?;
                self.发射(操作::装载局部(subj_slot), 位置);
                self.编译表达式(类, 位置)?;
                self.发射(操作::调用(2), 位置);
                fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                let tmp = self.新建隐藏("属性");
                for (attr, pat) in kwd_attrs {
                    self.发射(操作::装载局部(subj_slot), 位置);
                    let n = self.驻留名称(attr);
                    self.发射(操作::装载属性(n), 位置);
                    self.发射(操作::存储局部(tmp), 位置);
                    self.编译模式测试(pat, tmp, 位置)?;
                    fails.push(self.发射跳转(操作::弹出并假跳转(0), 位置));
                }
                {
                    let c = self.驻留常量(值::布尔(true));
                    self.发射(操作::装载常量(c), 位置);
                }
                let ok_end = self.发射跳转(操作::跳转(0), 位置);
                let fail_label = self.此处();
                for j in fails {
                    self.补丁(j, fail_label);
                }
                let c = self.驻留常量(值::布尔(false));
                self.发射(操作::装载常量(c), 位置);
                let fin = self.此处();
                self.补丁(ok_end, fin);
            }
            模式节点::映射(_, _) | 模式节点::类 { .. } => {
                return Err(self.在位置错误(位置, "暂不支持这种匹配模式".into()));
            }
        }
        Ok(())
    }

    // —— 表达式 ——

    fn 编译表达式(&mut self, e: &表达式, 位置: 位置) -> Result<(), 编译错误> {
        match e {
            表达式::布尔(b) => {
                let c = self.驻留常量(值::布尔(*b));
                self.发射(操作::装载常量(c), 位置);
            }
            表达式::None => {
                let c = self.驻留常量(值::空);
                self.发射(操作::装载常量(c), 位置);
            }
            表达式::整数(i) => {
                let c = self.驻留常量(值::整数(*i));
                self.发射(操作::装载常量(c), 位置);
            }
            表达式::浮点(f) => {
                let c = self.驻留常量(值::浮点(*f));
                self.发射(操作::装载常量(c), 位置);
            }
            表达式::文本(s) => {
                let c = self.驻留常量(值::文本(s.as_str().into()));
                self.发射(操作::装载常量(c), 位置);
            }
            表达式::格式文本(parts) => {
                for p in parts {
                    match p {
                        格式化部分::字面(s) => {
                            let c = self.驻留常量(值::文本(s.as_str().into()));
                            self.发射(操作::装载常量(c), 位置);
                        }
                        格式化部分::表达式(x) => {
                            self.编译表达式(x, 位置)?;
                            let s = self.驻留常量(值::文本(Rc::from("")));
                            self.发射(操作::装载常量(s), 位置);
                            self.发射(操作::格式化值(0), 位置);
                        }
                        格式化部分::表达式转换(x, ch) => {
                            self.编译表达式(x, 位置)?;
                            let s = self.驻留常量(值::文本(Rc::from("")));
                            self.发射(操作::装载常量(s), 位置);
                            let code = match ch {
                                'r' => 2u8,
                                'a' => 3u8,
                                _ => 1u8,
                            };
                            self.发射(操作::格式化值(code), 位置);
                        }
                        格式化部分::表达式格式(x, spec) => {
                            self.编译表达式(x, 位置)?;
                            let s = self.驻留常量(值::文本(Rc::from(spec.as_str())));
                            self.发射(操作::装载常量(s), 位置);
                            self.发射(操作::格式化值(0), 位置);
                        }
                    }
                }
                self.发射(操作::构建文本(parts.len()), 位置);
            }
            表达式::名字(n) => self.编译加载(n, 位置),
            表达式::属性 { 值, attr } => {
                self.编译表达式(值, 位置)?;
                let n = self.驻留名称(attr);
                self.发射(操作::装载属性(n), 位置);
            }
            表达式::调用 {
                函数,
                实参,
                keywords,
            } => self.编译调用(函数, 实参, keywords, 位置)?,
            表达式::下标形式 { 值, index } => {
                self.编译表达式(值, 位置)?;
                self.编译表达式(index, 位置)?;
                self.发射(操作::取项, 位置);
            }
            表达式::元组(elts) => {
                if elts.iter().any(|e| matches!(e, 表达式::星号(_))) {
                    self.编译带星显示(elts, true, 位置)?;
                } else {
                    for e in elts {
                        self.编译表达式(e, 位置)?;
                    }
                    self.发射(操作::构建元组(elts.len()), 位置);
                }
            }
            表达式::列表(elts) => {
                if elts.iter().any(|e| matches!(e, 表达式::星号(_))) {
                    self.编译带星显示(elts, false, 位置)?;
                } else {
                    for e in elts {
                        self.编译表达式(e, 位置)?;
                    }
                    self.发射(操作::构建列表(elts.len()), 位置);
                }
            }
            表达式::集合(elts) => {
                for e in elts {
                    self.编译表达式(e, 位置)?;
                }
                self.发射(操作::构建集合(elts.len()), 位置);
            }
            表达式::字典(项目) => {
                // 用隐藏局部变量累积：既支持普通键值对，也支持 `**` 解包（可交错出现）。
                let slot = self.新建隐藏("字典");
                self.发射(操作::构建字典(0), 位置);
                self.发射(操作::存储局部(slot), 位置);
                for (k, v) in 项目 {
                    match k {
                        Some(k) => {
                            self.编译表达式(k, 位置)?;
                            self.编译表达式(v, 位置)?;
                            self.发射(操作::字典设项(slot), 位置);
                        }
                        None => {
                            self.编译表达式(v, 位置)?;
                            self.发射(操作::字典更新(slot), 位置);
                        }
                    }
                }
                self.发射(操作::装载局部(slot), 位置);
            }
            表达式::切片 { lower, upper, step } => {
                for part in [lower, upper, step] {
                    match part {
                        Some(x) => self.编译表达式(x, 位置)?,
                        None => {
                            let c = self.驻留常量(值::空);
                            self.发射(操作::装载常量(c), 位置);
                        }
                    }
                }
                self.发射(操作::构建切片, 位置);
            }
            表达式::二元运算 { left, op, right } => {
                self.编译表达式(left, 位置)?;
                self.编译表达式(right, 位置)?;
                self.发射(操作::二元运算(*op), 位置);
            }
            表达式::一元运算 { op, operand } => {
                self.编译表达式(operand, 位置)?;
                self.发射(操作::一元运算(*op), 位置);
            }
            表达式::布尔运算 { op, values } => self.编译布尔运算(*op, values, 位置)?,
            表达式::比较 {
                left,
                ops,
                comparators,
            } => self.编译比较(left, ops, comparators, 位置)?,
            表达式::条件表达式 { test, body, orelse } => {
                self.编译表达式(test, 位置)?;
                let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
                self.编译表达式(body, 位置)?;
                let j2 = self.发射跳转(操作::跳转(0), 位置);
                let else_start = self.此处();
                self.补丁(j, else_start);
                self.编译表达式(orelse, 位置)?;
                let end = self.此处();
                self.补丁(j2, end);
            }
            表达式::匿名函数 { 实参, body } => {
                let scope = self
                    .sym
                    .节点作用域(e as *const 表达式 as *const ())
                    .ok_or_else(|| self.在位置错误(位置, "找不到匿名函数的作用域".into()))?;
                self.编译匿名函数(实参, body, scope, 位置)?;
            }
            表达式::推导 {
                种类,
                elt,
                值,
                generators,
            } => self.编译推导式(
                *种类,
                elt,
                值,
                generators,
                e as *const 表达式 as *const (),
                位置,
            )?,
            表达式::星号(v) => self.编译表达式(v, 位置)?,
            表达式::让出自(inner) => {
                // `让出自 e`：把 `e` 的每个元素依次让出，并把子生成器的
                // 返回值（以及 `发送`/`抛入`）转发出去。运行时由
                // `操作::YieldFrom` 接管（生成器委托，普通迭代器也能用）。
                self.编译表达式(inner, 位置)?;
                self.单元可变().has_yield = true;
                self.发射(操作::让出自, 位置);
            }
            表达式::让出(v) => {
                match v {
                    Some(v) => self.编译表达式(v, 位置)?,
                    None => {
                        let c = self.驻留常量(值::空);
                        self.发射(操作::装载常量(c), 位置);
                    }
                }
                self.单元可变().has_yield = true;
                self.发射(操作::让出, 位置);
                // `让出` 表达式的值由**恢复生成器时**压栈：`发送(x)` 送进来的
                // `x`，普通的 `下一个()` 送进来的 `空`。这里不额外压常量。
            }
            表达式::等待(v) => {
                self.编译表达式(v, 位置)?;
                self.发射(操作::等待值, 位置);
            }
            表达式::命名表达式 { 目标, 值 } => {
                self.编译表达式(值, 位置)?;
                self.发射(操作::复制栈顶, 位置);
                self.编译存储目标(目标, 位置)?;
            }
        }
        Ok(())
    }

    /// 含 `*` 的元组/列表字面量：用「隐藏列表 + 追加/扩展」拼出来。
    fn 编译带星显示(
        &mut self,
        elts: &[表达式],
        as_tuple: bool,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        let slot = self.新建隐藏("展开");
        self.发射(操作::构建列表(0), 位置);
        self.发射(操作::存储局部(slot), 位置);
        for e in elts {
            match e {
                表达式::星号(inner) => {
                    self.编译表达式(inner, 位置)?;
                    self.发射(操作::列表扩展(slot), 位置);
                }
                其他 => {
                    self.编译表达式(其他, 位置)?;
                    self.发射(操作::列表添加(slot), 位置);
                }
            }
        }
        self.发射(操作::装载局部(slot), 位置);
        if as_tuple {
            self.发射(操作::列表转元组, 位置);
        }
        Ok(())
    }

    /// 布尔运算：结果保留**真实的操作数**（Python 语义）。
    fn 编译布尔运算(
        &mut self,
        op: 布尔运算,
        values: &[表达式],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if values.is_empty() {
            let c = self.驻留常量(值::布尔(true));
            self.发射(操作::装载常量(c), 位置);
            return Ok(());
        }
        self.编译表达式(&values[0], 位置)?;
        for v in &values[1..] {
            self.发射(操作::复制栈顶, 位置);
            let j = match op {
                布尔运算::与 => self.发射跳转(操作::弹出并假跳转(0), 位置),
                布尔运算::或 => self.发射跳转(操作::弹出并真跳转(0), 位置),
            };
            self.发射(操作::弹出值, 位置);
            self.编译表达式(v, 位置)?;
            let end = self.此处();
            self.补丁(j, end);
        }
        Ok(())
    }

    /// 比较链：`a < b < c`。
    fn 编译比较(
        &mut self,
        left: &表达式,
        ops: &[比较运算],
        comparators: &[表达式],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if ops.len() == 1 {
            self.编译表达式(left, 位置)?;
            self.编译表达式(&comparators[0], 位置)?;
            self.发射(操作::比较(ops[0]), 位置);
            return Ok(());
        }
        let a = self.新建隐藏("比较左");
        let b = self.新建隐藏("比较右");
        let r = self.新建隐藏("比较结果");
        self.编译表达式(left, 位置)?;
        self.发射(操作::存储局部(a), 位置);
        for (i, op) in ops.iter().enumerate() {
            self.编译表达式(&comparators[i], 位置)?;
            self.发射(操作::存储局部(b), 位置);
            self.发射(操作::装载局部(a), 位置);
            self.发射(操作::装载局部(b), 位置);
            self.发射(操作::比较(*op), 位置);
            self.发射(操作::存储局部(r), 位置);
            self.发射(操作::装载局部(r), 位置);
            let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
            self.发射(操作::装载局部(b), 位置);
            self.发射(操作::存储局部(a), 位置);
            let end = self.此处();
            self.补丁(j, end);
        }
        self.发射(操作::装载局部(r), 位置);
        Ok(())
    }

    fn 编译调用(
        &mut self,
        函数: &表达式,
        实参: &[实参节点],
        keywords: &[关键字实参],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        let has_star = 实参
            .iter()
            .any(|a| matches!(a.值项, crate::语法树::表达式::星号(_)));
        let has_dstar = keywords.iter().any(|k| k.名称 == "**");

        self.编译表达式(函数, 位置)?;

        if !has_star && !has_dstar {
            // —— 快路径 ——
            for a in 实参 {
                self.编译表达式(&a.值项, 位置)?;
            }
            if keywords.is_empty() {
                self.发射(操作::调用(实参.len()), 位置);
            } else {
                for k in keywords {
                    self.编译表达式(&k.值项, 位置)?;
                }
                let names: Vec<值> = keywords
                    .iter()
                    .map(|k| 值::文本(k.名称.as_str().into()))
                    .collect();
                let kwnames = self.新常量(值::元组(Rc::new(names)));
                self.发射(
                    操作::关键字调用 {
                        参数个数: 实参.len(),
                        关键字个数: keywords.len(),
                        关键字名: kwnames,
                    },
                    位置,
                );
            }
            return Ok(());
        }

        // —— 慢路径：先拼出位置参数元组与关键字参数字典 ——
        let list_slot = self.新建隐藏("位置参数");
        self.发射(操作::构建列表(0), 位置);
        self.发射(操作::存储局部(list_slot), 位置);
        for a in 实参 {
            match &a.值项 {
                crate::语法树::表达式::星号(inner) => {
                    // `*x`
                    self.编译表达式(inner, 位置)?;
                    self.发射(操作::列表扩展(list_slot), 位置);
                }
                其他 => {
                    self.编译表达式(其他, 位置)?;
                    self.发射(操作::列表添加(list_slot), 位置);
                }
            }
        }
        self.发射(操作::装载局部(list_slot), 位置);
        self.发射(操作::列表转元组, 位置);

        let dict_slot = self.新建隐藏("关键字参数");
        self.发射(操作::构建字典(0), 位置);
        self.发射(操作::存储局部(dict_slot), 位置);
        for k in keywords {
            if k.名称 == "**" {
                self.编译表达式(&k.值项, 位置)?;
                self.发射(操作::字典更新(dict_slot), 位置);
            } else {
                let c = self.驻留常量(值::文本(k.名称.as_str().into()));
                self.发射(操作::装载常量(c), 位置);
                self.编译表达式(&k.值项, 位置)?;
                self.发射(操作::字典设项(dict_slot), 位置);
            }
        }
        self.发射(操作::装载局部(dict_slot), 位置);
        self.发射(操作::解包调用, 位置);
        Ok(())
    }

    fn 编译匿名函数(
        &mut self,
        实参: &形参表,
        body: &表达式,
        scope: usize,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        // 默认值在定义处（外层作用域）求值。
        for d in &实参.默认值 {
            self.编译表达式(d, 位置)?;
        }
        let mut nkwdefaults = 0usize;
        for d in &实参.kw_defaults {
            if let Some(d) = d {
                self.编译表达式(d, 位置)?;
                nkwdefaults += 1;
            }
        }

        // 函数体。
        let mut 单元 = self.新建单元(scope, "<匿名函数>", "<匿名函数>", 位置.行);
        let mut argnames: Vec<String> = Vec::new();
        argnames.extend(实参.posonly.iter().cloned());
        argnames.extend(实参.实参.iter().cloned());
        let kwonlynames = 实参.kwonly.clone();
        let varargname = 实参.vararg.clone();
        let kwargname = 实参.kwarg.clone();
        let argcount = argnames.len();
        let posonlyargcount = 实参.posonly.len();
        let kwonlyargcount = kwonlynames.len();
        let mut fl = 0u32;
        if varargname.is_some() {
            fl |= flags::可变参数标志;
        }
        if kwargname.is_some() {
            fl |= flags::可变关键字参数标志;
        }
        单元.参数名表 = argnames;
        单元.仅关键字参数名表 = kwonlynames;
        单元.可变参数名 = varargname;
        单元.可变关键字参数名 = kwargname;
        单元.参数个数 = argcount;
        单元.位置参数个数 = posonlyargcount;
        单元.仅关键字参数个数 = kwonlyargcount;
        单元.标志 = fl;
        self.单元s.push(单元);
        self.编译表达式(body, 位置)?;
        self.发射(操作::返回, 位置);
        let code_idx = self.弹出单元()?;

        let closure = self.闭包(scope);
        self.发射(
            操作::创建函数 {
                代码: code_idx,
                默认值个数: 实参.默认值.len(),
                仅关键字默认值个数: nkwdefaults,
                标志: fl,
                闭包: closure,
            },
            位置,
        );
        Ok(())
    }

    fn 编译推导式(
        &mut self,
        kind: 推导种类,
        elt: &表达式,
        值: &Option<Box<表达式>>,
        generators: &[推导],
        node: *const (),
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if kind == 推导种类::生成器对象 {
            return self.编译生成器表达式(node, elt, generators, 位置);
        }
        if generators.is_empty() {
            return Err(self.在位置错误(位置, "推导式缺少循环子句".into()));
        }

        // 结果容器。
        let res_slot = self.新建隐藏("推导结果");
        match kind {
            推导种类::列表 => self.发射(操作::构建列表(0), 位置),
            推导种类::集合 => self.发射(操作::构建集合(0), 位置),
            推导种类::字典 => self.发射(操作::构建字典(0), 位置),
            推导种类::生成器对象 => unreachable!(),
        }
        self.发射(操作::存储局部(res_slot), 位置);

        // 名字覆盖层：推导式的循环变量不会污染外层同名变量。
        self.单元可变().overlays.push(HashMap::new());

        let result =
            self.编译推导式外层(generators, 0, res_slot, kind, elt, 值, 位置);

        self.单元可变().overlays.pop();

        result?;
        self.发射(操作::装载局部(res_slot), 位置);
        Ok(())
    }

    /// 编译生成器表达式 `(项 循环 ...)`。
    ///
    /// 对应 CPython 的「隐式生成器函数」：整段推导式编译成一个独立的代码对象，
    /// **第一个可迭代表达式在外层求值**，再作为唯一实参传给这个隐式函数。
    fn 编译生成器表达式(
        &mut self,
        node: *const (),
        elt: &表达式,
        generators: &[推导],
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if generators.is_empty() {
            return Err(self.在位置错误(位置, "推导式缺少循环子句".into()));
        }
        let scope = match self.sym.节点作用域(node) {
            Some(s) => s,
            None => return Err(self.在位置错误(位置, "生成器表达式缺少作用域信息".into())),
        };
        let closure = self.闭包(scope);

        // 隐式生成器函数：一个形参接住外层求好的第一个可迭代对象。
        let mut 单元 = self.新建单元(scope, "<生成器表达式>", "<生成器表达式>", 位置.行);
        单元.参数个数 = 1;
        单元.has_yield = true;
        self.单元s.push(单元);
        let param = self.新建隐藏("迭代对象");
        let pname = self.单元().变量名表[param].clone();
        self.单元可变().参数名表 = vec![pname];

        self.发射(操作::装载局部(param), 位置);
        self.发射(操作::取迭代器, 位置);
        self.编译生成器循环(generators, 0, elt, 位置)?;
        {
            let c = self.驻留常量(值::空);
            self.发射(操作::装载常量(c), 位置);
        }
        self.发射(操作::返回, 位置);
        let code_idx = self.弹出单元()?;

        // 外层：先造函数，再求第一个可迭代对象，最后调用一次拿到生成器。
        self.发射(
            操作::创建函数 {
                代码: code_idx,
                默认值个数: 0,
                仅关键字默认值个数: 0,
                标志: crate::字节码::flags::生成器标志,
                闭包: closure,
            },
            位置,
        );
        self.编译表达式(&generators[0].iter, 位置)?;
        self.发射(操作::调用(1), 位置);
        Ok(())
    }

    /// 生成器表达式内部的循环骨架：每轮把一个元素 `让出` 出去。
    fn 编译生成器循环(
        &mut self,
        generators: &[推导],
        index: usize,
        elt: &表达式,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if index >= generators.len() {
            self.编译表达式(elt, 位置)?;
            self.单元可变().has_yield = true;
            self.发射(操作::让出, 位置);
            // 恢复时压进来的是「送进来的值」，这里是语句，丢掉。
            self.发射(操作::弹出值, 位置);
            return Ok(());
        }
        let g = &generators[index];
        if index > 0 {
            self.编译表达式(&g.iter, 位置)?;
            self.发射(操作::取迭代器, 位置);
        }
        let cont = self.此处();
        let for_iter = self.发射跳转(操作::循环迭代(0), 位置);
        let slot = self.新建隐藏("推导变量");
        self.bind_overlay(&g.目标, slot);
        self.编译存储目标(&g.目标, 位置)?;
        let mut filter_jumps = Vec::new();
        for cond in &g.ifs {
            self.编译表达式(cond, 位置)?;
            let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
            filter_jumps.push(j);
        }
        self.编译生成器循环(generators, index + 1, elt, 位置)?;
        let next = self.此处();
        for j in filter_jumps {
            self.补丁(j, next);
        }
        let back = self.发射跳转(操作::跳转(0), 位置);
        self.补丁(back, cont);
        let end = self.此处();
        self.补丁(for_iter, end);
        Ok(())
    }

    fn 编译推导式外层(
        &mut self,
        generators: &[推导],
        index: usize,
        res_slot: usize,
        kind: 推导种类,
        elt: &表达式,
        值: &Option<Box<表达式>>,
        位置: 位置,
    ) -> Result<(), 编译错误> {
        if index >= generators.len() {
            // 最内层：产生元素。
            match kind {
                推导种类::字典 => {
                    self.编译表达式(elt, 位置)?;
                    if let Some(v) = 值 {
                        self.编译表达式(v, 位置)?;
                    } else {
                        let c = self.驻留常量(值::空);
                        self.发射(操作::装载常量(c), 位置);
                    }
                    self.发射(操作::字典设项(res_slot), 位置);
                }
                推导种类::集合 => {
                    self.编译表达式(elt, 位置)?;
                    self.发射(操作::集合添加(res_slot), 位置);
                }
                _ => {
                    self.编译表达式(elt, 位置)?;
                    self.发射(操作::列表添加(res_slot), 位置);
                }
            }
            return Ok(());
        }

        let g = &generators[index];
        self.编译表达式(&g.iter, 位置)?;
        self.发射(操作::取迭代器, 位置);
        let cont = self.此处();
        let for_iter = self.发射跳转(操作::循环迭代(0), 位置);

        // 循环变量放进覆盖层。
        let slot = self.新建隐藏("推导变量");
        self.bind_overlay(&g.目标, slot);
        self.编译存储目标(&g.目标, 位置)?;

        // 过滤条件。
        let mut filter_jumps = Vec::new();
        for cond in &g.ifs {
            self.编译表达式(cond, 位置)?;
            let j = self.发射跳转(操作::弹出并假跳转(0), 位置);
            filter_jumps.push(j);
        }

        self.编译推导式外层(generators, index + 1, res_slot, kind, elt, 值, 位置)?;

        // 过滤不通过 → 下一轮。
        let next = self.此处();
        for j in filter_jumps {
            self.补丁(j, next);
        }
        let back = self.发射跳转(操作::跳转(0), 位置);
        self.补丁(back, cont);
        let end = self.此处();
        self.补丁(for_iter, end);
        Ok(())
    }

    /// 把一个赋值目标登记到当前的名字覆盖层。
    fn bind_overlay(&mut self, target: &表达式, slot: usize) {
        match target {
            表达式::名字(n) => {
                if let Some(layer) = self.单元可变().overlays.last_mut() {
                    layer.insert(n.clone(), slot);
                }
            }
            表达式::元组(elts) | 表达式::列表(elts) => {
                for e in elts {
                    let s = self.新建隐藏("推导变量");
                    self.bind_overlay(e, s);
                }
            }
            _ => {}
        }
    }

    fn 在位置错误(&self, 位置: 位置, message: String) -> 编译错误 {
        编译错误 {
            消息: message,
            文件: self.文件名.clone().into(),
            行: 位置.行,
            列: 位置.列,
        }
    }
}

/// 表达式种类（用于报错信息）。
fn 表达式种类(e: &表达式) -> &'static str {
    match e {
        表达式::名字(_) => "名字",
        表达式::属性 { .. } => "属性",
        表达式::下标形式 { .. } => "下标",
        表达式::调用 { .. } => "调用",
        表达式::元组(_) => "元组",
        表达式::列表(_) => "列表",
        _ => "表达式",
    }
}

/// 常量是否完全相同。
///
/// 不能直接用 `值: PartialEq` —— 它实现了数值塔，`真 == 1` 与 `1.0 == 1` 都成立，
/// 会让 `真` 复用 `1` 的常量槽，打印出 `1` 而不是 `真`。
fn 常量相等(a: &值, b: &值) -> bool {
    if std::mem::discriminant(a) != std::mem::discriminant(b) {
        return false;
    }
    a == b
}

/// 每条指令对栈的影响：(弹出数, 压入数)。
pub fn 栈效应(op: &操作) -> (i32, i32) {
    match op {
        操作::装载常量(_)
        | 操作::装载名称(_)
        | 操作::装载全局(_)
        | 操作::装载局部(_)
        | 操作::装载单元(_)
        | 操作::装载自由(_)
        | 操作::装载属性(_)
        | 操作::复制栈顶
        | 操作::取迭代器 => (0, 1),
        操作::存储属性(_) => (1, 0),

        操作::存储名称(_)
        | 操作::存储全局(_)
        | 操作::存储局部(_)
        | 操作::存储单元(_)
        | 操作::存储自由(_)
        | 操作::删除名称(_)
        | 操作::删除全局(_)
        | 操作::删除局部(_)
        | 操作::删除自由(_)
        | 操作::删除属性(_)
        | 操作::弹出值 => (1, 0),

        操作::调用(n) => (-(*n as i32 + 1), 1),
        操作::关键字调用 { 参数个数, 关键字个数, .. } => (-(*参数个数 as i32 + *关键字个数 as i32 + 1), 1),
        操作::调用方法(_, n) => (-(*n as i32 + 1), 1),
        操作::调用方法带关键字(_, n, _) => (-(*n as i32 + 1), 1),
        操作::解包调用 => (-3, 1),
        操作::二元运算(_) => (-2, 1),
        操作::一元运算(_) => (-1, 1),
        操作::比较(_) => (-2, 1),
        操作::构建列表(n) | 操作::构建元组(n) | 操作::构建集合(n) | 操作::构建文本(n) => {
            (-(*n as i32), 1)
        }
        操作::格式化值(_) => (-2, 1),
        操作::构建字典(n) => (-(2 * *n as i32), 1),
        操作::构建切片 => (-3, 1),
        操作::取项 => (-2, 1),
        操作::取长度 => (-1, 1),
        操作::设项 => (-3, 0),
        操作::删除项 => (-2, 0),
        操作::循环迭代(_) | 操作::异步循环迭代(_) => (0, 1),
        操作::取异步迭代器 => (0, 1),
        操作::跳转(_) => (0, 0),
        操作::弹出并假跳转(_) | 操作::弹出并真跳转(_) => (-1, 0),
        操作::返回 => (-1, 0),
        操作::让出 => (-1, 1),
        操作::让出自 => (-1, 1),
        操作::等待值 => (-1, 1),
        操作::压入处理器 { .. } | 操作::弹出处理器 | 操作::最终块结束 { .. } => (0, 0),
        操作::弹出异常 => (0, 0),
        操作::抛出 => (-1, 0),
        操作::抛出源于 => (-2, 0),
        操作::重新抛出 => (0, 0),
        操作::设置待处理异常 => (-1, 0),
        操作::导入(_) | 操作::从导入 { .. } => (0, 1),
        操作::导入星号 { .. } => (0, 0),
        操作::断言(_) => (0, 0),
        操作::断言失败 => (-1, 0),
        操作::检查异常 { .. } => (-1, 0),
        操作::检查星号 { .. } => (-1, 0),
        操作::星号结束 { .. } => (-1, 0),
        操作::捕获全部 { .. } => (0, 0),
        操作::建立使用 | 操作::建立异步使用 => (-1, 2),
        操作::结束使用 { .. } | 操作::结束异步使用 { .. } => (0, 0),
        操作::创建函数 {
            默认值个数,
            仅关键字默认值个数,
            ..
        } => (-(*默认值个数 as i32 + *仅关键字默认值个数 as i32), 1),
        操作::创建类 { 基类个数, .. } => (-(*基类个数 as i32), 1),
        操作::迭代器转元组 | 操作::元组转列表 | 操作::元组转集合 | 操作::转字典 | 操作::列表转元组 => (1, 1),
        操作::字典合并 => (-2, 1),
        操作::连接元组 { 个数 } => (-(*个数 as i32), 1),
        操作::解包 { 个数, .. } => (-1, *个数 as i32),
        操作::交换 | 操作::旋转三 => (0, 0),
        操作::列表添加(_) | 操作::列表扩展(_) | 操作::集合添加(_) => (-1, 0),
        操作::字典设项(_) => (-2, 0),
        操作::字典更新(_) => (-1, 0),
        操作::列表推导压入 => (0, 1),
    }
}
