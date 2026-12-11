use super::*;

/// 名字在当前作用域里的位置。
#[derive(Clone, Copy, Debug)]
/// 名字的存放位置。`Name` 是「按名字查命名空间」的兜底分支（预留给将来的动态作用域）。
#[allow(dead_code)]
pub enum 名字位置 {
    /// 本地变量槽位下标。
    局部(usize),
    /// 本作用域定义的闭包单元下标（帧下标 = 自由变量数 + 该下标）。
    单元(usize),
    /// 来自外层的自由变量下标（帧下标）。
    自由(usize),
    /// 全局变量（全局命名空间 → 内建命名空间）。
    全局,
    /// 普通名字（命名空间字典）。
    名字,
}

/// 一个待编译的 `try…finally` 块。
#[derive(Clone)]
pub struct 最终信息 {
    /// `finally` 子句的语句列表（要复制多份：正常副本、异常副本、内联副本）。
    pub(crate) 函数体: Vec<语句节点>,
}

/// 一个 `with` 块的上下文。
#[derive(Clone, Copy)]
pub struct 使用上下文 {
    /// 退出可调用对象所在的局部槽位。
    pub(crate) 退出槽: usize,
    /// 是否是 `异步 使用`（退出返回值要驱动完）。
    pub(crate) 是异步: bool,
}

/// 循环上下文。
#[allow(dead_code)]
pub struct 循环上下文 {    /// `跳出` 的待回填跳转。
    pub(crate) 跳出跳转集: Vec<usize>,
    /// `继续` 的待回填跳转。
    pub(crate) 继续跳转集: Vec<usize>,
    /// 循环体所在位置的栈深（`跳出` 时要弹回到这里）。
    pub(crate) 目标深度: i32,
    /// 进入循环时的处理器栈深。
    pub(crate) 基础头部: usize,
    /// 进入循环时的 `finally` 栈深。
    pub(crate) 基础收尾: usize,
    /// `继续` 的跳转目标。
    pub(crate) 继续目标: usize,
}

/// 一个编译单元。
pub struct 单元 {
    /// 对应的符号表作用域下标。
    pub(crate) 作用域: usize,
    /// 代码名。
    pub(crate) 名称: String,
    /// 限定名。
    pub(crate) 限定名: String,
    /// 起始行号。
    pub(crate) 首行号: u32,
    /// 常量池。
    pub(crate) 常量表: Vec<值>,
    /// 名字池。
    pub(crate) 名称表: Vec<String>,
    /// 局部变量名（下标即槽位，与符号表一致）。
    pub(crate) 变量名表: Vec<String>,
    /// 闭包单元名（本作用域定义、被内层捕获）。
    pub(crate) 单元变量表: Vec<String>,
    /// 自由变量名（来自外层）。
    pub(crate) 自由变量表: Vec<String>,
    /// 指令序列。
    pub(crate) 指令表: Vec<指令>,
    /// 嵌套代码对象池。
    pub(crate) 子项: Vec<Rc<代码对象>>,
    /// 编译期栈深。
    pub(crate) 深度: i32,
    /// 运行期处理器栈深（编译期记账）。
    pub(crate) 处理器深度: usize,
    /// 当前活跃的 `finally` 块（最内层在末尾）。
    pub(crate) 最终栈: Vec<最终信息>,
    /// 当前活跃的 `with` 块（最内层在末尾）：退出可调用对象所在的槽位。
    ///
    /// `跳出` / `继续` 离开 `with` 块时，要先调用 `__退出__` 再跳转。
    pub(crate) 使用栈: Vec<使用上下文>,
    /// 隐藏局部变量计数（生成不重名的内部名字）。
    pub(crate) 隐藏槽: usize,
    /// 名字覆盖层（推导式用），最内层在末尾。
    pub(crate) 覆盖表: Vec<HashMap<String, usize>>,
    /// 本单元是否出现过 `让出`（决定是否打上生成器标志）。
    pub(crate) 有让出: bool,
    /// 循环上下文栈。
    pub(crate) 循环栈: Vec<循环上下文>,
    // —— 形参信息（函数单元用）——
    /// 位置形参名（位置或关键字均可）。
    pub(crate) 参数名表: Vec<String>,
    /// 仅关键字形参名。
    pub(crate) 仅关键字参数名表: Vec<String>,
    /// 带默认值的仅关键字形参名（顺序即 `创建函数` 压栈顺序）。
    pub(crate) 关键字默认名表: Vec<String>,
    /// `*args` 的名字。
    pub(crate) 可变参数名: Option<String>,
    /// `**kwargs` 的名字。
    pub(crate) 可变关键字参数名: Option<String>,
    /// 位置形参数。
    pub(crate) 参数个数: usize,
    /// 仅位置形参数。
    pub(crate) 位置参数个数: usize,
    /// 仅关键字形参数。
    pub(crate) 仅关键字参数个数: usize,
    /// 标志位。
    pub(crate) 标志: u32,
    /// 文档字符串（函数体首条字符串，对应 CPython 的 `__doc__`）。
    pub(crate) 文档: Option<String>,
}

impl 单元 {
    /// 帧单元数组的长度（自由变量 + 闭包单元）。
    pub(crate) fn 单元数(&self) -> usize {
        self.自由变量表.len() + self.单元变量表.len()
    }
}

/// 退出动作。
pub enum 转移 {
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
    pub(crate) 符号表: 符号表对象,
    /// 单元栈。
    pub(crate) 单元s: Vec<单元>,
    /// 文件名。
    pub(crate) 文件名: String,
    /// 当前正在编译的类名（CPython 私有名字改编：`__名` → `_类名__名`）。
    pub(crate) 当前类名: Option<String>,
}

impl 编译器对象 {
    /// CPython 的私有名字改编：类体内的 `__名`（不以 `__` 结尾）改成 `_类名__名`。
    pub(crate) fn 改编名字(&self, 名: &str) -> String {
        match &self.当前类名 {
            Some(类名) if 名.starts_with("__") && !名.ends_with("__") && 名.len() > 2 => {
                format!("_{}__{}", 类名.trim_start_matches('_'), &名[2..])
            }
            _ => 名.to_string(),
        }
    }

    /// 属性名：改编后驻留。
    pub(crate) fn 属性名(&mut self, 名: &str) -> usize {
        let 最终值 = self.改编名字(名);
        self.驻留名称(&最终值)
    }
}
