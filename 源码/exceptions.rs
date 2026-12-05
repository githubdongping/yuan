//! 异常体系 —— 对应 CPython 的 `Python/exceptions.c` 与 `Include/pyerrors.h`。
//!
//! CPython 在 `Python/exceptions.c` 里用一张静态表描述全部内置异常：
//! 每条记录给出**异常名**与**直接基类**。`PyErr_NewException` 依此建出
//! 异常类型对象，`PyErr_ExceptionMatches` 则沿类型对象的 MRO 判断
//! 「某异常是不是某类异常的子类」。本模块沿用那张表的写法搬到 Rust 侧：
//! [`HIERARCHY`] 就是那张表（层级约定见其文档注释），
//! 异常类型对象则由 [`ExceptionRegistry`] 统一建好。
//!
//! 与 CPython 最大的不同是**命名**：源语言 以中文为母语，
//! 于是每个异常都有两个等价的名字——
//! 英文名（`ValueError`）用于内部表示，好让 `RuntimeError::exc_type`
//! 里的字符串与 CPython 的错误信息逐字对齐；
//! 中文名（`值错误`）用于书写与阅读。
//! 两个名字指向**同一个**类型对象：
//!
//! - `ExceptionRegistry::types` 以英文名为键；
//! - `ExceptionRegistry::by_chinese` 以中文名为键；
//! - 类型自己的字典里同时放入中英文两个名字（值都是该类型自身），
//!   于是 `捕获 值错误:` 与 `捕获 ValueError:` 走同一条 `LoadName` 路径，
//!   捕到的也是同一个类型对象。
//!
//! 错误信息的呈现也统一用中文类名：`RuntimeError::Display` 输出
//! 「中文类名: 消息」，与 `RuntimeError::display_name` 一致。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::RuntimeError;
use crate::spec;
use crate::types::{type_new, TypeKind, TypeObject};
use crate::value::{Instance, Value};

/// 异常层级（英文名 -> 直接基类英文名）。
///
/// 表按**拓扑序**排列：直接基类一定排在子类之前，
/// 因此 [`ExceptionRegistry::new`] 可以顺序建类型，不必再拓扑排序。
///
/// 根节点 `BaseException` 的父写作它自己，表示「没有基类」——
/// CPython 里它的父是 `object`，而 `object` 不是异常，不在本表内。
///
/// 表里出现的名字全部来自 `spec::EXCEPTIONS`（共 65 条），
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
pub const HIERARCHY: &[(&str, &str)] = &[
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
    ("StopAsyncIteration", "Exception"),
    ("StopIteration", "Exception"),
    ("SyntaxError", "Exception"),
    ("SystemError", "Exception"),
    ("TypeError", "Exception"),
    ("ValueError", "Exception"),
    // 正则表达式错误（对应 CPython 的 `re.error`，中文名见 tables.rs）。
    ("RegexError", "Exception"),
    ("Warning", "Exception"),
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
];

