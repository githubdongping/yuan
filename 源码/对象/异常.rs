//! 异常体系 —— 对应 CPython 的 `Python/异常项.c` 与 `Include/pyerrors.h`。
//!
//! CPython 在 `Python/异常项.c` 里用一张静态表描述全部内置异常：
//! 每条记录给出**异常名**与**直接基类**。`PyErr_NewException` 依此建出
//! 异常类型对象，`PyErr_ExceptionMatches` 则沿类型对象的 MRO 判断
//! 「某异常是不是某类异常的子类」。本模块沿用那张表的写法搬到 Rust 侧：
//! [`异常层级`] 就是那张表（层级约定见其文档注释），
//! 异常类型对象则由 [`异常登记表`] 统一建好。
//!
//! 与 CPython 最大的不同是**命名**：源语言 以中文为母语，
//! 于是每个异常都有两个等价的名字——
//! 英文名（`ValueError`）用于内部表示，好让 `运行时错误::异常类型`
//! 里的字符串与 CPython 的错误信息逐字对齐；
//! 中文名（`值错误`）用于书写与阅读。
//! 两个名字指向**同一个**类型对象：
//!
//! - `异常登记表::types` 以英文名为键；
//! - `异常登记表::by_chinese` 以中文名为键；
//! - 类型自己的字典里同时放入中英文两个名字（值都是该类型自身），
//!   于是 `捕获 值错误:` 与 `捕获 ValueError:` 走同一条 `装载名称` 路径，
//!   捕到的也是同一个类型对象。
//!
//! 错误信息的呈现也统一用中文类名：`运行时错误::Display` 输出
//! 「中文类名: 消息」，与 `运行时错误::display_name` 一致。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::错误::运行时错误;
use crate::语法规范;
use crate::类型对象::{新建类型, 类型种类, 类型对象};
use crate::值模块::{实例, 值};

