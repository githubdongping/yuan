//! 虚拟机 —— 对应 CPython 的 `Python/ceval.c`。
//!
//! ## 帧模型
//!
//! 虚拟机用**显式帧栈**（而不是 Rust 的递归调用）执行代码：
//!
//! ```文本错误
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
//! `压入处理器` / `弹出处理器` 维护它。异常发生时从栈顶往下找处理器：
//!
//! - `捕获`：把异常值压栈，跳到分派块（分派块负责匹配类型）；
//! - `最终`：弹掉自己，把异常压栈，跳到 `finally` 的异常副本；
//! - `With`：弹掉自己，调用 `__退出__`，返回真则抑制异常。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::语法树::{二元运算, 比较运算, 一元运算};
use crate::内建类型::内建类型表;
use crate::字节码::{代码对象, 处理器, 处理器种类, 指令, 操作};
use crate::错误::{运行时错误, 回溯项};
use crate::异常::异常登记表;
use crate::值模块::{
    十进制对齐, 十进制比较部分, 十进制解析, 十进制转文本, 绑定方法对象, 函数对象,
    实例, 迭代来源, 模块对象, 字典, 迭代器对象, 值,
};

/// 一次执行的控制流。
enum 流程 {
    /// 继续执行下一条指令。
    继续,
    /// 从当前帧返回。
    返回(值),
    /// 生成器让出（帧已回存到生成器对象里，执行循环应当退出）。
    Suspend,
    /// 任务在等一个还没完成的未来（帧原样留在任务里，执行循环应当退出）。
    等待,
}

/// `让出自` 的委托目标。
#[derive(Clone)]
pub enum 委托 {
    /// 委托给另一个生成器：`发送`/`抛入`/`关闭` 都要转发过去。
    生成器(Rc<RefCell<生成器对象>>),
    /// 委托给普通迭代器：只逐个取出元素，不接收发送值。
    迭代器(值),
}

/// 生成器对象。
///
/// 对应 CPython 的 `PyGenObject`：挂起时把整个 `帧` 存在这里，
/// 恢复时再推回帧栈继续跑。
pub struct 生成器对象 {
    /// 挂起的帧；`None` 表示从未开始或已结束。
    pub 帧: Option<帧>,
    /// 是否已经跑完。
    pub 已完成: bool,
    /// 生成器函数的限定名（用于显示）。
    pub 名称: String,
    /// 跑完时的返回值（`返回 x`；生成器通常为 `空`）。
    pub 返回值: Option<值>,
    /// 是协程（`异步 定义`）还是普通生成器（`让出`）。
    pub 是协程: bool,
    /// 是否已经开始执行（第一个 `下一个` 之前为假）。
    ///
    /// CPython 据此拒绝「向刚创建的生成器发送非空值」。
    pub 开始时刻: bool,
    /// `让出自` 的委托目标（`None` 表示没有在委托）。
    pub 委托: Option<委托>,
}

/// 一个执行帧 —— 对应 CPython 的 `_PyInterpreter帧`。
pub struct 帧 {
    /// 当前代码对象。
    pub 代码: Rc<代码对象>,
    /// 下一条要执行的指令下标。
    pub 程序计数器: usize,
    /// 值栈。
    pub 栈: Vec<值>,
    /// 局部变量槽（与 `code.varnames` 一一对应）。
    pub 局部: Vec<值>,
    /// 闭包单元数组：`[自由变量..., 闭包单元...]`。
    pub 单元: Vec<Rc<RefCell<值>>>,
    /// 处理器栈。
    pub 处理器: Vec<处理器>,
    /// 全局命名空间。
    pub 全局变量表: Rc<RefCell<HashMap<String, 值>>>,
    /// 帧名（用于回溯）。
    pub 名称: String,
    /// 本帧是否为生成器帧（决定 `操作::Return` 是结束迭代还是返回值）。
    pub 生成器: bool,
    /// 本帧是「`等待` 某个协程」压进来的子帧时指向那个协程对象，
    /// 返回时要把结果回填（标记完成 + 存返回值）。
    pub 等待目标: Option<Rc<RefCell<生成器对象>>>,
    /// 类体帧的命名空间映射（`__准备__` 的返回值或新建的字典）。
    pub 类命名空间: Option<值>,
    /// 类体里按执行顺序记录下来的 `名字 → 值`（供自定义映射建类时用）。
    pub 类项: Vec<(String, 值)>,
    /// 本帧正在处理的异常（`except` 体里最内层那个），用于给新抛出的异常
    /// 自动挂上 `__上下文__`；帧弹出时整体丢弃，相当于 CPython 的
    /// 「按帧保存 exc_info」。
    pub 已处理异常: Vec<值>,
}

impl 帧 {
    fn 新建(
        代码值: Rc<代码对象>,
        全局表: Rc<RefCell<HashMap<String, 值>>>,
        闭包: Vec<Rc<RefCell<值>>>,
    ) -> 帧 {
        let mut 单元 = 闭包;
        for _ in 0..代码值.单元变量表.len() {
            单元.push(Rc::new(RefCell::new(值::空)));
        }
        let 局部表长度 = 代码值.变量名表.len();
        帧 {
            名称: 代码值.名称.clone(),
            代码: 代码值,
            程序计数器: 0,
            栈: Vec::new(),
            局部: vec![值::空; 局部表长度],
            单元,
            处理器: Vec::new(),
            全局变量表: 全局表,
            生成器: false,
            等待目标: None,
            类命名空间: None,
            类项: Vec::new(),
            已处理异常: Vec::new(),
        }
    }
}

/// 把一个名字按执行顺序记进类体的 `类项`（同名覆盖，保留首次出现的位置）。
fn 记录类入口(entries: &mut Vec<(String, 值)>, 名称: &str, 值: 值) {
    if let Some(槽位值) = entries.iter_mut().find(|(n, _)| n == 名称) {
        槽位值.1 = 值;
    } else {
        entries.push((名称.to_string(), 值));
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
    pub fn 新建() -> 调试状态 {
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
pub struct 性能数据 {
    pub 调用记录: std::collections::HashMap<String, u64>,
    pub 累计纳秒: std::collections::HashMap<String, u64>,
    pub 开始时刻: Option<std::time::Instant>,
}

/// 「性能分析」模块使用的只读快照。
pub struct 性能报告 {
    pub 条目: Vec<(String, u64, u64)>,
    pub 总纳秒: u64,
}

pub struct 虚拟机 {
    /// 全局命名空间。
    pub 全局变量表: Rc<RefCell<HashMap<String, 值>>>,
    /// 内建命名空间。
    pub 内建表: Rc<RefCell<HashMap<String, 值>>>,
    /// 已导入的模块。
    pub 模块表: Rc<RefCell<HashMap<String, 值>>>,
    /// 帧栈。
    pub 帧列表: Vec<帧>,
    /// 内建类型。
    pub 内建类型表: Rc<内建类型表>,
    /// 异常类型注册表。
    pub 异常项: 异常登记表,
    /// 最大调用深度。
    pub 最大深度: usize,
    /// 最近一次未处理的异常。
    pub 上次错误: Option<运行时错误>,
    /// 最近一个执行完毕的帧（`执行类体` 用它取类命名空间）。
    pub 已完成: Option<帧>,
    /// 交互模式：记录模块层最后一个被丢弃的表达式值，供 REPL 回显。
    pub 交互回显: bool,
    /// 性能分析状态；`性能分析.开始()` 时置为 Some。
    pub 性能: Option<性能数据>,
    /// 交互模式下最后一个被 `弹出值` 掉的模块层值。
    pub 上次弹出: Option<值>,
    /// 嵌套求值（`求值()` 内建）时强制把模块级弹出值记入 `上次弹出`。
    pub 强制回显: usize,
    /// 模块搜索目录（按顺序查找 `<名字>.y`）。
    pub 脚本目录: Vec<std::path::PathBuf>,
    /// 正在执行的模块名栈（栈顶是当前模块），相对导入靠它算基准包。
    pub 导入栈: Vec<String>,
    /// 哪些模块是「包」（文件是 `__初始化__.y`）。
    pub 是包: HashMap<String, bool>,
    /// 正在恢复的生成器（让出时把当前帧回存到这里）。
    pub 生成器栈: Vec<Rc<RefCell<生成器对象>>>,
    /// 最近一次让出的值。
    pub 上次让出: Option<值>,
    /// 生成器是否刚好跑完（用于把「跑完」与「让出空」区分开）。
    pub 生成器已完成: bool,
    /// 任务模式：`等待` 未完成的未来时挂起，而不是当成普通值。
    pub 任务模式: bool,
    /// 挂起原因：正在等的那个未来。
    pub 待定未来: Option<Rc<RefCell<crate::事件循环::未来对象>>>,
    /// 事件循环状态（任务表、定时器、就绪队列）。
    pub 事件循环: crate::事件循环::事件循环对象,
    /// 任务运行期间登记的定时器（此时 `事件循环` 正被借出去跑，先暂存在这里）。
    pub 待定定时器: Vec<(std::time::Instant, Rc<RefCell<crate::事件循环::未来对象>>)>,
    /// 任务运行期间提交的子任务（同上）。
    pub 待定提交: Vec<(
        Rc<RefCell<生成器对象>>,
        Rc<RefCell<crate::事件循环::未来对象>>,
    )>,
    /// 任务运行期间被 `完成()` 唤醒的任务编号（同上）。
    pub 待定唤醒: Vec<u64>,
    /// 是否保留刚结束的帧（只有执行类体时用得到）。
    /// 平时不保留，否则最后一帧的局部变量会一直被占着，
    /// 它们引用的对象就永远回收不掉。
    pub 保留已完成: bool,
    /// 内建函数被带关键字调用时暂存的关键字实参（`类型.__新建__` 要用）。
    pub 待定关键字: Vec<(String, 值)>,
    /// 类语句按执行顺序记下的 `名字 → 值`，建类时取走。
    pub 待定类项: Option<Vec<(String, 值)>>,
    /// 调试器状态（`None` 表示没开调试）。
    pub 调试: Option<调试状态>,
}

impl 虚拟机 {
    /// 新建虚拟机。
    pub fn 新建() -> Result<虚拟机, 运行时错误> {
        let 内建类型表 = 内建类型表::新建()?;
        let mut 虚机 = 虚拟机 {
            全局变量表: Rc::new(RefCell::new(HashMap::new())),
            内建表: Rc::new(RefCell::new(HashMap::new())),
            模块表: Rc::new(RefCell::new(HashMap::new())),
            帧列表: Vec::new(),
            内建类型表,
            异常项: 异常登记表::新建(),
            最大深度: 200,
            上次错误: None,
            已完成: None,
            交互回显: false,
            性能: None,
            上次弹出: None,
            强制回显: 0,
            生成器栈: Vec::new(),
            上次让出: None,
            生成器已完成: false,
            任务模式: false,
            待定未来: None,
            事件循环: crate::事件循环::事件循环对象::新建(),
            待定定时器: Vec::new(),
            待定提交: Vec::new(),
            待定唤醒: Vec::new(),
            保留已完成: false,
            待定关键字: Vec::new(),
            待定类项: None,
            导入栈: Vec::new(),
            是包: HashMap::new(),
            脚本目录: {
                let mut 目录集 = Vec::new();
                if let Ok(cwd) = std::env::current_dir() {
                    目录集.push(cwd);
                }
                if let Ok(p) = std::env::var("源语言路径") {
                    for 片段值 in p.split(';') {
                        if !片段值.trim().is_empty() {
                            目录集.push(std::path::PathBuf::from(片段值.trim()));
                        }
                    }
                }
                // 契约 §1：安装根 `<exe目录>\包` 与当前项目的 `包\` 也参与查找。
                let 安装根 = crate::包管理::包根();
                if 安装根.is_dir() {
                    目录集.push(安装根);
                }
                if let Ok(cwd) = std::env::current_dir() {
                    let 项目包 = cwd.join("包");
                    if 项目包.is_dir() {
                        目录集.push(项目包);
                    }
                }
                目录集
            },
            调试: None,
        };
        crate::内建函数::安装(&mut 虚机)?;
        crate::标准库::安装(&mut 虚机)?;
        Ok(虚机)
    }

    /// 真值判定（会查自定义对象的 `__布尔__` 槽）。
    pub fn 为真(&mut self, v: &值) -> Result<bool, 运行时错误> {
        match v {
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__布尔__", "__bool__") {
                    let r = self.调用值(&f, vec![v.clone()], vec![])?;
                    return Ok(r.为真());
                }
                Ok(true)
            }
            _ => Ok(v.为真()),
        }
    }

    /// 把一个值当字节（0..=255）取出来。
    /// 取浮点值（整数/布尔/大整数/文本都可转换）。
    pub fn 取浮点(&mut self, v: &值) -> Result<f64, 运行时错误> {
        match v {
            值::浮点(f) => Ok(*f),
            值::整数(i) => Ok(*i as f64),
            值::布尔(b) => Ok(*b as i64 as f64),
            值::大整数(b) => Ok(b.到_f64()),
            值::分数(n, d) => Ok(*n as f64 / *d as f64),
            值::文本(s) => {
                // CPython 允许数字之间用 `_` 分组（如 "1_000.5"），出现在别处是错误。
                let 字符: Vec<char> = s.chars().collect();
                let mut 清洗 = String::with_capacity(s.len());
                for (i, c) in 字符.iter().enumerate() {
                    if *c == '_' {
                        let 前是数字 = i > 0 && 字符[i - 1].is_ascii_digit();
                        let 后是数字 = i + 1 < 字符.len() && 字符[i + 1].is_ascii_digit();
                        if !前是数字 || !后是数字 {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!("无法把文本“{}”转换成浮点数", s),
                            ));
                        }
                        continue;
                    }
                    清洗.push(*c);
                }
                清洗.trim().parse::<f64>().map_err(|_| {
                    self.构造运行时错误("ValueError", format!("无法把文本“{}”转换成浮点数", s))
                })
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("需要浮点数，却得到「{}」", 其他.类型名()),
            )),
        }
    }

    pub fn 取字节(&mut self, v: &值) -> Result<u8, 运行时错误> {
        match v {
            值::整数(n) => {
                if *n < 0 || *n > 255 {
                    Err(self.构造运行时错误(
                        "ValueError",
                        format!("byte must be in range(0, 256)，得到 {}", n),
                    ))
                } else {
                    Ok(*n as u8)
                }
            }
            值::布尔(b) => Ok(*b as u8),
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("序列元素应当是整数，却得到「{}」", 其他.类型名()),
            )),
        }
    }

