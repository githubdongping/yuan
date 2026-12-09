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

impl 虚拟机 {
    /// 从池里取一个可复用帧（避免每次调用都分配栈/局部数组）。
    pub(crate) fn 取帧(
        &mut self,
        代码值: Rc<代码对象>,
        全局表: Rc<RefCell<HashMap<String, 值>>>,
        闭包: Vec<Rc<RefCell<值>>>,
    ) -> 帧 {
        let 局部表长度 = 代码值.变量名表.len();
        if let Some(mut f) = self.线程.帧池.pop() {
            f.代码 = 代码值;
            f.程序计数器 = 0;
            f.栈.clear();
            f.局部.clear();
            f.局部.resize(局部表长度, 值::未绑定);
            f.单元.clear();
            f.单元.extend(闭包);
            let 单元数 = f.代码.单元变量表.len();
            for _ in 0..单元数 {
                f.单元.push(Rc::new(RefCell::new(值::空)));
            }
            f.处理器.clear();
            f.全局变量表 = 全局表;
            f.生成器 = false;
            f.等待目标 = None;
            f.类命名空间 = None;
            f.类项.clear();
            f.已处理异常.clear();
            return f;
        }
        帧::新建(代码值, 全局表, 闭包)
    }

    /// 归还帧到池（上限 256，防止无限增长）。
    pub(crate) fn 归还帧(&mut self, f: 帧) {
        if self.线程.帧池.len() < 256 {
            self.线程.帧池.push(f);
        }
    }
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
            代码: 代码值,
            程序计数器: 0,
            栈: Vec::new(),
            局部: vec![值::未绑定; 局部表长度],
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

/// 解释器状态：整个解释器共享一份（对应 CPython 的 `PyInterpreterState`）。
///
/// 命名空间、内建类型表、异常类型注册表、导入路径等与「执行哪一段代码」无关的状态放在这里。
pub struct 解释器状态 {
    /// 全局命名空间。
    pub 全局变量表: Rc<RefCell<HashMap<String, 值>>>,    /// 内建命名空间。
    pub 内建表: Rc<RefCell<HashMap<String, 值>>>,    /// 已导入的模块。
    pub 模块表: Rc<RefCell<HashMap<String, 值>>>,    /// 内建类型。
    pub 内建类型表: Rc<内建类型表>,    /// 异常类型注册表。
    pub 异常项: 异常登记表,    /// 最大调用深度。
    pub 最大深度: usize,    /// 模块搜索目录（按顺序查找 `<名字>.y`）。
    pub 脚本目录: Vec<std::path::PathBuf>,    /// 正在执行的模块名栈（栈顶是当前模块），相对导入靠它算基准包。
    pub 导入栈: Vec<String>,    /// 哪些模块是「包」（文件是 `__初始化__.y`）。
    pub 是包: HashMap<String, bool>,    /// 是否允许按英文名取模块成员（**默认关**）。
    ///
    /// 默认纯中文：库的命名空间里只有中文名，英文名不写进去。
    /// 打开后（命令行 `--兼容英文`）才允许 `数学.sqrt` 这种英文写法，
    /// 用于兼容第三方 Python 代码。
    pub 允许英文别名: bool,    /// 模块级注解表：`x: 整数 = 1` 执行时记下 `"x" → 整数`，`注解()` 返回它的副本。
    pub 注解表: 字典,
    /// 导入查找器链（对应 CPython 的 `sys.meta_path`）。
    ///
    /// 按顺序询问「这个模块从哪儿来」；全都不认才算找不到。
    /// 默认链里放的是目录查找器（按脚本目录找 `<名字>.y`）。
    pub 查找器链: Vec<Box<dyn 导入器::导入查找器>>,}

/// 线程状态：每条线程一份（对应 CPython 的 `PyThreadState`）。
///
/// 帧栈、待定关键字、生成器与异步挂起、事件循环、调试与性能状态等与「当前执行到哪」有关的状态放在这里。
pub struct 线程状态 {
    /// 帧栈。
    pub 帧列表: Vec<帧>,    /// 最近一次未处理的异常。
    pub 上次错误: Option<运行时错误>,    /// 最近一个执行完毕的帧（`执行类体` 用它取类命名空间）。
    pub 已完成: Option<帧>,    /// 帧复用池：`返回` 弹出的帧放这里，下次调用复用其栈/局部数组。
    pub 帧池: Vec<帧>,    /// 交互模式：记录模块层最后一个被丢弃的表达式值，供 REPL 回显。
    pub 交互回显: bool,    /// 性能分析状态；`性能分析.开始()` 时置为 Some。
    pub 性能: Option<性能数据>,    /// 交互模式下最后一个被 `弹出值` 掉的模块层值。
    pub 上次弹出: Option<值>,    /// 嵌套求值（`求值()` 内建）时强制把模块级弹出值记入 `上次弹出`。
    pub 强制回显: usize,    /// 正在恢复的生成器（让出时把当前帧回存到这里）。
    pub 生成器栈: Vec<Rc<RefCell<生成器对象>>>,    /// 最近一次让出的值。
    pub 上次让出: Option<值>,    /// 生成器是否刚好跑完（用于把「跑完」与「让出空」区分开）。
    pub 生成器已完成: bool,    /// 任务模式：`等待` 未完成的未来时挂起，而不是当成普通值。
    pub 任务模式: bool,    /// 挂起原因：正在等的那个未来。
    pub 待定未来: Option<Rc<RefCell<crate::事件循环::未来对象>>>,    /// 事件循环状态（任务表、定时器、就绪队列）。
    pub 事件循环: crate::事件循环::事件循环对象,    /// 任务运行期间登记的定时器（此时 `事件循环` 正被借出去跑，先暂存在这里）。
    pub 待定定时器: Vec<(std::time::Instant, Rc<RefCell<crate::事件循环::未来对象>>)>,    /// 任务运行期间提交的子任务（同上）。
    pub 待定提交: Vec<(
        Rc<RefCell<生成器对象>>,
        Rc<RefCell<crate::事件循环::未来对象>>,
    )>,    /// 任务运行期间被 `完成()` 唤醒的任务编号（同上）。
    pub 待定唤醒: Vec<u64>,    /// 是否保留刚结束的帧（只有执行类体时用得到）。
    /// 平时不保留，否则最后一帧的局部变量会一直被占着，
    /// 它们引用的对象就永远回收不掉。
    pub 保留已完成: bool,    /// 内建函数被带关键字调用时暂存的关键字实参（`类型.__新建__` 要用）。
    pub 待定关键字: Vec<(String, 值)>,    /// 异步循环的挂起栈：(协程, 循环出口指令)。协程正常结束由 `返回` 弹出，
    /// 协程抛 StopAsyncIteration 由 `运行` 的错误分支弹出并跳出循环。
    pub 异步循环栈: Vec<(Rc<RefCell<生成器对象>>, usize)>,    /// `异步 使用` 进入时先算好退出对象，等 `__异步进入__` 的协程返回后
    /// 再把它压回栈（顺序：[进入结果, 退出对象]）。
    pub 待压退出: Option<值>,    /// 协程返回时丢弃返回值（`异步 使用` 的退出协程不需要结果）。
    pub 待弃结果: bool,    /// 类语句按执行顺序记下的 `名字 → 值`，建类时取走。
    pub 待定类项: Option<Vec<(String, 值)>>,    /// 调试器状态（`None` 表示没开调试）。
    pub 调试: Option<调试状态>,}

/// 解释器：解释器状态 + 当前线程状态。
pub struct 虚拟机 {
    /// 解释器共享状态。
    pub 解释器: 解释器状态,
    /// 当前线程状态。
    pub 线程: 线程状态,
}

#[path = "虚拟机_执行.rs"]
mod 虚拟机_执行;
#[path = "虚拟机_运行.rs"]
mod 虚拟机_运行;
#[path = "虚拟机_调试.rs"]
mod 虚拟机_调试;
#[path = "虚拟机_命名.rs"]
mod 虚拟机_命名;
#[path = "虚拟机_属性.rs"]
mod 虚拟机_属性;
#[path = "虚拟机_下标.rs"]
mod 虚拟机_下标;
#[path = "虚拟机_迭代.rs"]
mod 虚拟机_迭代;
#[path = "虚拟机_运算.rs"]
mod 虚拟机_运算;
#[path = "虚拟机_调用.rs"]
mod 虚拟机_调用;
#[path = "虚拟机_异常.rs"]
mod 虚拟机_异常;
#[path = "虚拟机_文本.rs"]
mod 虚拟机_文本;
#[path = "虚拟机_模块.rs"]
mod 虚拟机_模块;
#[path = "导入器.rs"]
pub mod 导入器;

impl 虚拟机 {
    /// 新建虚拟机。
    pub fn 新建() -> Result<虚拟机, 运行时错误> {
        let 内建类型表 = 内建类型表::新建()?;
        let mut 虚机 = 虚拟机 {
            解释器: 解释器状态 {
                全局变量表: Rc::new(RefCell::new(HashMap::new())),
                内建表: Rc::new(RefCell::new(HashMap::new())),
                模块表: Rc::new(RefCell::new(HashMap::new())),
                内建类型表,
                异常项: 异常登记表::新建(),
                最大深度: 200,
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
                导入栈: Vec::new(),
                是包: HashMap::new(),
                允许英文别名: false,
                注解表: 字典::新建(),
                查找器链: vec![
                    Box::new(导入器::内建查找器),
                    Box::new(导入器::目录查找器),
                ],
            },
            线程: 线程状态 {
                帧列表: Vec::new(),
                上次错误: None,
                已完成: None,
                帧池: Vec::new(),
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
                异步循环栈: Vec::new(),
                待压退出: None,
                待弃结果: false,
                待定类项: None,
                调试: None,
            },
        };
        crate::内建函数::安装(&mut 虚机)?;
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
        let b = &self.解释器.内建类型表;
        match v {
            值::空 => b.空值类型.clone(),
            值::未实现 => b.对象类型.clone(),
            值::未绑定 => b.对象类型.clone(),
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

}

/// 身份比较（对应 CPython 的 `is`）。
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
        let v = 类型值
            .取成员("__槽__")
            .or_else(|| 类型值.取成员("__槽位__"));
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