/// 异常层级（英文名 -> 直接基类英文名）。
///
/// 表按**拓扑序**排列：直接基类一定排在子类之前，
/// 因此 [`异常登记表::new`] 可以顺序建类型，不必再拓扑排序。
///
/// 根节点 `BaseException` 的父写作它自己，表示「没有基类」——
/// CPython 里它的父是 `对象`，而 `对象` 不是异常，不在本表内。
///
/// 表里出现的名字全部来自 `语法规范::异常表`（共 65 条），
/// 中文名以该表为准；CPython 3.11+ 的 `ExceptionGroup` /
/// `BaseExceptionGroup` 用 `异常组` / `基础异常组` 表示（`捕获*` 按它们拆分）。
///
/// # 层级约定
///
/// - `BaseException`（基础异常）是一切异常的根；
///   `Exception`（异常）、`SystemExit`（系统退出）、
///   `KeyboardInterrupt`（键盘中断）、`GeneratorExit`（生成器退出）
///   以及 `BaseExceptionGroup`（基础异常组）直接继承它，
///   `ExceptionGroup`（异常组）继承 `BaseExceptionGroup`。
/// - 下列类别与 CPython 3.x 完全一致：
///   `ArithmeticError`（算术错误）、`LookupError`（查找错误）、
///   `OSError`（操作系统错误）、`ConnectionError`（连接错误）
///   各自成树，其余常见异常直接继承 `Exception`。
/// - **其余未单列父子关系的异常一律直接继承 `Exception`**：
///   例如「模块未找到」「未绑定局部变量错误」「Unicode解码错误」
///   以及十种警告，都直接挂在 `Exception` 下面。
///
/// 由此带来一个可预期的后果：`捕获 警告:` 不会接住「弃用警告」，
/// `捕获 值错误:` 也不会接住「Unicode解码错误」——
/// 因为它们在表里不是那些类的子类。
/// 若将来要完全对齐 CPython 的中间层（例如把 `ModuleNotFoundError`
/// 挂到 `ImportError` 下面、把各种 `*Warning` 挂到 `Warning` 下面），
/// 只需改写这张表里的父名，其余代码无需改动。
pub const 异常层级: &[(&str, &str)] = &[
    // —— 根与直接子类 ——
    ("BaseException", "BaseException"),
    ("Exception", "BaseException"),
    // 「错误」是「异常」的同义别名（CPython 没有，但中文读者常用）。
    ("Error", "Exception"),
    ("SystemExit", "BaseException"),
    ("KeyboardInterrupt", "BaseException"),
    ("GeneratorExit", "BaseException"),
    // —— 异常组（CPython 3.11+）：`捕获*` 用 ——
    ("BaseExceptionGroup", "BaseException"),
    ("ExceptionGroup", "BaseExceptionGroup"),
    ("ArithmeticError", "Exception"),
    ("AssertionError", "Exception"),
    ("AttributeError", "Exception"),
    ("EOFError", "Exception"),
    ("ImportError", "Exception"),
    ("LookupError", "Exception"),
    ("MemoryError", "Exception"),
    ("NameError", "Exception"),
    ("OSError", "Exception"),
    ("ReferenceError", "Exception"),
    ("RuntimeError", "Exception"),
    // 3.13 新增；CPython 里它继承 RuntimeError。
    ("PythonFinalizationError", "RuntimeError"),
    ("StopAsyncIteration", "Exception"),
    ("StopIteration", "Exception"),
    ("SyntaxError", "Exception"),
    ("SystemError", "Exception"),
    ("TypeError", "Exception"),
    ("ValueError", "Exception"),
    // 正则表达式错误（对应 CPython 的 `re.错误`，中文名见 tables.rs）。
    ("RegexError", "Exception"),
    ("BufferError", "Exception"),
    ("Warning", "Exception"),
    ("EncodingWarning", "Warning"),
    // —— ArithmeticError 的子类 ——
    ("FloatingPointError", "ArithmeticError"),
    ("OverflowError", "ArithmeticError"),
    ("ZeroDivisionError", "ArithmeticError"),
    // —— LookupError 的子类 ——
    ("IndexError", "LookupError"),
    ("KeyError", "LookupError"),
    // —— OSError 的子类 ——
    ("BlockingIOError", "OSError"),
    ("ChildProcessError", "OSError"),
    ("ConnectionError", "OSError"),
    ("FileExistsError", "OSError"),
    ("FileNotFoundError", "OSError"),
    ("InterruptedError", "OSError"),
    ("IsADirectoryError", "OSError"),
    ("NotADirectoryError", "OSError"),
    ("PermissionError", "OSError"),
    ("ProcessLookupError", "OSError"),
    // CPython 里这三个是 OSError 的别名（同一个类）；这里挂成子类，
    // 于是 `捕获 操作系统错误` 也能接住它们，行为差别只在 `是` 比较。
    ("IOError", "OSError"),
    ("EnvironmentError", "OSError"),
    ("WindowsError", "OSError"),
    ("TimeoutError", "OSError"),
    // —— ConnectionError 的子类 ——
    ("BrokenPipeError", "ConnectionError"),
    ("ConnectionAbortedError", "ConnectionError"),
    ("ConnectionRefusedError", "ConnectionError"),
    ("ConnectionResetError", "ConnectionError"),
    // —— 其余异常：一律直接继承 Exception ——
    ("ModuleNotFoundError", "Exception"),
    ("UnboundLocalError", "Exception"),
    ("NotImplementedError", "Exception"),
    ("RecursionError", "Exception"),
    ("IndentationError", "Exception"),
    ("TabError", "Exception"),
    ("UnicodeError", "Exception"),
    ("UnicodeDecodeError", "Exception"),
    ("UnicodeEncodeError", "Exception"),
    ("UnicodeTranslateError", "Exception"),
    ("DeprecationWarning", "Exception"),
    ("PendingDeprecationWarning", "Exception"),
    ("RuntimeWarning", "Exception"),
    ("SyntaxWarning", "Exception"),
    ("UserWarning", "Exception"),
    ("FutureWarning", "Exception"),
    ("ImportWarning", "Exception"),
    ("UnicodeWarning", "Exception"),
    ("BytesWarning", "Exception"),
    ("ResourceWarning", "Exception"),
    // —— 模块自带的异常类（CPython 里是 `queue.Empty` / `queue.Full`）——
    ("Empty", "Exception"),
    ("Full", "Exception"),
];