/// 每个异常的文档字符串（英文名 -> 一句中文说明）。
///
/// 缺省时回落到一句通用说明，保证 `__文档__` 一定有内容。
const DOCS: &[(&str, &str)] = &[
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
pub struct ExceptionRegistry {
    /// 键：英文异常名（`"ValueError"`）。
    types: HashMap<String, Rc<TypeObject>>,
    /// 键：中文异常名（`"值错误"`）。
    by_chinese: HashMap<String, Rc<TypeObject>>,
    /// 中文名 → 英文名：内部比较（`exc_type == "ValueError"`）用。
    en_of_chinese: HashMap<String, String>,
}

/// 给异常类型补上中英文名字与文档。
///
/// 中英文名字都指向类型自身：`捕获 值错误:` 与 `捕获 ValueError:`
/// 找到的是同一个类型对象。
fn install_names(t: &Rc<TypeObject>, en: &str) {
    let zh = spec::exception_chinese(en).unwrap_or(en);
    spec::register_chinese_alias(en, zh);
    let doc = doc_of(en);
    let mut d = t.dict.borrow_mut();
    d.insert(zh.to_string(), Value::Type(t.clone()));
    d.insert("__名字__".to_string(), Value::Str(Rc::from(zh)));
    d.insert("__名称__".to_string(), Value::Str(Rc::from(zh)));
    d.insert("__限定名__".to_string(), Value::Str(Rc::from(zh)));
    d.insert("__文档__".to_string(), Value::Str(Rc::from(doc)));
}

impl ExceptionRegistry {
    /// 构造全部异常类型。
    ///
    /// 依照 [`HIERARCHY`] 的拓扑序逐个建立：基类先建，子类才能把它
    /// 当作直接基类，MRO 也才算得出来。每个类型建好后再补上：
    ///
    /// - 英文名与中文名 → 类型自身（供 `LoadName` 找到异常类）；
    /// - `__名字__` / `__名称__` / `__限定名__` → 英文名字符串；
    /// - `__文档__` → 一句中文说明。
    pub fn new() -> Self {
        let mut reg = ExceptionRegistry {
            types: HashMap::new(),
            by_chinese: HashMap::new(),
            en_of_chinese: HashMap::new(),
        };

        for &(en, parent_en) in HIERARCHY {
            // 根节点（BaseException）没有基类，其余取直接基类。
            let bases: Vec<Rc<TypeObject>> = if parent_en == en {
                Vec::new()
            } else {
                match reg.types.get(parent_en) {
                    Some(p) => vec![p.clone()],
                    None => panic!("异常层级表顺序有误：{} 的基类 {} 尚未建立", en, parent_en),
                }
            };

            // 类型名用中文（用户可见）；英文名只留在注册表里做内部查找。
            let zh = spec::exception_chinese(en).unwrap_or(en);
            let t = match type_new(zh, &bases, HashMap::new(), TypeKind::Exception, false) {
                Ok(t) => t,
                Err(e) => panic!("创建异常类型 {} 失败：{}", en, e),
            };
            install_names(&t, en);
            // 字典补齐后再算一次槽表，`__名称__`、`__文档__` 等槽才有效。
            t.slots.borrow_mut().fill(&t);

            reg.types.insert(en.to_string(), t.clone());
            reg.by_chinese.insert(zh.to_string(), t);
            reg.en_of_chinese.insert(zh.to_string(), en.to_string());
        }

        // `ExceptionGroup` 在 CPython 里是 `class ExceptionGroup(BaseExceptionGroup, Exception)`
        // ——同时是「异常」和「基础异常组」。单基类的层级表表达不了，
        // 这里按 CPython 的 MRO 重建一次，其余元数据保持不变。
        {
            let base_group = reg.types.get("BaseExceptionGroup").unwrap().clone();
            let exception = reg.types.get("Exception").unwrap().clone();
            let t = type_new(
                "异常组",
                &[base_group, exception],
                HashMap::new(),
                TypeKind::Exception,
                false,
            )
            .unwrap_or_else(|e| panic!("重建异常类型 ExceptionGroup 失败：{}", e));
            install_names(&t, "ExceptionGroup");
            t.slots.borrow_mut().fill(&t);
            reg.types.insert("ExceptionGroup".to_string(), t.clone());
            reg.by_chinese.insert("异常组".to_string(), t);
            reg.en_of_chinese.insert("异常组".to_string(), "ExceptionGroup".to_string());
        }

        reg
    }

    /// 按英文名查（也接受中文名，两者等价）。
    pub fn get(&self, name: &str) -> Option<&Rc<TypeObject>> {
        self.types
            .get(name)
            .or_else(|| self.by_chinese.get(name))
    }

    /// 按中文名查。
    pub fn get_chinese(&self, name: &str) -> Option<&Rc<TypeObject>> {
        self.by_chinese.get(name)
    }

    /// 把用户可见的名字（中文或英文）归一成内部英文名。
    ///
    /// 类型对象的名字现在是中文（用户可见），但内部大量比较依赖英文名
    /// （`StopIteration`、`GeneratorExit` 等），抛异常时必须归一。
    pub fn english_name(&self, name: &str) -> String {
        if self.types.contains_key(name) {
            return name.to_string();
        }
        self.en_of_chinese
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }

    /// 全部异常类名（英文），按字母序。
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.types.keys().cloned().collect();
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
    pub fn make_instance(&self, exc_type: &str, message: &str) -> Result<Value, RuntimeError> {
        let t = self.get(exc_type).ok_or_else(|| {
            RuntimeError::new("NameError", format!("未知的异常类型：{}", exc_type))
        })?;

        let mut dict: HashMap<String, Value> = HashMap::new();
        dict.insert("__消息__".to_string(), Value::Str(Rc::from(message)));
        dict.insert(
            "实参".to_string(),
            Value::Tuple(Rc::new(vec![Value::Str(Rc::from(message))])),
        );

        Ok(Value::new_instance(Instance {
            class: t.clone(),
            dict: RefCell::new(dict),
            payload: RefCell::new(None),
        }))
    }
}

impl Default for ExceptionRegistry {
    fn default() -> Self {
        ExceptionRegistry::new()
    }
}

/// 构造一个运行时错误（不注册到任何 VM）。
pub fn error(exc_type: &str, message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(exc_type, message)
}

/// 中文异常名（未知则回退英文名）。
pub fn chinese_name(exc_type: &str) -> String {
    spec::exception_chinese(exc_type)
        .unwrap_or(exc_type)
        .to_string()
}

/// 查文档字符串。
fn doc_of(en: &str) -> &'static str {
    DOCS
        .iter()
        .find(|(e, _)| *e == en)
        .map(|(_, d)| *d)
        .unwrap_or("异常：运行期发生的错误")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 全部异常都能建出来() {
        let reg = ExceptionRegistry::new();
        // 规格表里的异常必须一条不多一条不少地建出来。
        assert_eq!(reg.names().len(), spec::EXCEPTIONS.len());
        assert_eq!(reg.names().len(), 67);
        for &(en, _) in spec::EXCEPTIONS {
            assert!(reg.get(en).is_some(), "缺少异常类型 {}", en);
            assert!(reg.get_chinese(spec::exception_chinese(en).unwrap()).is_some());
        }
    }

    #[test]
    fn 中文名与英文名等价() {
        let reg = ExceptionRegistry::new();
        for &(en, zh) in spec::EXCEPTIONS {
            let by_en = reg.get(en).unwrap();
            let by_zh = reg.get_chinese(zh).unwrap();
            assert!(Rc::ptr_eq(by_en, by_zh), "{} 与 {} 不是同一个类型", en, zh);

            // 运行时 API 只保留中文名：类型字典里只有中文名指向自身。
            let d = by_en.dict.borrow();
            match d.get(zh) {
                Some(Value::Type(x)) => assert!(Rc::ptr_eq(x, by_en)),
                _ => panic!("{} 的字典里没有自身", zh),
            }
            assert!(d.get(en).is_none(), "{} 的字典里不应再有英文名", en);
        }
    }

    #[test]
    fn 层级与项目约定一致() {
        let reg = ExceptionRegistry::new();
        let zh = |en: &str| -> String {
            crate::spec::exception_chinese(en)
                .map(|s| s.to_string())
                .unwrap_or_else(|| en.to_string())
        };
        let base_of = |name: &str| -> String {
            let t = reg.get(name).unwrap();
            let bases = t.bases.borrow();
            assert_eq!(bases.len(), 1, "{} 应当恰有一个直接基类", name);
            let base_name = bases[0].name.borrow().clone();
            base_name
        };

        // 与 CPython 一致的那些层级。
        assert_eq!(base_of("Exception"), zh("BaseException"));
        assert_eq!(base_of("SystemExit"), zh("BaseException"));
        assert_eq!(base_of("KeyboardInterrupt"), zh("BaseException"));
        assert_eq!(base_of("GeneratorExit"), zh("BaseException"));
        assert_eq!(base_of("ValueError"), zh("Exception"));
        assert_eq!(base_of("ZeroDivisionError"), zh("ArithmeticError"));
        assert_eq!(base_of("IndexError"), zh("LookupError"));
        assert_eq!(base_of("FileNotFoundError"), zh("OSError"));
        assert_eq!(base_of("BrokenPipeError"), zh("ConnectionError"));

        // 其余未单列父子关系的异常一律直接继承 Exception。
        assert_eq!(base_of("UnicodeDecodeError"), zh("Exception"));
        assert_eq!(base_of("ModuleNotFoundError"), zh("Exception"));
        assert_eq!(base_of("DeprecationWarning"), zh("Exception"));

        // 根节点没有基类。
        assert!(reg.get("BaseException").unwrap().bases.borrow().is_empty());

        // 表里的每一条都指向真实存在的基类。
        for &(en, base) in HIERARCHY {
            if en == "BaseException" {
                continue;
            }
            assert!(reg.get(base).is_some(), "{} 的基类 {} 不存在", en, base);
        }

        // MRO 里能看到祖先，捕获取代异常时才能被 `捕获 异常:` 接住。
        let mro_names: Vec<String> = {
            let t = reg.get("UnicodeDecodeError").unwrap();
            let mro = t.mro.borrow();
            mro.iter().map(|t| t.name.borrow().clone()).collect()
        };
        assert!(mro_names.contains(&zh("Exception")));
        assert!(mro_names.contains(&zh("BaseException")));

        // 分层的异常也能沿 MRO 被祖先接住。
        let mro_names: Vec<String> = {
            let t = reg.get("BrokenPipeError").unwrap();
            let mro = t.mro.borrow();
            mro.iter().map(|t| t.name.borrow().clone()).collect()
        };
        assert!(mro_names.contains(&zh("ConnectionError")));
        assert!(mro_names.contains(&zh("OSError")));
    }

    #[test]
    fn 实例带着消息与参数() {
        let reg = ExceptionRegistry::new();
        let v = reg.make_instance("ValueError", "值不合适").unwrap();
        let (class_name, message, args) = match &v {
            Value::Instance(i) => {
                let inst = i.borrow();
                let class_name = inst.class.name.borrow().clone();
                let message = match inst.dict.borrow().get("__消息__") {
                    Some(Value::Str(s)) => Some(s.to_string()),
                    _ => None,
                };
                let args = match inst.dict.borrow().get("实参") {
                    Some(Value::Tuple(items)) => {
                        let mut v = Vec::new();
                        for item in items.iter() {
                            match item {
                                Value::Str(s) => v.push(s.to_string()),
                                _ => v.push(String::new()),
                            }
                        }
                        Some(v)
                    }
                    _ => None,
                };
                (class_name, message, args)
            }
            _ => panic!("应当是实例"),
        };
        assert_eq!(class_name, "值错误");
        assert_eq!(message.as_deref(), Some("值不合适"));
        assert_eq!(args, Some(vec!["值不合适".to_string()]));
    }

    #[test]
    fn 未知异常类型报名称错误() {
        let reg = ExceptionRegistry::new();
        let e = reg.make_instance("不存在的异常", "消息").unwrap_err();
        assert_eq!(&*e.exc_type, "NameError");
        assert!(e.message.contains("不存在的异常"));
    }

    #[test]
    fn 中文名回退与错误构造() {
        assert_eq!(chinese_name("ValueError"), "值错误");
        assert_eq!(chinese_name("查无此类"), "查无此类");
        let e = error("KeyError", "找不到键");
        assert_eq!(&*e.exc_type, "KeyError");
        assert_eq!(e.display_name(), "键错误");
        assert_eq!(e.to_string(), "键错误: 找不到键");
    }
}