/// 切片的文本表示：`切片(1, 3, 空)`，缺省边界显示 `空`。
fn 切片显示(下界: &Option<Box<值>>, 上界: &Option<Box<值>>, step: &Option<Box<值>>) -> String {
    let 取 = |o: &Option<Box<值>>| match o {
        Some(v) => match &**v {
            值::空 => "空".to_string(),
            其他 => format!("{:?}", 其他),
        },
        None => "空".to_string(),
    };
    format!("切片({}, {}, {})", 取(下界), 取(上界), 取(step))
}

    /// 取值的类型对象。
    pub fn 类型(&self, v: &值) -> Rc<crate::类型对象::类型对象> {
        let b = &self.内建类型表;
        match v {
            值::空 => b.空值类型.clone(),
            值::未实现 => b.对象类型.clone(),
            值::布尔(_) => b.布尔类型.clone(),
            值::整数(_) => b.整数类型.clone(),
            值::大整数(_) => b.整数类型.clone(),
            值::浮点(_) => b.浮点类型.clone(),
            值::复数(_, _) => b.复数类型.clone(),
            值::分数(_, _) => b.分数类型.clone(),
            值::十进制(_, _) => b.十进制类型.clone(),
            值::文本(_) => b.文本类型.clone(),
            值::字节串(_) => b.字节串类型.clone(),
            值::字节数组(_) => b.字节数组类型.clone(),
            值::内存视图(_) => b.内存视图类型.clone(),
            值::部分(_) => b.对象类型.clone(),
            值::列表(_) => b.列表类型.clone(),
            值::元组(_) => b.元组类型.clone(),
            值::字典(_) => b.字典类型.clone(),
            值::字典视图(_, 0) => b.字典键视图类型.clone(),
            值::字典视图(_, 1) => b.字典值视图类型.clone(),
            值::字典视图(_, _) => b.字典项视图类型.clone(),
            值::集合(_) => b.集合类型.clone(),
            值::冻结集合(_) => b.冻结集合类型.clone(),
            值::实例(i) => i.borrow().所属类.clone(),
            // 类对象是它元类的实例：`类型(整数)` 是 `类型`，而 `元类(某类)`
            // 返回用户定义的元类。没登记元类时退回内建 `类型`。
            值::类型(t) => t
                .元类
                .borrow()
                .clone()
                .unwrap_or_else(|| b.类型类型.clone()),
            值::函数(_) => b.函数类型.clone(),
            值::内建(_) => b.内建函数类型.clone(),
            值::扩展函数(_) => b.内建函数类型.clone(),
            值::绑定方法(_) => b.方法类型.clone(),
            值::模块(_) => b.模块类型.clone(),
            值::迭代器(迭代项) => {
                // 惰性范围用专门的范围类型，`类型(范围(5))` 才是「范围」。
                if matches!(迭代项.borrow().来源, crate::值模块::迭代来源::范围 { .. }) {
                    b.范围类型.clone()
                } else {
                    b.迭代器类型.clone()
                }
            }
            值::生成器(g) => {
                if g.borrow().是协程 {
                    b.协程类型.clone()
                } else {
                    b.生成器类型.clone()
                }
            }
            值::未来(_) => b.未来类型.clone(),
            值::切片 { .. } => b.切片类型.clone(),
        }
    }

    // —— 执行 ——

    /// 执行一段代码（模块）。
    /// 交互模式执行：返回模块层最后一个表达式语句的值。
    pub fn 运行交互代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        self.上次弹出 = None;
        self.交互回显 = true;
        self.强制回显 += 1;
        let 结果值2 = self.运行代码(代码值);
        self.强制回显 -= 1;
        self.交互回显 = false;
        match 结果值2 {
            Ok(值::空) => Ok(self.上次弹出.take().unwrap_or(值::空)),
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn 运行代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        let 帧 = 帧::新建(代码值, self.全局变量表.clone(), Vec::new());
        let 基准 = self.帧列表.len();
        self.帧列表.push(帧);
        let r = self.运行(基准);
        self.帧列表.truncate(基准);
        r
    }

    /// 主循环：一直执行，直到帧栈深度回到 `base`。
    fn 运行(&mut self, 基准: usize) -> Result<值, 运行时错误> {
        let mut 结果值2 = 值::空;
        loop {
            if self.帧列表.len() <= 基准 {
                return Ok(结果值2);
            }
            // 安全点：这里处在指令边界上，做循环垃圾回收是安全的。
            if crate::回收器::到期() {
                self.回收垃圾();
            }
            let 指令2 = {
                let f = self.帧列表.last().unwrap();
                if f.程序计数器 >= f.代码.指令表.len() {
                    return Err(self.构造运行时错误("SystemError", "代码对象意外结束"));
                }
                f.代码.指令表[f.程序计数器].clone()
            };
            {
                let f = self.帧列表.last_mut().unwrap();
                f.程序计数器 += 1;
            }
            // 调试钩子：只在显式开启调试时生效，且只在「换行」时判断。
            if self.调试.is_some() {
                self.调试检查(&指令2)?;
            }
            // 快路径：最常见的几条指令直接在这里处理，省掉一次函数调用与完整分发。
            let 快速值完成值 = {
                let f = self.帧列表.last_mut().unwrap();
                match &指令2.操作码 {
                    crate::字节码::操作::装载局部(i) => {
                        let v = f.局部.get(*i).cloned().unwrap_or(值::空);
                        f.栈.push(v);
                        true
                    }
                    crate::字节码::操作::存储局部(i) => {
                        let v = f.栈.pop().unwrap_or(值::空);
                        if *i < f.局部.len() {
                            f.局部[*i] = v;
                        }
                        true
                    }
                    crate::字节码::操作::装载常量(i) => {
                        let v = f.代码.常量表.get(*i).cloned().unwrap_or(值::空);
                        f.栈.push(v);
                        true
                    }
                    crate::字节码::操作::跳转(t) => {
                        f.程序计数器 = *t;
                        true
                    }
                    crate::字节码::操作::弹出并假跳转(t) => {
                        let v = f.栈.pop().unwrap_or(值::空);
                        match v {
                            值::布尔(false) => {
                                f.程序计数器 = *t;
                                true
                            }
                            值::布尔(true) => true,
                            其他 => {
                                f.栈.push(其他);
                                false
                            }
                        }
                    }
                    crate::字节码::操作::二元运算(操作) => {
                        let b = f.栈.pop().unwrap_or(值::空);
                        let a = f.栈.pop().unwrap_or(值::空);
                        let mut 已处理 = false;
                        if let (值::整数(x), 值::整数(y)) = (&a, &b) {
                            let r = match 操作 {
                                crate::语法树::二元运算::加 => x.checked_add(*y),
                                crate::语法树::二元运算::减 => x.checked_sub(*y),
                                crate::语法树::二元运算::乘 => x.checked_mul(*y),
                                _ => None,
                            };
                            if let Some(z) = r {
                                f.栈.push(值::整数(z));
                                已处理 = true;
                            }
                        }
                        if !已处理 {
                            f.栈.push(a);
                            f.栈.push(b);
                        }
                        已处理
                    }
                    _ => false,
                }
            };
            if 快速值完成值 {
                continue;
            }
            match self.执行(指令2) {
                Ok(流程::继续) => {}
                Ok(流程::等待) => {
                    // 任务挂起在某个未来上：帧原样留在任务里，直接退出。
                    return Ok(结果值2);
                }
                Ok(流程::Suspend) => {
                    // 生成器让出或结束：帧已经被取走，若已到 base 层就收尾。
                    if self.帧列表.len() <= 基准 {
                        return Ok(结果值2);
                    }
                }
                Ok(流程::返回(v)) => {
                    let f = self.帧列表.pop().unwrap();
                    if self.保留已完成 {
                        self.已完成 = Some(f);
                    }
                    if self.帧列表.len() <= 基准 {
                        结果值2 = v;
                    } else {
                        self.帧列表.last_mut().unwrap().栈.push(v);
                    }
                }
                Err(错误值) => {
                    // 尝试在当前帧处理异常。
                    match self.处理异常(错误值)? {
                        Some(()) => continue,
                        None => {
                            self.帧列表.truncate(基准);
                            return Err(self
                                .上次错误
                                .clone()
                                .unwrap_or_else(|| 运行时错误::新建("RuntimeError", "未知错误")));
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
            self.调试 = Some(调试状态::新建());
        }
        if let Some(状态) = self.调试.as_mut() {
            if !状态.断点函数.iter().any(|n| n == &名) {
                状态.断点函数.push(名);
            }
        }
    }

    /// 清掉所有断点（行断点与函数断点），保留调试会话本身。
    pub fn 清除断点(&mut self) {
        if let Some(状态) = self.调试.as_mut() {
            状态.断点.clear();
            状态.断点函数.clear();
        }
    }

    pub fn 启用调试(&mut self, 断点: Vec<(String, u32)>) {
        let mut 状态 = 调试状态::新建();
        状态.断点 = 断点;
        self.调试 = Some(状态);
    }

    /// 主循环里每条指令调用一次：只在换行时判断要不要停下。
    fn 调试检查(&mut self, 指令2: &指令) -> Result<(), 运行时错误> {
        let (文件2, 行号, 函数, 深度值) = {
            let f = self.帧列表.last().unwrap();
            (
                f.代码.文件名.clone(),
                指令2.行,
                f.名称.clone(),
                self.帧列表.len(),
            )
        };
        let 停止值 = {
            let 状态 = match self.调试.as_mut() {
                Some(s) => s,
                None => return Ok(()),
            };
            let 位置 = (文件2.clone(), 行号);
            if 状态.上次位置.as_ref() == Some(&位置) {
                return Ok(());
            }
            状态.上次位置 = Some(位置);
            let 命中 = 状态.断点.iter().any(|(f, l)| f == &文件2 && *l == 行号);
            let step = 状态.单步;
            let 溢出值 = 状态.步过深度.map(|d| 深度值 <= d).unwrap_or(false);
            let 输出 = 状态.步出深度.map(|d| 深度值 < d).unwrap_or(false);
            if 命中 || step || 溢出值 || 输出 {
                状态.单步 = false;
                状态.步过深度 = None;
                状态.步出深度 = None;
                true
            } else {
                false
            }
        };
        if 停止值 {
            return self.调试会话(&文件2, 行号, &函数, 深度值);
        }
        Ok(())
    }

    /// 程序里调用 `调试.断点()`：在当前位置停下（没有调试状态就临时开一个）。
    pub fn 调试断点(&mut self) -> Result<(), 运行时错误> {
        if self.调试.is_none() {
            self.调试 = Some(调试状态::新建());
        }
        let (文件2, 行号, 函数, 深度值) = match self.帧列表.last() {
            Some(f) => {
                let 行号 = f
                    .代码
                    .指令表
                    .get(f.程序计数器.saturating_sub(1))
                    .map(|i| i.行)
                    .unwrap_or(f.代码.首行号);
                (f.代码.文件名.clone(), 行号, f.名称.clone(), self.帧列表.len())
            }
            None => return Ok(()),
        };
        if let Some(状态) = self.调试.as_mut() {
            状态.上次位置 = Some((文件2.clone(), 行号));
        }
        self.调试会话(&文件2, 行号, &函数, 深度值)
    }

    /// 交互式调试会话：读命令，直到「继续」或输入结束。
    fn 调试会话(
        &mut self,
        文件2: &str,
        行号: u32,
        函数: &str,
        深度值: usize,
    ) -> Result<(), 运行时错误> {
        println!();
        println!("-- 调试：停在 {}:{}（{}）", 文件2, 行号, 函数);
        self.打印源码行(文件2, 行号);
        let mut last = String::new();
        loop {
            {
                use std::io::Write as _;
                print!("(调试) ");
                let _ = std::io::stdout().flush();
            }
            let mut 输入 = String::new();
            match std::io::stdin().read_line(&mut 输入) {
                Ok(0) | Err(_) => return Ok(()), // 输入结束：继续跑
                _ => {}
            }
            let 原文 = 输入.trim().trim_start_matches('\u{feff}').trim().to_string();
            let 命令值 = if 原文.is_empty() { last.clone() } else { 原文 };
            if 命令值.is_empty() {
                continue;
            }
            last = 命令值.clone();
            let mut 片段 = 命令值.split_whitespace();
            let 头部 = 片段.next().unwrap_or("");
            match 头部 {
                "继续" | "c" | "cont" | "continue" | "g" => return Ok(()),
                "单步" | "s" | "step" => {
                    if let Some(状态) = self.调试.as_mut() {
                        状态.单步 = true;
                    }
                    return Ok(());
                }
                "步出" | "finish" => {
                    if let Some(状态) = self.调试.as_mut() {
                        状态.步过深度 = Some(深度值);
                        状态.步出深度 = Some(深度值);
                    }
                    println!("（步出：执行到当前函数返回）");
                    return Ok(());
                }
                "下一步" | "n" | "next" => {
                    if let Some(状态) = self.调试.as_mut() {
                        状态.步过深度 = Some(深度值);
                    }
                    return Ok(());
                }
                "栈" | "bt" | "where" => self.调试打印栈(),
                "局部" | "l" | "局部" => {
                    let 文本错误 = self.调试局部文本()?;
                    print!("{}", 文本错误);
                }
                "源码" | "行" | "src" => self.打印源码行(文件2, 行号),
                "断点" | "b" | "break" => match 片段.next().and_then(|s| s.parse::<u32>().ok()) {
                    Some(l) => {
                        if let Some(状态) = self.调试.as_mut() {
                            if !状态.断点.iter().any(|(f, x)| f == 文件2 && *x == l) {
                                状态.断点.push((文件2.to_string(), l));
                            }
                        }
                        println!("已在 {}:{} 设断点", 文件2, l);
                    }
                    None => {
                        let mut 列表值 = String::new();
                        if let Some(状态) = self.调试.as_ref() {
                            for (f, l) in &状态.断点 {
                                列表值.push_str(&format!("  {}:{}\n", f, l));
                            }
                        }
                        if 列表值.is_empty() {
                            println!("（没有断点）");
                        } else {
                            print!("{}", 列表值);
                        }
                    }
                },
                "看" | "p" | "print" => match 片段.next() {
                    Some(名称) => println!("{}", self.调试查名字(名称)?),
                    None => println!("用法：看 名字"),
                },
                "帮助" | "h" | "?" => {
                    println!(
                        "命令：继续(cont) 单步(step) 下一步(next) 栈(bt) 局部(局部)\n      源码(src) 断点 [行] 看 名字 退出(quit)"
                    );
                }
                "退出" | "q" | "quit" => {
                    return Err(运行时错误::新建("SystemExit", "调试器退出"));
                }
                _ => println!("未知命令：{}（输入 帮助 查看命令）", 头部),
            }
        }
    }

    /// 打印源码某一行（文件读不到就静默跳过）。
    fn 打印源码行(&self, 文件2: &str, 行号: u32) {
        if let Ok(文本错误) = std::fs::read_to_string(文件2) {
            if let Some(l) = 文本错误.lines().nth((行号 as usize).saturating_sub(1)) {
                println!("  {:>4} | {}", 行号, l);
            }
        }
    }

    /// 打印从内到外的帧栈。
    fn 调试打印栈(&self) {
        for i in (0..self.帧列表.len()).rev() {
            let f = &self.帧列表[i];
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|x| x.行)
                .unwrap_or(f.代码.首行号);
            println!("  #{} {}:{} 在 {}", i, f.代码.文件名, 行号, f.名称);
        }
    }

    /// 当前帧的局部变量文本。
    fn 调试局部文本(&mut self) -> Result<String, 运行时错误> {
        let (名称集, 值集) = match self.帧列表.last() {
            Some(f) => (f.代码.变量名表.clone(), f.局部.clone()),
            None => return Ok("（没有帧）\n".into()),
        };
        let mut 输出 = String::new();
        for (n, v) in 名称集.iter().zip(值集.iter()) {
            let r = self.表示(v)?;
            输出.push_str(&format!("  {} = {}\n", n, r));
        }
        if 输出.is_empty() {
            输出.push_str("（没有局部变量）\n");
        }
        Ok(输出)
    }

    /// 按名字查值：从最内层帧的局部变量往外找，再找全局。
    fn 调试查名字(&mut self, 名称: &str) -> Result<String, 运行时错误> {
        for i in (0..self.帧列表.len()).rev() {
            let v = {
                let f = &self.帧列表[i];
                match f.代码.变量名表.iter().position(|n| n == 名称) {
                    Some(位置) => Some(f.局部[位置].clone()),
                    None => None,
                }
            };
            if let Some(v) = v {
                return Ok(format!("{} = {}", 名称, self.表示(&v)?));
            }
        }
        let 全局值 = self.全局变量表.borrow().get(名称).cloned();
        if let Some(v) = 全局值 {
            return Ok(format!("{} = {}", 名称, self.表示(&v)?));
        }
        Ok(format!("（没有名字 {}）", 名称))
    }

    /// 构造运行时错误（附带当前帧的行号）。
    pub fn 构造运行时错误(&self, 异常类型: &str, 消息值: impl Into<String>) -> 运行时错误 {
        let mut e = 运行时错误::新建(异常类型, 消息值);
        if let Some(f) = self.帧列表.last() {
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|i| i.行)
                .unwrap_or(f.代码.首行号);
            e.回溯.push(回溯项 {
                文件: Rc::from(f.代码.文件名.as_str()),
                行: 行号,
                函数值: Rc::from(f.名称.as_str()),
            });
        }
        e
    }

    /// 把当前帧记进错误的回溯里（`抛出` 时调用；同一帧重复记录会去重）。
    fn 压入回溯帧(&self, e: &mut 运行时错误) {
        if let Some(f) = self.帧列表.last() {
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|i| i.行)
                .unwrap_or(f.代码.首行号);
            let 条目 = 回溯项 {
                文件: Rc::from(f.代码.文件名.as_str()),
                行: 行号,
                函数值: Rc::from(f.名称.as_str()),
            };
            if e.回溯.last().map(|t| (t.文件.clone(), t.行, t.函数值.clone()))
                != Some((条目.文件.clone(), 条目.行, 条目.函数值.clone()))
            {
                e.回溯.push(条目);
            }
        }
    }

    /// 把错误里收集到的帧链物化成 `回溯` 对象链（异常实例的 `__回溯__`）。
    fn 回溯链(&self, entries: &[回溯项]) -> 值 {
        let mut 帧集: Vec<(String, usize, String)> = Vec::new();
        if entries.is_empty() {
            if let Some(f) = self.帧列表.last() {
                let 行号 = f
                    .代码
                    .指令表
                    .get(f.程序计数器.saturating_sub(1))
                    .map(|i| i.行)
                    .unwrap_or(f.代码.首行号);
                帧集.push((f.代码.文件名.to_string(), 行号 as usize, f.名称.to_string()));
            }
        } else {
            for e in entries {
                帧集.push((e.文件.to_string(), e.行 as usize, e.函数值.to_string()));
            }
        }
        // `err.回溯` 按「最内层在最前」收集；逐层向后串，链头就是最外层。
        let mut next = 值::空;
        for (文件2, 行号, 函数) in 帧集.into_iter() {
            let mut d = HashMap::new();
            d.insert("文件名".to_string(), 值::文本(Rc::from(文件2.as_str())));
            d.insert("行号".to_string(), 值::整数(行号 as i64));
            d.insert("函数名".to_string(), 值::文本(Rc::from(函数.as_str())));
            d.insert("下一层".to_string(), next);
            next = 值::新建实例(实例 {
                所属类: self.内建类型表.回溯类型.clone(),
                字典字段: RefCell::new(d),
                载荷: RefCell::new(None),
            });
        }
        next
    }

    /// 在当前帧寻找处理器。返回 `None` 表示没有处理器，异常继续向上传播。
    fn 处理异常(&mut self, 错误值: 运行时错误) -> Result<Option<()>, 运行时错误> {
        self.上次错误 = Some(错误值.clone());
        let 异常值 = match 错误值.载荷.clone() {
            Some(v) => v,
            None => {
                self.异常项.创建实例(&错误值.异常类型, &错误值.消息)?
            }
        };
        // 异常实例上的 `__回溯__`：把错误里收集到的帧链物化成 `回溯` 对象。
        // 跨帧传播时回溯条目才逐渐齐全；每次覆盖成更完整的一条链。
        if !错误值.回溯.is_empty() {
            if let 值::实例(i) = &异常值 {
                let 回溯值 = self.回溯链(&错误值.回溯);
                let 实例 = i.borrow();
                let mut d = 实例.字典字段.borrow_mut();
                d.insert("__回溯__".to_string(), 回溯值.clone());
                d.insert("__traceback__".to_string(), 回溯值);
            }
        }
        loop {
            // 「等待 协程」压进来的子帧和调用者的帧在**同一个**帧栈上，
            // 所以这里没处理器时要把它弹掉、让父帧继续处理 ——
            // 否则异常会跳过父帧的 `尝试`，直接从最外层漏出去。
            let 已等待 = self
                .帧列表
                .last()
                .map(|f| f.等待目标.is_some() && f.处理器.is_empty())
                .unwrap_or(false);
            if 已等待 {
                self.帧列表.pop();
                continue;
            }
            let 处理 = match self.帧列表.last_mut() {
                Some(f) => f.处理器.pop(),
                None => return Ok(None),
            };
            let 处理 = match 处理 {
                Some(h) => h,
                None => return Ok(None),
            };
            match 处理.种类 {
                处理器种类::捕获 => {
                    let 回溯值 = self.回溯链(&错误值.回溯);
                    let f = self.帧列表.last_mut().unwrap();
                    // 与 CPython 的 exc_info 栈一致：进入新的 `except` 体时，
                    // 只有仍然挂在本帧处理器栈上的那些「正在处理」才算数，
                    // 处理器体里逃逸出去的旧异常要丢掉。
                    let 保留值 = f.处理器.len();
                    f.已处理异常.truncate(保留值);
                    f.已处理异常.push(异常值.clone());
                    f.栈.push(异常值.clone());
                    // 同一帧内抛出并捕获时没有跨帧条目，就用当前帧补一层。
                    if let 值::实例(i) = &异常值 {
                        let 实例 = i.borrow();
                        if !实例.字典字段.borrow().contains_key("__回溯__") {
                            let mut d = 实例.字典字段.borrow_mut();
                            d.insert("__回溯__".to_string(), 回溯值.clone());
                            d.insert("__traceback__".to_string(), 回溯值);
                        }
                    }
                    f.程序计数器 = 处理.目标;
                    return Ok(Some(()));
                }
                处理器种类::最终 => {
                    let f = self.帧列表.last_mut().unwrap();
                    f.栈.push(异常值.clone());
                    f.程序计数器 = 处理.目标;
                    return Ok(Some(()));
                }
                处理器种类::使用 => {
                    // 调用 `__退出__(异常类型, 异常值, None)`。
                    let exit = match 处理.数据.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let 异常类型 = match &异常值 {
                        值::实例(i) => 值::类型(i.borrow().所属类.clone()),
                        _ => 值::空,
                    };
                    let r = self.调用值(&exit, vec![异常类型, 异常值.clone(), 值::空], vec![])?;
                    if r.为真() {
                        let f = self.帧列表.last_mut().unwrap();
                        f.程序计数器 = 处理.目标;
                        return Ok(Some(()));
                    }
                    // 返回假 → 异常继续传播。
                    continue;
                }
                处理器种类::异步使用 => {
                    // 与 `With` 相同，但退出可调用对象返回的等待对象要驱动完。
                    let exit = match 处理.数据.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let 异常类型 = match &异常值 {
                        值::实例(i) => 值::类型(i.borrow().所属类.clone()),
                        _ => 值::空,
                    };
                    let r = self.调用值(&exit, vec![异常类型, 异常值.clone(), 值::空], vec![])?;
                    let r = self.等待值(r)?;
                    if r.为真() {
                        let f = self.帧列表.last_mut().unwrap();
                        f.程序计数器 = 处理.目标;
                        return Ok(Some(()));
                    }
                    continue;
                }
            }
        }
    }

    /// 执行一条指令。
    fn 执行(&mut self, 指令2: crate::字节码::指令) -> Result<流程, 运行时错误> {        let 操作 = 指令2.操作码;
        let 行号 = 指令2.行;
        let _ = 行号;
        macro_rules! 帧 {
            () => {
                self.帧列表.last_mut().unwrap()
            };
        }
        macro_rules! 弹出 {
            () => {
                帧!().栈.pop().unwrap_or(值::空)
            };
        }
        macro_rules! 弹出多个 {
            ($n:expr) => {{
                let f = 帧!();
                let n = $n;
                let 位置值 = f.栈.len() - n;
                f.栈.drain(位置值..).collect::<Vec<_>>()
            }};
        }

        match 操作 {
            操作::装载常量(i) => {
                let v = 帧!().代码.常量表.get(i).cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            // 模块作用域的名字就是模块的全局命名空间；类体帧有 `类命名空间`，
            // 先查类命名空间，再落到全局命名空间与内建命名空间。
            操作::装载名称(i) => {
                let (名称, 类命名空间, 已记录) = {
                    let f = 帧!();
                    let 已记录 = f
                        .类项
                        .iter()
                        .rev()
                        .find(|(n, _)| n == &f.代码.名称表[i])
                        .map(|(_, v)| v.clone());
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), 已记录)
                };
                let mut 值 = 已记录;
                if 值.is_none() {
                    if let Some(命名空间) = &类命名空间 {
                        值 = self.命名空间查找(命名空间, &名称)?;
                    }
                }
                match 值 {
                    Some(v) => 帧!().栈.push(v),
                    None => {
                        let g = 帧!().全局变量表.clone();
                        let v = self.在其中查找(&g, &名称)?;
                        帧!().栈.push(v);
                    }
                }
            }
            操作::存储名称(i) => {
                let (名称, 类命名空间, 全局表) = {
                    let f = 帧!();
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), f.全局变量表.clone())
                };
                let v = 弹出!();
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间设置(&命名空间, &名称, &v)?;
                        let f = 帧!();
                        记录类入口(&mut f.类项, &名称, v);
                    }
                    None => {
                        全局表.borrow_mut().insert(名称, v);
                    }
                }
            }
            操作::删除名称(i) => {
                let (名称, 类命名空间, 全局表) = {
                    let f = 帧!();
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), f.全局变量表.clone())
                };
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间删除(&命名空间, &名称)?;
                        let f = 帧!();
                        f.类项.retain(|(n, _)| n != &名称);
                    }
                    None => {
                        全局表.borrow_mut().remove(&名称);
                    }
                }
            }
            操作::装载全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let g = 帧!().全局变量表.clone();
                let v = self.在其中查找(&g, &名称)?;
                帧!().栈.push(v);
            }
            操作::存储全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let v = 弹出!();
                let g = 帧!().全局变量表.clone();
                g.borrow_mut().insert(名称, v);
            }
            操作::删除全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let g = 帧!().全局变量表.clone();
                g.borrow_mut().remove(&名称);
            }
            操作::装载局部(i) => {
                let v = 帧!().局部.get(i).cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            操作::存储局部(i) => {
                let v = 弹出!();
                let f = 帧!();
                if i < f.局部.len() {
                    f.局部[i] = v;
                }
            }
            操作::删除局部(i) => {
                let f = 帧!();
                if i < f.局部.len() {
                    f.局部[i] = 值::空;
                }
            }
            操作::装载单元(i) | 操作::装载自由(i) => {
                let cell = 帧!().单元.get(i).cloned();
                let v = match cell {
                    Some(c) => c.borrow().clone(),
                    None => 值::空,
                };
                帧!().栈.push(v);
            }
            操作::存储单元(i) | 操作::存储自由(i) => {
                let v = 弹出!();
                if let Some(c) = 帧!().单元.get(i) {
                    *c.borrow_mut() = v;
                }
            }
            操作::删除自由(i) => {
                if let Some(c) = 帧!().单元.get(i) {
                    *c.borrow_mut() = 值::空;
                }
            }
            操作::弹出值 => {
                let v = 帧!().栈.pop();
                if self.交互回显 && (self.帧列表.len() <= 1 || self.强制回显 > 0) {
                    self.上次弹出 = v;
                }
            }
            操作::复制栈顶 => {
                let v = 帧!().栈.last().cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            操作::交换 => {
                let f = 帧!();
                let n = f.栈.len();
                if n >= 2 {
                    f.栈.swap(n - 1, n - 2);
                }
            }
            操作::旋转三 => {
                let f = 帧!();
                let n = f.栈.len();
                if n >= 3 {
                    let v = f.栈.remove(n - 3);
                    f.栈.push(v);
                }
            }
            操作::装载属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 对象 = 弹出!();
                let v = self.取属性(&对象, &名称)?;
                帧!().栈.push(v);
            }
            操作::存储属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 值 = 弹出!();
                let 对象 = 弹出!();
                self.设属性(&对象, &名称, 值)?;
            }
            操作::删除属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 对象 = 弹出!();
                self.删属性(&对象, &名称)?;
            }
            操作::调用(n) => {
                let 实参 = 弹出多个!(n);
                let 被调者 = 弹出!();
                let v = self.调用值(&被调者, 实参, vec![])?;
                帧!().栈.push(v);
            }
            操作::关键字调用 { 参数个数, 关键字个数, 关键字名 } => {
                let 关键字名集值项 = 帧!().代码.常量表.get(关键字名).cloned();
                let 名称集: Vec<String> = match 关键字名集值项 {
                    Some(值::元组(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let 值集 = 弹出多个!(关键字个数);
                let 实参 = 弹出多个!(参数个数);
                let 被调者 = 弹出!();
                let 关键字实参: Vec<(String, 值)> = 名称集
                    .into_iter()
                    .zip(值集)
                    .collect();
                let v = self.调用值(&被调者, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
            操作::解包调用 => {
                let 关键字 = 弹出!();
                let 元组2 = 弹出!();
                let 被调者 = 弹出!();
                let 实参: Vec<值> = match 元组2 {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                let 关键字实参: Vec<(String, 值)> = match &关键字 {
                    值::字典(d) => d
                        .borrow()
                        .项()
                        .into_iter()
                        .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v)))
                        .collect(),
                    _ => Vec::new(),
                };
                let v = self.调用值(&被调者, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
            操作::调用方法(name_i, n) => {
                let 名称 = 帧!().代码.名称表[name_i].clone();
                let 实参 = 弹出多个!(n);
                let 对象 = 弹出!();
                let m = self.取属性(&对象, &名称)?;
                let v = self.调用值(&m, 实参, vec![])?;
                帧!().栈.push(v);
            }
            操作::调用方法带关键字(name_i, n, kwnames_i) => {
                let 名称 = 帧!().代码.名称表[name_i].clone();
                let 关键字名集值项 = 帧!().代码.常量表.get(kwnames_i).cloned();
                let 名称集: Vec<String> = match 关键字名集值项 {
                    Some(值::元组(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let 关键字数 = 名称集.len();
                let 值集 = 弹出多个!(关键字数);
                let 实参 = 弹出多个!(n);
                let 对象 = 弹出!();
                let m = self.取属性(&对象, &名称)?;
                let 关键字实参: Vec<(String, 值)> = 名称集.into_iter().zip(值集).collect();
                let v = self.调用值(&m, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
            操作::二元运算(操作) => {
                let b = 弹出!();
                let a = 弹出!();
                let v = self.二元运算(操作, &a, &b)?;
                帧!().栈.push(v);
            }
            操作::一元运算(操作) => {
                let a = 弹出!();
                let v = self.一元运算(操作, &a)?;
                帧!().栈.push(v);
            }
            操作::比较(操作) => {
                let b = 弹出!();
                let a = 弹出!();
                let v = self.比较(操作, &a, &b)?;
                帧!().栈.push(v);
            }
            操作::构建列表(n) => {
                let 项目 = 弹出多个!(n);
                帧!().栈.push(值::新建列表(项目));
            }
            操作::构建元组(n) => {
                let 项目 = 弹出多个!(n);
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::构建集合(n) => {
                let 项目 = 弹出多个!(n);
                let mut 集合值: Vec<值> = Vec::new();
                for 迭代项 in 项目 {
                    if !self.集合包含项(&集合值, &迭代项)? {
                        集合值.push(迭代项);
                    }
                }
                帧!().栈.push(值::新建集合(集合值));
            }
            操作::构建字典(n) => {
                let 项目 = 弹出多个!(n * 2);
                let mut d = 字典::新建();
                let mut i = 0;
                while i + 1 < 项目.len() {
                    d.插入(项目[i].clone(), 项目[i + 1].clone());
                    i += 2;
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::格式化值(代码值) => {
                let 说明 = 弹出!();
                let v = 弹出!();
                let 说明文本 = match &说明 {
                    值::文本(s) => s.to_string(),
                    其他 => self.转文本(其他)?,
                };
                let mut 值项 = v;
                if 代码值 != 0 {
                    let 文本错误 = match 代码值 {
                        2 | 3 => self.表示(&值项)?,
                        _ => self.转文本(&值项)?,
                    };
                    值项 = 值::文本(Rc::from(文本错误.as_str()));
                }
                let 已渲染 = crate::内建类型::应用格式说明(self, &值项, &说明文本)?;
                帧!().栈.push(值::文本(Rc::from(已渲染.as_str())));
            }
            操作::构建文本(n) => {
                let 项目 = 弹出多个!(n);
                let mut s = String::new();
                for 迭代项 in 项目 {
                    s.push_str(&self.转文本(&迭代项)?);
                }
                帧!().栈.push(值::文本(Rc::from(s.as_str())));
            }
            操作::构建切片 => {
                let step = 弹出!();
                let 上界 = 弹出!();
                let 下界 = 弹出!();
                帧!().栈.push(值::切片 {
                    下界: if matches!(下界, 值::空) {
                        None
                    } else {
                        Some(Box::new(下界))
                    },
                    上界: if matches!(上界, 值::空) {
                        None
                    } else {
                        Some(Box::new(上界))
                    },
                    step: if matches!(step, 值::空) {
                        None
                    } else {
                        Some(Box::new(step))
                    },
                });
            }
            操作::取迭代器 => {
                let v = 弹出!();
                let 迭代项 = self.取迭代器(&v)?;
                帧!().栈.push(迭代项);
            }
            操作::取异步迭代器 => {
                let v = 弹出!();
                match self.取属性(&v, "__异步迭代__") {
                    Ok(f) => {
                        let r = self.调用值(&f, vec![], vec![])?;
                        帧!().栈.push(r);
                    }
                    Err(_) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("{} 不可异步迭代", self.显示类型名(&self.类型(&v))),
                        ));
                    }
                }
            }
            操作::异步循环迭代(目标2) => {
                let 迭代项 = 帧!().栈.last().cloned().unwrap_or(值::空);
                let next = self.取属性(&迭代项, "__异步下一个__")?;
                let step = self
                    .调用值(&next, vec![], vec![])
                    .and_then(|可等待值| self.等待值(可等待值));
                match step {
                    Ok(v) => {
                        帧!().栈.push(v);
                    }
                    Err(e) if e.异常类型.as_ref() == "StopAsyncIteration" => {
                        帧!().栈.pop();
                        帧!().程序计数器 = 目标2;
                    }
                    Err(e) => return Err(e),
                }
            }
            操作::循环迭代(目标2) => {
                let 迭代项 = 帧!().栈.last().cloned().unwrap_or(值::空);
                match self.迭代下一项(&迭代项)? {
                    Some(v) => 帧!().栈.push(v),
                    None => {
                        帧!().栈.pop();
                        帧!().程序计数器 = 目标2;
                    }
                }
            }
            操作::跳转(t) => {
                帧!().程序计数器 = t;
            }
            操作::弹出并假跳转(t) => {
                let v = 弹出!();
                if !self.为真(&v)? {
                    帧!().程序计数器 = t;
                }
            }
            操作::弹出并真跳转(t) => {
                let v = 弹出!();
                if self.为真(&v)? {
                    帧!().程序计数器 = t;
                }
            }
            操作::返回 => {
                let v = 弹出!();
                // 「等待 某协程」压进来的子帧：返回时把结果交回协程对象。
                let 已等待 = self.帧列表.last().and_then(|f| f.等待目标.clone());
                if let Some(g) = 已等待 {
                    let mut b = g.borrow_mut();
                    b.已完成 = true;
                    b.返回值 = Some(v.clone());
                    b.帧 = None;
                }
                // 生成器帧的「返回」表示迭代结束，不返回值。
                let 是否生成值 = self
                    .帧列表
                    .last()
                    .map(|f| f.生成器)
                    .unwrap_or(false);
                if 是否生成值 {
                    let f = self.帧列表.pop().unwrap();
                    if let Some(g) = self.生成器栈.last() {
                        let mut b = g.borrow_mut();
                        b.帧 = None;
                        b.已完成 = true;
                        b.返回值 = Some(v.clone());
                    }
                    self.生成器已完成 = true;
                    if self.保留已完成 {
                        self.已完成 = Some(f);
                    }
                    return Ok(流程::Suspend);
                }
                return Ok(流程::返回(v));
            }
            操作::等待值 => {
                let v = 弹出!();
                match &v {
                    // 未来：完成了就取值，没完成就让整个任务挂起。
                    值::未来(f) => {
                        let f = f.clone();
                        let 就绪值 = f.borrow().结果();
                        match 就绪值 {
                            Some(r) => 帧!().栈.push(r),
                            None => {
                                if !self.任务模式 {
                                    return Err(self.构造运行时错误(
                                        "RuntimeError",
                                        "等待 一个还没完成的未来只能在任务里做（先用 运行(协程) 或 创建任务 调度它）",
                                    ));
                                }
                                self.待定未来 = Some(f);
                                return Ok(流程::等待);
                            }
                        }
                    }
                    // 协程：把它的帧压进来当子帧，天然共享同一个任务帧栈，
                    // 于是它里头的 `等待` 挂起时整个任务一起挂起。
                    值::生成器(g) => {
                        let g = g.clone();
                        let (完成值, is_coro, 返回值2) = {
                            let b = g.borrow();
                            (b.已完成, b.是协程, b.返回值.clone())
                        };
                        if 完成值 {
                            帧!().栈.push(返回值2.unwrap_or(值::空));
                        } else if !is_coro {
                            // 普通生成器：照旧驱动到结束。
                            let 输出 = self.驱动协程(&g)?;
                            帧!().栈.push(输出);
                        } else {
                            let 帧值 = { g.borrow_mut().帧.take() };
                            match 帧值 {
                                Some(mut f) => {
                                    f.生成器 = false;
                                    f.等待目标 = Some(g.clone());
                                    self.帧列表.push(f);
                                }
                                None => 帧!().栈.push(值::空),
                            }
                        }
                    }
                    其他 => 帧!().栈.push(其他.clone()),
                }
            }
            操作::让出 => {
                let v = 弹出!();
                self.上次让出 = Some(v);
                self.生成器已完成 = false;
                // 把当前帧整个存进生成器对象，退出执行循环实现「挂起」。
                if let Some(f) = self.帧列表.pop() {
                    match self.生成器栈.last() {
                        Some(g) => g.borrow_mut().帧 = Some(f),
                        None => {
                            return Err(self.构造运行时错误(
                                "SystemError",
                                "在非生成器里出现让出",
                            ))
                        }
                    }
                }
                return Ok(流程::Suspend);
            }
            操作::让出自 => {
                let v = 弹出!();
                let 父 = match self.生成器栈.last() {
                    Some(g) => g.clone(),
                    None => {
                        return Err(
                            self.构造运行时错误("SystemError", "在非生成器里出现让出自")
                        )
                    }
                };
                if let 值::生成器(子项) = &v {
                    父.borrow_mut().委托 = Some(委托::生成器(子项.clone()));
                } else {
                    let 迭代项 = self.取迭代器(&v)?;
                    父.borrow_mut().委托 = Some(委托::迭代器(迭代项));
                }
                match self.驱动委托(&父) {
                    Ok(Some(y)) => {
                        // 委托目标让出了一个值：父生成器跟着挂起。
                        self.上次让出 = Some(y);
                        self.生成器已完成 = false;
                        if let Some(f) = self.帧列表.pop() {
                            父.borrow_mut().帧 = Some(f);
                        }
                        return Ok(流程::Suspend);
                    }
                    Ok(None) => {
                        // 委托结束，返回值已经压在栈上，继续执行。
                    }
                    Err(e) => {
                        父.borrow_mut().委托 = None;
                        if self.处理异常(e.clone())?.is_none() {
                            return Err(e);
                        }
                    }
                }
            }
            操作::压入处理器 { 目标, 种类, 槽位 } => {
                let 数据2 = match 槽位 {
                    Some(s) => 帧!().局部.get(s).cloned(),
                    None => None,
                };
                帧!().处理器.push(处理器 {
                    目标: 目标,
                    种类: 种类,
                    数据: 数据2,
                });
            }
            操作::弹出处理器 => {
                帧!().处理器.pop();
            }
            操作::弹出异常 => {
                // 只退出「正在处理」状态；异常值早在处理器体开头就丢弃了。
                帧!().已处理异常.pop();
            }
            操作::最终块结束 { .. } => {
                // `finally` 收尾：正常路径继续往下走。
            }
            操作::抛出 => {
                let v = 弹出!();
                let mut 错误值 = self.异常值转错误(&v)?;
                self.压入回溯帧(&mut 错误值);
                self.附加隐式上下文(&mut 错误值);
                self.从实例同步链(&mut 错误值, &v);
                return Err(错误值);
            }
            操作::抛出源于 => {
                let 异常 = 弹出!();
                let 原因 = 弹出!();
                let mut 错误值 = self.异常值转错误(&异常)?;
                self.压入回溯帧(&mut 错误值);
                self.附加隐式上下文(&mut 错误值);
                // 显式原因：写入 `__原因__`，并标记「抑制上下文」——
                // 对应 CPython 的 `raise ... from ...`（含 `from None`）。
                if let 值::实例(i) = &异常 {
                    let 实例 = i.borrow();
                    let mut d = 实例.字典字段.borrow_mut();
                    d.insert("__原因__".to_string(), 原因.clone());
                    d.insert("__cause__".to_string(), 原因);
                    d.insert("__抑制上下文__".to_string(), 值::布尔(true));
                    d.insert("__suppress_context__".to_string(), 值::布尔(true));
                }
                self.从实例同步链(&mut 错误值, &异常);
                return Err(错误值);
            }
            操作::重新抛出 => {
                let 当前 = self.帧列表.last().and_then(|f| f.已处理异常.last()).cloned();
                return match 当前 {
                    Some(v) => Err(self.异常值转错误(&v)?),
                    None => Err(self.构造运行时错误("RuntimeError", "没有正在处理的异常")),
                };
            }
            操作::设置待处理异常 => {
                帧!().栈.pop();
            }
            操作::导入(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                // 导入 包.子 要先把整条链都导进来，但**绑定的名字是顶层包**
                // （与 Python 一致：import a.b 之后只有  可见）。
                let 完整值 = self.导入模块(&名称)?;
                let 栈顶 = 名称.split('.').next().unwrap_or(名称.as_str()).to_string();
                let m = if 栈顶 == 名称 { 完整值 } else { self.导入模块(&栈顶)? };
                帧!().栈.push(m);
            }
            操作::从导入 {
                模块,
                名称,
                层级值,
            } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 属性 = match 帧!().代码.常量表.get(名称) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 完整值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let v = self.导入成员(&完整值, &属性)?;
                帧!().栈.push(v);
            }
            操作::导入星号 { 模块, 层级值 } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 方法名值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let 模块 = self.导入模块(&方法名值)?;
                if let 值::模块(mm) = &模块 {
                    let 项目: Vec<(String, 值)> = mm
                        .borrow()
                        .字典字段
                        .borrow()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (k, v) in 项目 {
                        if !k.starts_with('_') {
                            self.全局变量表.borrow_mut().insert(k, v);
                        }
                    }
                }
            }
            操作::断言(消息) => {
                let v = 弹出!();
                if !self.为真(&v)? {
                    let 文本错误 = match 消息 {
                        Some(i) => match 帧!().代码.常量表.get(i) {
                            Some(值::文本(s)) => s.to_string(),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    let e = if 文本错误.is_empty() {
                        self.构造运行时错误("AssertionError", "断言失败")
                    } else {
                        self.构造运行时错误("AssertionError", 文本错误)
                    };
                    return Err(e);
                }
            }
            操作::断言失败 => {
                let v = 弹出!();
                let 文本错误 = self.转文本(&v)?;
                return Err(self.构造运行时错误("AssertionError", 文本错误));
            }
            操作::检查异常 { 目标, 绑定, 失败目标 } => {
                let 类型 = 弹出!();
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                if self.异常匹配(&异常, &类型)? {
                    if let Some(槽位值) = 绑定 {
                        let f = 帧!();
                        if 槽位值 < f.局部.len() {
                            f.局部[槽位值] = 异常;
                        }
                    }
                    帧!().程序计数器 = 目标;
                } else {
                    // 不匹配：跳到下一个 `except` 的类型判断（或最后抛出）。
                    帧!().程序计数器 = 失败目标;
                }
            }
            操作::检查星号 { 目标, 失败目标, 绑定, 剩余 } => {
                let 类型 = 弹出!();
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                // 首次进入分派块时把异常组拆成子异常列表，之后每个分支
                // 都在这份「剩余」列表上继续拆。
                let 当前值 = 帧!().局部.get(剩余).cloned().unwrap_or(值::空);
                let 其余列表 = match 当前值 {
                    值::列表(l) => l,
                    _ => {
                        let 项目 = self.异常组调用("剥", vec![异常.clone()])?;
                        let l = match 项目 {
                            值::列表(l) => l,
                            其他 => Rc::new(RefCell::new(self.迭代为列表(&其他)?)),
                        };
                        if 剩余 < 帧!().局部.len() {
                            帧!().局部[剩余] = 值::列表(l.clone());
                        }
                        l
                    }
                };
                let 分割值 = self.异常组调用(
                    "拆开",
                    vec![值::新建列表(其余列表.borrow().clone()), 类型.clone()],
                )?;
                let (matched, 剩余集) = match 分割值 {
                    值::元组(t) if t.len() == 2 => (t[0].clone(), t[1].clone()),
                    其他 => {
                        let 已显示 = self.表示(&其他)?;
                        return Err(self.构造运行时错误(
                            "SystemError",
                            format!("异常组拆分返回了意外的值：{}", 已显示),
                        ));
                    }
                };
                let 已匹配条目集 = match &matched {
                    值::列表(l) => l.borrow().clone(),
                    _ => Vec::new(),
                };
                if 已匹配条目集.is_empty() {
                    帧!().程序计数器 = 失败目标;
                } else {
                    let 分组值 = self.异常组调用("成组", vec![matched.clone(), 异常.clone()])?;
                    let f = 帧!();
                    if 绑定 < f.局部.len() {
                        f.局部[绑定] = 分组值;
                    }
                    if 剩余 < f.局部.len() {
                        f.局部[剩余] = 剩余集.clone();
                    }
                    帧!().程序计数器 = 目标;
                }
            }
            操作::星号结束 { 剩余 } => {
                let 异常 = 弹出!();
                let 剩余集 = 帧!().局部.get(剩余).cloned().unwrap_or(值::空);
                let 计数 = match &剩余集 {
                    值::列表(l) => l.borrow().len(),
                    _ => 0,
                };
                if 计数 > 0 {
                    // 还有没人认领的子异常：把剩下的重新包成组抛出。
                    let 错误值 = match self.异常组调用("重抛", vec![异常, 剩余集]) {
                        Ok(_) => self.构造运行时错误("RuntimeError", "异常组里还有未处理的异常"),
                        Err(e) => e,
                    };
                    return Err(错误值);
                }
            }
            操作::捕获全部 { 目标, 绑定 } => {
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                if let Some(槽位值) = 绑定 {
                    let f = 帧!();
                    if 槽位值 < f.局部.len() {
                        f.局部[槽位值] = 异常;
                    }
                }
                帧!().程序计数器 = 目标;
            }
            操作::建立使用 => {
                let 上下文值 = 弹出!();
                let 进入值 = self.特殊方法(&上下文值, "__进入__", "__enter__")?;
                let exit = self.特殊方法(&上下文值, "__退出__", "__exit__")?;
                let 类型名称 = self.显示类型名(&self.类型(&上下文值));
                if 进入值.is_none() {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("{} 不支持使用语句（缺少 __进入__）", 类型名称),
                    ));
                }
                if exit.is_none() {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("{} 不支持使用语句（缺少 __退出__）", 类型名称),
                    ));
                }
                let 退出值边界值 = match &exit {
                    Some(e) => self.绑定描述符(e, &上下文值)?,
                    None => 值::空,
                };
                let 结果值2 = match 进入值 {
                    Some(f) => self.调用值(&f, vec![上下文值.clone()], vec![])?,
                    None => 上下文值.clone(),
                };
                // 栈序：先压 `__进入__` 的返回值，再压退出可调用对象（它在栈顶，
                // 紧跟着的 `存储局部(exit_slot)` 正好把它存起来）。
                帧!().栈.push(结果值2);
                帧!().栈.push(退出值边界值);
            }
            操作::建立异步使用 => {
                let 上下文值 = 弹出!();
                let 进入值 = self.取属性(&上下文值, "__异步进入__")?;
                let exit = self.取属性(&上下文值, "__异步退出__")?;
                let 已进入 = self.调用值(&进入值, vec![], vec![])?;
                let 结果值2 = self.等待值(已进入)?;
                // 栈序：先压 `__进入异步__` 的结果，再压退出可调用对象。
                帧!().栈.push(结果值2);
                帧!().栈.push(exit);
            }
            操作::结束异步使用 { 退出槽 } => {
                let exit = 帧!().局部.get(退出槽).cloned().unwrap_or(值::空);
                let r = self.调用值(&exit, vec![值::空, 值::空, 值::空], vec![])?;
                self.等待值(r)?;
            }
            操作::结束使用 { 退出槽 } => {
                let exit = 帧!().局部.get(退出槽).cloned().unwrap_or(值::空);
                self.调用值(&exit, vec![值::空, 值::空, 值::空], vec![])?;
            }
            操作::创建函数 {
                代码,
                默认值个数,
                仅关键字默认值个数,
                闭包,
                ..
            } => {
                let 关键字默认集值项 = 弹出多个!(仅关键字默认值个数);
                let 默认值集值项 = 弹出多个!(默认值个数);
                let 代码对象2 = {
                    let f = 帧!();
                    f.代码.代码表.get(代码).cloned()
                };
                let 代码对象2 = match 代码对象2 {
                    Some(c) => c,
                    None => {
                        return Err(self.构造运行时错误("SystemError", "找不到嵌套代码对象"));
                    }
                };
                let 单元: Vec<Rc<RefCell<值>>> = {
                    let f = 帧!();
                    闭包
                        .iter()
                        .filter_map(|i| f.单元.get(*i).cloned())
                        .collect()
                };
                // 仅关键字参数的默认值：按 `code.kwdefault_names` 的顺序配对。
                let mut 关键字默认集: Vec<(String, 值)> = Vec::new();
                for (i, 名称) in 代码对象2.关键字默认名表.iter().enumerate() {
                    if let Some(v) = 关键字默认集值项.get(i) {
                        关键字默认集.push((名称.clone(), v.clone()));
                    }
                }
                let f = 函数对象 {
                    名称: 代码对象2.名称.clone(),
                    限定名: 代码对象2.限定名.clone(),
                    代码: 代码对象2,
                    全局变量表: 帧!().全局变量表.clone(),
                    闭包: 单元,
                    默认值: 默认值集值项,
                    关键字默认值: 关键字默认集,
                    文档: None,
                };
                帧!().栈.push(值::函数(Rc::new(f)));
            }
            操作::创建类 { 代码, 基类个数, 名称, 关键字名 } => {
                let 关键字值集 = 弹出多个!(关键字名.len());
                let 基类集 = 弹出多个!(基类个数);
                let 代码对象2 = {
                    let f = 帧!();
                    f.代码.代码表.get(代码).cloned()
                };
                let 代码对象2 = match 代码对象2 {
                    Some(c) => c,
                    None => {
                        return Err(self.构造运行时错误("SystemError", "找不到类的代码对象"));
                    }
                };
                let (类名值, kw_names) = {
                    let f = 帧!();
                    let 类名值 = match f.代码.常量表.get(名称) {
                        Some(值::文本(s)) => s.to_string(),
                        _ => 代码对象2.名称.clone(),
                    };
                    let 关键字集: Vec<String> = 关键字名
                        .iter()
                        .map(|i| f.代码.名称表[*i].clone())
                        .collect();
                    (类名值, 关键字集)
                };
                // 类关键字：`元类=` 单独取出来，其余转给 `__准备__` 与 `__初始化子类__`。
                let mut 关键字实参: Vec<(String, 值)> = Vec::new();
                for (n, v) in kw_names.into_iter().zip(关键字值集) {
                    关键字实参.push((n, v));
                }
                let 元信息关键字 = 关键字实参
                    .iter()
                    .position(|(k, _)| k == "元类" || k == "元类");
                let 显式值元信息 = 元信息关键字.map(|i| 关键字实参.remove(i).1);
                // 基类必须是类型。
                let mut 基础值类型集 = Vec::new();
                for b in &基类集 {
                    match b {
                        值::类型(t) => 基础值类型集.push(t.clone()),
                        其他 => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", 其他.类型名()),
                            ))
                        }
                    }
                }
                // 元类：显式指定优先；否则取所有基类元类里最派生的那个。
                let 类型标记 = self.内建类型表.类型类型.clone();
                let 元信息 = match 显式值元信息 {
                    Some(值::类型(m)) => m,
                    Some(其他) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("元类必须是类型，得到的是{}", 其他.类型名()),
                        ))
                    }
                    None => {
                        let mut m = 类型标记.clone();
                        for b in &基础值类型集 {
                            let 位图 = b
                                .元类
                                .borrow()
                                .clone()
                                .unwrap_or_else(|| 类型标记.clone());
                            if !位图.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, &类型标记)) {
                                continue;
                            }
                            if 位图.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, &m)) {
                                m = 位图;
                            }
                        }
                        m
                    }
                };
                // `__准备__`：元类上的实现（若有）先造命名空间。
                // 按 CPython 的调用约定传 `(元类, 名字, 基类元组, **类关键字)`。
                let 基类集元组 = 值::元组(Rc::new(基类集.clone()));
                let 命名空间 = match 元信息.查特殊方法("__准备__", "__prepare__") {
                    Some(mut prep) => {
                        let 比较值函数值 = match &prep {
                            值::实例(i) => {
                                let 是否比较值 =
                                    i.borrow().所属类.名称.borrow().as_str() == "类方法";
                                if 是否比较值 {
                                    i.borrow().字典字段.borrow().get("函数").cloned()
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        };
                        if let Some(f) = 比较值函数值 {
                            prep = f;
                        }
                        self.调用值(
                            &prep,
                            vec![
                                值::类型(元信息.clone()),
                                值::文本(Rc::from(类名值.as_str())),
                                基类集元组.clone(),
                            ],
                            关键字实参.clone(),
                        )?
                    }
                    None => 值::新建字典(字典::新建()),
                };
                match &命名空间 {
                    值::字典(_) => {}
                    值::实例(i) => {
                        let 已有值 = i
                            .borrow()
                            .所属类
                            .查特殊方法("__设置项__", "__setitem__")
                            .is_some();
                        if !已有值 {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "`__准备__` 必须返回字典或支持 `__设置项__` 的映射",
                            ));
                        }
                    }
                    其他 => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!(
                                "`__准备__` 必须返回字典或映射，得到的是{}",
                                其他.类型名()
                            ),
                        ))
                    }
                }
                // 执行类体，再把命名空间交给元类建类。
                let (命名空间, entries) = self.执行类体(&代码对象2, 命名空间)?;
                self.待定类项 = Some(entries);
                let 结果值2 = self.调用值(
                    &值::类型(元信息.clone()),
                    vec![值::文本(Rc::from(类名值.as_str())), 基类集元组, 命名空间],
                    关键字实参,
                );
                self.待定类项 = None;
                let 结果值2 = 结果值2?;
                // 让直接写在类体里的函数知道「自己定义在哪个类」，零参 `超级()` 要用。
                if let 值::类型(t) = &结果值2 {
                    for 子项 in &代码对象2.代码表 {
                        *子项.所属类.borrow_mut() = Some(t.clone());
                    }
                }
                帧!().栈.push(结果值2);
            }
            操作::迭代器转元组 => {
                let v = 弹出!();
                let 项目 = self.迭代为列表(&v)?;
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::元组转列表 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                帧!().栈.push(值::新建列表(项目));
            }
            操作::列表转元组 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::列表(l) => l.borrow().clone(),
                    其他 => vec![其他],
                };
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::元组转集合 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                let mut 集合值 = Vec::new();
                for 迭代项 in 项目 {
                    if !self.集合包含项(&集合值, &迭代项)? {
                        集合值.push(迭代项);
                    }
                }
                帧!().栈.push(值::新建集合(集合值));
            }
            操作::转字典 => {
                let v = 弹出!();
                let mut d = 字典::新建();
                if let 值::字典(来源值) = &v {
                    for (k, 值项) in 来源值.borrow().项() {
                        d.插入(k, 值项);
                    }
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::字典合并 => {
                let b = 弹出!();
                let a = 弹出!();
                let mut d = 字典::新建();
                if let 值::字典(x) = &a {
                    for (k, v) in x.borrow().项() {
                        d.插入(k, v);
                    }
                }
                if let 值::字典(x) = &b {
                    for (k, v) in x.borrow().项() {
                        d.插入(k, v);
                    }
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::连接元组 { 个数 } => {
                let 项目 = 弹出多个!(个数);
                let mut 输出 = Vec::new();
                for 迭代项 in 项目 {
                    match 迭代项 {
                        值::元组(t) => 输出.extend(t.iter().cloned()),
                        其他 => 输出.push(其他),
                    }
                }
                帧!().栈.push(值::元组(Rc::new(输出)));
            }
            操作::解包 { 个数, 星号位置 } => {
                let v = 弹出!();
                let 来源值 = self.迭代为列表(&v)?;
                let mut 值集: Vec<值> = Vec::new();
                match 星号位置 {
                    None => {
                        for x in 来源值.into_iter().take(个数) {
                            值集.push(x);
                        }
                    }
                    Some(s) => {
                        // `a, *b, c = …`：星号吃掉中间的一段。
                        let n = 个数;
                        let 尾部长度 = n.saturating_sub(s + 1);
                        if 来源值.len() + 1 < n {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!("解包时值太少：需要 {} 个，得到 {} 个", n, 来源值.len()),
                            ));
                        }
                        let 分割值 = 来源值.len() - 尾部长度;
                        let 头结束 = s.min(分割值);
                        for x in 来源值[..头结束].iter() {
                            值集.push(x.clone());
                        }
                        let 中间值: Vec<值> = 来源值[头结束..分割值].to_vec();
                        值集.push(值::新建列表(中间值));
                        for x in 来源值[分割值..].iter() {
                            值集.push(x.clone());
                        }
                    }
                }
                // **逆序**压栈：首个元素在栈顶。
                for 迭代项 in 值集.into_iter().rev() {
                    帧!().栈.push(迭代项);
                }
            }
            操作::取项 => {
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                let v = self.取项(&对象, &下标)?;
                帧!().栈.push(v);
            }
            操作::取长度 => {
                let 对象 = 弹出!();
                let n = self.迭代为列表(&对象)?.len();
                帧!().栈.push(值::整数(n as i64));
            }
            操作::设项 => {
                let 值 = 弹出!();
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                self.设项(&对象, &下标, 值)?;
            }
            操作::删除项 => {
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                self.删项(&对象, &下标)?;
            }
            操作::列表添加(槽位值) => {
                let v = 弹出!();
                let f = 帧!();
                if let Some(值::列表(l)) = f.局部.get(槽位值) {
                    l.borrow_mut().push(v);
                }
            }
            操作::列表扩展(槽位值) => {
                let v = 弹出!();
                let 项目 = self.迭代为列表(&v)?;
                let f = 帧!();
                if let Some(值::列表(l)) = f.局部.get(槽位值) {
                    l.borrow_mut().extend(项目);
                }
            }
            操作::集合添加(槽位值) => {
                let v = 弹出!();
                let f = 帧!();
                if let Some(值::集合(s)) = f.局部.get(槽位值) {
                    s.borrow_mut().插入(v);
                }
            }
            操作::字典设项(槽位值) => {
                let 值 = 弹出!();
                let 键值 = 弹出!();
                let f = 帧!();
                if let Some(值::字典(d)) = f.局部.get(槽位值) {
                    d.borrow_mut().插入(键值, 值);
                }
            }
            操作::字典更新(槽位值) => {
                let v = 弹出!();
                // 字典解包要按键值对合并；`iterate_to_vec` 对字典只给键。
                let 对组: Vec<(值, 值)> = match &v {
                    值::字典(来源值) => 来源值.borrow().项(),
                    其他 => {
                        let 项目 = self.迭代为列表(其他)?;
                        项目
                            .into_iter()
                            .filter_map(|迭代项| match 迭代项 {
                                值::元组(t) if t.len() == 2 => {
                                    Some((t[0].clone(), t[1].clone()))
                                }
                                _ => None,
                            })
                            .collect()
                    }
                };
                let f = 帧!();
                if let Some(值::字典(d)) = f.局部.get(槽位值) {
                    for (k, 值项) in 对组 {
                        d.borrow_mut().插入(k, 值项);
                    }
                }
            }
            操作::列表推导压入 => {
                // 保留操作码，语义与 `列表添加` 相同。
            }
        }
        Ok(流程::继续)
    }

    // —— 垃圾回收 ——

    /// 从所有根出发做一次标记-清除，回收只能被自己引用的环状垃圾。
    ///
    /// 返回这次清掉的对象数。调用方应当保证处在**指令边界**上（安全点）。
    pub fn 回收垃圾(&mut self) -> usize {
        let mut 根集: Vec<值> = Vec::new();
        for (k, v) in self.全局变量表.borrow().iter() {
            根集.push(值::文本(Rc::from(k.as_str())));
            根集.push(v.clone());
        }
        for v in self.内建表.borrow().values() {
            根集.push(v.clone());
        }
        for v in self.模块表.borrow().values() {
            根集.push(v.clone());
        }
        for f in self.帧列表.iter() {
            压帧根(f, &mut 根集);
        }
        if let Some(f) = self.已完成.as_ref() {
            压帧根(f, &mut 根集);
        }
        for g in self.生成器栈.iter() {
            let b = g.borrow();
            if let Some(f) = b.帧.as_ref() {
                压帧根(f, &mut 根集);
            }
            if let Some(根值2) = b.返回值.as_ref() {
                根集.push(根值2.clone());
            }
        }
        if let Some(v) = self.上次让出.as_ref() {
            根集.push(v.clone());
        }
        if let Some(v) = self.上次弹出.as_ref() {
            根集.push(v.clone());
        }
        if let Some(e) = self.上次错误.as_ref() {
            if let Some(v) = e.载荷.as_ref() {
                根集.push(v.clone());
            }
        }
        crate::回收器::回收(&根集)
    }

    // —— 名字查找 ——

    /// 在**指定**的全局命名空间里找名字（先全局、再内建）。
    ///
    /// 必须按帧来找：模块 `甲` 里的函数读的是 `甲` 的全局命名空间，
    /// 而不是「当前 `self.globals`」—— 导入多个模块之后 `self.globals`
    /// 指向主程序那一份，用错就会报「名字没有定义」。
    fn 在其中查找(
        &mut self,
        全局表: &Rc<RefCell<HashMap<String, 值>>>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        if let Some(v) = 全局表.borrow().get(名称) {
            return Ok(v.clone());
        }
        if let Some(v) = self.内建表.borrow().get(名称) {
            return Ok(v.clone());
        }
        Err(self.构造运行时错误(
            "NameError",
            format!(
                "名字 “{}” 没有定义{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
        ))
    }

    // —— 类命名空间映射 ——

    /// 从类命名空间映射里读一个名字。映射可以是字典，也可以是带
    /// `__获取项__` 的实例（`__准备__` 返回的自定义映射）。
    fn 命名空间查找(&mut self, 命名空间: &值, 名称: &str) -> Result<Option<值>, 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                Ok(d.borrow().取(&键值).cloned())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__获取项__", "__getitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    // 缺键通常抛 `键错误`，类体的名字查找要退回全局命名空间。
                    match self.调用值(&f, vec![命名空间.clone(), 键值], vec![]) {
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
    fn 命名空间设置(&mut self, 命名空间: &值, 名称: &str, 值: &值) -> Result<(), 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                d.borrow_mut().插入(键值, 值.clone());
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__设置项__", "__setitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    self.调用值(&f, vec![命名空间.clone(), 键值, 值.clone()], vec![])?;
                    Ok(())
                } else {
                    Err(self.构造运行时错误(
                        "TypeError",
                        "类命名空间必须是字典或支持 __设置项__ 的映射",
                    ))
                }
            }
            _ => Err(self.构造运行时错误(
                "TypeError",
                "类命名空间必须是字典或支持 __设置项__ 的映射",
            )),
        }
    }

    /// 从类命名空间映射里删一个名字。
    fn 命名空间删除(&mut self, 命名空间: &值, 名称: &str) -> Result<(), 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                d.borrow_mut().移除(&键值);
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__删除项__", "__delitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    // 删除不存在的键时忽略（`删除 名字` 的语义由调用方决定）。
                    let _ = self.调用值(&f, vec![命名空间.clone(), 键值], vec![]);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    // —— 属性 ——

    /// 取属性。
    pub fn 取属性(&mut self, 对象: &值, 名称: &str) -> Result<值, 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if t.名称.borrow().as_str() == "超级" {
                    return self.父类属性(实例, 名称);
                }
                match 名称 {
                    "__类__" => return Ok(值::类型(t.clone())),
                    "__字典__" => {
                        let mut d = 字典::新建();
                        for (k, v) in 实例.borrow().字典字段.borrow().iter() {
                            d.插入(值::文本(Rc::from(k.as_str())), v.clone());
                        }
                        return Ok(值::新建字典(d));
                    }
                    // 异常链：CPython 里没设过也返回 `None`，不会报属性错误。
                    "__原因__" | "__上下文__"
                        if t.是异常 =>
                    {
                        return Ok(实例
                            .borrow()
                            .字典字段
                            .borrow()
                            .get(名称)
                            .cloned()
                            .unwrap_or(值::空))
                    }
                    "__抑制上下文__" | "__suppress_context__" if t.是异常 => {
                        return Ok(实例
                            .borrow()
                            .字典字段
                            .borrow()
                            .get(名称)
                            .cloned()
                            .unwrap_or(值::布尔(false)))
                    }
                    _ => {}
                }
                // 1. 数据描述符优先。
                if let Some(desc) = t.在继承链查找(名称) {
                    if crate::类型对象::是数据描述符(&desc) {
                        return self.绑定描述符(&desc, 对象);
                    }
                }
                // 2. 实例字典。
                if let Some(v) = 实例.borrow().字典字段.borrow().get(名称) {
                    return Ok(v.clone());
                }
                // 3. 类型 MRO（普通方法要绑定）。
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                // 4. `__获取属性__` 兜底。
                if let Some(f) = t.查特殊方法("__获取属性__", "__getattr__") {
                    return self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称))],
                        vec![],
                    );
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                对象.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::类型(t) => {
                // 类对象的内建属性：比类型字典优先。
                match 名称 {
                    "__名称__" | "__限定名__" => {
                        return Ok(值::文本(Rc::from(self.显示类型名(&t).as_str())))
                    }
                    "__模块__" => {
                        return Ok(t
                            .字典字段
                            .borrow()
                            .get("__模块__")
                            .cloned()
                            .unwrap_or_else(|| 值::文本(Rc::from("内建"))))
                    }
                    "__文档__" => {
                        return Ok(t
                            .字典字段
                            .borrow()
                            .get("__文档__")
                            .cloned()
                            .unwrap_or(值::空))
                    }
                    "__基类__" => {
                        let 基类集: Vec<值> = t
                            .基类
                            .borrow()
                            .iter()
                            .map(|b| 值::类型(b.clone()))
                            .collect();
                        return Ok(值::元组(Rc::new(基类集)));
                    }
                    "__方法解析顺序__" => {
                        let 方法序: Vec<值> = t
                            .方法解析顺序
                            .borrow()
                            .iter()
                            .map(|b| 值::类型(b.clone()))
                            .collect();
                        return Ok(值::元组(Rc::new(方法序)));
                    }
                    "__类__" => {
                        return Ok(值::类型(self.类型(对象)));
                    }
                    _ => {}
                }
                // 元类的数据描述符优先于类自己的字典（CPython 的查找顺序）。
                let 元信息 = self.类型(对象);
                if let Some(desc) = 元信息.在继承链查找(名称) {
                    if crate::类型对象::是数据描述符(&desc) {
                        return self.绑定描述符(&desc, 对象);
                    }
                }
                if let Some(v) = t.在继承链查找(名称) {
                    // 类上访问描述符：`__获取描述器__(描述符, 空, 类)`。
                    // 这样 `类.类方法` 绑定到类、`类.静态方法` 原样返回、`类.属性` 返回属性对象。
                    if let 值::实例(_) = v {
                        let 数据表 = self.类型(&v);
                        if let Some(g) = 数据表.查特殊方法("__获取描述器__", "__get__") {
                            return self.调用值(
                                &g,
                                vec![v.clone(), 值::空, 值::类型(t.clone())],
                                vec![],
                            );
                        }
                    }
                    return Ok(v);
                }
                // 类自己的字典里没有：看元类（元类方法会绑定到类对象）。
                if let Some(v) = 元信息.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "类型 “{}” 没有属性 “{}”{}",
                t.名称.borrow(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::模块(m) => {
                if let Some(v) = m.borrow().字典字段.borrow().get(名称) {
                    return Ok(v.clone());
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "模块 “{}” 没有属性 “{}”{}",
                m.borrow().名称,
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::复数(正则值, 导入值) => match 名称 {
                "实部" => Ok(值::浮点(*正则值)),
                "虚部" => Ok(值::浮点(*导入值)),
                "模" => Ok(值::浮点(正则值.hypot(*导入值))),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                "复数 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                    ))
                }
            },
            值::分数(数值实参, 分母) => match 名称 {
                "分子" => Ok(值::整数(*数值实参)),
                "分母" => Ok(值::整数(*分母)),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                "分数 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                    ))
                }
            },
            值::字典(d) => {
                // 字典的点号访问：CPython 没有这个语法，但源语言里
                // 库函数返回的字典用点号取字段更顺手，这里作为扩展支持。
                let 键值 = 值::文本(Rc::from(名称));
                if let Some(v) = d.borrow().取(&键值) {
                    return Ok(v.clone());
                }
                // 字典自己的方法（`键`/`值`/`项目` 等）走类型字典。
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "字典 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::文本(_) | 值::字节串(_) | 值::列表(_) | 值::元组(_)
            | 值::集合(_) | 值::生成器(_) | 值::字节数组(_) | 值::冻结集合(_)
            | 值::十进制(_, _) | 值::内存视图(_) | 值::整数(_) | 值::浮点(_)
            | 值::布尔(_) => {
                // 内建类型的方法直接挂在自己的类型字典里。
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                对象.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!(
                "{} 没有属性 “{}”{}",
                其他.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
            )),
        }
    }

    /// 设属性。
    pub fn 设属性(&mut self, 对象: &值, 名称: &str, 值: 值) -> Result<(), 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                // 数据描述符优先。
                if let Some(desc) = t.在继承链查找(名称) {
                    if crate::类型对象::是数据描述符(&desc) {
                        // 注意：`__设置描述器__` 在**描述符自己的类型**上，不在实例的类型上。
                        let 数据表 = self.类型(&desc);
                        if let Some(s) = 数据表.查特殊方法("__设置描述器__", "__set__") {
                            self.调用值(&s, vec![desc.clone(), 对象.clone(), 值], vec![])?;
                            return Ok(());
                        }
                    }
                }
                if let Some(f) = t.查特殊方法("__设置属性__", "__setattr__") {
                    self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称)), 值],
                        vec![],
                    )?;
                    return Ok(());
                }
                // `__slots__`：只允许出现声明过的字段（以及 MRO 上任一类型的类属性）。
                if let Some(allowed) = 取槽位表(&t) {
                    if !allowed.iter().any(|s| s == 名称) && t.在继承链查找(名称).is_none() {
                        return Err(self.构造运行时错误(
                            "AttributeError",
                            format!(
                                "{} 用了 __槽位__，不能添加字段 “{}”（允许：{}）",
                                t.名称.borrow(),
                                名称,
                                allowed.join("、")
                            ),
                        ));
                    }
                }
                实例.borrow_mut().字典字段.borrow_mut().insert(名称.to_string(), 值);
                Ok(())
            }
            值::模块(m) => {
                m.borrow_mut()
                    .字典字段
                    .borrow_mut()
                    .insert(名称.to_string(), 值);
                Ok(())
            }
            值::类型(t) => {
                // 给类设属性（`计数.总数 = ...`）。CPython 里这是完全合法的。
                t.字典字段.borrow_mut().insert(名称.to_string(), 值);
                Ok(())
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!("不能给{}设置属性 “{}”", 其他.类型名(), 名称),
            )),
        }
    }

    /// 删属性。
    pub fn 删属性(&mut self, 对象: &值, 名称: &str) -> Result<(), 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                // 1) 类上的数据描述符：`__删除描述器__(描述符, 实例)`。
                if let Some(v) = t.字典字段.borrow().get(名称).cloned() {
                    if let 值::实例(d) = &v {
                        let 描述符类型 = d.borrow().所属类.clone();
                        if let Some(删除) =
                            描述符类型.查特殊方法("__删除描述器__", "__delete__")
                        {
                            self.调用值(&删除, vec![v.clone(), 对象.clone()], vec![])?;
                            return Ok(());
                        }
                    }
                }
                // 2) `__删除属性__` 钩子：类上定义了就先交给她。
                if let Some(f) = t.查特殊方法("__删除属性__", "__delattr__") {
                    self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称))],
                        vec![],
                    )?;
                    return Ok(());
                }
                // 3) 普通实例属性。
                let 存在 = 实例.borrow_mut().字典字段.borrow_mut().remove(名称).is_some();
                if !存在 {
                    return Err(self.构造运行时错误(
                        "AttributeError",
                        format!("{} 没有属性 “{}”", 对象.类型名(), 名称),
                    ));
                }
                Ok(())
            }
            值::模块(m) => {
                m.borrow_mut().字典字段.borrow_mut().remove(名称);
                Ok(())
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!("不能删除{}的属性 “{}”", 其他.类型名(), 名称),
            )),
        }
    }

    /// 把描述符绑定到实例。
    pub fn 绑定描述符(&mut self, desc: &值, 对象: &值) -> Result<值, 运行时错误> {
        match desc {
            值::函数(_) | 值::内建(_) => Ok(值::绑定方法(Rc::new(绑定方法对象 {
                函数值: desc.clone(),
                自身对象: 对象.clone(),
            }))),
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(getter) = t.查特殊方法("__获取描述器__", "__get__") {
                    // 槽的第一个参数恒是「描述符自己」，之后才是 (对象, 属主)。
                    let 拥有者 = self.类型(对象);
                    return self.调用值(
                        &getter,
                        vec![desc.clone(), 对象.clone(), 值::类型(拥有者)],
                        vec![],
                    );
                }
                Ok(desc.clone())
            }
            _ => Ok(desc.clone()),
        }
    }

    /// `超级` 对象的属性访问：从指定类的**下一个**类型开始沿 MRO 找。
    fn 父类属性(
        &mut self,
        实例: &Rc<RefCell<crate::值模块::实例>>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        let (类, 对象) = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            (d.get("类").cloned(), d.get("对象").cloned())
        };
        let 类 = match 类 {
            Some(值::类型(t)) => t,
            _ => return Err(self.构造运行时错误("TypeError", "超级：第一个参数必须是类")),
        };
        let 对象 = match 对象 {
            Some(v) => v,
            None => return Err(self.构造运行时错误("TypeError", "超级：缺少对象")),
        };
        // 选 MRO：与 CPython 的 `super(type, 对象)` 一致——类对象先用它
        // **自己的** MRO（`__初始化子类__` 里的 `超级()`、元类 `__新建__`
        // 里的 `超级()` 都属于这种），自己的 MRO 里找不到 `类` 时再退回
        // 元类的 MRO（元类 `__初始化__(类, ...)` 里 `对象` 是刚建的类）。
        let 元信息 = self.类型(&对象);
        let 起点 = match &对象 {
            值::类型(tt) if tt.方法解析顺序.borrow().iter().any(|t| Rc::ptr_eq(t, &类)) => tt.clone(),
            _ => 元信息,
        };
        let 方法序 = 起点.方法解析顺序.borrow().clone();
        let 位置 = match 方法序.iter().position(|t| Rc::ptr_eq(t, &类)) {
            Some(p) => p,
            None => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!(
                        "超级：{} 不是 {} 的基类",
                        类.名称.borrow(),
                        起点.名称.borrow()
                    ),
                ))
            }
        };
        for 类型值 in 方法序.iter().skip(位置 + 1) {
            if let Some(v) = 类型值.字典字段.borrow().get(名称).cloned() {
                return self.绑定描述符(&v, &对象);
            }
        }
        Err(self.构造运行时错误(
            "AttributeError",
            format!(
                "超级({}) 没有属性 “{}”{}",
                类.名称.borrow(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
        ))
    }

    /// 从**当前帧**按名字读一个局部（含闭包单元），零参 `超级()` 要用。
    pub fn 帧局部(
        &self,
        代码值: &Rc<代码对象>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        let f = match self.帧列表.last() {
            Some(f) => f,
            None => return Err(self.构造运行时错误("RuntimeError", "当前没有正在执行的帧")),
        };
        if let Some(i) = 代码值.变量名表.iter().position(|n| n == 名称) {
            return Ok(f.局部.get(i).cloned().unwrap_or(值::空));
        }
        if let Some(i) = 代码值.单元变量表.iter().position(|n| n == 名称) {
            let 下标 = 代码值.自由变量表.len() + i;
            return Ok(f.单元.get(下标).map(|c| c.borrow().clone()).unwrap_or(值::空));
        }
        if let Some(i) = 代码值.自由变量表.iter().position(|n| n == 名称) {
            return Ok(f.单元.get(i).map(|c| c.borrow().clone()).unwrap_or(值::空));
        }
        Ok(值::空)
    }

    /// 查找特殊方法（中文名优先）。
    pub fn 特殊方法(&self, 对象: &值, 中文值2: &str, 英文值: &str) -> Result<Option<值>, 运行时错误> {
        let t = self.类型(对象);
        Ok(t.查特殊方法(中文值2, 英文值))
    }

    // —— 下标 ——

    /// 把索引值归一成整数：`真`/`假` 当 0/1，自定义对象走 `__索引__` 槽。
    pub fn 归一化下标(&mut self, 下标: &值) -> Result<值, 运行时错误> {
        match 下标 {
            值::整数(_) => Ok(下标.clone()),
            值::布尔(b) => Ok(值::整数(*b as i64)),
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__索引__", "__index__") {
                    let r = self.调用值(&f, vec![下标.clone()], vec![])?;
                    return self.归一化下标(&r);
                }
                Ok(下标.clone())
            }
            _ => Ok(下标.clone()),
        }
    }

    pub fn 取项(&mut self, 对象: &值, 下标: &值) -> Result<值, 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            // 惰性范围按下标取值：先算长度、再算偏移，不materialize。
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    let n = if step > 0 {
                        if 结束 <= 当前值 { 0 } else { (结束 - 当前值 + step - 1) / step }
                    } else if 结束 >= 当前值 {
                        0
                    } else {
                        (当前值 - 结束 + (-step) - 1) / (-step)
                    };
                    if matches!(下标, 值::切片 { .. }) {
                        // 切片：范围本身不materialize，切片时才展开成列表。
                        let mut 项目 = Vec::new();
                        let mut 当前 = 当前值;
                        while (step > 0 && 当前 < 结束) || (step < 0 && 当前 > 结束) {
                            项目.push(值::整数(当前));
                            当前 += step;
                        }
                        drop(借用值);
                        let 列表值 = 值::新建列表(项目);
                        return self.取项(&列表值, 下标);
                    }
                    let 值::整数(i) = 下标 else {
                        return Err(self.构造运行时错误("TypeError", "范围的索引必须是整数"));
                    };
                    let i = if *i < 0 { i + n } else { *i };
                    if i < 0 || i >= n {
                        return Err(self.构造运行时错误(
                            "IndexError",
                            format!("范围索引越界：{}", i),
                        ));
                    }
                    return Ok(值::整数(当前值 + i * step));
                }
                drop(借用值);
                Err(self.构造运行时错误("TypeError", "这个迭代器不支持下标"))
            }
            值::列表(l) => {
                let 项目 = l.borrow();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片 { .. } => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::新建列表(输出))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::元组(t) => {
                let 项目 = t.as_ref().clone();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("元组索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片 { .. } => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::元组(Rc::new(输出)))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("元组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::文本(s) => {
                let chars: Vec<char> = s.chars().collect();
                match 下标 {
                    值::整数(i) => {
                        let n = chars.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("文本索引越界：{}", i),
                            ));
                        }
                        Ok(值::文本(Rc::from(chars[i as usize].to_string().as_str())))
                    }
                    值::切片 { .. } => {
                        let 输出 = self.切片项目(&chars, 下标)?;
                        Ok(值::文本(Rc::from(输出.iter().collect::<String>().as_str())))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("文本的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节串(b) => {
                let 项目: Vec<值> = b.iter().map(|x| 值::整数(*x as i64)).collect();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节串索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片 { .. } => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::字节串(Rc::new(
                            输出.iter().map(|v| v.取整数().unwrap_or(0) as u8).collect(),
                        )))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节串的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节数组(b) => {
                let 项目: Vec<值> = b
                    .borrow()
                    .iter()
                    .map(|x| 值::整数(*x as i64))
                    .collect();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片 { .. } => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::字节数组(Rc::new(RefCell::new(
                            输出.iter().map(|v| v.取整数().unwrap_or(0) as u8).collect(),
                        ))))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::内存视图(m) => {
                match 下标 {
                    值::整数(i) => {
                        if m.形状.len() > 1 {
                            // 多维：返回降一维的子视图（与 CPython 一致）。
                            let n = m.长度() as i64;
                            let i = if *i < 0 { i + n } else { *i };
                            if i < 0 || i >= n {
                                return Err(self.构造运行时错误(
                                    "IndexError",
                                    format!("内存视图索引越界：{}", i),
                                ));
                            }
                            return Ok(值::内存视图(Rc::new(m.子视图(i as usize))));
                        }
                        let n = m.长度() as i64;
                        let i = if *i < 0 { i + n } else { *i };
                        if i < 0 || i >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("内存视图索引越界：{}", i),
                            ));
                        }
                        match m.解码(i as usize) {
                            Some(v) => Ok(v),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                "无法解码内存视图元素",
                            )),
                        }
                    }
                    值::切片 { .. } => {
                        if m.形状.len() > 1 && m.步长.first().copied() != Some(m.项大小 as isize) {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "多维内存视图切片暂只支持步长 1",
                            ));
                        }
                        let n = m.长度() as i64;
                        let (起点, 停止值, 状态) = self.切片边界(m.长度(), 下标)?;
                        let s = 起点.max(0).min(n) as usize;
                        let e = 停止值.max(s as i64).min(n) as usize;
                        if 状态 > 0 {
                            Ok(值::内存视图(Rc::new(m.首维切片(
                                s,
                                e as isize,
                                状态 as isize,
                            ))))
                        } else {
                            let 序列值2 = (起点.max(0).min(n) as usize).min(n.saturating_sub(1) as usize);
                            let 第二值: isize = if 停止值 < 0 { -1 } else { 停止值.min(n) as isize };
                            Ok(值::内存视图(Rc::new(m.首维切片(
                                序列值2,
                                第二值,
                                状态 as isize,
                            ))))
                        }
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("内存视图的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                if let Some(v) = d.borrow().取(下标) {
                    return Ok(v.clone());
                }
                // `__缺失__` 钩子。
                let t = self.内建类型表.字典类型.clone();
                if let Some(missing) = t.查特殊方法("__缺失__", "__missing__") {
                    let 字典值 = 对象.clone();
                    return self.调用值(&missing, vec![字典值, 下标.clone()], vec![]);
                }
                {
                    let 已显示 = self.表示(下标)?;
                    Err(self.构造运行时错误("KeyError", format!("字典里没有键 {}", 已显示)))
                }
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__获取项__", "__getitem__") {
                    return self.调用值(&f, vec![对象.clone(), 下标.clone()], vec![]);
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标访问", 对象.类型名()),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标访问", 其他.类型名()),
            )),
        }
    }

    pub fn 设项(&mut self, 对象: &值, 下标: &值, 值: 值) -> Result<(), 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            值::列表(l) => {
                let mut 项目 = l.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        项目[i as usize] = 值;
                        Ok(())
                    }
                    值::切片 { .. } => {
                        let 新值条目集 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
                        if 状态 == 1 {
                            // 普通切片：整段替换，长度可变（与 CPython 一致）。
                            let 起 = 起点.max(0) as usize;
                            let 止 = 停止值.max(0) as usize;
                            let n = 项目.len();
                            let 起 = 起.min(n);
                            let 止 = 止.max(起).min(n);
                            项目.splice(起..止, 新值条目集.into_iter());
                            return Ok(());
                        }
                        // 扩展切片：长度必须与目标位置数一致。
                        let mut 目标集: Vec<i64> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        }
                        if 目标集.len() != 新值条目集.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!(
                                    "扩展切片赋值长度不匹配：目标 {} 个，给 {} 个",
                                    目标集.len(),
                                    新值条目集.len()
                                ),
                            ));
                        }
                        for (位置, 新项) in 目标集.into_iter().zip(新值条目集.into_iter()) {
                            let 位置 = if 位置 < 0 {
                                位置 + 项目.len() as i64
                            } else {
                                位置
                            };
                            if 位置 >= 0 && (位置 as usize) < 项目.len() {
                                项目[位置 as usize] = 新项;
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节数组(b) => {
                let mut bytes = b.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = bytes.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        bytes[i as usize] = self.取字节(&值)?;
                        Ok(())
                    }
                    值::切片 { .. } => {
                        let 新值条目集 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(bytes.len(), 下标)?;
                        let mut 目标集: Vec<usize> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 && i < bytes.len() as i64 {
                                目标集.push(i as usize);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 && i >= 0 {
                                目标集.push(i as usize);
                                i += 状态;
                            }
                        }
                        if 新值条目集.len() != 目标集.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "字节数组的切片赋值必须等长（暂不支持改变长度）",
                            ));
                        }
                        for (位置, item) in 目标集.iter().zip(新值条目集.iter()) {
                            bytes[*位置] = self.取字节(item)?;
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::内存视图(m) => {
                if !m.可写 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "内存视图来自不可变对象，不能赋值",
                    ));
                }
                match 下标 {
                    值::整数(i) => {
                        let n = m.长度() as i64;
                        let i = if *i < 0 { i + n } else { *i };
                        if i < 0 || i >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("内存视图索引越界：{}", i),
                            ));
                        }
                        if !m.编码(i as usize, &值) {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "内存视图元素赋值失败（格式不支持）",
                            ));
                        }
                        Ok(())
                    }
                    值::切片 { .. } => {
                        let 条目 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(m.长度(), 下标)?;
                        let mut 位置集: Vec<usize> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 && i < m.长度() as i64 {
                                位置集.push(i as usize);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 && i >= 0 {
                                位置集.push(i as usize);
                                i += 状态;
                            }
                        }
                        if 位置集.len() != 条目.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "内存视图的切片赋值必须等长",
                            ));
                        }
                        for (位置, 项) in 位置集.iter().zip(条目.iter()) {
                            if !m.编码(*位置, 项) {
                                return Err(self.构造运行时错误(
                                    "TypeError",
                                    "内存视图元素赋值失败（格式不支持）",
                                ));
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("内存视图的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                d.borrow_mut().插入(下标.clone(), 值);
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__设置项__", "__setitem__") {
                    self.调用值(&f, vec![对象.clone(), 下标.clone(), 值], vec![])?;
                    return Ok(());
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标赋值", 对象.类型名()),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标赋值", 其他.类型名()),
            )),
        }
    }

    pub fn 删项(&mut self, 对象: &值, 下标: &值) -> Result<(), 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            值::列表(l) => {
                let mut 项目 = l.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        项目.remove(i as usize);
                        Ok(())
                    }
                    值::切片 { .. } => {
                        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
                        let mut 目标集: Vec<i64> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        }
                        // 从后往前删，避免下标漂移。
                        目标集.sort_unstable();
                        for 位置 in 目标集.into_iter().rev() {
                            if 位置 >= 0 && (位置 as usize) < 项目.len() {
                                项目.remove(位置 as usize);
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                if d.borrow_mut().移除(下标).is_none() {
                    let 已显示 = self.表示(下标)?;
                    return Err(self.构造运行时错误("KeyError", format!("字典里没有键 {}", 已显示)));
                }
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__删除项__", "__delitem__") {
                    self.调用值(&f, vec![对象.clone(), 下标.clone()], vec![])?;
                    return Ok(());
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标删除", 对象.类型名()),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标删除", 其他.类型名()),
            )),
        }
    }

    /// 计算切片边界：返回 `(起始, 结束, 步长)`，结束为开区间。
    fn 切片边界(&self, len: usize, 下标: &值) -> Result<(i64, i64, i64), 运行时错误> {
        let (下界, 上界, step) = match 下标 {
            值::切片 { 下界, 上界, step } => (下界, 上界, step),
            _ => return Ok((0, len as i64, 1)),
        };
        let n = len as i64;
        let 状态 = match step {
            Some(s) => s.取整数().unwrap_or(1),
            None => 1,
        };
        if 状态 == 0 {
            return Err(self.构造运行时错误("ValueError", "切片的步长不能为 0"));
        }
        if 状态 > 0 {
            let mut 起点 = match 下界 {
                Some(v) => v.取整数().unwrap_or(0),
                None => 0,
            };
            let mut 停止值 = match 上界 {
                Some(v) => v.取整数().unwrap_or(n),
                None => n,
            };
            if 起点 < 0 {
                起点 += n;
                if 起点 < 0 {
                    起点 = 0;
                }
            }
            if 停止值 < 0 {
                停止值 += n;
                if 停止值 < 0 {
                    停止值 = 0;
                }
            }
            Ok((起点.min(n), 停止值.min(n), 状态))
        } else {
            // Python 的规则：负步长时缺省的起点是「末尾」，缺省的终点是「0 之前」（-1）。
            // 这个 -1 是**哨兵**，绝不能被当成显式负索引去加 n —— 否则 `[::-1]` 会算成空列表。
            let mut 起点 = match 下界 {
                Some(v) => v.取整数().unwrap_or(n - 1),
                None => n - 1,
            };
            let 停止值 = match 上界 {
                Some(v) => {
                    let mut s = v.取整数().unwrap_or(-1);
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
            if 起点 < 0 {
                起点 += n;
                if 起点 < 0 {
                    起点 = -1;
                }
            }
            Ok((起点.min(n - 1), 停止值, 状态))
        }
    }

    /// 按切片取出元素。
    fn 切片项目<T: Clone>(&self, 项目: &[T], 下标: &值) -> Result<Vec<T>, 运行时错误> {
        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
        let n = 项目.len() as i64;
        let mut 输出 = Vec::new();
        let mut i = 起点;
        if 状态 > 0 {
            while i < 停止值 && i < n {
                if i >= 0 {
                    输出.push(项目[i as usize].clone());
                }
                i += 状态;
            }
        } else {
            while i > 停止值 && i >= 0 {
                if i < n {
                    输出.push(项目[i as usize].clone());
                }
                i += 状态;
            }
        }
        Ok(输出)
    }

    // —— 迭代 ——

    /// 取迭代器。
    pub fn 取迭代器(&mut self, v: &值) -> Result<值, 运行时错误> {
        let 迭代项 = match v {
            值::迭代器(_) => v.clone(),
            值::生成器(g) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::生成器 {
                    值: 值::生成器(g.clone()),
                },
            }))),
            值::列表(l) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: l.borrow().clone(),
                    下标2: 0,
                    活: Some(l.clone()),
                },
            }))),
            值::元组(t) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: t.as_ref().clone(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::集合(s) => {
                let 项目 = s.borrow().转向量();
                let 期望 = s.borrow().长度();
                值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                    来源: 迭代来源::集合 {
                        项目,
                        下标2: 0,
                        来源: Some(s.clone()),
                        期望,
                    },
                })))
            }
            值::冻结集合(s) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: s.as_ref().clone(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::文本(s) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::文本 {
                    chars: s.chars().collect(),
                    下标2: 0,
                },
            }))),
            值::字节串(b) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: b.iter().map(|x| 值::整数(*x as i64)).collect(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::字节数组(b) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: b
                        .borrow()
                        .iter()
                        .map(|x| 值::整数(*x as i64))
                        .collect(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::内存视图(m) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: if m.形状.len() > 1 {
                        (0..m.长度())
                            .map(|i| 值::内存视图(Rc::new(m.子视图(i))))
                            .collect()
                    } else {
                        (0..m.元素个数())
                            .filter_map(|i| m.解码元素(i))
                            .collect()
                    },
                    下标2: 0,
                    活: None,
                },
            }))),
            值::字典(d) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::字典 {
                    项目: d.borrow().键(),
                    下标2: 0,
                    来源: Some(d.clone()),
                    期望: d.borrow().长度(),
                },
            }))),
            值::字典视图(d, kind) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: crate::值模块::字典视图项目(d, *kind),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                // 优先用 `__迭代器__`。
                if let Some(f) = t.查特殊方法("__迭代器__", "__iter__") {
                    let r = self.调用值(&f, vec![v.clone()], vec![])?;
                    return Ok(r);
                }
                // 其次用 `__下一个__`。
                if t.查特殊方法("__下一个__", "__next__").is_some() {
                    return Ok(值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                        来源: 迭代来源::自定义 { 对象: v.clone() },
                    }))));
                }
                // 否则按序列处理。
                if let Some(值::列表(l)) = 实例.borrow().载荷.borrow().as_ref() {
                    let 项目 = l.borrow().clone();
                    return Ok(值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                        来源: 迭代来源::序列 {
                            项目,
                            下标2: 0,
                            活: None,
                        },
                    }))));
                }
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不是可迭代对象", v.类型名()),
                ));
            }
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不是可迭代对象", 其他.类型名()),
                ))
            }
        };
        Ok(迭代项)
    }

    /// 取下一个值。返回 `None` 表示迭代结束。
    pub fn 迭代下一项(&mut self, 迭代项: &值) -> Result<Option<值>, 运行时错误> {
        let 迭代器 = match 迭代项 {
            值::迭代器(i) => i.clone(),
            _ => return Ok(None),
        };
        // 生成器要先取出句柄、放掉对迭代器的借用，再恢复它的帧。
        let 生成值 = {
            let b = 迭代器.borrow();
            match &b.来源 {
                迭代来源::生成器 { 值 } => match 值 {
                    值::生成器(g) => Some(g.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        if let Some(g) = 生成值 {
            return self.恢复生成器(&g);
        }
        let mut 借用值 = 迭代器.borrow_mut();
        match &mut 借用值.来源 {
            迭代来源::序列 { 项目, 下标2, 活 } => {
                if let Some(表) = 活 {
                    let 持有 = 表.borrow();
                    if *下标2 < 持有.len() {
                        let v = 持有[*下标2].clone();
                        *下标2 += 1;
                        Ok(Some(v))
                    } else {
                        Ok(None)
                    }
                } else if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::范围 {
                当前值,
                结束,
                step,
            } => {
                let 完成值 = if *step > 0 { *当前值 >= *结束 } else { *当前值 <= *结束 };
                if 完成值 {
                    Ok(None)
                } else {
                    let v = 值::整数(*当前值);
                    *当前值 += *step;
                    Ok(Some(v))
                }
            }
            迭代来源::字典 {
                项目,
                下标2,
                来源,
                期望,
            } => {
                if let Some(d) = 来源 {
                    if d.borrow().长度() != *期望 {
                        return Err(运行时错误::新建(
                            "RuntimeError",
                            "字典在迭代期间改变了大小",
                        ));
                    }
                }
                if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::集合 {
                项目,
                下标2,
                来源,
                期望,
            } => {
                if let Some(s) = 来源 {
                    if s.borrow().长度() != *期望 {
                        return Err(运行时错误::新建(
                            "RuntimeError",
                            "集合在迭代期间改变了大小",
                        ));
                    }
                }
                if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::文本 { chars, 下标2 } => {
                if *下标2 < chars.len() {
                    let v = 值::文本(Rc::from(chars[*下标2].to_string().as_str()));
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::生成器 { .. } => {
                // 上面已经处理过（生成器要先放掉借用再恢复帧）。
                Ok(None)
            }
            迭代来源::自定义 { 对象 } => {
                let 对象 = 对象.clone();
                drop(借用值);
                let t = self.类型(&对象);
                if let Some(f) = t.查特殊方法("__下一个__", "__next__") {
                    match self.调用值(&f, vec![对象], vec![]) {
                        Ok(v) => Ok(Some(v)),
                        Err(e) if e.异常类型.as_ref() == "StopIteration" => Ok(None),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// 把可迭代对象展开成 `Vec<值>`。
    /// 让生成器跑到下一次 `让出`。
    ///
    /// 返回 `Ok(Some(v))` 表示让出了 `v`，`Ok(None)` 表示已经结束。
    pub fn 恢复生成器(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
    ) -> Result<Option<值>, 运行时错误> {
        self.恢复生成器扩展(g, None, None)
    }

    /// 推进 `让出自` 的委托目标一次（父帧仍在执行栈上，用于 `操作::YieldFrom`）。
    ///
    /// `Ok(Some(v))` 表示委托目标让出了 `v`；`Ok(None)` 表示委托已经结束，
    /// 结束值（子生成器的返回值，或普通迭代器的 `空`）已经压进父帧栈。
    fn 驱动委托(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
    ) -> Result<Option<值>, 运行时错误> {
        let d = g.borrow().委托.clone();
        match d {
            Some(委托::生成器(子项)) => match self.恢复生成器扩展(&子项, None, None)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let 根值2 = 子项.borrow().返回值.clone().unwrap_or(值::空);
                    g.borrow_mut().委托 = None;
                    if let Some(f) = self.帧列表.last_mut() {
                        f.栈.push(根值2);
                    }
                    Ok(None)
                }
            },
            Some(委托::迭代器(迭代项)) => match self.迭代下一项(&迭代项)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().委托 = None;
                    if let Some(f) = self.帧列表.last_mut() {
                        f.栈.push(值::空);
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
    fn 步进委托(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
        已发送: Option<值>,
        已抛出: Option<值>,
    ) -> Result<Option<值>, 运行时错误> {
        let d = g.borrow().委托.clone();
        match d {
            Some(委托::生成器(子项)) => match self.恢复生成器扩展(&子项, 已发送, 已抛出)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let 根值2 = 子项.borrow().返回值.clone().unwrap_or(值::空);
                    g.borrow_mut().委托 = None;
                    if let Some(f) = g.borrow_mut().帧.as_mut() {
                        f.栈.push(根值2);
                    }
                    Ok(None)
                }
            },
            Some(委托::迭代器(迭代项)) => match self.迭代下一项(&迭代项)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().委托 = None;
                    if let Some(f) = g.borrow_mut().帧.as_mut() {
                        f.栈.push(值::空);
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
    pub fn 恢复生成器扩展(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
        已发送: Option<值>,
        已抛出: Option<值>,
    ) -> Result<Option<值>, 运行时错误> {
        let mut 已抛出 = 已抛出;
        let mut 已压入 = false;
        // 挂在 `让出自` 上：先把动作转发给委托目标。
        if g.borrow().委托.is_some() {
            match self.步进委托(g, 已发送.clone(), 已抛出.take()) {
                Ok(Some(v)) => {
                    self.上次让出 = Some(v.clone());
                    return Ok(Some(v));
                }
                Ok(None) => {
                    // 委托结束：结束值已经压进父帧栈，不能再压发送值。
                    g.borrow_mut().委托 = None;
                    已压入 = true;
                }
                Err(e) => {
                    // 委托目标抛出的异常，按「在 `让出自` 处抛出」注入父生成器。
                    g.borrow_mut().委托 = None;
                    let 异常 = match e.载荷.clone() {
                        Some(p) => p,
                        None => self.异常项.创建实例(&e.异常类型, &e.消息)?,
                    };
                    已抛出 = Some(异常);
                }
            }
        }
        let 帧 = {
            let mut b = g.borrow_mut();
            if b.已完成 {
                return Ok(None);
            }
            if b.帧.is_none() {
                return Ok(None);
            }
            b.开始时刻 = true;
            b.帧.take()
        };
        let mut 帧 = match 帧 {
            Some(f) => f,
            None => return Ok(None),
        };
        // 从 `让出` 处恢复：把发送的值压回栈上，作为 `让出` 表达式的值。
        // 注入异常时没有值可压——`让出` 处直接抛异常。
        if 帧.程序计数器 > 0 && 已抛出.is_none() && !已压入 {
            帧.栈.push(已发送.unwrap_or(值::空));
        }
        let 基准 = self.帧列表.len();
        self.帧列表.push(帧);
        self.生成器栈.push(g.clone());
        self.上次让出 = None;
        self.生成器已完成 = false;
        let 结果值2 = (|| -> Result<(), 运行时错误> {
            if let Some(异常) = 已抛出 {
                // 注入异常：生成器内部有处理器就跳进去，否则异常从这里出去。
                let 错误值 = self.异常值转错误(&异常)?;
                match self.处理异常(错误值.clone())? {
                    Some(()) => {}
                    None => return Err(错误值),
                }
            }
            self.运行(基准)?;
            Ok(())
        })();
        self.生成器栈.pop();
        if let Err(e) = 结果值2 {
            // 异常穿出生成器：它从此结束，帧不再保留。
            self.帧列表.truncate(基准);
            let mut b = g.borrow_mut();
            b.已完成 = true;
            b.帧 = None;
            return Err(e);
        }
        if self.生成器已完成 && self.上次让出.is_none() {
            g.borrow_mut().已完成 = true;
        }
        Ok(self.上次让出.take())
    }

    /// 跑一个任务，直到它结束或挂起在某个未来上。
    ///
    /// 任务的帧栈是它**私有**的：进入时搬到 `self.frames`，退出时搬回去。
    /// 这样「任务挂起」就等于「帧还留在任务里」，恢复时原样接着跑。
    pub fn 恢复任务(
        &mut self,
        任务值: &Rc<RefCell<crate::事件循环::任务>>,
    ) -> Result<(), 运行时错误> {
        let (outer, waiting) = {
            let mut t = 任务值.borrow_mut();
            let 帧集 = std::mem::take(&mut t.帧列表);
            (std::mem::replace(&mut self.帧列表, 帧集), t.等待中.take())
        };
        // 上次挂起是因为 `等待` 一个未来：这次恢复要把它的结果压回栈上
        // （`等待` 挂起时已经把未来从栈上弹掉了）。
        if let Some(f) = waiting {
            if let Some(r) = f.borrow().结果() {
                if let Some(栈顶) = self.帧列表.last_mut() {
                    栈顶.栈.push(r);
                }
            }
        }
        self.任务模式 = true;
        self.待定未来 = None;
        let r = self.运行(0);
        self.任务模式 = false;
        let 内部 = std::mem::replace(&mut self.帧列表, outer);
        let 已挂起 = self.待定未来.take();
        match r {
            Ok(v) => {
                let mut t = 任务值.borrow_mut();
                t.帧列表 = 内部;
                if t.帧列表.is_empty() && 已挂起.is_none() {
                    t.已完成 = true;
                    t.结果值 = Some(v);
                } else {
                    t.等待中 = 已挂起;
                }
                Ok(())
            }
            Err(e) => {
                let mut t = 任务值.borrow_mut();
                t.帧列表.clear();
                t.已完成 = true;
                Err(e)
            }
        }
    }

    /// 驱动一个等待对象（`等待` 的值）：协程跑到结束返回结果，其他值原样返回。
    pub fn 等待值(&mut self, v: 值) -> Result<值, 运行时错误> {
        match v {
            值::生成器(g) => self.驱动协程(&g),
            其他 => Ok(其他),
        }
    }

    /// 把协程跑到结束，返回它的返回值。
    ///
    /// 这是本实现的「事件循环」：没有真正的 I/O 调度，`等待` 就是把子协程
    /// 一路推到结束（子协程里再 `等待` 会递归驱动），语义与 CPython 一致，
    /// 只是没有并发。
    pub fn 驱动协程(&mut self, g: &Rc<RefCell<生成器对象>>) -> Result<值, 运行时错误> {
        loop {
            if g.borrow().已完成 {
                break;
            }
            let step = self.恢复生成器(g)?;
            if step.is_none() && g.borrow().已完成 {
                break;
            }
        }
        let 返回值2 = g.borrow().返回值.clone();
        Ok(返回值2.unwrap_or(值::空))
    }

    /// 把生成器函数变成一个生成器对象（此时**还不会执行函数体**）。
    pub fn 创建生成器(
        &mut self,
        f: &Rc<函数对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        let 代码值 = f.代码.clone();
        let mut 帧 = 帧::新建(代码值.clone(), f.全局变量表.clone(), f.闭包.clone());
        self.绑定实参(&代码值, &f.默认值, &f.关键字默认值, 实参, 关键字实参, &mut 帧)?;
        帧.生成器 = true;
        let g = Rc::new(RefCell::new(生成器对象 {
            帧: Some(帧),
            已完成: false,
            名称: f.限定名.clone(),
            返回值: None,
            是协程: 代码值.标志 & crate::字节码::flags::协程标志 != 0,
            开始时刻: false,
            委托: None,
        }));
        crate::回收器::登记生成器(&g);
        Ok(值::生成器(g))
    }

    pub fn 迭代为列表(&mut self, v: &值) -> Result<Vec<值>, 运行时错误> {
        match v {
            值::列表(l) => Ok(l.borrow().clone()),
            值::元组(t) => Ok(t.as_ref().clone()),
            值::集合(s) => Ok(s.borrow().转向量()),
            值::冻结集合(s) => Ok(s.as_ref().clone()),
            值::字典(d) => Ok(d.borrow().键()),
            值::文本(s) => Ok(s.chars().map(|c| 值::文本(Rc::from(c.to_string().as_str()))).collect()),
            其他 => {
                let 迭代项 = self.取迭代器(其他)?;
                let mut 输出 = Vec::new();
                loop {
                    match self.迭代下一项(&迭代项)? {
                        Some(x) => 输出.push(x),
                        None => break,
                    }
                    if 输出.len() > 100_000_000 {
                        return Err(self.构造运行时错误("MemoryError", "展开的对象过大"));
                    }
                }
                Ok(输出)
            }
        }
    }

    // —— 运算 ——

    /// 任意精度整数的二元运算。
    fn 大整数二元(&mut self, 操作: 二元运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("不支持的操作：{} 和 {}", a.类型名(), b.类型名()),
                ))
            }
        };
        match 操作 {
            加 => Ok(值::自动整数(x.加(&y))),
            减 => Ok(值::自动整数(x.减(&y))),
            乘 => Ok(值::自动整数(x.乘(&y))),
            除 => {
                if y.是否为零() {
                    return Err(self.构造运行时错误("ZeroDivisionError", "除以零"));
                }
                Ok(值::浮点(x.到_f64() / y.到_f64()))
            }
            整除 => {
                let (q, _) = self.大整数除法取余(&x, &y)?;
                Ok(值::自动整数(q))
            }
            取模 => {
                let (_, r) = self.大整数除法取余(&x, &y)?;
                Ok(值::自动整数(r))
            }
            幂 => self.大整数幂(&值::自动整数(x), &值::自动整数(y)),
            左移 => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.构造运行时错误("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.构造运行时错误("OverflowError", "移位数超出范围"));
                }
                Ok(值::自动整数(x.左移(n as u32)))
            }
            右移 => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.构造运行时错误("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.构造运行时错误("OverflowError", "移位数超出范围"));
                }
                let (q, _) = self.大整数除法取余(&x, &crate::大整数::大整数::一().左移(n as u32))?;
                Ok(值::自动整数(q))
            }
            按位或 | 按位异或 | 按位与 => Err(self.构造运行时错误(
                "TypeError",
                "大整数的按位运算暂未实现（请先用 整数() 收窄到 64 位）",
            )),
            _ => Err(self.构造运行时错误("TypeError", "不支持的大整数运算")),
        }
    }

    /// 大整数整除与取余，按 Python 语义：商向下取整，余数与被除数同号。
    fn 大整数除法取余(
        &mut self,
        x: &crate::大整数::大整数,
        y: &crate::大整数::大整数,
    ) -> Result<(crate::大整数::大整数, crate::大整数::大整数), 运行时错误> {
        if y.是否为零() {
            return Err(self.构造运行时错误("ZeroDivisionError", "整数除零"));
        }
        let (q, r) = x
            .除余(y)
            .ok_or_else(|| self.构造运行时错误("ZeroDivisionError", "整数除零"))?;
        if !r.是否为零() && (r.负 != y.负) {
            Ok((q.减(&crate::大整数::大整数::一()), r.加(y)))
        } else {
            Ok((q, r))
        }
    }

    /// 大整数幂：指数必须是非负且不大，结果位数也设上限。
    fn 大整数幂(&mut self, a: &值, b: &值) -> Result<值, 运行时错误> {
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => return Err(self.构造运行时错误("TypeError", "乘方的操作数不是整数")),
        };
        if y.负 {
            return Ok(值::浮点(x.到_f64().powf(y.到_f64())));
        }
        let n = match y.到_i64() {
            Some(n) if n >= 0 => n as u32,
            _ => return Err(self.构造运行时错误("OverflowError", "乘方的指数太大")),
        };
        let 位集 = x.位长().saturating_mul(n as usize);
        if 位集 > 8_000_000 {
            return Err(self.构造运行时错误(
                "OverflowError",
                "乘方结果太大（超过 8 兆位），已拒绝计算",
            ));
        }
        Ok(值::自动整数(x.幂(n)))
    }

    pub fn 二元运算(&mut self, 操作: 二元运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 二元运算::*;
        // 任意精度整数：只要有一边是大整数，整体走高精度路径。
        if matches!(a, 值::大整数(_)) || matches!(b, 值::大整数(_)) {
            return self.大整数二元(操作, a, b);
        }
        // 内建类型的快速路径。
        match (操作, a, b) {
            (取模, 值::文本(f), 其他) => {
                return self.百分号格式化(f, 其他);
            }
            (按位或, 值::字典(x), 值::字典(y)) => {
                let mut d = crate::值模块::字典::新建();
                for (k, v) in x.borrow().项() {
                    d.插入(k, v);
                }
                for (k, v) in y.borrow().项() {
                    d.插入(k, v);
                }
                return Ok(值::新建字典(d));
            }
            (加, 值::文本(x), 值::文本(y)) => {
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                return Ok(值::文本(Rc::from(s.as_str())));
            }
            (加, 值::列表(x), 值::列表(y)) => {
                let mut v = x.borrow().clone();
                v.extend(y.borrow().iter().cloned());
                return Ok(值::新建列表(v));
            }
            (加, 值::元组(x), 值::元组(y)) => {
                let mut v = x.as_ref().clone();
                v.extend(y.iter().cloned());
                return Ok(值::元组(Rc::new(v)));
            }
            (加, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_add(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).加(&转大整数(&值::整数(*y)))),
                })
            }
            (减, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_sub(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).减(&转大整数(&值::整数(*y)))),
                })
            }
            (乘, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_mul(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).乘(&转大整数(&值::整数(*y)))),
                })
            }
            (左移, 值::整数(x), 值::整数(y)) => {
                if *y < 0 {
                    return Err(self.构造运行时错误("ValueError", "负数移位"));
                }
                if *y >= 127 {
                    return Ok(值::自动整数(转大整数(&值::整数(*x)).左移(*y as u32)));
                }
                let 宽值 = (*x as i128) << (*y as u32);
                return Ok(match i64::try_from(宽值) {
                    Ok(v) => 值::整数(v),
                    Err(_) => 值::自动整数(转大整数(&值::整数(*x)).左移(*y as u32)),
                });
            }
            (右移, 值::整数(x), 值::整数(y)) => {
                if *y < 0 {
                    return Err(self.构造运行时错误("ValueError", "负数移位"));
                }
                // 算术右移等价于「除以 2 的幂并向下取整」，负数也正确。
                if *y >= 63 {
                    return Ok(值::整数(if *x < 0 { -1 } else { 0 }));
                }
                return Ok(值::整数(*x >> (*y as u32)));
            }
            (按位或, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x | *y)),
            (按位异或, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x ^ *y)),
            (按位与, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x & *y)),
            (乘, 值::文本(x), 值::整数(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                return Ok(值::文本(Rc::from(x.repeat(n).as_str())));
            }
            (乘, 值::列表(x), 值::整数(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                let mut v = Vec::new();
                for _ in 0..n {
                    v.extend(x.borrow().iter().cloned());
                }
                return Ok(值::新建列表(v));
            }
            _ => {}
        }
        // 集合类运算：`集合`/`冻结集合`/字典视图（与 CPython 的 Set 抽象一致）。
        if matches!(操作, 按位或 | 按位与 | 按位异或 | 减) {
            let 起始值 = 集合类元素(a);
            let 字符串缓冲 = 集合类元素(b);
            if let (Some(xs), Some(ys)) = (起始值, 字符串缓冲) {
                let mut 输出: Vec<值> = Vec::new();
                match 操作 {
                    按位或 => {
                        for x in xs.iter().chain(ys.iter()) {
                            if !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    按位与 => {
                        for x in xs.iter() {
                            if ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    减 => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    按位异或 => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                        for y in ys.iter() {
                            if !xs.contains(y) && !输出.contains(y) {
                                输出.push(y.clone());
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                // CPython 的 Set 抽象：结果类型跟随左操作数（冻结集合 与 集合 混算时）。
                if matches!(a, 值::冻结集合(_)) {
                    return Ok(值::冻结集合(std::rc::Rc::new(输出)));
                }
                return Ok(值::新建集合(输出));
            }
        }
        if matches!(a, 值::十进制(_, _)) || matches!(b, 值::十进制(_, _)) {
            let (x, y) = match (转十进制(a), 转十进制(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        format!(
                            "十进制不能与 {} 直接运算",
                            if matches!(a, 值::十进制(_, _)) {
                                b.类型名()
                            } else {
                                a.类型名()
                            }
                        ),
                    ))
                }
            };
            if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                return self.十进制运算(操作, x, y);
            }
        }
        if matches!(a, 值::分数(_, _)) || matches!(b, 值::分数(_, _)) {
            if matches!(a, 值::浮点(_)) || matches!(b, 值::浮点(_)) {
                let (x, y) = (转浮点(a), 转浮点(b));
                if let (Some(x), Some(y)) = (x, y) {
                    if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                        return self.数值运算(
                            操作,
                            crate::值模块::数值::浮点(x),
                            crate::值模块::数值::浮点(y),
                        );
                    }
                }
            } else if let (Some(x), Some(y)) = (转分数(a), 转分数(b)) {
                if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                    return self.分数运算(操作, x, y);
                }
            }
        }
        // 数值塔。
        if matches!(a, 值::复数(_, _)) || matches!(b, 值::复数(_, _)) {
            if let (Some(x), Some(y)) = (转复数(a), 转复数(b)) {
                if matches!(操作, 加 | 减 | 乘 | 除 | 幂) {
                    return self.复数运算(操作, x, y);
                }
                return Err(self.构造运行时错误(
                    "TypeError",
                    "复数不支持整除、取模和移位",
                ));
            }
        }
        if let (Some(x), Some(y)) = (a.取数值(), b.取数值()) {
            if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                return Ok(self.数值运算(操作, x, y)?);
            }
        }
        // 特殊方法分派。
        let (中文值2, 英文值) = 二元槽位(操作);
        let 表值 = self.类型(a);
        if let Some(f) = 表值.查特殊方法(中文值2, 英文值) {
            let r = self.调用值(&f, vec![a.clone(), b.clone()], vec![])?;
            if !matches!(r, 值::未实现) {
                return Ok(r);
            }
        }
        // 反向分派。
        if let Some((rcn, ren)) = 反射二元槽位(操作) {
            let 回溯值 = self.类型(b);
            if let Some(f) = 回溯值.查特殊方法(rcn, ren) {
                let r = self.调用值(&f, vec![b.clone(), a.clone()], vec![])?;
                if !matches!(r, 值::未实现) {
                    return Ok(r);
                }
            }
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!(
                "不支持的运算：{} {} {}",
                a.类型名(),
                操作.符号(),
                b.类型名()
            ),
        ))
    }

    /// `%` 字符串格式化（CPython 风格）。
    fn 百分号格式化(&mut self, fmt: &str, arg: &值) -> Result<值, 运行时错误> {
        let mut 已使用 = 0usize;
        let (项目, named) = match arg {
            值::元组(t) => (t.as_ref().clone(), None),
            值::字典(d) => (Vec::new(), Some(d.clone())),
            其他 => (vec![其他.clone()], None),
        };
        let mut 输出 = String::new();
        let chars: Vec<char> = fmt.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c != '%' {
                输出.push(c);
                i += 1;
                continue;
            }
            i += 1;
            if i < chars.len() && chars[i] == '%' {
                输出.push('%');
                i += 1;
                continue;
            }
            let mut 左侧值 = false;
            let mut 加号值 = false;
            let mut 空格值 = false;
            let mut 零值 = false;
            let mut 井号值 = false;
            while i < chars.len() {
                match chars[i] {
                    '-' => 左侧值 = true,
                    '+' => 加号值 = true,
                    ' ' => 空格值 = true,
                    '0' => 零值 = true,
                    '#' => 井号值 = true,
                    _ => break,
                }
                i += 1;
            }
            let mut 宽度 = 0usize;
            if i < chars.len() && chars[i] == '*' {
                // `%*d`：宽度由下一个位置参数给出（负数表示左对齐）。
                if named.is_some() {
                    return Err(self.构造运行时错误("TypeError", "命名格式不支持 * 宽度"));
                }
                i += 1;
                let w = match 项目.get(已使用) {
                    Some(值::整数(n)) => *n as i64,
                    Some(值::布尔(b)) => {
                        if *b {
                            1
                        } else {
                            0
                        }
                    }
                    Some(_) => {
                        return Err(self.构造运行时错误("TypeError", "%* 的宽度必须是整数"))
                    }
                    None => return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足")),
                };
                已使用 += 1;
                if w < 0 {
                    左侧值 = true;
                    宽度 = (-w) as usize;
                } else {
                    宽度 = w as usize;
                }
            } else {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    宽度 = 宽度 * 10 + chars[i].to_digit(10).unwrap() as usize;
                    i += 1;
                }
            }
            let mut 精度值: Option<usize> = None;
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                if i < chars.len() && chars[i] == '*' {
                    // `%.*f`：精度由下一个位置参数给出。
                    if named.is_some() {
                        return Err(self.构造运行时错误("TypeError", "命名格式不支持 * 精度"));
                    }
                    i += 1;
                    let p = match 项目.get(已使用) {
                        Some(值::整数(n)) => (*n).max(0) as usize,
                        Some(_) => {
                            return Err(self.构造运行时错误("TypeError", "%.* 的精度必须是整数"))
                        }
                        None => {
                            return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足"))
                        }
                    };
                    已使用 += 1;
                    精度值 = Some(p);
                } else {
                    let mut p = 0usize;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        p = p * 10 + chars[i].to_digit(10).unwrap() as usize;
                        i += 1;
                    }
                    精度值 = Some(p);
                }
            }
            let mut 键值: Option<String> = None;
            if i < chars.len() && chars[i] == '(' {
                let mut k = String::new();
                i += 1;
                while i < chars.len() && chars[i] != ')' {
                    k.push(chars[i]);
                    i += 1;
                }
                i += 1;
                键值 = Some(k);
            }
            if i >= chars.len() {
                return Err(self.构造运行时错误("ValueError", "格式字符串在 % 处意外结束"));
            }
            let 转换 = chars[i];
            i += 1;
            let v = if let Some(k) = 键值 {
                match &named {
                    Some(d) => {
                        match d.borrow().取(&值::文本(Rc::from(k.as_str()))) {
                            Some(x) => x.clone(),
                            None => {
                                return Err(self.构造运行时错误(
                                    "KeyError",
                                    format!("格式字符串的键 “{}” 不存在", k),
                                ))
                            }
                        }
                    }
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "命名格式需要字典参数",
                        ))
                    }
                }
            } else if 已使用 < 项目.len() {
                let v = 项目[已使用].clone();
                已使用 += 1;
                v
            } else {
                return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足"));
            };
            let 主体 = self.百分号项(转换, &v, 精度值, 井号值)?;
            输出.push_str(&填充文本(主体, 宽度, 左侧值, 零值, 加号值, 空格值));
        }
        if named.is_none() && 已使用 < 项目.len() {
            return Err(self.构造运行时错误("TypeError", "格式字符串还有多余参数"));
        }
        Ok(值::文本(Rc::from(输出.as_str())))
    }

    fn 百分号项(
        &mut self,
        转换: char,
        v: &值,
        精度值: Option<usize>,
        井号值: bool,
    ) -> Result<String, 运行时错误> {
        let 转为浮点 = |v: &值| -> Option<f64> { v.取数值().map(|n| n.取浮点()) };
        let 取整数 = |v: &值| -> Option<i128> {
            match v {
                值::整数(n) => Some(*n as i128),
                值::布尔(b) => Some(if *b { 1 } else { 0 }),
                值::浮点(f) => Some(*f as i128),
                _ => None,
            }
        };
        match 转换 {
            's' => {
                let mut s = self.转文本(v)?;
                if let Some(p) = 精度值 {
                    s = s.chars().take(p).collect();
                }
                Ok(s)
            }
            'r' | 'a' => self.表示(v),
            'd' | 'i' | 'u' => match v {
                值::大整数(b) => Ok(b.到文本()),
                _ => match 取整数(v) {
                    Some(n) => Ok(n.to_string()),
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("%{} 需要整数", 转换),
                    )),
                },
            },
            'x' | 'X' | 'o' => match v {
                值::大整数(_) => Err(self.构造运行时错误(
                    "TypeError",
                    "大整数的进制格式暂不支持",
                )),
                _ => match 取整数(v) {
                    Some(n) => {
                        let 主体 = match 转换 {
                            'x' => format!("{:x}", n),
                            'X' => format!("{:X}", n),
                            _ => format!("{:o}", n),
                        };
                        if 井号值 {
                            Ok(match 转换 {
                                'x' => format!("0x{}", 主体),
                                'X' => format!("0X{}", 主体),
                                _ => format!("0o{}", 主体),
                            })
                        } else {
                            Ok(主体)
                        }
                    }
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("%{} 需要整数", 转换),
                    )),
                },
            },
            'f' | 'F' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6);
                    Ok(format!("{:.*}", p, x))
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'e' | 'E' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6);
                    let s = format!("{:.*e}", p, x);
                    let (尾数, exp) = s.split_once('e').unwrap_or((s.as_str(), "0"));
                    let e: i32 = exp.parse().unwrap_or(0);
                    let mut 输出 = format!(
                        "{}e{}{:02}",
                        尾数,
                        if e < 0 { '-' } else { '+' },
                        e.abs()
                    );
                    if 转换 == 'E' {
                        输出 = 输出.to_uppercase();
                    }
                    Ok(输出)
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'g' | 'G' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6).max(1);
                    Ok(格式化通用(x, p, 转换 == 'G'))
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'c' => match v {
                值::文本(s) if s.chars().count() == 1 => Ok(s.to_string()),
                值::整数(n) => match u32::try_from(*n).ok().and_then(char::from_u32) {
                    Some(c) => Ok(c.to_string()),
                    None => Err(self.构造运行时错误("ValueError", "%c 的整数超出范围")),
                },
                _ => Err(self.构造运行时错误("TypeError", "%c 需要整数或单字符文本")),
            },
            其他 => Err(self.构造运行时错误(
                "ValueError",
                format!("不支持的格式字符 “{}”", 其他),
            )),
        }
    }

    fn 数值运算(&mut self, 操作: 二元运算, x: crate::值模块::数值, y: crate::值模块::数值) -> Result<值, 运行时错误> {
        use crate::值模块::数值;
        use 二元运算::*;
        let 两者值整数 = x.是整数值() && y.是整数值();
        match 操作 {
            加 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_add(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 + b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() + y.取浮点()))
            }
            减 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_sub(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 - b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() - y.取浮点()))
            }
            乘 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_mul(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 * b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() * y.取浮点()))
            }
            除 => {
                if y.取浮点() == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "除以零"));
                }
                Ok(值::浮点(x.取浮点() / y.取浮点()))
            }
            整除 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "整数除以零"));
                    }
                    return Ok(值::整数(整除取余(a, b).0));
                }
                if y.取浮点() == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "整除的除数为零"));
                }
                Ok(值::浮点((x.取浮点() / y.取浮点()).floor()))
            }
            取模 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "整数取模除以零"));
                    }
                    return Ok(值::整数(整除取余(a, b).1));
                }
                // 浮点也一样：Python 的 `%` 结果与除数同号，不是 C 的 `fmod`。
                let (xf, yf) = (x.取浮点(), y.取浮点());
                if yf == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "浮点取模除以零"));
                }
                Ok(值::浮点(xf - (xf / yf).floor() * yf))
            }
            幂 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b >= 0 {
                        if let Some(v) = a.checked_pow(b as u32) {
                            return Ok(值::整数(v));
                        }
                        // 溢出：走任意精度整数（Python 的整数幂就是精确的）。
                        return self.大整数幂(&值::整数(a), &值::整数(b));
                    }
                }
                Ok(值::浮点(x.取浮点().powf(y.取浮点())))
            }
            _ => {
                let _ = 数值::整数(0);
                Err(self.构造运行时错误("TypeError", "不支持的数值运算"))
            }
        }
    }

    /// 十进制数的四则运算与乘方。
    fn 十进制运算(
        &mut self,
        操作: 二元运算,
        x: (i128, u32),
        y: (i128, u32),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 溢出值 = || self.构造运行时错误("OverflowError", "十进制运算结果超出范围");
        let 零值 = |自身值: &mut Self| 自身值.构造运行时错误("ZeroDivisionError", "十进制除以零");
        let 创建 = |v: i128, s: u32| 值::十进制(v, s);
        match 操作 {
            加 | 减 => {
                let (x1, y1, s) = match 十进制对齐(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(溢出值()),
                };
                let v = if matches!(操作, 加) {
                    x1.checked_add(y1)
                } else {
                    x1.checked_sub(y1)
                };
                match v {
                    Some(v) => {
                        let (系数, 比例) = 十进制舍入精度(v, s, 28);
                        Ok(创建(系数, 比例))
                    }
                    None => Err(溢出值()),
                }
            }
            乘 => match x.0.checked_mul(y.0) {
                Some(v) => {
                    let (系数, 比例) = 十进制舍入精度(v, x.1 + y.1, 28);
                    Ok(创建(系数, 比例))
                }
                None => Err(溢出值()),
            },
            除 => {
                if y.0 == 0 {
                    return Err(零值(self));
                }
                // CPython Decimal 默认上下文：28 位有效数字、ROUND_HALF_EVEN。
                if let Some((系数, 比例)) = 十进制除法舍入(x.0, x.1, y.0, y.1, 28) {
                    let (系数, 比例) = 十进制舍入精度(系数, 比例, 28);
                    return Ok(创建(系数, 比例));
                }
                // 兜底（结果超出 i128 表示范围时）：尝试让结果为有限小数。
                let mut 数值实参 = x.0;
                let mut 分母 = y.0;
                let mut 比例值: i64 = x.1 as i64 - y.1 as i64;
                let mut 额外值: u32 = 0;
                loop {
                    if 分母 != 0 && 数值实参 % 分母 == 0 {
                        break;
                    }
                    if 额外值 >= 24 {
                        break;
                    }
                    match 数值实参.checked_mul(10) {
                        Some(n) => 数值实参 = n,
                        None => return Err(溢出值()),
                    }
                    比例值 += 1;
                    额外值 += 1;
                }
                let q = 数值实参 / 分母;
                if 比例值 < 0 {
                    let mut k = (-比例值) as u32;
                    let mut 系数值 = q;
                    while k > 0 {
                        系数值 = match 系数值.checked_mul(10) {
                            Some(c) => c,
                            None => return Err(溢出值()),
                        };
                        k -= 1;
                    }
                    Ok(创建(系数值, 0))
                } else {
                    Ok(创建(q, 比例值 as u32))
                }
            }
            整除 | 取模 => {
                if y.0 == 0 {
                    return Err(零值(self));
                }
                let (x1, y1, s) = match 十进制对齐(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(溢出值()),
                };
                // CPython 的 Decimal：// 向零截断、% 与被除数同号（与整数不同）。
                let q = x1 / y1;
                if matches!(操作, 整除) {
                    let mut 系数值 = q;
                    let mut k = s;
                    while k > 0 {
                        系数值 /= 10;
                        k -= 1;
                    }
                    return Ok(创建(系数值, 0));
                }
                // 取模：x - trunc(x/y) * y
                let 余数 = x1 - q * y1;
                Ok(创建(余数, s))
            }
            幂 => {
                if y.1 != 0 {
                    return Err(self.构造运行时错误("TypeError", "十进制的乘方指数必须是整数"));
                }
                if y.0 < 0 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "十进制的负指数乘方暂不支持",
                    ));
                }
                let mut 累加器: i128 = 1;
                let mut 基准 = x.0;
                let mut 比例值 = x.1 as i64;
                let mut k = y.0;
                while k > 0 {
                    if k & 1 == 1 {
                        match 累加器.checked_mul(基准) {
                            Some(v) => 累加器 = v,
                            None => return Err(溢出值()),
                        }
                    }
                    match 基准.checked_mul(基准) {
                        Some(v) => 基准 = v,
                        None => return Err(溢出值()),
                    }
                    比例值 = 比例值.saturating_mul(2);
                    k >>= 1;
                }
                if 比例值 > u32::MAX as i64 {
                    return Err(溢出值());
                }
                Ok(创建(累加器, 比例值 as u32))
            }
            _ => Err(self.构造运行时错误("TypeError", "十进制不支持的运算")),
        }
    }

    /// 分数的四则运算与乘方。
    fn 分数运算(
        &mut self,
        操作: 二元运算,
        x: (i64, i64),
        y: (i64, i64),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 溢出值 = || self.构造运行时错误("OverflowError", "分数运算结果超出 64 位整数范围");
        match 操作 {
            加 => {
                let 数值实参 = x.0 as i128 * y.1 as i128 + y.0 as i128 * x.1 as i128;
                let 分母 = x.1 as i128 * y.1 as i128;
                match 约分(数值实参, 分母) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            减 => {
                let 数值实参 = x.0 as i128 * y.1 as i128 - y.0 as i128 * x.1 as i128;
                let 分母 = x.1 as i128 * y.1 as i128;
                match 约分(数值实参, 分母) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            乘 => match 约分(x.0 as i128 * y.0 as i128, x.1 as i128 * y.1 as i128) {
                Some(f) => Ok(f),
                None => Err(溢出值()),
            },
            除 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数除以零"));
                }
                match 约分(x.0 as i128 * y.1 as i128, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            整除 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数整除除数为零"));
                }
                // floor((xn/xd) / (yn/yd))
                let 数值实参 = x.0 as i128 * y.1 as i128;
                let 分母 = x.1 as i128 * y.0 as i128;
                let mut q = 数值实参 / 分母;
                let r = 数值实参 % 分母;
                if r != 0 && (r < 0) != (分母 < 0) {
                    q -= 1;
                }
                match i64::try_from(q) {
                    Ok(v) => Ok(值::整数(v)),
                    Err(_) => Err(溢出值()),
                }
            }
            取模 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数取模除数为零"));
                }
                let 数值实参 = x.0 as i128 * y.1 as i128;
                let 分母 = x.1 as i128 * y.0 as i128;
                let mut q = 数值实参 / 分母;
                let r = 数值实参 % 分母;
                if r != 0 && (r < 0) != (分母 < 0) {
                    q -= 1;
                }
                // x - floor(x/y) * y
                let 文件数 = 数值实参 - q * 分母;
                match 约分(文件数, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            幂 => {
                if y.1 != 1 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "分数的乘方指数必须是整数",
                    ));
                }
                let mut n = y.0;
                if n < 0 {
                    if x.0 == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "零的负数次乘方"));
                    }
                    let 逆序值 = (x.1, x.0);
                    if 逆序值.1 < 0 {
                        n = -n;
                        return self.分数运算(幂, (-逆序值.0, -逆序值.1), (n, 1));
                    }
                    return self.分数运算(幂, 逆序值, (-n, 1));
                }
                if n > 64 {
                    return Err(self.构造运行时错误("OverflowError", "分数乘方指数过大"));
                }
                let mut 累加器 = (1i128, 1i128);
                let mut 基准 = (x.0 as i128, x.1 as i128);
                let mut k = n;
                while k > 0 {
                    if k & 1 == 1 {
                        累加器 = (累加器.0 * 基准.0, 累加器.1 * 基准.1);
                    }
                    基准 = (基准.0 * 基准.0, 基准.1 * 基准.1);
                    k >>= 1;
                    if 累加器.0.unsigned_abs() > i64::MAX as u128 || 基准.0.unsigned_abs() > i64::MAX as u128 {
                        return Err(溢出值());
                    }
                }
                match 约分(累加器.0, 累加器.1) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            _ => Err(self.构造运行时错误("TypeError", "分数不支持的运算")),
        }
    }

    /// 复数的四则运算与乘方（`x`、`y` 为 `(实部, 虚部)`）。
    fn 复数运算(
        &mut self,
        操作: 二元运算,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 创建 = |正则值: f64, 导入值: f64| 值::复数(正则值, 导入值);
        match 操作 {
            加 => Ok(创建(x.0 + y.0, x.1 + y.1)),
            减 => Ok(创建(x.0 - y.0, x.1 - y.1)),
            乘 => Ok(创建(
                x.0 * y.0 - x.1 * y.1,
                x.0 * y.1 + x.1 * y.0,
            )),
            除 => {
                let d = y.0 * y.0 + y.1 * y.1;
                if d == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "复数除以零"));
                }
                Ok(创建(
                    (x.0 * y.0 + x.1 * y.1) / d,
                    (x.1 * y.0 - x.0 * y.1) / d,
                ))
            }
            幂 => {
                // 整数指数用重复乘法（结果精确），其余用极坐标 `exp(w ln z)`。
                if y.1 == 0.0 && y.0.fract() == 0.0 && y.0.abs() <= 64.0 {
                    let mut n = y.0.abs() as i64;
                    let mut 基准 = x;
                    let mut 累加器 = (1.0f64, 0.0f64);
                    while n > 0 {
                        if n & 1 == 1 {
                            累加器 = (
                                累加器.0 * 基准.0 - 累加器.1 * 基准.1,
                                累加器.0 * 基准.1 + 累加器.1 * 基准.0,
                            );
                        }
                        基准 = (
                            基准.0 * 基准.0 - 基准.1 * 基准.1,
                            2.0 * 基准.0 * 基准.1,
                        );
                        n >>= 1;
                    }
                    if y.0 < 0.0 {
                        let d = 累加器.0 * 累加器.0 + 累加器.1 * 累加器.1;
                        if d == 0.0 {
                            return Err(self.构造运行时错误(
                                "ZeroDivisionError",
                                "复数的负数次乘方：底数为零",
                            ));
                        }
                        累加器 = (累加器.0 / d, -累加器.1 / d);
                    }
                    return Ok(创建(累加器.0, 累加器.1));
                }
                let r = (x.0 * x.0 + x.1 * x.1).sqrt();
                if r == 0.0 {
                    if y.0 > 0.0 {
                        return Ok(创建(0.0, 0.0));
                    }
                    return Err(self.构造运行时错误("ZeroDivisionError", "零的负数次乘方"));
                }
                let 表值2 = x.1.atan2(x.0);
                let a = (y.0 * r.ln() - y.1 * 表值2).exp();
                let b = y.0 * 表值2 + y.1 * r.ln();
                Ok(创建(a * b.cos(), a * b.sin()))
            }
            _ => Err(self.构造运行时错误("TypeError", "复数不支持的运算")),
        }
    }

    pub fn 一元运算(&mut self, 操作: 一元运算, a: &值) -> Result<值, 运行时错误> {
        match 操作 {
            一元运算::非 => Ok(值::布尔(!self.为真(a)?)),
            一元运算::正 => {
                if let 值::十进制(v, s) = a {
                    return Ok(值::十进制(*v, *s));
                }
                if let 值::分数(数值实参, 分母) = a {
                    return Ok(值::分数(*数值实参, *分母));
                }
                if let 值::复数(正则值, 导入值) = a {
                    return Ok(值::复数(*正则值, *导入值));
                }
                if let 值::大整数(b) = a {
                    return Ok(值::大整数(b.clone()));
                }
                if let Some(n) = a.取数值() {
                    return Ok(match n {
                        crate::值模块::数值::整数(i) => 值::整数(i),
                        crate::值模块::数值::浮点(f) => 值::浮点(f),
                    });
                }
                self.槽一元(a, "__正数__", "__pos__")
            }
            一元运算::负 => {
                if let 值::十进制(v, s) = a {
                    return Ok(值::十进制(-*v, *s));
                }
                if let 值::分数(数值实参, 分母) = a {
                    return Ok(值::分数(-*数值实参, *分母));
                }
                if let 值::复数(正则值, 导入值) = a {
                    return Ok(值::复数(-*正则值, -*导入值));
                }
                if let 值::大整数(b) = a {
                    return Ok(值::自动整数(b.取负()));
                }
                if let Some(n) = a.取数值() {
                    return Ok(match n {
                        crate::值模块::数值::整数(i) => 值::整数(-i),
                        crate::值模块::数值::浮点(f) => 值::浮点(-f),
                    });
                }
                self.槽一元(a, "__负数__", "__neg__")
            }
            一元运算::按位取反 => {
                if let 值::大整数(b) = a {
                    // 大整数的取反：`~x == -x - 1`。
                    let r = b.取负().减(&转大整数(&值::整数(1)));
                    return Ok(值::自动整数(r));
                }
                if let Some(crate::值模块::数值::整数(i)) = a.取数值() {
                    return Ok(值::整数(!i));
                }
                self.槽一元(a, "__取反__", "__invert__")
            }
        }
    }

    fn 槽一元(&mut self, a: &值, 中文值2: &str, 英文值: &str) -> Result<值, 运行时错误> {
        let t = self.类型(a);
        if let Some(f) = t.查特殊方法(中文值2, 英文值) {
            return self.调用值(&f, vec![a.clone()], vec![]);
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!("{} 不支持这个一元运算", a.类型名()),
        ))
    }

    /// 自定义对象参与集合去重时的相等判断（走 `__相等__/__等于__` 槽）。
    ///
    /// `值` 的 `PartialEq` 对实例只比较指针，所以集合字面量/`集合(...)` 需要
    /// 逐个用虚拟机比较，才能与 CPython 的「哈希相等 + `__eq__` 相等」行为一致。
    fn 集合包含项(&mut self, 已有: &[值], 项: &值) -> Result<bool, 运行时错误> {
        for 旧项 in 已有 {
            if self.比较(比较运算::相等, 旧项, 项)?.为真() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn 比较(&mut self, 操作: 比较运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 比较运算::*;
        // 集合 / 冻结集合的子集与超集比较（与 CPython 的 `<=`/`<`/`>=`/`>` 一致）。
        if let (Some(甲), Some(乙)) = (集合快照(a), 集合快照(b)) {
            let 子集 = 甲.iter().all(|x| 集合含(b, x));
            let 超集 = 乙.iter().all(|x| 集合含(a, x));
            let 结果 = match 操作 {
                相等 => Some(子集 && 超集),
                不等 => Some(!(子集 && 超集)),
                小于 => Some(子集 && 甲.len() < 乙.len()),
                小于等于 => Some(子集),
                大于 => Some(超集 && 甲.len() > 乙.len()),
                大于等于 => Some(超集),
                _ => None,
            };
            if let Some(结果值) = 结果 {
                return Ok(值::布尔(结果值));
            }
        }
        match 操作 {
            是 => return Ok(值::布尔(值同一(a, b))),
            不是 => return Ok(值::布尔(!值同一(a, b))),
            在 => return Ok(值::布尔(self.包含(b, a)?)),
            不在 => return Ok(值::布尔(!self.包含(b, a)?)),
            _ => {}
        }
        // 自定义对象的比较走槽。
        if let 值::实例(i) = a {
            let t = i.borrow().所属类.clone();
            let (中文值2, 英文值) = match 操作 {
                相等 => ("__等于__", "__eq__"),
                不等 => ("__不等于__", "__ne__"),
                小于 => ("__小于__", "__lt__"),
                小于等于 => ("__小于等于__", "__le__"),
                大于 => ("__大于__", "__gt__"),
                大于等于 => ("__大于等于__", "__ge__"),
                _ => ("__等于__", "__eq__"),
            };
            if let Some(f) = t.查特殊方法(中文值2, 英文值) {
                let r = self.调用值(&f, vec![a.clone(), b.clone()], vec![])?;
                if !matches!(r, 值::未实现) {
                    return Ok(值::布尔(r.为真()));
                }
            }
        }
        if let (值::内存视图(x), 值::内存视图(y)) = (a, b) {
            if matches!(操作, 相等 | 不等) {
                let mut 同 = x.格式 == y.格式 && x.形状 == y.形状;
                if 同 {
                    let n = x.长度();
                    for i in 0..n {
                        if x.解码(i) != y.解码(i) {
                            同 = false;
                            break;
                        }
                    }
                }
                let 结果 = if matches!(操作, 不等) { !同 } else { 同 };
                return Ok(值::布尔(结果));
            }
        }
        let 结果值2 = match 操作 {
            相等 => a == b,
            不等 => a != b,
            小于 => self.有序比较(a, b)?.map(|o| o == std::cmp::Ordering::Less).unwrap_or(false),
            小于等于 => self.有序比较(a, b)?.map(|o| o != std::cmp::Ordering::Greater).unwrap_or(false),
            大于 => self.有序比较(a, b)?.map(|o| o == std::cmp::Ordering::Greater).unwrap_or(false),
            大于等于 => self.有序比较(a, b)?.map(|o| o != std::cmp::Ordering::Less).unwrap_or(false),
            _ => false,
        };
        Ok(值::布尔(结果值2))
    }

    fn 有序比较(
        &self,
        a: &值,
        b: &值,
    ) -> Result<Option<std::cmp::Ordering>, 运行时错误> {
        if matches!(a, 值::大整数(_)) || matches!(b, 值::大整数(_)) {
            if let (Some(x), Some(y)) = (a.大整数值(), b.大整数值()) {
                return Ok(Some(x.cmp(&y)));
            }
            return Err(self.构造运行时错误(
                "TypeError",
                format!("无法比较 {} 和 {}", a.类型名(), b.类型名()),
            ));
        }
        if matches!(a, 值::十进制(_, _)) || matches!(b, 值::十进制(_, _)) {
            let (x, y) = match (转十进制(a), 转十进制(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "十进制只能与数字比较",
                    ))
                }
            };
            return Ok(十进制比较部分(x.0, x.1, y.0, y.1));
        }
        if matches!(a, 值::分数(_, _)) || matches!(b, 值::分数(_, _)) {
            let (x, y) = match (转分数(a), 转分数(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "分数只能与数字比较",
                    ))
                }
            };
            let 左侧 = x.0 as i128 * y.1 as i128;
            let 右侧 = y.0 as i128 * x.1 as i128;
            return Ok(左侧.partial_cmp(&右侧));
        }
        if matches!(a, 值::复数(_, _)) || matches!(b, 值::复数(_, _)) {
            let (x, y) = match (转复数(a), 转复数(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "复数只能与数字比较",
                    ))
                }
            };
            if x.1 == 0.0 && y.1 == 0.0 {
                return Ok(x.0.partial_cmp(&y.0));
            }
            return Err(self.构造运行时错误(
                "TypeError",
                "复数之间不支持大小比较（只能比较是否相等）",
            ));
        }
        if let (Some(x), Some(y)) = (a.取数值(), b.取数值()) {
            return Ok(x.取浮点().partial_cmp(&y.取浮点()));
        }
        if let (值::文本(x), 值::文本(y)) = (a, b) {
            return Ok(Some(x.as_ref().cmp(y.as_ref())));
        }
        if let (值::列表(x), 值::列表(y)) = (a, b) {
            let (x, y) = (x.borrow(), y.borrow());
            for (u, v) in x.iter().zip(y.iter()) {
                if u != v {
                    return Ok(if 值小于(u, v) {
                        Some(std::cmp::Ordering::Less)
                    } else {
                        Some(std::cmp::Ordering::Greater)
                    });
                }
            }
            return Ok(Some(x.len().cmp(&y.len())));
        }
        // 元组按字典序比较（CPython `(1, 2) < (1, 3)`）。
        if let (值::元组(x), 值::元组(y)) = (a, b) {
            for (u, v) in x.iter().zip(y.iter()) {
                if u != v {
                    match self.有序比较(u, v)? {
                        Some(序) => return Ok(Some(序)),
                        None => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("无法比较 {} 和 {}", u.类型名(), v.类型名()),
                            ))
                        }
                    }
                }
            }
            return Ok(Some(x.len().cmp(&y.len())));
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!("无法比较 {} 和 {}", a.类型名(), b.类型名()),
        ))
    }

    /// `b` 是否包含 `a`。
    fn 包含(&mut self, container: &值, item: &值) -> Result<bool, 运行时错误> {
        match container {
            // 惰性范围的成员判断用算术，不materialize。
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    let Some(x) = item.大整数值().and_then(|b| b.到_i64()) else {
                        return Ok(false);
                    };
                    let 内部值 = if step > 0 { x >= 当前值 && x < 结束 } else { x <= 当前值 && x > 结束 };
                    return Ok(内部值 && (x - 当前值) % step == 0);
                }
                drop(借用值);
                Ok(false)
            }
            值::列表(l) => Ok(l.borrow().contains(item)),
            值::元组(t) => Ok(t.contains(item)),
            值::集合(s) => Ok(s.borrow().包含(item)),
            值::冻结集合(s) => Ok(s.contains(item)),
            值::文本(s) => match item {
                值::文本(sub) => Ok(s.contains(sub.as_ref())),
                _ => Ok(false),
            },
            值::字典(d) => Ok(d.borrow().有键(item)),
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                Ok(项目.iter().any(|x| x == item))
            }
            值::内存视图(m) => match item.取整数() {
                Some(x) => Ok((0..m.元素个数())
                    .filter_map(|i| m.解码(i))
                    .any(|v| v.取整数() == Some(x))),
                None => Ok(false),
            },
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__包含__", "__contains__") {
                    let r = self.调用值(&f, vec![container.clone(), item.clone()], vec![])?;
                    return Ok(r.为真());
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    // —— 调用 ——

    /// 调用一个可调用对象。
    pub fn 调用值(
        &mut self,
        被调对象: &值,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        if self.帧列表.len() > self.最大深度 {
            return Err(self.构造运行时错误(
                "RecursionError",
                "递归层数太多（也许忘了写终止条件）",
            ));
        }
        match 被调对象 {
            值::函数(f) => {
                if f.代码.标志 & crate::字节码::flags::生成器标志 != 0 {
                    self.创建生成器(f, 实参, 关键字实参)
                } else {
                    self.调用函数(f, 实参, 关键字实参)
                }
            }
            值::内建(b) => {
                let 函数 = b.函数值;
                // 内建函数没有关键字形参，但 `类型.__新建__` 这类内建需要
                // 看到类关键字（转发给 `__初始化子类__`），先暂存起来。
                let 已保存值 = std::mem::replace(&mut self.待定关键字, 关键字实参);
                let r = 函数(self, 实参);
                self.待定关键字 = 已保存值;
                r
            }
            值::扩展函数(f) => {
                let 个数 = 实参.len() as u32;
                let 上限 = if f.最多 == u32::MAX { u32::MAX } else { f.最多 };
                if 个数 < f.最少 || 个数 > 上限 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        format!(
                            "扩展函数 {} 需要 {}..{} 个参数，给了 {} 个",
                            f.中文名, f.最少, f.最多, 个数
                        ),
                    ));
                }
                let mut 句柄集: Vec<*mut std::ffi::c_void> = 实参
                    .iter()
                    .map(|v| crate::窄接口::句柄(v.clone()))
                    .collect();
                let 运行时 = crate::窄接口::运行时表();
                crate::窄接口::设置当前虚拟机(Some(self as *mut 虚拟机));
                let 结果 = (f.调用)(
                    运行时,
                    std::ptr::null_mut(),
                    个数,
                    句柄集.as_mut_ptr(),
                );
                crate::窄接口::设置当前虚拟机(None);
                for 句柄 in 句柄集.iter() {
                    crate::窄接口::释放句柄(*句柄);
                }
                if 结果.is_null() {
                    let (异常名, 消息) = crate::窄接口::取走异常().unwrap_or_else(|| {
                        (
                            "RuntimeError".to_string(),
                            format!("扩展函数 {} 没有返回值", f.中文名),
                        )
                    });
                    return Err(运行时错误::新建(&异常名, 消息));
                }
                let 返回值 = unsafe { crate::窄接口::从句柄(结果) }.ok_or_else(|| {
                    self.构造运行时错误("TypeError", "扩展函数返回了无法识别的句柄")
                })?;
                crate::窄接口::释放句柄(结果);
                Ok(返回值)
            }
            值::绑定方法(m) => {
                let mut 全部 = Vec::with_capacity(实参.len() + 1);
                全部.push(m.自身对象.clone());
                全部.extend(实参);
                self.调用值(&m.函数值, 全部, 关键字实参)
            }
            值::部分(p) => {
                let mut 全部 = Vec::with_capacity(p.实参.len() + 实参.len());
                全部.extend(p.实参.iter().cloned());
                全部.extend(实参);
                self.调用值(&p.函数值, 全部, 关键字实参)
            }
            值::类型(t) => {
                // 元类自己可以定义 `__调用__`，此时调用类对象走元类的
                // `__调用__`，而不是默认的实例化流程。
                let 元信息 = self.类型(被调对象);
                if !Rc::ptr_eq(&元信息, &self.内建类型表.类型类型) {
                    if let Some(f) = 元信息.查特殊方法("__调用__", "__call__") {
                        let mut 全部 = Vec::with_capacity(实参.len() + 1);
                        全部.push(被调对象.clone());
                        全部.extend(实参);
                        return self.调用值(&f, 全部, 关键字实参);
                    }
                }
                self.实例化(t, 实参, 关键字实参)
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                let f = t.查特殊方法("__调用__", "__call__");
                match f {
                    Some(f) => {
                        let mut 全部 = Vec::with_capacity(实参.len() + 1);
                        全部.push(被调对象.clone());
                        全部.extend(实参);
                        self.调用值(&f, 全部, 关键字实参)
                    }
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("{} 不是可调用对象", 被调对象.类型名()),
                    )),
                }
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不是可调用对象", 其他.类型名()),
            )),
        }
    }

    /// 调用 Python 函数。
    pub fn 调用函数(
        &mut self,
        f: &Rc<函数对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        let 代码值 = f.代码.clone();
        let mut 帧 = 帧::新建(代码值.clone(), f.全局变量表.clone(), f.闭包.clone());
        self.绑定实参(&代码值, &f.默认值, &f.关键字默认值, 实参, 关键字实参, &mut 帧)?;
                let 性能已开始 = if self.性能.is_some() { Some(std::time::Instant::now()) } else { None };
        let 性能键值 = format!("{}:{}", 代码值.文件名, 代码值.名称);
        let 基准 = self.帧列表.len();
        self.帧列表.push(帧);
        // 函数断点：进入该函数时立刻停下（在跑第一行之前）。
        let 命中值函数值 = self
            .调试
            .as_ref()
            .map(|状态| 状态.断点函数.iter().any(|n| n == &代码值.名称))
            .unwrap_or(false);
        if 命中值函数值 {
            let 主机 = 代码值.文件名.clone();
            let ln = 代码值.首行号;
            let 名称值 = 代码值.名称.clone();
            self.调试会话(&主机, ln, &名称值, 基准)?;
        }
        let r = self.运行(基准);
        if let (Some(t0), Some(p)) = (性能已开始, self.性能.as_mut()) {
            *p.调用记录.entry(性能键值.clone()).or_insert(0) += 1;
            *p.累计纳秒.entry(性能键值).or_insert(0) += t0.elapsed().as_nanos() as u64;
        }
        match r {
            Ok(v) => Ok(v),
            Err(mut e) => {
                self.帧列表.truncate(基准);
                // 回溯按「每层活动调用一条」收集，这里补上调用者那一帧。
                if let Some(caller) = self.帧列表.last() {
                    let 行号 = caller
                        .代码
                        .指令表
                        .get(caller.程序计数器.saturating_sub(1))
                        .map(|i| i.行)
                        .unwrap_or(caller.代码.首行号);
                    let 条目 = crate::错误::回溯项 {
                        文件: Rc::from(caller.代码.文件名.as_str()),
                        行: 行号,
                        函数值: Rc::from(caller.名称.as_str()),
                    };
                    if e.回溯.last().map(|t| (t.文件.clone(), t.行, t.函数值.clone()))
                        != Some((条目.文件.clone(), 条目.行, 条目.函数值.clone()))
                    {
                        e.回溯.push(条目);
                    }
                }
                Err(e)
            }
        }
    }

    /// 把实参绑定到局部槽。
    fn 绑定实参(
        &self,
        代码值: &Rc<代码对象>,
        defaults: &[值],
        关键字默认值: &[(String, 值)],
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
        帧: &mut 帧,
    ) -> Result<(), 运行时错误> {
        // 形参不一定落在局部槽里：被内层函数捕获的形参会被符号表升级成闭包单元，
        // 那时它只出现在 `cellvars` 里，必须写进单元而不是 `局部`。
        enum 槽 {
            局部(usize),
            单元(usize),
        }
        fn 槽位(代码值: &代码对象, 名称: &str) -> Option<槽> {
            if let Some(i) = 代码值.变量名表.iter().position(|n| n == 名称) {
                return Some(槽::局部(i));
            }
            if let Some(i) = 代码值.单元变量表.iter().position(|n| n == 名称) {
                return Some(槽::单元(i));
            }
            None
        }
        fn 放入(帧: &mut 帧, 代码值: &代码对象, 名称: &str, v: 值) -> bool {
            match 槽位(代码值, 名称) {
                Some(槽::局部(i)) => {
                    帧.局部[i] = v;
                    true
                }
                Some(槽::单元(i)) => {
                    // 帧单元数组布局是 `[自由变量..., 闭包单元...]`，形参落单元时要跳过自由变量。
                    *帧.单元[代码值.自由变量表.len() + i].borrow_mut() = v;
                    true
                }
                None => false,
            }
        }

        let mut 已赋值: Vec<String> = Vec::new();
        let 无位置 = 代码值.参数个数;
        if 实参.len() > 无位置 && 代码值.可变参数名.is_none() {
            return Err(self.构造运行时错误(
                "TypeError",
                format!(
                    "函数 “{}” 需要 {} 个位置参数，但给了 {} 个",
                    代码值.名称,
                    无位置,
                    实参.len()
                ),
            ));
        }
        for i in 0..无位置.min(实参.len()) {
            let 名称 = 代码值.参数名表[i].clone();
            if 放入(帧, 代码值, &名称, 实参[i].clone()) {
                已赋值.push(名称);
            }
        }
        // 多余的位置参数 → `*args`。
        if let Some(va) = 代码值.可变参数名.clone() {
            let 额外值: Vec<值> = if 实参.len() > 无位置 {
                实参[无位置..].to_vec()
            } else {
                Vec::new()
            };
            if 放入(帧, 代码值, &va, 值::元组(Rc::new(额外值))) {
                已赋值.push(va);
            }
        }
        // 关键字参数。
        let mut 额外值关键字实参集: Vec<(String, 值)> = Vec::new();
        for (k, v) in 关键字实参 {
            let mut 命中 = false;
            for (i, an) in 代码值.参数名表.iter().enumerate() {
                if an == &k && i < 无位置 {
                    if 放入(帧, 代码值, an, v.clone()) {
                        已赋值.push(an.clone());
                    }
                    命中 = true;
                    break;
                }
            }
            if 命中 {
                continue;
            }
            if let Some(i) = 代码值.仅关键字参数名表.iter().position(|n| n == &k) {
                let 已知数量 = 代码值.仅关键字参数名表[i].clone();
                if 放入(帧, 代码值, &已知数量, v.clone()) {
                    已赋值.push(已知数量);
                }
                continue;
            }
            if 代码值.可变关键字参数名.is_some() {
                额外值关键字实参集.push((k, v));
                continue;
            }
            return Err(self.构造运行时错误(
                "TypeError",
                format!("函数 “{}” 没有名为 “{}” 的参数", 代码值.名称, k),
            ));
        }
        if let Some(ka) = 代码值.可变关键字参数名.clone() {
            let mut d = 字典::新建();
            for (k, v) in 额外值关键字实参集 {
                d.插入(值::文本(Rc::from(k.as_str())), v);
            }
            if 放入(帧, 代码值, &ka, 值::新建字典(d)) {
                已赋值.push(ka);
            }
        }
        // 仅关键字参数的默认值：先按定义时保存的默认值补齐。
        for (名称, v) in 关键字默认值 {
            if 槽位(代码值, 名称).is_some() && !已赋值.iter().any(|n| n == 名称) {
                if 放入(帧, 代码值, 名称, v.clone()) {
                    已赋值.push(名称.clone());
                }
            }
        }
        for 已知数量 in &代码值.仅关键字参数名表 {
            if 槽位(代码值, 已知数量).is_some() && !已赋值.iter().any(|n| n == 已知数量) {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("函数 “{}” 缺少仅关键字参数 “{}”", 代码值.名称, 已知数量),
                ));
            }
        }
        // 位置参数的默认值（从右往左）。
        let 定义数 = defaults.len();
        if 定义数 > 0 {
            for i in (无位置 - 定义数)..无位置 {
                let 名称 = 代码值.参数名表[i].clone();
                if 槽位(代码值, &名称).is_some() && !已赋值.iter().any(|n| n == &名称) {
                    let v = defaults[i - (无位置 - 定义数)].clone();
                    if 放入(帧, 代码值, &名称, v) {
                        已赋值.push(名称);
                    }
                }
            }
        }
        // 未赋值的参数（仅关键字）→ 用 None。
        for 已知数量 in &代码值.仅关键字参数名表 {
            let 名称 = 已知数量.clone();
            if 槽位(代码值, &名称).is_some() && !已赋值.iter().any(|n| n == &名称) {
                放入(帧, 代码值, &名称, 值::空);
            }
        }
        Ok(())
    }

    /// 实例化一个类。
    fn 实例化(
        &mut self,
        t: &Rc<crate::类型对象::类型对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        // `类型(x)` 的单参数形式：返回 `x` 的类型。
        if Rc::ptr_eq(t, &self.内建类型表.类型类型) && 实参.len() == 1 && 关键字实参.is_empty() {
            return Ok(值::类型(self.类型(&实参[0])));
        }
        // 内建类型的实例化。
        let 名称 = t.名称.borrow().clone();
        // 描述符与 super：它们都是「带几个字段的实例」，不需要新的值变体。
        match 名称.as_str() {
            "属性" => {
                let mut d = HashMap::new();
                d.insert("取".to_string(), 实参.first().cloned().unwrap_or(值::空));
                d.insert("设".to_string(), 实参.get(1).cloned().unwrap_or(值::空));
                d.insert("删".to_string(), 实参.get(2).cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "类方法" | "静态方法" => {
                let mut d = HashMap::new();
                d.insert("函数".to_string(), 实参.first().cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "超级" => {
                let mut d = HashMap::new();
                d.insert("类".to_string(), 实参.first().cloned().unwrap_or(值::空));
                d.insert("对象".to_string(), 实参.get(1).cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "切片" => {
                if 实参.len() > 3 {
                    return Err(self.构造运行时错误("TypeError", "切片() 最多三个参数"));
                }
                let 取 = |i: usize| match 实参.get(i) {
                    Some(值::空) | None => None,
                    Some(其他) => Some(Box::new(其他.clone())),
                };
                return Ok(值::切片 {
                    下界: 取(0),
                    上界: 取(1),
                    step: 取(2),
                });
            }
            _ => {}
        }
        // 自定义对象先交给它的转换魔术方法（`__整数__`/`__字符串__` 等），
        // 这样 `整数(数(42))` 才会走 `__整数__` 而不是把对象当成 0。
        if let Some(v @ 值::实例(_)) = 实参.first().cloned() {
            let 类值 = match &v {
                值::实例(i) => i.borrow().所属类.clone(),
                _ => unreachable!(),
            };
            let 槽位值 = match 名称.as_str() {
                "整数" => 类值
                    .查特殊方法("__整数__", "__int__")
                    .or_else(|| 类值.查特殊方法("__索引__", "__index__")),
                "浮点数" => 类值.查特殊方法("__浮点数__", "__float__"),
                "文本" => 类值.查特殊方法("__字符串__", "__str__"),
                "布尔值" => 类值.查特殊方法("__布尔__", "__bool__"),
                _ => None,
            };
            if let Some(f) = 槽位值 {
                return self.调用值(&f, vec![v], vec![]);
            }
        }
        match 名称.as_str() {
            "整数" => {
                let v = 实参.first().cloned().unwrap_or(值::整数(0));
                let 基准 = match 实参.get(1) {
                    Some(值::整数(b)) => Some(*b),
                    Some(值::空) => None,
                    Some(其他) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("整数() 的进制参数必须是整数，收到「{}」", 其他.类型名()),
                        ))
                    }
                    None => None,
                };
                if let 值::文本(s) = &v {
                    let t = s.trim();
                    if let Some(b) = 基准 {
                        if b != 0 && !(2..=36).contains(&b) {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "整数() 的进制必须在 2 到 36 之间（0 表示自动）",
                            ));
                        }
                        return match 解析_整数文本(t, b as u32) {
                            Some(n) => Ok(n),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                format!("无法把文本“{}”按进制 {} 转换成整数", t, b),
                            )),
                        };
                    }
                    return match 解析_整数文本(t, 0) {
                        Some(n) => Ok(n),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成整数", t),
                        )),
                    };
                }
                if 基准.is_some() {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "整数() 带进制参数时只接受文本",
                    ));
                }
                if let 值::大整数(b) = &v {
                    return Ok(值::大整数(b.clone()));
                }
                return Ok(match v.取数值() {
                    Some(crate::值模块::数值::整数(i)) => 值::整数(i),
                    Some(crate::值模块::数值::浮点(f)) => 值::整数(f as i64),
                    None => 值::整数(0),
                });
            }
            "浮点数" => {
                let v = 实参.first().cloned().unwrap_or(值::浮点(0.0));
                if let 值::文本(s) = &v {
                    // 统一走 `取浮点`：下划线分组、inf/nan 等都按 CPython 规则解析。
                    return self.取浮点(&v).map(值::浮点);
                }
                if let 值::大整数(b) = &v {
                    return Ok(值::浮点(b.到_f64()));
                }
                if let 值::分数(n, d) = &v {
                    return Ok(值::浮点(*n as f64 / *d as f64));
                }
                return Ok(值::浮点(v.取数值().map(|n| n.取浮点()).unwrap_or(0.0)));
            }
            "复数" => {
                if 实参.len() >= 2 {
                    let (正则值, 导入值) = (实参[0].clone(), 实参[1].clone());
                    let 正则值 = self.取浮点(&正则值)?;
                    let 导入值 = self.取浮点(&导入值)?;
                    return Ok(值::复数(正则值, 导入值));
                }
                let v = 实参.first().cloned().unwrap_or(值::复数(0.0, 0.0));
                if let 值::复数(正则值, 导入值) = v {
                    return Ok(值::复数(正则值, 导入值));
                }
                if let 值::文本(s) = &v {
                    return match 解析_复数文本(s) {
                        Some((正则值, 导入值)) => Ok(值::复数(正则值, 导入值)),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成复数", s),
                        )),
                    };
                }
                return Ok(match 转复数(&v) {
                    Some((正则值, 导入值)) => 值::复数(正则值, 导入值),
                    None => 值::复数(0.0, 0.0),
                });
            }
            "内存视图" => {
                let v = match 实参.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "内存视图() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    值::内存视图(m) => Ok(值::内存视图(m.clone())),
                    值::字节串(b) => {
                        let mut m = crate::值模块::内存视图对象::新建(
                            Rc::new(RefCell::new(b.as_ref().clone())),
                            0,
                            b.len(),
                        );
                        m.可写 = false;
                        Ok(值::内存视图(Rc::new(m)))
                    }
                    值::字节数组(b) => {
                        let len = b.borrow().len();
                        Ok(值::内存视图(Rc::new(
                            crate::值模块::内存视图对象::新建(b.clone(), 0, len),
                        )))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成内存视图", 其他.类型名()),
                    )),
                };
            }
            "十进制" => {
                let v = match 实参.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "十进制() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    值::十进制(n, s) => Ok(值::十进制(*n, *s)),
                    值::整数(i) => Ok(值::十进制(*i as i128, 0)),
                    值::布尔(b) => Ok(值::十进制(*b as i128, 0)),
                    值::文本(s) => match 十进制解析(s) {
                        Some((n, sc)) => Ok(值::十进制(n, sc)),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成十进制", s),
                        )),
                    },
                    值::浮点(f) => {
                        // 用 f64 的最短往返文本作为十进制值（与 CPython 的二进制展开不同，
                        // 这是刻意的简化）。
                        let 文本错误 = f.to_string();
                        match 十进制解析(&文本错误) {
                            Some((n, sc)) => Ok(值::十进制(n, sc)),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                "无法把浮点数转换成十进制",
                            )),
                        }
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成十进制", 其他.类型名()),
                    )),
                };
            }
            "分数" => {
                // 分数(): 0/1；分数(整数|分数|浮点数|文本)；
                // 分数(分子, 分母)。
                if 实参.len() >= 2 {
                    let 数值实参 = match &实参[0] {
                        值::整数(i) => *i,
                        值::布尔(b) => *b as i64,
                        值::分数(n, _) => *n,
                        _ => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "分数的分子必须是整数",
                            ))
                        }
                    };
                    let 分母 = match &实参[1] {
                        值::整数(i) => *i,
                        值::布尔(b) => *b as i64,
                        值::分数(_, d) => *d,
                        _ => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "分数的分母必须是整数",
                            ))
                        }
                    };
                    if 分母 == 0 {
                        return Err(self.构造运行时错误(
                            "ZeroDivisionError",
                            "分数的分母不能为零",
                        ));
                    }
                    return match 约分(数值实参 as i128, 分母 as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.构造运行时错误(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    };
                }
                let v = 实参.first().cloned().unwrap_or(值::整数(0));
                let 对 = match &v {
                    值::整数(i) => Some((*i, 1)),
                    值::布尔(b) => Some((*b as i64, 1)),
                    值::分数(n, d) => Some((*n, *d)),
                    值::浮点(f) => 浮点转分数(*f, 1_000_000),
                    值::文本(s) => match 解析_分数文本(s) {
                        Some(p) => Some(p),
                        None => {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!("无法把文本“{}”转换成分数", s),
                            ))
                        }
                    },
                    _ => None,
                };
                return match 对 {
                    Some((n, d)) => match 约分(n as i128, d as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.构造运行时错误(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    },
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成分数", v.类型名()),
                    )),
                };
            }
            "布尔值" => {
                let v = 实参.first().cloned().unwrap_or(值::布尔(false));
                return Ok(值::布尔(self.为真(&v)?));
            }
            "文本" => {
                let v = 实参.first().cloned().unwrap_or(值::文本(Rc::from("")));
                return Ok(值::文本(Rc::from(self.转文本(&v)?.as_str())));
            }
            "字节串" => {
                let mut 输出: Vec<u8> = Vec::new();
                match 实参.first().cloned() {
                    None => {}
                    Some(值::字节串(b)) => 输出 = b.as_ref().clone(),
                    Some(值::字节数组(b)) => 输出 = b.borrow().clone(),
                    Some(值::文本(s)) => 输出 = s.as_bytes().to_vec(),
                    Some(其他) => {
                        let 项目 = self.迭代为列表(&其他)?;
                        for 迭代项 in 项目 {
                            输出.push(self.取字节(&迭代项)?);
                        }
                    }
                }
                return Ok(值::字节串(Rc::new(输出)));
            }
            "字节数组" => {
                let mut 输出: Vec<u8> = Vec::new();
                match 实参.first().cloned() {
                    None => {}
                    Some(值::整数(n)) => {
                        if n < 0 {
                            return Err(self.构造运行时错误("ValueError", "negative count"));
                        }
                        if n > 100_000_000 {
                            return Err(self.构造运行时错误("MemoryError", "字节数组过大"));
                        }
                        输出 = vec![0u8; n as usize];
                    }
                    Some(v) => match &v {
                        值::字节数组(b) => 输出 = b.borrow().clone(),
                        值::字节串(b) => 输出 = b.as_ref().clone(),
                        值::文本(s) => 输出 = s.as_bytes().to_vec(),
                        其他 => {
                            let 项目 = self.迭代为列表(其他)?;
                            for 迭代项 in 项目 {
                                输出.push(self.取字节(&迭代项)?);
                            }
                        }
                    },
                }
                return Ok(值::字节数组(Rc::new(RefCell::new(输出))));
            }
            "列表" => {
                let v = 实参.first().cloned().unwrap_or(值::新建列表(Vec::new()));
                let 项目 = match v {
                    值::列表(l) => l.borrow().clone(),
                    其他 => self.迭代为列表(&其他)?,
                };
                return Ok(值::新建列表(项目));
            }
            "元组" => {
                let v = 实参.first().cloned().unwrap_or(值::元组(Rc::new(Vec::new())));
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => self.迭代为列表(&其他)?,
                };
                return Ok(值::元组(Rc::new(项目)));
            }
            "字典" => {
                let mut d = 字典::新建();
                if let Some(v) = 实参.first() {
                    if let 值::字典(来源值) = v {
                        for (k, 值项) in 来源值.borrow().项() {
                            d.插入(k, 值项);
                        }
                    }
                }
                return Ok(值::新建字典(d));
            }
            "集合" => {
                let mut 集合值: Vec<值> = Vec::new();
                if let Some(v) = 实参.first() {
                    for 迭代项 in self.迭代为列表(v)? {
                        if !self.集合包含项(&集合值, &迭代项)? {
                            集合值.push(迭代项);
                        }
                    }
                }
                return Ok(值::新建集合(集合值));
            }
            "冻结集合" => {
                let mut 集合值: Vec<值> = Vec::new();
                if let Some(v) = 实参.first() {
                    for 迭代项 in self.迭代为列表(v)? {
                        if !self.集合包含项(&集合值, &迭代项)? {
                            集合值.push(迭代项);
                        }
                    }
                }
                return Ok(值::冻结集合(Rc::new(集合值)));
            }
            _ => {}
        }
        // 异常类型：直接带上消息与参数元组。
        if t.是异常 {
            let 参数集 = 值::元组(Rc::new(实参.clone()));
            let 消息值 = match 实参.len() {
                0 => 值::文本(Rc::from("")),
                1 => 实参[0].clone(),
                _ => {
                    let mut 片段 = Vec::new();
                    for a in &实参 {
                        片段.push(self.表示(a)?);
                    }
                    值::文本(Rc::from(format!("({})", 片段.join(", ")).as_str()))
                }
            };
            let mut 字典 = HashMap::new();
            字典.insert("__消息__".to_string(), 消息值);
            字典.insert("实参".to_string(), 参数集);
            // 异常组：`异常组("消息", [子异常, ...])` 的第二个参数就是子异常列表。
            // CPython 里这是 `ExceptionGroup.__new__` 的语义，这里按形状识别。
            if 实参.len() == 2 && t.名称.borrow().as_str() == "异常组" {
                if let Some(项目) = match &实参[1] {
                    值::列表(l) => Some(l.borrow().clone()),
                    值::元组(ts) => Some(ts.as_ref().clone()),
                    _ => None,
                } {
                    // CPython：`ExceptionGroup("x", [])` 直接报错，要求非空序列。
                    if 项目.is_empty() {
                        return Err(self.构造运行时错误(
                            "ValueError",
                            "second argument (异常项) must be a non-empty sequence",
                        ));
                    }
                    字典.insert("异常".to_string(), 值::新建列表(项目));
                    // CPython 的 `ExceptionGroup.message` 是原始消息文本。
                    if let Some(值::文本(_)) = 字典.get("__消息__") {
                        字典.insert("消息".to_string(), 实参[0].clone());
                    }
                }
            }
            return Ok(值::新建实例(实例 {
                所属类: t.clone(),
                字典字段: RefCell::new(字典),
                载荷: RefCell::new(None),
            }));
        }
        // 元类实例化：`类型("名", (基类,), 命名空间)` 或用户元类被调用。
        // 这里既创建类，又跑元类的 `__初始化__`。
        if self.是元类(t) {
            let 新文件值 = t.查特殊方法("__新建__", "__new__");
            let 值 = match 新文件值 {
                // 默认实现（`类型.__新建__`）直接由 VM 建类，才能拿到
                // 类关键字去调用 `__初始化子类__`。
                None => self.创建类值(t, &实参, &关键字实参)?,
                Some(f) if self.是默认类新建(&f) => {
                    self.创建类值(t, &实参, &关键字实参)?
                }
                Some(f) => {
                    let mut 全部 = vec![值::类型(t.clone())];
                    全部.extend(实参.iter().cloned());
                    let v = self.调用值(&f, 全部, 关键字实参.clone())?;
                    if !self.值是否实例(&v, t) {
                        return Ok(v);
                    }
                    v
                }
            };
            if let Some(initf) = t.查特殊方法("__初始化__", "__init__") {
                let mut 全部 = vec![值.clone()];
                全部.extend(实参);
                self.调用值(&initf, 全部, 关键字实参)?;
            }
            return Ok(值);
        }
        // 普通类：`__新建__` 走类自己的 MRO（`对象.__新建__` 提供默认实现），
        // 成功后调用类自己的 `__初始化__`。
        let 值 = match t.查特殊方法("__新建__", "__new__") {
            Some(f) => {
                let mut 全部 = vec![值::类型(t.clone())];
                全部.extend(实参.iter().cloned());
                let v = self.调用值(&f, 全部, 关键字实参.clone())?;
                if !self.值是否实例(&v, t) {
                    return Ok(v);
                }
                v
            }
            None => 值::新建实例(实例 {
                所属类: t.clone(),
                字典字段: RefCell::new(HashMap::new()),
                载荷: RefCell::new(None),
            }),
        };
        if let Some(initf) = t.查特殊方法("__初始化__", "__init__") {
            let mut 全部 = vec![值.clone()];
            全部.extend(实参);
            self.调用值(&initf, 全部, 关键字实参)?;
        }
        Ok(值)
    }

    /// `t` 是不是元类（`类型` 或它的子类）。
    fn 是元类(&self, t: &Rc<crate::类型对象::类型对象>) -> bool {
        if Rc::ptr_eq(t, &self.内建类型表.类型类型) {
            return true;
        }
        let 类型标记 = &self.内建类型表.类型类型;
        t.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, 类型标记))
    }

    /// 找到的 `__新建__` 是不是 `类型.__新建__` 这个默认实现。
    fn 是默认类新建(&self, v: &值) -> bool {
        let 类型标记 = &self.内建类型表.类型类型;
        match (v, 类型标记.字典字段.borrow().get("__新建__")) {
            (值::内建(a), Some(值::内建(b))) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// `v` 是不是类型 `t` 的实例——包含「类对象是元类实例」这一层。
    fn 值是否实例(&self, v: &值, t: &Rc<crate::类型对象::类型对象>) -> bool {
        match v {
            值::类型(tt) => {
                let 元信息 = tt
                    .元类
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.内建类型表.类型类型.clone());
                let 命中 = 元信息.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                命中
            }
            其他 => {
                let 其他值 = self.类型(其他);
                let 命中 = 其他值.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                命中
            }
        }
    }

    /// 造一个类对象：解析参数、建类型、跑 `__设置名称__` 与 `__初始化子类__`。
    ///
    /// `args` 为 `[名字, 基类元组, 命名空间]`。类关键字（`元类=` 与
    /// `__初始化子类__` 的额外参数）从参数里传进来，`元类` 本身由调用方剔除。
    pub fn 创建类值(
        &mut self,
        元信息: &Rc<crate::类型对象::类型对象>,
        实参: &[值],
        关键字实参: &[(String, 值)],
    ) -> Result<值, 运行时错误> {
        if 实参.len() != 3 {
            return Err(self.构造运行时错误(
                "TypeError",
                format!(
                    "建类需要 3 个参数：名字、基类、命名空间，实际给了 {} 个",
                    实参.len()
                ),
            ));
        }
        let 类名值 = match &实参[0] {
            值::文本(s) => s.to_string(),
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("类名必须是文本，得到的是{}", 其他.类型名()),
                ))
            }
        };
        let mut 基础值类型集 = match &实参[1] {
            值::元组(项目) => {
                let mut 输出 = Vec::new();
                for 迭代项 in 项目.iter() {
                    match 迭代项 {
                        值::类型(t) => 输出.push(t.clone()),
                        其他 => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", 其他.类型名()),
                            ))
                        }
                    }
                }
                输出
            }
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("基类必须是元组，得到的是{}", 其他.类型名()),
                ))
            }
        };
        // 没有基类时隐式继承 `对象`，与 CPython 一致（`对象` 自己显式传空）。
        if 基础值类型集.is_empty() {
            基础值类型集.push(self.内建类型表.对象类型.clone());
        }
        // 命名空间：字典直接取；自定义映射用类体执行时记录下来的有序表。
        let (mut 字典, entries) = match &实参[2] {
            值::字典(d) => {
                let mut map = HashMap::new();
                let mut entries = Vec::new();
                for (k, v) in d.borrow().项() {
                    if let 值::文本(s) = &k {
                        map.insert(s.to_string(), v.clone());
                        entries.push((s.to_string(), v.clone()));
                    }
                }
                (map, entries)
            }
            _ => (HashMap::new(), Vec::new()),
        };
        let entries = self.待定类项.take().unwrap_or(entries);
        // 自定义映射（`__准备__` 返回的实例）没法直接读出键值，用类体执行时
        // 记下的有序表补进类字典。
        for (k, v) in &entries {
            字典.insert(k.clone(), v.clone());
        }
        let 模块 = self
            .全局变量表
            .borrow()
            .get("__名称__")
            .cloned()
            .unwrap_or_else(|| 值::文本(Rc::from("内建")));
        字典.insert("__名称__".to_string(), 值::文本(Rc::from(类名值.as_str())));
        字典.insert("__限定名__".to_string(), 值::文本(Rc::from(类名值.as_str())));
        字典.entry("__模块__".to_string()).or_insert(模块);
        let t = crate::类型对象::新建类型(
            &类名值,
            &基础值类型集,
            字典,
            crate::类型对象::类型种类::对象,
            true,
        )?;
        *t.元类.borrow_mut() = Some(元信息.clone());
        // 1) `__设置名称__`：按类体里名字出现的顺序，对描述符挨个调用。
        for (名称, 值) in &entries {
            let 值类型 = self.类型(值);
            if let Some(setter) = 值类型.查特殊方法("__设置名称__", "__set_name__") {
                self.调用值(
                    &setter,
                    vec![
                        值.clone(),
                        值::类型(t.clone()),
                        值::文本(Rc::from(名称.as_str())),
                    ],
                    vec![],
                )?;
            }
        }
        // 2) `__初始化子类__`：沿 MRO 找最近的一个实现，只调一次。
        let mut 子串钩子 = None;
        for 基准 in t.方法解析顺序.borrow().iter().skip(1) {
            if let Some(f) = 基准.查特殊方法("__初始化子类__", "__init_subclass__") {
                子串钩子 = Some(f);
                break;
            }
        }
        if let Some(f) = 子串钩子 {
            let 全部 = vec![值::类型(t.clone())];
            let 关键字对组集: Vec<(String, 值)> = 关键字实参
                .iter()
                .filter(|(k, _)| k != "元类" && k != "元类")
                .cloned()
                .collect();
            self.调用值(&f, 全部, 关键字对组集)?;
        }
        Ok(值::类型(t))
    }

    /// 执行类体，把名字写进 `ns`（`__准备__` 返回的映射或新字典），
    /// 返回 `(命名空间, 按执行顺序记录的名字表格)`。
    fn 执行类体(
        &mut self,
        代码值: &Rc<代码对象>,
        命名空间: 值,
    ) -> Result<(值, Vec<(String, 值)>), 运行时错误> {
        let 全局表 = self
            .帧列表
            .last()
            .map(|f| f.全局变量表.clone())
            .unwrap_or_else(|| self.全局变量表.clone());
        let mut 帧 = 帧::新建(代码值.clone(), 全局表, Vec::new());
        帧.类命名空间 = Some(命名空间.clone());
        let 基准 = self.帧列表.len();
        self.帧列表.push(帧);
        let 保留值之前值 = self.保留已完成;
        self.保留已完成 = true;
        let r = self.运行(基准);
        self.保留已完成 = 保留值之前值;
        self.帧列表.truncate(基准);
        r?;
        // `run` 会把结束的帧放进 `已完成`。
        let 已完成 = self.已完成.take();
        let entries = match 已完成 {
            Some(f) => f.类项,
            None => Vec::new(),
        };
        // 命名空间可能被 `__准备__` 换成了别的映射，直接用帧里记的那个。
        Ok((命名空间, entries))
    }

    // —— 异常辅助 ——

    /// 把异常值转成运行时错误。
    fn 异常值转错误(&mut self, v: &值) -> Result<运行时错误, 运行时错误> {
        match v {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                let 异常类型 = self.异常项.英文名(&t.名称.borrow());
                let 消息值 = 实例
                    .borrow()
                    .字典字段
                    .borrow()
                    .get("__消息__")
                    .map(|m| self.转文本(m).unwrap_or_default())
                    .unwrap_or_default();
                let mut e = 运行时错误::新建(&异常类型, 消息值);
                e.载荷 = Some(v.clone());
                // 异常链与回溯对象：从实例的 `__原因__`/`__上下文__`/`__回溯__` 转成 Rust 结构。
                let (原因, context, suppress, 回溯值) = {
                    let i = 实例.borrow();
                    let d = i.字典字段.borrow();
                    (
                        d.get("__原因__").cloned(),
                        d.get("__上下文__").cloned(),
                        matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
                        d.get("__回溯__").cloned(),
                    )
                };
                e.抑制上下文 = suppress;
                let 回溯值条目集 = self.项目列表(回溯值.as_ref());
                if !回溯值条目集.is_empty() {
                    e.回溯 = 回溯值条目集;
                }
                if let Some(c) = 原因 {
                    if !matches!(c, 值::空) {
                        e.原因 = Some(Box::new(self.实例失败(&c, 0)));
                    }
                }
                if let Some(c) = context {
                    if !matches!(c, 值::空) {
                        e.上下文 = Some(Box::new(self.实例失败(&c, 0)));
                    }
                }
                Ok(e)
            }
            值::类型(t) => {
                let 名称 = t.名称.borrow().clone();
                let mut e = self.构造运行时错误(&名称, "");
                e.载荷 = Some(v.clone());
                Ok(e)
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("抛出异常时必须给出异常类或实例，得到的是{}", 其他.类型名()),
            )),
        }
    }

    /// 把异常实例转成 `运行时错误`（含原因/上下文/回溯），递归深度设上限。
    fn 实例失败(&mut self, v: &值, 深度值: usize) -> 运行时错误 {
        if 深度值 > 32 {
            return 运行时错误::新建("RecursionError", "异常链过深");
        }
        let 值::实例(实例) = v else {
            return 运行时错误::新建("Exception", self.转文本(v).unwrap_or_default());
        };
        let t = 实例.borrow().所属类.clone();
        let 名称 = t.名称.borrow().clone();
        let 消息值 = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            d.get("__消息__").cloned()
        }
        .map(|m| self.转文本(&m).unwrap_or_default())
        .unwrap_or_default();
        let mut e = 运行时错误::新建(&名称, 消息值);
        e.载荷 = Some(v.clone());
        let (原因, context, suppress, 回溯值) = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
                d.get("__回溯__").cloned(),
            )
        };
        e.抑制上下文 = suppress;
        e.回溯 = self.项目列表(回溯值.as_ref());
        if let Some(c) = 原因 {
            if !matches!(c, 值::空) {
                e.原因 = Some(Box::new(self.实例失败(&c, 深度值 + 1)));
            }
        }
        if let Some(c) = context {
            if !matches!(c, 值::空) {
                e.上下文 = Some(Box::new(self.实例失败(&c, 深度值 + 1)));
            }
        }
        e
    }

    /// 把实例上已有的 `__原因__`/`__上下文__` 同步进 `运行时错误`（抛出时补挂后调用）。
    fn 从实例同步链(&mut self, 错误值: &mut 运行时错误, 异常: &值) {
        let 值::实例(i) = 异常 else {
            return;
        };
        let (原因, context, suppress) = {
            let 实例 = i.borrow();
            let d = 实例.字典字段.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
            )
        };
        if 错误值.原因.is_none() {
            if let Some(c) = 原因 {
                if !matches!(c, 值::空) {
                    错误值.原因 = Some(Box::new(self.实例失败(&c, 0)));
                }
            }
        }
        if 错误值.上下文.is_none() {
            if let Some(c) = context {
                if !matches!(c, 值::空) {
                    错误值.上下文 = Some(Box::new(self.实例失败(&c, 0)));
                }
            }
        }
        错误值.抑制上下文 = 错误值.抑制上下文 || suppress;
    }

    /// 把 `__回溯__` 实例链转成帧列表（最内层在前）。
    fn 项目列表(&self, 回溯值: Option<&值>) -> Vec<回溯项> {
        let mut 输出 = Vec::new();
        let mut 当前 = 回溯值.cloned();
        let mut 深度值 = 0;
        while let Some(值::实例(i)) = 当前 {
            if 深度值 > 64 {
                break;
            }
            let (文件2, 行号, 函数, next) = {
                let 实例 = i.borrow();
                let d = 实例.字典字段.borrow();
                (
                    d.get("文件名").cloned(),
                    d.get("行号").cloned(),
                    d.get("函数名").cloned(),
                    d.get("下一层").cloned(),
                )
            };
            let 文件集合值: Rc<str> = match 文件2 {
                Some(值::文本(s)) => s,
                _ => Rc::from("<未知>"),
            };
            let 行值数量 = match 行号 {
                Some(值::整数(n)) => n.max(0) as u32,
                _ => 0,
            };
            let 函数值集合值: Rc<str> = match 函数 {
                Some(值::文本(s)) => s,
                _ => Rc::from("?"),
            };
            输出.push(回溯项 { 文件: 文件集合值, 行: 行值数量, 函数值: 函数值集合值 });
            当前 = next;
            深度值 += 1;
        }
        输出
    }

    /// 给异常实例挂上隐式上下文（`__上下文__`）：正在处理别的异常时又抛出新的，
    /// CPython 会记住前一个。显式的 `从` 原因由 `抛出源于` 另写入 `__原因__`。
    fn 附加隐式上下文(&mut self, 错误值: &mut 运行时错误) {
        let 牺牲值 = match 错误值.载荷.as_ref() {
            Some(v @ 值::实例(_)) => v.clone(),
            _ => return,
        };
        let 当前 = match self.帧列表.last().and_then(|f| f.已处理异常.last()) {
            Some(v @ 值::实例(_)) => v.clone(),
            _ => return,
        };
        let 相同值 = match (&牺牲值, &当前) {
            (值::实例(a), 值::实例(b)) => Rc::ptr_eq(a, b),
            _ => false,
        };
        if 相同值 {
            return;
        }
        if let 值::实例(i) = &牺牲值 {
            let 实例 = i.borrow();
            let mut d = 实例.字典字段.borrow_mut();
            if !d.contains_key("__上下文__") && !d.contains_key("__context__") {
                d.insert("__上下文__".to_string(), 当前.clone());
                d.insert("__context__".to_string(), 当前);
            }
        }
    }

    /// 异常实例是否匹配给定的类型。
    fn 异常匹配(&mut self, 异常: &值, 类型: &值) -> Result<bool, 运行时错误> {
        match 类型 {
            值::类型(t) => {
                if let 值::实例(i) = 异常 {
                    let 类 = i.borrow().所属类.clone();
                    for m in 类.方法解析顺序.borrow().iter() {
                        if Rc::ptr_eq(m, t) {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            值::元组(项目) => {
                for 迭代项 in 项目.iter() {
                    if self.异常匹配(异常, 迭代项)? {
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
    pub fn 转文本(&mut self, v: &值) -> Result<String, 运行时错误> {
        match v {
            值::文本(s) => Ok(s.to_string()),
            值::分数(数值实参, 分母) => Ok(if *分母 == 1 {
                数值实参.to_string()
            } else {
                format!("{}/{}", 数值实参, 分母)
            }),
            值::十进制(v, s) => Ok(十进制转文本(*v, *s)),
            值::字节串(b) => Ok(字节串表示(b)),
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                let 名称 = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", 名称, 片段.join(", ")))
            }
            值::字节数组(b) => Ok(字节数组表示(&b.borrow())),
            _ => {
                if let 值::实例(i) = v {
                    let t = i.borrow().所属类.clone();
                    if t.是异常 {
                        let 消息 = self.异常消息(v)?;
                        return self.转文本(&消息);
                    }
                    if let Some(f) = t.查特殊方法("__字符串__", "__str__") {
                        let r = self.调用值(&f, vec![v.clone()], vec![])?;
                        return self.转文本(&r);
                    }
                    if let Some(f) = t.查特殊方法("__表示__", "__repr__") {
                        let r = self.调用值(&f, vec![v.clone()], vec![])?;
                        return self.转文本(&r);
                    }
                }
                Ok(self.表示(v)?)
            }
        }
    }

    /// 异常实例携带的消息文本。
    pub fn 异常消息(&mut self, v: &值) -> Result<值, 运行时错误> {
        if let 值::实例(i) = v {
            let 已存储 = i.borrow().字典字段.borrow().get("__消息__").cloned();
            if let Some(m) = 已存储 {
                return Ok(m);
            }
        }
        Ok(值::文本(Rc::from("")))
    }

    /// 类型的中文显示名（异常类型按其中文名显示）。
    pub fn 显示类型名(&self, t: &Rc<crate::类型对象::类型对象>) -> String {
        let 英文值 = t.名称.borrow().clone();
        if t.是异常 {
            if let Some(中文值2) = crate::语法规范::异常中文名(&英文值) {
                return 中文值2.to_string();
            }
        }
        英文值
    }

    /// `repr(x)` 的结果。
    pub fn 表示(&mut self, v: &值) -> Result<String, 运行时错误> {
        match v {
            值::未来(f) => Ok(if f.borrow().是待定() {
                "<未来（等待中）>".to_string()
            } else {
                "<未来（已完成）>".to_string()
            }),
            值::空 => Ok("空".into()),
            值::未实现 => Ok("未实现".into()),
            值::布尔(b) => Ok(if *b { "真".into() } else { "假".into() }),
            值::整数(i) => Ok(i.to_string()),
            值::大整数(b) => Ok(b.到文本()),
            值::浮点(f) => Ok(浮点表示(*f)),
            值::复数(正则值, 导入值) => Ok(复数表示(*正则值, *导入值)),
            值::分数(数值实参, 分母) => Ok(分数表示(*数值实参, *分母)),
            值::十进制(v, s) => Ok(format!("十进制('{}')", 十进制转文本(*v, *s))),
            值::内存视图(m) => Ok(format!(
                "<内存视图 格式={} 长度={} 偏移={}>",
                m.格式,
                m.长度(),
                m.偏移
            )),

              值::部分(p) => {
                  let 目标2 = self.表示(&p.函数值)?;
                  let mut 片段 = Vec::new();
                  for a in p.实参.iter() {
                      片段.push(self.表示(a)?);
                  }
                  Ok(format!("部分({}, [{}])", 目标2, 片段.join(", ")))
              }            值::文本(s) => Ok(文本表示(s)),
            值::字节串(b) => Ok(字节串表示(b)),
            值::字节数组(b) => Ok(字节数组表示(&b.borrow())),
            值::列表(l) => {
                let 项目 = l.borrow().clone();
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                Ok(format!("[{}]", 片段.join(", ")))
            }
            值::元组(t) => {
                let mut 片段 = Vec::new();
                for 迭代项 in t.iter() {
                    片段.push(self.表示(迭代项)?);
                }
                // CPython 的单元素元组带尾逗号：`(1,)`。
                if 片段.len() == 1 {
                    Ok(format!("({},)", 片段[0]))
                } else {
                    Ok(format!("({})", 片段.join(", ")))
                }
            }
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    return Ok(format!("范围({}, {}, {})", 当前值, 结束, step));
                }
                drop(借用值);
                Ok(format!("<迭代器>"))
            }
            值::字典(d) => {
                let 项目 = d.borrow().项();
                let mut 片段 = Vec::new();
                for (k, 值项) in 项目 {
                    // 文本键用双引号（CPython 用单引号，这是刻意的显示差异）。
                    let 键集 = match &k {
                        值::文本(t) => format!("\"{}\"", t),
                        其他 => self.表示(其他)?,
                    };
                    片段.push(format!("{}: {}", 键集, self.表示(&值项)?));
                }
                Ok(format!("{{{}}}", 片段.join(", ")))
            }
            值::集合(s) => {
                let 项目 = s.borrow().转向量();
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                Ok(format!("{{{}}}", 片段.join(", ")))
            }
            值::冻结集合(s) => {
                let mut 片段 = Vec::new();
                for 迭代项 in s.iter() {
                    片段.push(self.表示(迭代项)?);
                }
                if 片段.is_empty() {
                    Ok("冻结集合()".into())
                } else {
                    Ok(format!("冻结集合({{{}}})", 片段.join(", ")))
                }
            }
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__表示__", "__repr__") {
                    let r = self.调用值(&f, vec![v.clone()], vec![])?;
                    return self.转文本(&r);
                }
                if t.是异常 {
                    let 中文值2 = crate::语法规范::异常中文名(&t.名称.borrow())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| t.名称.borrow().clone());
                    let 消息 = self.异常消息(v)?;
                    let 已显示 = self.转文本(&消息)?;
                    return Ok(if 已显示.is_empty() {
                        format!("{}()", 中文值2)
                    } else {
                        format!("{}({})", 中文值2, self.表示(&消息)?)
                    });
                }
                Ok(format!("<{} 对象>", self.显示类型名(&t)))
            }
            值::类型(t) => Ok(format!("<类型 {}>", self.显示类型名(&t))),
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                let 名称 = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", 名称, 片段.join(", ")))
            }
            值::函数(f) => Ok(format!("<函数 {}>", f.名称)),
            值::内建(f) => Ok(format!("<内建函数 {}>", f.名称)),
            值::扩展函数(f) => Ok(format!("<扩展函数 {}>", f.中文名)),
            值::绑定方法(_) => Ok("<绑定方法>".into()),
            值::模块(m) => Ok(format!("<模块 {}>", m.borrow().名称)),
            值::生成器(g) => {
                let b = g.borrow();
                if b.已完成 {
                    Ok(format!("<生成器 {}（已结束）>", b.名称))
                } else if b.帧.is_some() {
                    Ok(format!("<生成器 {}（运行中）>", b.名称))
                } else {
                    Ok(format!("<生成器 {}>", b.名称))
                }
            }
            值::切片 { 下界, 上界, step } => Ok(Self::切片显示(下界, 上界, step)),
        }
    }

    // —— 模块 ——

    /// 导入模块。
    /// 导入模块（`导入 X`）。
    ///
    /// 与 CPython 一致的三条行为：
    /// 1. **先登记再生效**：模块对象在跑它的模块体之前就进了 `模块表`，
    ///    于是循环导入拿到的是「跑到一半的模块」，而不是无限递归。
    /// 2. **导入子模块会先导入父包**，并把子模块挂成父包的属性。
    /// 3. 模块自己的命名空间里放 `__名称__` / `__文件__` / `__包名__`。
    pub fn 导入模块(&mut self, 名称: &str) -> Result<值, 运行时错误> {
        let 名称 = 名称.trim_end_matches('.').to_string();
        if 名称.is_empty() {
            return Err(self.构造运行时错误("ImportError", "导入的模块名是空的"));
        }
        if let Some(v) = self.模块表.borrow().get(&名称) {
            return Ok(v.clone());
        }

        // 父包先就位（`导入 包.子` 之前，`包` 必须已经执行过）。
        let 父 = 拆分父类(&名称);
        if let Some((包值, _)) = &父 {
            if !包值.is_empty() && !self.模块表.borrow().contains_key(包值) {
                self.导入模块(包值)?;
            }
        }

        let (path, is_package) = match self.查找模块文件(&名称) {
            Some(p) => p,
            None => {
                return Err(self.构造运行时错误(
                    "ModuleNotFoundError",
                    format!(
                        "没有找到模块 “{}”{}（找过：{}）",
                        名称,
                        match crate::语法规范::模块中文提示(&名称) {
                            Some(中文值2) => format!("（中文名是 “{}”）", 中文值2),
                            None => String::new(),
                        },
                        self.脚本目录
                            .iter()
                            .map(|d| d.display().to_string())
                            .collect::<Vec<_>>()
                            .join("；")
                    ),
                ))
            }
        };
        let 来源值 = std::fs::read_to_string(&path).map_err(|e| {
            self.构造运行时错误(
                "ImportError",
                format!("无法读取模块 “{}”（{}）：{}", 名称, path.display(), e),
            )
        })?;
        let 来源值 = 来源值.strip_prefix('\u{feff}').unwrap_or(&来源值).to_string();
        let 已显示 = path.display().to_string();
        let 模块值语法树 = crate::解析器::解析_源码(&来源值, &已显示).map_err(|e| {
            self.构造运行时错误("SyntaxError", format!("模块 “{}” 有语法错误：{}", 名称, e))
        })?;
        let 表 = crate::符号表::构建(&模块值语法树);
        let 代码值 = crate::编译器::编译器对象::新建(表, &已显示)
            .编译源码(&模块值语法树)
            .map_err(|e| {
                self.构造运行时错误("SyntaxError", format!("模块 “{}” 编译失败：{}", 名称, e))
            })?;

        // 先登记空壳，跑完再填内容。
        let 模块 = 模块对象 {
            名称: 名称.clone(),
            字典字段: RefCell::new(HashMap::new()),
        };
        let 值 = 值::模块(Rc::new(RefCell::new(模块)));
        self.模块表.borrow_mut().insert(名称.clone(), 值.clone());
        self.是包.insert(名称.clone(), is_package);

        // 在**独立的全局命名空间**里执行模块体。
        let 模块值全局表: Rc<RefCell<HashMap<String, 值>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let 包 = match &父 {
            Some((包值, _)) if is_package => 名称.clone(),
            _ => 父.clone().map(|(p, _)| p).unwrap_or_default(),
        };
        {
            let mut g = 模块值全局表.borrow_mut();
            g.insert("__名称__".to_string(), 值::文本(Rc::from(名称.as_str())));
            g.insert("__文件__".to_string(), 值::文本(Rc::from(已显示.as_str())));
            g.insert("__包名__".to_string(), 值::文本(Rc::from(包.as_str())));
        }
        let 已保存值 = std::mem::replace(&mut self.全局变量表, 模块值全局表.clone());
        self.导入栈.push(名称.clone());
        let 结果值2 = self.运行代码(代码值);
        self.导入栈.pop();
        self.全局变量表 = 已保存值;

        // 无论成败，都把已经跑出来的名字收进模块字典（循环导入能看到部分内容）。
        if let 值::模块(mm) = &值 {
            let map: HashMap<String, 值> = 模块值全局表.borrow().clone();
            *mm.borrow().字典字段.borrow_mut() = map;
        }
        // 挂成父包的属性。
        if let Some((包值, 子项)) = &父 {
            if let Some(值::模块(p)) = self.模块表.borrow().get(包值).cloned() {
                p.borrow()
                    .字典字段
                    .borrow_mut()
                    .insert(子项.clone(), 值.clone());
            }
        }
        结果值2?;
        Ok(值)
    }

    /// 执行一个用源语言写的内建模块，并把结果登记成模块对象。
    ///
    /// 与 [`虚拟机::导入模块`] 的区别：源码已经嵌在可执行文件里（`include_str!`），
    /// 不落磁盘；模块在独立的全局命名空间里执行，执行完把名字收进模块字典。
    pub fn 安装源模块(&mut self, 名称: &str, 来源值: &str) -> Result<(), 运行时错误> {
        let 已显示 = format!("<内置模块 {}>", 名称);
        let 语法树2 = crate::解析器::解析_源码(来源值, &已显示).map_err(|e| {
            self.构造运行时错误("SyntaxError", format!("内置模块 “{}” 有语法错误：{}", 名称, e))
        })?;
        let 表 = crate::符号表::构建(&语法树2);
        let 代码值 = crate::编译器::编译器对象::新建(表, &已显示)
            .编译源码(&语法树2)
            .map_err(|e| {
                self.构造运行时错误(
                    "SyntaxError",
                    format!("内置模块 “{}” 编译失败：{}", 名称, e),
                )
            })?;

        let 模块值全局表: Rc<RefCell<HashMap<String, 值>>> =
            Rc::new(RefCell::new(HashMap::new()));
        {
            let mut g = 模块值全局表.borrow_mut();
            g.insert("__名称__".to_string(), 值::文本(Rc::from(名称)));
            g.insert("__文件__".to_string(), 值::文本(Rc::from(已显示.as_str())));
            g.insert("__包名__".to_string(), 值::文本(Rc::from("")));
        }
        let 已保存值 = std::mem::replace(&mut self.全局变量表, 模块值全局表.clone());
        let 结果值2 = self.运行代码(代码值);
        self.全局变量表 = 已保存值;

        let map: HashMap<String, 值> = 模块值全局表.borrow().clone();
        let 模块 = 模块对象 {
            名称: 名称.to_string(),
            字典字段: RefCell::new(map),
        };
        self.模块表
            .borrow_mut()
            .insert(名称.to_string(), 值::模块(Rc::new(RefCell::new(模块))));
        结果值2.map(|_| ())
    }

    /// 调用 `异常组` 模块里的一个函数（`剥`/`拆开`/`成组`/`重抛`）。
    ///
    /// `捕获*` 的拆分逻辑用源语言写在 `src/异常组.y` 里，启动时执行成
    /// 模块对象；虚拟机按名字取函数调用，避免在 Rust 侧重复实现一遍。
    fn 异常组调用(&mut self, 名称: &str, 实参: Vec<值>) -> Result<值, 运行时错误> {
        let 模块 = self.模块表.borrow().get("异常组").cloned();
        let 函数 = match 模块 {
            Some(值::模块(m)) => m.borrow().字典字段.borrow().get(名称).cloned(),
            _ => None,
        };
        match 函数 {
            Some(f) => self.调用值(&f, 实参, vec![]),
            None => Err(self.构造运行时错误(
                "SystemError",
                format!("异常组模块缺少 “{}”", 名称),
            )),
        }
    }

    /// 把 `level` 个点的相对导入换算成绝对模块名。
    ///
    /// `level` 为 0 是绝对导入，原样返回；大于 0 时从当前模块所在的包开始上溯。
    pub fn 解析导入名(
        &self,
        模块: &str,
        层级值: usize,
    ) -> Result<String, 运行时错误> {
        if 层级值 == 0 {
            return Ok(模块.to_string());
        }
        let mut 基准 = self.当前包().unwrap_or_default();
        let mut 已回溯 = 1;
        while 已回溯 < 层级值 {
            基准 = match 基准.rfind('.') {
                Some(i) => 基准[..i].to_string(),
                None => String::new(),
            };
            已回溯 += 1;
        }
        if 基准.is_empty() {
            return Err(运行时错误::新建(
                "ImportError",
                format!(
                    "相对导入（{} 个点）超出了顶层包：最多只能上溯到顶层",
                    层级值
                ),
            ));
        }
        if 模块.is_empty() {
            Ok(基准)
        } else {
            Ok(format!("{}.{}", 基准, 模块))
        }
    }

    /// 当前模块所属的包名（用于相对导入）。主程序没有包，返回 `None`。
    fn 当前包(&self) -> Option<String> {
        let 当前 = self.导入栈.last()?;
        if self.是包.get(当前).copied().unwrap_or(false) {
            return Some(当前.clone());
        }
        match 当前.rfind('.') {
            Some(i) => Some(当前[..i].to_string()),
            None => None,
        }
    }

    /// `从 模块 导入 名字`：先当属性找，找不到再当子模块导入。
    pub fn 导入成员(
        &mut self,
        模块: &str,
        属性: &str,
    ) -> Result<值, 运行时错误> {
        let m = self.导入模块(模块)?;
        if let 值::模块(mm) = &m {
            if let Some(v) = mm.borrow().字典字段.borrow().get(属性).cloned() {
                return Ok(v);
            }
        }
        // 不是属性，那可能是子模块：`从 包 导入 子`。
        let 完整值 = if 模块.is_empty() {
            属性.to_string()
        } else {
            format!("{}.{}", 模块, 属性)
        };
        match self.导入模块(&完整值) {
            Ok(v) => Ok(v),
            Err(_) => Err(运行时错误::新建(
                "ImportError",
                format!(
                "模块 “{}” 既没有属性 “{}”，也不是它的子模块{}",
                模块,
                属性,
                crate::语法规范::提示后缀(属性)
            ),
            )),
        }
    }

    /// 在 `脚本目录` 里找 `<名字>.y` 或 `<名字>/__初始化__.y`（兼容旧名 `__init__.y`）。
    fn 查找模块文件(&self, 名称: &str) -> Option<(std::path::PathBuf, bool)> {
        let 相对值 = 名称.replace('.', "/");
        for 目录 in &self.脚本目录 {
            let 扁平集 = 目录.join(format!("{}.y", 相对值));
            if 扁平集.is_file() {
                return Some((扁平集, false));
            }
            let 包值 = 目录.join(&相对值).join("__初始化__.y");
            if 包值.is_file() {
                return Some((包值, true));
            }
            let 包值旧值 = 目录.join(&相对值).join("__init__.y");
            if 包值旧值.is_file() {
                return Some((包值旧值, true));
            }
        }
        None
    }

    /// 注册一个模块。
    pub fn 加模块(&mut self, 名称: &str, 字典: HashMap<String, 值>) {
        let m = 模块对象 {
            名称: 名称.to_string(),
            字典字段: RefCell::new(字典),
        };
        self.模块表
            .borrow_mut()
            .insert(名称.to_string(), 值::模块(Rc::new(RefCell::new(m))));
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 造_vm() -> 虚拟机 {
        虚拟机::新建().expect("建不出虚拟机")
    }

    #[test]
    fn 相对导入按点数上溯() {
        let mut 虚机 = 造_vm();
        虚机.导入栈.push("外.内.深".to_string());
        // 深.y 所在包是 外.内
        assert_eq!(虚机.解析导入名("", 1).unwrap(), "外.内");
        assert_eq!(虚机.解析导入名("兄弟", 1).unwrap(), "外.内.兄弟");
        assert_eq!(虚机.解析导入名("", 2).unwrap(), "外");
        assert_eq!(虚机.解析导入名("甲", 2).unwrap(), "外.甲");
        // 再上溯就越过顶层了
        assert!(虚机.解析导入名("", 3).is_err());
    }

    #[test]
    fn 包自身的基准是它自己() {
        let mut 虚机 = 造_vm();
        虚机.导入栈.push("外.内".to_string());
        虚机.是包.insert("外.内".to_string(), true);
        assert_eq!(虚机.解析导入名("子", 1).unwrap(), "外.内.子");
        assert_eq!(虚机.解析导入名("外.内", 0).unwrap(), "外.内");
    }

    #[test]
    fn 主程序没有包() {
        let mut 虚机 = 造_vm();
        虚机.导入栈.push("主程序".to_string());
        assert!(虚机.解析导入名("工具", 1).is_err());
        assert_eq!(虚机.解析导入名("工具", 0).unwrap(), "工具");
    }

    #[test]
    fn 拆分父包() {
        assert_eq!(拆分父类("包.子"), Some(("包".into(), "子".into())));
        assert_eq!(拆分父类("工具"), None);
        assert_eq!(
            拆分父类("外.内.深"),
            Some(("外.内".into(), "深".into()))
        );
    }
}

/// 把 `包.子` 拆成 `("包", "子")`；没有点的名字返回 `None`。
fn 拆分父类(名称: &str) -> Option<(String, String)> {
    名称.rfind('.').map(|i| {
        (名称[..i].to_string(), 名称[i + 1..].to_string())
    })
}

/// 二元运算的槽名。
fn 二元槽位(操作: 二元运算) -> (&'static str, &'static str) {
    use 二元运算::*;
    match 操作 {
        加 => ("__加法__", "__add__"),
        减 => ("__减法__", "__sub__"),
        乘 => ("__乘法__", "__mul__"),
        矩阵乘 => ("__矩阵乘法__", "__matmul__"),
        除 => ("__真除法__", "__truediv__"),
        整除 => ("__整除__", "__floordiv__"),
        取模 => ("__取模__", "__mod__"),
        幂 => ("__乘方__", "__pow__"),
        左移 => ("__左移__", "__lshift__"),
        右移 => ("__右移__", "__rshift__"),
        按位或 => ("__按位或__", "__or__"),
        按位异或 => ("__按位异或__", "__xor__"),
        按位与 => ("__按位与__", "__and__"),
    }
}

/// 二元运算的反向槽名。
fn 反射二元槽位(操作: 二元运算) -> Option<(&'static str, &'static str)> {
    use 二元运算::*;
    Some(match 操作 {
        加 => ("__反向加法__", "__radd__"),
        减 => ("__反向减法__", "__rsub__"),
        乘 => ("__反向乘法__", "__rmul__"),
        矩阵乘 => ("__反向矩阵乘法__", "__rmatmul__"),
        除 => ("__反向真除法__", "__rtruediv__"),
        整除 => ("__反向整除__", "__rfloordiv__"),
        取模 => ("__反向取模__", "__rmod__"),
        幂 => ("__反向乘方__", "__rpow__"),
        左移 => ("__反向左移__", "__rlshift__"),
        右移 => ("__反向右移__", "__rrshift__"),
        按位或 => ("__反向按位或__", "__ror__"),
        按位异或 => ("__反向按位异或__", "__rxor__"),
        按位与 => ("__反向按位与__", "__rand__"),
    })
}

/// Python 的整数除法语义：商**向下取整**（向负无穷），余数与除数同号。
///
/// 不能直接用 `div_euclid`/`rem_euclid` —— 那是欧几里得除法，
/// 余数恒非负，除数为负时与 Python 不一致（`7 // -2` 在 Python 里是 `-4`）。
/// 取任意精度整数形式；不是整数时返回零（内部使用，调用方已保证类型）。
fn 转大整数(v: &值) -> crate::大整数::大整数 {
    v.大整数值().unwrap_or_else(crate::大整数::大整数::零)
}

fn 整除取余(a: i64, b: i64) -> (i64, i64) {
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

/// 两个值的「小于」比较（`值` 没实现 `Ord`，只能手写）。
fn 值小于(a: &值, b: &值) -> bool {
    match (a.取数值(), b.取数值()) {
        (Some(x), Some(y)) => x.取浮点() < y.取浮点(),
        _ => match (a, b) {
            (值::文本(x), 值::文本(y)) => x.as_ref() < y.as_ref(),
            _ => false,
        },
    }
}

/// 身份比较（对应 CPython 的 `is`）。
pub fn 值同一(a: &值, b: &值) -> bool {
    match (a, b) {
        (值::空, 值::空) => true,
        (值::未实现, 值::未实现) => true,
        (值::布尔(x), 值::布尔(y)) => x == y,
        (值::整数(x), 值::整数(y)) => x == y,
        (值::浮点(x), 值::浮点(y)) => x == y,
        (值::文本(x), 值::文本(y)) => Rc::ptr_eq(x, y),
        (值::字节串(x), 值::字节串(y)) => Rc::ptr_eq(x, y),
        (值::列表(x), 值::列表(y)) => Rc::ptr_eq(x, y),
        (值::元组(x), 值::元组(y)) => Rc::ptr_eq(x, y),
        (值::字典(x), 值::字典(y)) => Rc::ptr_eq(x, y),
        (值::集合(x), 值::集合(y)) => Rc::ptr_eq(x, y),
        (值::实例(x), 值::实例(y)) => Rc::ptr_eq(x, y),
        (值::类型(x), 值::类型(y)) => Rc::ptr_eq(x, y),
        (值::函数(x), 值::函数(y)) => Rc::ptr_eq(x, y),
        (值::内建(x), 值::内建(y)) => Rc::ptr_eq(x, y),
        (值::绑定方法(x), 值::绑定方法(y)) => Rc::ptr_eq(x, y),
        (值::模块(x), 值::模块(y)) => Rc::ptr_eq(x, y),
        (值::迭代器(x), 值::迭代器(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// 自由函数形式的调用（供 `types.rs` 的描述符协议使用）。
///
/// 只在**没有虚拟机上下文**时可用；需要回调用户代码的场景请用
/// `虚拟机::call_value`。
pub fn 调用可调用(
    被调对象: &值,
    实参: Vec<值>,
    关键字实参: Vec<(String, 值)>,
) -> Result<值, 运行时错误> {
    match 被调对象 {
        值::内建(b) => {
            let 函数 = b.函数值;
            let mut 虚机 = 虚拟机::新建()?;
            函数(&mut 虚机, 实参)
        }
        值::函数(f) => {
            let mut 虚机 = 虚拟机::新建()?;
            虚机.调用函数(f, 实参, 关键字实参)
        }
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("{} 不是可调用对象", 其他.类型名()),
        )),
    }
}

/// 把一帧里所有可能持有堆对象的地方收集成根。
impl crate::虚拟机::生成器对象 {
    /// 把这个（挂起的）生成器帧里持有的值都倒出来，供垃圾回收器追踪可达性。
    ///
    /// 挂起的生成器帧不在 `虚拟机.frames` 里 —— 它被搬进了生成器对象，
    /// 所以必须从生成器这边补上，否则帧里的局部变量会被当成垃圾清掉。
    pub fn 回溯子项(&self, 输出: &mut Vec<值>) {
        if let Some(f) = self.帧.as_ref() {
            输出.extend(f.栈.iter().cloned());
            输出.extend(f.局部.iter().cloned());
            for c in f.单元.iter() {
                输出.push(c.borrow().clone());
            }
            for h in f.处理器.iter() {
                if let Some(d) = h.数据.as_ref() {
                    输出.push(d.clone());
                }
            }
        }
        if let Some(v) = self.返回值.as_ref() {
            输出.push(v.clone());
        }
    }
}

fn 压帧根(f: &帧, 输出: &mut Vec<值>) {
    输出.extend(f.栈.iter().cloned());
    输出.extend(f.局部.iter().cloned());
    for c in f.单元.iter() {
        输出.push(c.borrow().clone());
    }
    for h in f.处理器.iter() {
        if let Some(d) = h.数据.as_ref() {
            输出.push(d.clone());
        }
    }
}

/// 收集一个类型（沿 MRO）声明的 `__槽__`；没有任何类型声明过就返回 `None`。
fn 取槽位表(t: &Rc<crate::类型对象::类型对象>) -> Option<Vec<String>> {
    let mut 输出: Vec<String> = Vec::new();
    let mut 已找到 = false;
    for 类型值 in t.方法解析顺序.borrow().iter() {
        let v = 类型值.字典字段.borrow().get("__槽__").cloned().or_else(|| 类型值.字典字段.borrow().get("__槽位__").cloned());
        if let Some(v) = v {
            已找到 = true;
            match v {
                值::文本(s) => {
                    for 片段值 in s.split(|c| c == ',' || c == ' ') {
                        if !片段值.is_empty() {
                            输出.push(片段值.to_string());
                        }
                    }
                }
                值::列表(l) => {
                    for 迭代项 in l.borrow().iter() {
                        if let 值::文本(s) = 迭代项 {
                            输出.push(s.to_string());
                        }
                    }
                }
                值::元组(l) => {
                    for 迭代项 in l.iter() {
                        if let 值::文本(s) = 迭代项 {
                            输出.push(s.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if 已找到 { Some(输出) } else { None }
}

/// `浮点值` 的显示形式（与 CPython 一致：整数值带 `.0`，无穷/NaN 用
/// `inf`/`nan`）。
fn 浮点表示(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    // CPython 的 repr 规则：绝对值 >= 1e16 或 < 1e-4（且非零）时用科学计数法。
    // 尾数用最短往返表示（Rust 的 `to_string`/`{:e}` 都是最短往返）。
    let 绝对值 = f.abs();
    if f != 0.0 && (绝对值 >= 1e16 || 绝对值 < 1e-4) {
        let 原始 = format!("{:e}", f); // 形如 "1e20"、"1.5e-7"
        if let Some((尾数, 指数)) = 原始.split_once('e') {
            let 指数值: i32 = 指数.parse().unwrap_or(0);
            return format!(
                "{}e{}{:02}",
                尾数,
                if 指数值 < 0 { '-' } else { '+' },
                指数值.abs()
            );
        }
        return 原始;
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
fn 引号文本(s: &str, 引号: char) -> String {
    let mut 输出 = String::with_capacity(s.len() + 2);
    输出.push(引号);
    for c in s.chars() {
        match c {
            '\\' => 输出.push_str("\\\\"),
            '\n' => 输出.push_str("\\n"),
            '\r' => 输出.push_str("\\r"),
            '\t' => 输出.push_str("\\t"),
            c if c == 引号 => {
                输出.push('\\');
                输出.push(c);
            }
            c => 输出.push(c),
        }
    }
    输出.push(引号);
    输出
}

/// 文本值的显示形式（`repr`）：按上面的规则选定界符。
fn 文本表示(s: &str) -> String {
    let 引号 = if s.contains('"') && !s.contains('\'') {
        '\''
    } else {
        '"'
    };
    引号文本(s, 引号)
}

/// `bytearray(b'...')` 的显示形式（字节里的可打印字符原样，其余用 `\xNN`）。
fn 字节数组表示(bytes: &[u8]) -> String {
    let mut 输出 = String::from("bytearray(");
    输出.push_str(&字节串表示(bytes));
    输出.push(')');
    输出
}

/// `b'...'` 的显示形式（定界符规则与文本一致）。
fn 字节串表示(bytes: &[u8]) -> String {
    // 字节串里若含双引号字节（0x22）而无单引号字节（0x27），用单引号。
    let 已有值双引号 = bytes.contains(&0x22);
    let 已有值单引号 = bytes.contains(&0x27);
    let 引号 = if 已有值双引号 && !已有值单引号 { b'\'' } else { b'"' };
    let mut 输出 = String::from("b");
    输出.push(引号 as char);
    for &b in bytes {
        match b {
            b'\\' => 输出.push_str("\\\\"),
            b'\n' => 输出.push_str("\\n"),
            b'\r' => 输出.push_str("\\r"),
            b'\t' => 输出.push_str("\\t"),
            b if b == 引号 => {
                输出.push('\\');
                输出.push(b as char);
            }
            32..=126 => 输出.push(b as char),
            _ => 输出.push_str(&format!("\\x{:02x}", b)),
        }
    }
    输出.push(引号 as char);
    输出
}

/// 取复数的 `(实部, 虚部)`；整数/浮点/布尔/大整数按虚部为零的复数看待。
fn 转复数(v: &值) -> Option<(f64, f64)> {
    match v {
        值::复数(正则值, 导入值) => Some((*正则值, *导入值)),
        值::浮点(f) => Some((*f, 0.0)),
        值::整数(i) => Some((*i as f64, 0.0)),
        值::布尔(b) => Some((*b as i64 as f64, 0.0)),
        值::大整数(b) => Some((b.到_f64(), 0.0)),
        _ => None,
    }
}

/// 复数的表示：`(1+2j)`、`1j`、`-1.5j`。
fn 复数表示(正则值: f64, 导入值: f64) -> String {
    if 正则值 == 0.0 {
        return format!("{}j", 导入值);
    }
    let 符号值 = if 导入值.is_sign_negative() { "-" } else { "+" };
    format!("({}{}{}j)", 正则值, 符号值, 导入值.abs())
}

/// 解析形如 `"1+2j"`、`"(1+2j)"`、`"2j"`、`"-1.5"` 的复数字符串。
fn 解析_复数文本(s: &str) -> Option<(f64, f64)> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let 主体 = if let Some(rest) = t.strip_suffix('j').or_else(|| t.strip_suffix('J')) {
        rest.strip_prefix('(').and_then(|x| x.strip_suffix(')')).unwrap_or(rest)
    } else {
        return t
            .strip_prefix('(')
            .and_then(|x| x.strip_suffix(')'))
            .unwrap_or(&t)
            .parse::<f64>()
            .ok()
            .map(|正则值| (正则值, 0.0));
    };
    if let Ok(导入值) = 主体.parse::<f64>() {
        return Some((0.0, 导入值));
    }
    let chars: Vec<char> = 主体.chars().collect();
    for i in (1..chars.len()).rev() {
        let c = chars[i];
        if (c == '+' || c == '-') && chars[i - 1] != 'e' && chars[i - 1] != 'E' {
            let 正则值: String = chars[..i].iter().collect();
            let 导入值片段 = &主体[i..];
            if let (Ok(正则值), Ok(导入值)) = (正则值.parse::<f64>(), 导入值片段.parse::<f64>()) {
                return Some((正则值, 导入值));
            }
            return None;
        }
    }
    None
}

/// 任意数值的 f64 形式（分数/复数取近似）。
fn 转浮点(v: &值) -> Option<f64> {
    match v {
        值::浮点(f) => Some(*f),
        值::整数(i) => Some(*i as f64),
        值::布尔(b) => Some(*b as i64 as f64),
        值::大整数(b) => Some(b.到_f64()),
        值::分数(n, d) => Some(*n as f64 / *d as f64),
        值::复数(正则值, 导入值) => {
            if *导入值 == 0.0 {
                Some(*正则值)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 取分数的 `(分子, 分母)`；整数按分母 1 处理。
fn 转分数(v: &值) -> Option<(i64, i64)> {
    match v {
        值::分数(n, d) => Some((*n, *d)),
        值::整数(i) => Some((*i, 1)),
        值::布尔(b) => Some(((*b as i64), 1)),
        _ => None,
    }
}

/// 约分并规范化（`den > 0`）；溢出或除零返回 `None`。
fn 约分(数值实参: i128, 分母: i128) -> Option<值> {
    if 分母 == 0 {
        return None;
    }
    let (mut 数值实参, mut 分母) = if 分母 < 0 { (-数值实参, -分母) } else { (数值实参, 分母) };
    if 数值实参 == 0 {
        return Some(值::分数(0, 1));
    }
    let mut a = 数值实参.unsigned_abs();
    let mut b = 分母.unsigned_abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let g = a as i128;
    数值实参 /= g;
    分母 /= g;
    let n = i64::try_from(数值实参).ok()?;
    let d = i64::try_from(分母).ok()?;
    Some(值::分数(n, d))
}

/// 分数的 `repr`：`分数(3, 4)`。
fn 分数表示(数值实参: i64, 分母: i64) -> String {
    format!("分数({}, {})", 数值实参, 分母)
}

/// 解析 `"3/4"`、`"3"`、`"0.75"` 三种形式的分数文本。
fn 解析_分数文本(s: &str) -> Option<(i64, i64)> {
    let t: String = s.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if let Some((a, b)) = t.split_once('/') {
        let 数值实参: i64 = a.parse().ok()?;
        let 分母: i64 = b.parse().ok()?;
        if 分母 == 0 {
            return None;
        }
        return Some((数值实参, 分母));
    }
    if t.contains('.') {
        let f: f64 = t.parse().ok()?;
        return 浮点转分数(f, 1_000_000);
    }
    t.parse::<i64>().ok().map(|i| (i, 1))
}

/// 用连分数把浮点数逼近成分数（限最大分母）。
fn 浮点转分数(x: f64, max_den: i64) -> Option<(i64, i64)> {
    if !x.is_finite() {
        return None;
    }
    let 符号值 = if x < 0.0 { -1i64 } else { 1 };
    let mut x = x.abs();
    let mut 头零 = 0i64;
    let mut 头一 = 1i64;
    let mut 键零 = 1i64;
    let mut 键一 = 0i64;
    for _ in 0..64 {
        let a = x.floor();
        if a > max_den as f64 {
            break;
        }
        let a = a as i64;
        let 头二 = a.checked_mul(头一)?.checked_add(头零)?;
        let 键二 = a.checked_mul(键一)?.checked_add(键零)?;
        if 键二 > max_den {
            break;
        }
        (头零, 头一) = (头一, 头二);
        (键零, 键一) = (键一, 键二);
        let 分数值 = x - a as f64;
        if 分数值.abs() < 1e-15 {
            break;
        }
        x = 1.0 / 分数值;
    }
    if 键一 == 0 {
        return None;
    }
    Some((符号值 * 头一, 键一))
}

/// 取十进制的 `(系数, 小数位数)`；整数按 0 位处理。
fn 转十进制(v: &值) -> Option<(i128, u32)> {
    match v {
        值::十进制(n, s) => Some((*n, *s)),
        值::整数(i) => Some((*i as i128, 0)),
        值::布尔(b) => Some((*b as i128, 0)),
        _ => None,
    }
}

/// 把「集合类」值取成元素列表：集合、冻结集合、字典视图。
fn 集合类元素(v: &值) -> Option<Vec<值>> {
    match v {
        值::集合(s) => Some(s.borrow().转向量()),
        值::冻结集合(s) => Some(s.as_ref().clone()),
        值::字典视图(d, k) => Some(crate::值模块::字典视图项目(d, *k)),
        _ => None,
    }
}

/// 按进制解析整数文本；`base == 0` 时按 `0x/0o/0b` 前缀推断（默认十进制）。
fn 解析_整数文本(文本错误: &str, 基准: u32) -> Option<值> {
    let t = 文本错误.trim();
    let 下界 = t.to_ascii_lowercase();
    let (neg, rest) = if let Some(r) = 下界.strip_prefix('-') {
        (true, r.to_string())
    } else if let Some(r) = 下界.strip_prefix('+') {
        (false, r.to_string())
    } else {
        (false, 下界.clone())
    };
    let 其余清理值: String = rest.chars().filter(|c| *c != '_').collect();
    let (b, digits) = if 基准 == 0 {
        if let Some(r) = 其余清理值.strip_prefix("0x") {
            (16u32, r.to_string())
        } else if let Some(r) = 其余清理值.strip_prefix("0o") {
            (8u32, r.to_string())
        } else if let Some(r) = 其余清理值.strip_prefix("0b") {
            (2u32, r.to_string())
        } else {
            (10u32, 其余清理值.clone())
        }
    } else {
        let (b, digits) = if 基准 == 16 {
            match 其余清理值.strip_prefix("0x") {
                Some(r) => (16u32, r.to_string()),
                None => (16u32, 其余清理值.clone()),
            }
        } else if 基准 == 8 {
            match 其余清理值.strip_prefix("0o") {
                Some(r) => (8u32, r.to_string()),
                None => (8u32, 其余清理值.clone()),
            }
        } else if 基准 == 2 {
            match 其余清理值.strip_prefix("0b") {
                Some(r) => (2u32, r.to_string()),
                None => (2u32, 其余清理值.clone()),
            }
        } else {
            (基准, 其余清理值.clone())
        };
        (b, digits)
    };
    if digits.is_empty() {
        return None;
    }
    if let Ok(n) = i64::from_str_radix(&digits, b) {
        return Some(值::整数(if neg { -n } else { n }));
    }
    let 大端值 = crate::大整数::大整数::从文本基数(&digits, b)?;
    Some(值::自动整数(if neg { 大端值.取负() } else { 大端值 }))
}

/// `%` 格式化里按宽度/标志补齐。
fn 填充文本(主体: String, 宽度: usize, 左侧值: bool, 零值: bool, 加号值: bool, 空格值: bool) -> String {
    let 负向值 = 主体.starts_with('-');
    let 符号值 = if 负向值 {
        ""
    } else if 加号值 {
        "+"
    } else if 空格值 {
        " "
    } else {
        ""
    };
    let len = 主体.chars().count() + 符号值.chars().count();
    if len >= 宽度 {
        return format!("{}{}", 符号值, 主体);
    }
    let 填充值 = 宽度 - len;
    if 左侧值 {
        return format!("{}{}{}", 符号值, 主体, " ".repeat(填充值));
    }
    if !零值 {
        return format!("{}{}{}", 符号值, " ".repeat(填充值), 主体);
    }
    if let Some(rest) = 主体.strip_prefix('-') {
        format!("-{}{}", "0".repeat(填充值), rest)
    } else {
        format!("{}{}{}", 符号值, "0".repeat(填充值), 主体)
    }
}

/// `%g` 的近似实现。
pub fn 格式化通用(x: f64, p: usize, 上界: bool) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let exp = x.abs().log10().floor() as i32;
    let s = if exp < -4 || exp >= p as i32 {
        let 尾数 = format!("{:.*e}", p.saturating_sub(1), x);
        let (m, e) = 尾数.split_once('e').unwrap_or((尾数.as_str(), "0"));
        let mut m = m.to_string();
        if m.contains('.') {
            m = m.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        let e: i32 = e.parse().unwrap_or(0);
        format!("{}e{}{:02}", m, if e < 0 { '-' } else { '+' }, e.abs())
    } else {
        let 十进制集 = (p as i32 - 1 - exp).max(0) as usize;
        let s = format!("{:.*}", 十进制集, x);
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    if 上界 {
        s.to_uppercase()
    } else {
        s
    }
}

fn 集合快照(v: &值) -> Option<Vec<值>> {
    match v {
        值::集合(s) => Some(s.borrow().迭代().cloned().collect()),
        值::冻结集合(s) => Some(s.iter().cloned().collect()),
        _ => None,
    }
}

fn 集合含(v: &值, 项: &值) -> bool {
    match v {
        值::集合(s) => s.borrow().包含(项),
        值::冻结集合(s) => s.contains(项),
        _ => false,
    }
}

/// 十进制除法：按 CPython `Decimal` 默认上下文（28 位有效数字、ROUND_HALF_EVEN）舍入。
/// 返回 None 表示中间结果超出 `u128` 范围（调用方回退到旧算法）。
fn 十进制除法舍入(a: i128, sa: u32, b: i128, sb: u32, 精度: u32) -> Option<(i128, u32)> {
    if b == 0 {
        return None;
    }
    let 负号 = (a < 0) != (b < 0);
    let a = a.unsigned_abs();
    let b = b.unsigned_abs();
    let 十的 = |n: u32| -> Option<u128> { (0..n).try_fold(1u128, |acc, _| acc.checked_mul(10)) };
    let 甲 = a.checked_mul(十的(sb)?)?;
    let 乙 = b.checked_mul(十的(sa)?)?;
    let mut 商 = 甲 / 乙;
    let mut 余 = 甲 % 乙;
    let mut 已产出 = if 商 == 0 { 0 } else { 十进制数字位数(商) };
    let mut 小数位 = 0u32;
    while 已产出 < 精度 && 余 != 0 {
        let t = 余.checked_mul(10)?;
        let d = t / 乙;
        余 = t % 乙;
        商 = 商.checked_mul(10)?.checked_add(d)?;
        小数位 += 1;
        if d != 0 || 已产出 > 0 {
            已产出 += 1;
        }
    }
    let 双倍 = 余.checked_mul(2)?;
    if 双倍 > 乙 || (双倍 == 乙 && 商 % 2 == 1) {
        商 = 商.checked_add(1)?;
    }
    let 商 = if 负号 { -(商 as i128) } else { 商 as i128 };
    Some((商, 小数位))
}

fn 十进制数字位数(mut n: u128) -> u32 {
    let mut k = 0u32;
    while n > 0 {
        n /= 10;
        k += 1;
    }
    k
}

/// 把一个十进制数舍入到 `精度` 位有效数字（ROUND_HALF_EVEN），必要时丢弃尾部小数位。
fn 十进制舍入精度(系数: i128, 比例: u32, 精度: u32) -> (i128, u32) {
    if 比例 == 0 || 系数 == 0 {
        return (系数, 比例);
    }
    let 位数 = 十进制数字位数(系数.unsigned_abs());
    if 位数 <= 精度 {
        return (系数, 比例);
    }
    let 多余 = 位数 - 精度;
    if 多余 > 比例 {
        // 需要舍掉的位数比小数位还多：整体截断到 0 附近。
        return (系数, 比例);
    }
    let 除子 = match (0..多余).try_fold(1i128, |acc, _| acc.checked_mul(10)) {
        Some(v) => v,
        None => return (系数, 比例),
    };
    let 商 = 系数 / 除子;
    let 余 = 系数 % 除子;
    let 半 = 除子 / 2;
    let 进一 = 余 > 半 || (余 == 半 && 商 % 2 != 0) || (余 < 0 && (-余) > 半)
        || (余 < 0 && (-余) == 半 && 商 % 2 != 0);
    let mut 商 = if 进一 {
        if 商 < 0 { 商 - 1 } else { 商 + 1 }
    } else {
        商
    };
    let mut 比例 = 比例 - 多余;
    // 进位可能多出一位（如 999…9 → 1000…0），再削一位保持精度。
    while 比例 > 0 && 十进制数字位数(商.unsigned_abs()) > 精度 {
        商 /= 10;
        比例 -= 1;
    }
    (商, 比例)
}