/// 每个异常的文档字符串（英文名 -> 一句中文说明）。
///
/// 缺省时回落到一句通用说明，保证 `__文档__` 一定有内容。
const 文档表: &[(&str, &str)] = &[
    ("BaseException", "基础异常：所有异常的根类"),
    ("Exception", "异常：普通异常的根类，不含系统退出等特殊异常"),
    ("SystemExit", "系统退出：请求终止解释器运行"),
    ("KeyboardInterrupt", "键盘中断：用户按下中断键"),
    ("GeneratorExit", "生成器退出：生成器被关闭时抛出的异常"),
    ("StopIteration", "停止迭代：迭代器已经取完元素"),
    ("StopAsyncIteration", "停止异步迭代：异步迭代器已经取完元素"),
    ("ArithmeticError", "算术错误：数值运算类异常的基类"),
    ("FloatingPointError", "浮点错误：浮点运算得不到有效结果"),
    ("OverflowError", "溢出错误：数值运算结果超出可表示范围"),
    ("ZeroDivisionError", "除零错误：除数或模数为零"),
    ("AssertionError", "断言失败：断言语句的条件不成立"),
    ("AttributeError", "属性错误：对象没有该属性，或该属性不可用"),
    ("OSError", "操作系统错误：系统调用失败的异常基类"),
    ("BlockingIOError", "阻塞IO错误：非阻塞操作遇到了阻塞的资源"),
    ("ChildProcessError", "子进程错误：对子进程的操作失败"),
    ("ConnectionError", "连接错误：连接类异常的基类"),
    ("BrokenPipeError", "管道破裂错误：写入时对端已关闭管道"),
    ("ConnectionAbortedError", "连接中止错误：连接被中止"),
    ("ConnectionRefusedError", "连接拒绝错误：对方拒绝建立连接"),
    ("ConnectionResetError", "连接重置错误：连接被对方重置"),
    ("FileExistsError", "文件已存在错误：目标文件已经存在"),
    ("FileNotFoundError", "文件未找到：目标文件或目录不存在"),
    ("InterruptedError", "中断错误：系统调用被信号中断"),
    ("IsADirectoryError", "是一个目录错误：期望文件却得到了目录"),
    ("NotADirectoryError", "不是一个目录错误：期望目录却得到了文件"),
    ("PermissionError", "权限错误：没有访问该资源的权限"),
    ("ProcessLookupError", "进程查找错误：目标进程不存在"),
    ("TimeoutError", "超时错误：在时限内没有完成操作"),
    ("EOFError", "文件结束错误：读取时提前遇到了文件末尾"),
    ("ImportError", "导入错误：导入模块失败"),
    ("ModuleNotFoundError", "模块未找到：要导入的模块不存在"),
    ("LookupError", "查找错误：容器或映射查找失败的基类"),
    ("IndexError", "索引错误：下标超出了序列范围"),
    ("KeyError", "键错误：字典或映射里没有这个键"),
    ("MemoryError", "内存错误：内存分配失败"),
    ("NameError", "名称错误：使用了尚未定义的名字"),
    ("UnboundLocalError", "未绑定局部变量错误：局部变量尚未赋值就被使用"),
    ("ReferenceError", "引用错误：对象已被回收后仍被引用"),
    ("RuntimeError", "运行时错误：没有更精确类别时的通用运行时异常"),
    ("NotImplementedError", "未实现错误：抽象方法或运算尚未实现"),
    ("RecursionError", "递归错误：递归层数超过了上限"),
    ("SyntaxError", "语法错误：代码的语法不合法"),
    ("IndentationError", "缩进错误：缩进方式不合法"),
    ("TabError", "Tab错误：缩进混用了制表符与空格"),
    ("SystemError", "系统错误：解释器内部发生了错误"),
    ("TypeError", "类型错误：对象的类型不符合操作要求"),
    ("ValueError", "值错误：传给函数的参数类型或值不合适"),
    ("UnicodeError", "Unicode错误：Unicode 编解码类异常的基类"),
    ("UnicodeDecodeError", "Unicode解码错误：按某种编码解码字节串失败"),
    ("UnicodeEncodeError", "Unicode编码错误：把文本编码成字节串失败"),
    ("UnicodeTranslateError", "Unicode转换错误：文本转换时出现了非法字符"),
    ("Warning", "警告：警告类异常的基类"),
    ("DeprecationWarning", "弃用警告：该特性已计划废弃"),
    ("PendingDeprecationWarning", "即将弃用警告：该特性将来会废弃"),
    ("RuntimeWarning", "运行时警告：运行期出现了可疑行为"),
    ("SyntaxWarning", "语法警告：代码可能有语法歧义"),
    ("UserWarning", "用户警告：用户代码自行发出的警告"),
    ("FutureWarning", "未来警告：该行为在将来会改变"),
    ("ImportWarning", "导入警告：导入过程中出现了可疑行为"),
    ("UnicodeWarning", "Unicode警告：Unicode 相关操作出现了可疑行为"),
    ("BytesWarning", "字节警告：字节串与文本相关的操作出现了可疑行为"),
    ("ResourceWarning", "资源警告：资源使用不当，可能已经泄漏"),
];

/// 异常类型注册表。
///
/// 持有全部内置异常的类型对象，并提供中英文两套查找方式。
/// 之所以要把类型对象**预先建好**（而不是等到第一次 `raise` 才建），
/// 是因为异常类本身也是名字：`捕获 值错误:` 需要在名字查找阶段
/// 就拿到 `值错误` 这个类型对象。
pub struct 异常登记表 {
    /// 键：英文异常名（`"ValueError"`）。
    类型表: HashMap<String, Rc<类型对象>>,
    /// 键：中文异常名（`"值错误"`）。
    按中文索引: HashMap<String, Rc<类型对象>>,
    /// 中文名 → 英文名：内部比较（`异常类型 == "ValueError"`）用。
    英文名: HashMap<String, String>,
}

/// 给异常类型补上中英文名字与文档。
///
/// 中英文名字都指向类型自身：`捕获 值错误:` 与 `捕获 ValueError:`
/// 找到的是同一个类型对象。
fn 安装名字(t: &Rc<类型对象>, 英文值: &str) {
    let 中文值 = 语法规范::异常中文名(英文值).unwrap_or(英文值);
    语法规范::登记中文别名(英文值, 中文值);
    let doc = 文档(英文值);
    t.设成员(中文值, 值::类型(t.clone()));
    t.设成员("__名字__", 值::文本(Rc::from(中文值)));
    t.设成员("__名称__", 值::文本(Rc::from(中文值)));
    t.设成员("__限定名__", 值::文本(Rc::from(中文值)));
    t.设成员("__文档__", 值::文本(Rc::from(doc)));
}

impl 异常登记表 {
    /// 构造全部异常类型。
    ///
    /// 依照 [`异常层级`] 的拓扑序逐个建立：基类先建，子类才能把它
    /// 当作直接基类，MRO 也才算得出来。每个类型建好后再补上：
    ///
    /// - 英文名与中文名 → 类型自身（供 `装载名称` 找到异常类）；
    /// - `__名字__` / `__名称__` / `__限定名__` → 英文名字符串；
    /// - `__文档__` → 一句中文说明。
    pub fn 新建() -> Self {
        let mut 寄存器 = 异常登记表 {
            类型表: HashMap::new(),
            按中文索引: HashMap::new(),
            英文名: HashMap::new(),
        };

        for &(英文值, parent_en) in 异常层级 {
            // 根节点（BaseException）没有基类，其余取直接基类。
            let 基类集: Vec<Rc<类型对象>> = if parent_en == 英文值 {
                Vec::new()
            } else {
                match 寄存器.类型表.get(parent_en) {
                    Some(p) => vec![p.clone()],
                    None => panic!("异常层级表顺序有误：{} 的基类 {} 尚未建立", 英文值, parent_en),
                }
            };

            // 类型名用中文（用户可见）；英文名只留在注册表里做内部查找。
            let 中文值 = 语法规范::异常中文名(英文值).unwrap_or(英文值);
            let t = match 新建类型(中文值, &基类集, HashMap::new(), 类型种类::异常, false) {
                Ok(t) => t,
                Err(e) => panic!("创建异常类型 {} 失败：{}", 英文值, e),
            };
            安装名字(&t, 英文值);
            // 字典补齐后再算一次槽表，`__名称__`、`__文档__` 等槽才有效。
            t.槽位表.borrow_mut().填充(&t);

            寄存器.类型表.insert(英文值.to_string(), t.clone());
            寄存器.按中文索引.insert(中文值.to_string(), t);
            寄存器.英文名.insert(中文值.to_string(), 英文值.to_string());
        }

        // `ExceptionGroup` 在 CPython 里是 `class ExceptionGroup(BaseExceptionGroup, Exception)`
        // ——同时是「异常」和「基础异常组」。单基类的层级表表达不了，
        // 这里按 CPython 的 MRO 重建一次，其余元数据保持不变。
        {
            let 基础值分组值 = 寄存器.类型表.get("BaseExceptionGroup").unwrap().clone();
            let 异常值 = 寄存器.类型表.get("Exception").unwrap().clone();
            let t = 新建类型(
                "异常组",
                &[基础值分组值, 异常值],
                HashMap::new(),
                类型种类::异常,
                false,
            )
            .unwrap_or_else(|e| panic!("重建异常类型 ExceptionGroup 失败：{}", e));
            安装名字(&t, "ExceptionGroup");
            t.槽位表.borrow_mut().填充(&t);
            寄存器.类型表.insert("ExceptionGroup".to_string(), t.clone());
            寄存器.按中文索引.insert("异常组".to_string(), t);
            寄存器.英文名.insert("异常组".to_string(), "ExceptionGroup".to_string());
        }

        寄存器
    }

    /// 按英文名查（也接受中文名，两者等价）。
    pub fn 取(&self, 名称: &str) -> Option<&Rc<类型对象>> {
        self.类型表
            .get(名称)
            .or_else(|| self.按中文索引.get(名称))
    }

    /// 按中文名查。
    pub fn 取中文(&self, 名称: &str) -> Option<&Rc<类型对象>> {
        self.按中文索引.get(名称)
    }

    /// 把用户可见的名字（中文或英文）归一成内部英文名。
    ///
    /// 类型对象的名字现在是中文（用户可见），但内部大量比较依赖英文名
    /// （`StopIteration`、`GeneratorExit` 等），抛异常时必须归一。
    pub fn 英文名(&self, 名称: &str) -> String {
        if self.类型表.contains_key(名称) {
            return 名称.to_string();
        }
        self.英文名
            .get(名称)
            .cloned()
            .unwrap_or_else(|| 名称.to_string())
    }

    /// 全部异常类名（英文），按字母序。
    pub fn 名字表(&self) -> Vec<String> {
        let mut v: Vec<String> = self.类型表.keys().cloned().collect();
        v.sort();
        v
    }

    /// 创建一个异常实例。
    ///
    /// 实例的字典里放两个约定字段：
    /// - `__消息__` → 消息文本；
    /// - `实参` → 只含消息的单元素元组。
    ///
    /// 异常类型不存在时返回 `NameError`，因为「用到一个不存在的名字」
    /// 在 CPython 里正是 `NameError`。
    pub fn 创建实例(&self, 异常类型: &str, 消息值: &str) -> Result<值, 运行时错误> {
        let t = self.取(异常类型).ok_or_else(|| {
            运行时错误::新建("NameError", format!("未知的异常类型：{}", 异常类型))
        })?;

        let mut 字典: HashMap<String, 值> = HashMap::new();
        字典.insert("__消息__".to_string(), 值::文本(Rc::from(消息值)));
        字典.insert(
            "实参".to_string(),
            值::元组(Rc::new(vec![值::文本(Rc::from(消息值))])),
        );

        Ok(值::新建实例(实例 {
            所属类: t.clone(),
            字典字段: RefCell::new(crate::快速表::转换(字典)),
            载荷: RefCell::new(None),
        }))
    }
}

impl Default for 异常登记表 {
    fn default() -> Self {
        异常登记表::新建()
    }
}

/// 构造一个运行时错误（不注册到任何 VM）。
pub fn 错误(异常类型: &str, 消息值: impl Into<String>) -> 运行时错误 {
    运行时错误::新建(异常类型, 消息值)
}

/// 中文异常名（未知则回退英文名）。
pub fn 中文名(异常类型: &str) -> String {
    语法规范::异常中文名(异常类型)
        .unwrap_or(异常类型)
        .to_string()
}

/// 查文档字符串。
fn 文档(英文值: &str) -> &'static str {
    文档表
        .iter()
        .find(|(e, _)| *e == 英文值)
        .map(|(_, d)| *d)
        .unwrap_or("异常：运行期发生的错误")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 全部异常都能建出来() {
        let 寄存器 = 异常登记表::新建();
        // 规格表里的异常必须一条不多一条不少地建出来。
        assert_eq!(寄存器.名字表().len(), 语法规范::异常表.len());
        assert_eq!(寄存器.名字表().len(), 75);
        for &(英文值, _) in 语法规范::异常表 {
            assert!(寄存器.取(英文值).is_some(), "缺少异常类型 {}", 英文值);
            assert!(寄存器.取中文(语法规范::异常中文名(英文值).unwrap()).is_some());
        }
    }

    #[test]
    fn 中文名与英文名等价() {
        let 寄存器 = 异常登记表::新建();
        for &(英文值, 中文值) in 语法规范::异常表 {
            let 按英文值 = 寄存器.取(英文值).unwrap();
            let 按中文值 = 寄存器.取中文(中文值).unwrap();
            assert!(Rc::ptr_eq(按英文值, 按中文值), "{} 与 {} 不是同一个类型", 英文值, 中文值);

            // 运行时 API 只保留中文名：类型字典里只有中文名指向自身。
            match 按英文值.取成员(中文值) {
                Some(值::类型(x)) => assert!(Rc::ptr_eq(&x, 按英文值)),
                _ => panic!("{} 的字典里没有自身", 中文值),
            }
            assert!(
                按英文值.取成员(英文值).is_none(),
                "{} 的字典里不应再有英文名",
                英文值
            );
        }
    }

    #[test]
    fn 层级与项目约定一致() {
        let 寄存器 = 异常登记表::新建();
        let 中文值 = |英文值: &str| -> String {
            crate::语法规范::异常中文名(英文值)
                .map(|s| s.to_string())
                .unwrap_or_else(|| 英文值.to_string())
        };
        let 基础值的 = |名称: &str| -> String {
            let t = 寄存器.取(名称).unwrap();
            let 基类集 = t.基类.borrow();
            assert_eq!(基类集.len(), 1, "{} 应当恰有一个直接基类", 名称);
            let 基础值名称 = 基类集[0].名称.borrow().clone();
            基础值名称
        };

        // 与 CPython 一致的那些层级。
        assert_eq!(基础值的("Exception"), 中文值("BaseException"));
        assert_eq!(基础值的("SystemExit"), 中文值("BaseException"));
        assert_eq!(基础值的("KeyboardInterrupt"), 中文值("BaseException"));
        assert_eq!(基础值的("GeneratorExit"), 中文值("BaseException"));
        assert_eq!(基础值的("ValueError"), 中文值("Exception"));
        assert_eq!(基础值的("ZeroDivisionError"), 中文值("ArithmeticError"));
        assert_eq!(基础值的("IndexError"), 中文值("LookupError"));
        assert_eq!(基础值的("FileNotFoundError"), 中文值("OSError"));
        assert_eq!(基础值的("BrokenPipeError"), 中文值("ConnectionError"));

        // 其余未单列父子关系的异常一律直接继承 Exception。
        assert_eq!(基础值的("UnicodeDecodeError"), 中文值("Exception"));
        assert_eq!(基础值的("ModuleNotFoundError"), 中文值("Exception"));
        assert_eq!(基础值的("DeprecationWarning"), 中文值("Exception"));

        // 根节点没有基类。
        assert!(寄存器.取("BaseException").unwrap().基类.borrow().is_empty());

        // 表里的每一条都指向真实存在的基类。
        for &(英文值, base) in 异常层级 {
            if 英文值 == "BaseException" {
                continue;
            }
            assert!(寄存器.取(base).is_some(), "{} 的基类 {} 不存在", 英文值, base);
        }

        // MRO 里能看到祖先，捕获取代异常时才能被 `捕获 异常:` 接住。
        let 方法序名称集: Vec<String> = {
            let t = 寄存器.取("UnicodeDecodeError").unwrap();
            let 方法序 = t.方法解析顺序.borrow();
            方法序.iter().map(|t| t.名称.borrow().clone()).collect()
        };
        assert!(方法序名称集.contains(&中文值("Exception")));
        assert!(方法序名称集.contains(&中文值("BaseException")));

        // 分层的异常也能沿 MRO 被祖先接住。
        let 方法序名称集: Vec<String> = {
            let t = 寄存器.取("BrokenPipeError").unwrap();
            let 方法序 = t.方法解析顺序.borrow();
            方法序.iter().map(|t| t.名称.borrow().clone()).collect()
        };
        assert!(方法序名称集.contains(&中文值("ConnectionError")));
        assert!(方法序名称集.contains(&中文值("OSError")));
    }

    #[test]
    fn 实例带着消息与参数() {
        let 寄存器 = 异常登记表::新建();
        let v = 寄存器.创建实例("ValueError", "值不合适").unwrap();
        let (类值名称, 消息值, 实参) = match &v {
            值::实例(i) => {
                let 实例 = i.borrow();
                let 类值名称 = 实例.所属类.名称.borrow().clone();
                let 消息值 = match 实例.字典字段.borrow().get("__消息__") {
                    Some(值::文本(s)) => Some(s.to_string()),
                    _ => None,
                };
                let 实参 = match 实例.字典字段.borrow().get("实参") {
                    Some(值::元组(项目)) => {
                        let mut v = Vec::new();
                        for 条目 in 项目.iter() {
                            match 条目 {
                                值::文本(s) => v.push(s.to_string()),
                                _ => v.push(String::new()),
                            }
                        }
                        Some(v)
                    }
                    _ => None,
                };
                (类值名称, 消息值, 实参)
            }
            _ => panic!("应当是实例"),
        };
        assert_eq!(类值名称, "值错误");
        assert_eq!(消息值.as_deref(), Some("值不合适"));
        assert_eq!(实参, Some(vec!["值不合适".to_string()]));
    }

    #[test]
    fn 未知异常类型报名称错误() {
        let 寄存器 = 异常登记表::新建();
        let e = 寄存器.创建实例("不存在的异常", "消息").unwrap_err();
        assert_eq!(&*e.异常类型, "NameError");
        assert!(e.消息.contains("不存在的异常"));
    }

    #[test]
    fn 中文名回退与错误构造() {
        assert_eq!(中文名("ValueError"), "值错误");
        assert_eq!(中文名("查无此类"), "查无此类");
        let e = 错误("KeyError", "找不到键");
        assert_eq!(&*e.异常类型, "KeyError");
        assert_eq!(e.显示名(), "键错误");
        assert_eq!(e.to_string(), "键错误: 找不到键");
    }
}
