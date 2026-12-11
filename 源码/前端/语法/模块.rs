//! 语言规格 —— 关键字、魔术方法、内建方法名、异常名。
//!
//! 全部数据来自用户既有的 CPython fork 成果（`python.gram` / `ast_opt.c` /
//! `Objects/*.c` / `sitecustomize.py`），由 `gen_tables.py` 生成到 `tables.rs`。
//!
//! 本模块提供**编译期**的枚举与查找表，避免运行期字符串比较。

#[path = "表.rs"]
pub mod 表;

pub use 表::{双下划线表, 异常表, 关键字表};

/// 关键字枚举。中文与英文各占一个 `关键字种类`，二者语义完全等价。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum 关键字种类 {
    与, As, 断言, 异步, 等待, 跳出, 为, 类, 继续, 定义, 删除,
    或如, 否则, 捕获, 假, 最终, 循环, From, 全局, 如果, 导入,
    在, 是, 匿名函数, 匹配, None, 非局部, 非, 或, 空语句, 抛出, 返回,
    真, 尝试, 当, 使用, 让出, 不是, 不在,
}

impl 关键字种类 {
    /// 英文写法（用于 `__name__` 之类的自省与 `dis` 输出）。
    pub fn 英文名(self) -> &'static str {
        use 关键字种类::*;
        match self {
            与 => "and", As => "as", 断言 => "assert", 异步 => "async", 等待 => "await",
            跳出 => "break", 为 => "case", 类 => "class", 继续 => "continue",
            定义 => "def", 删除 => "del", 或如 => "elif", 否则 => "else", 捕获 => "except",
            假 => "False", 最终 => "finally", 循环 => "for", From => "from",
            全局 => "global", 如果 => "if", 导入 => "import", 在 => "in", 是 => "is",
            匿名函数 => "lambda", 匹配 => "match", None => "None", 非局部 => "nonlocal",
            非 => "not", 或 => "or", 空语句 => "pass", 抛出 => "raise", 返回 => "return",
            真 => "True", 尝试 => "try", 当 => "while", 使用 => "with", 让出 => "yield",
            不是 => "is not", 不在 => "not in",
        }
    }

    /// 中文写法。
    pub fn 中文名(self) -> &'static str {
        use 关键字种类::*;
        match self {
            与 => "与", As => "作为", 断言 => "断言", 异步 => "异步", 等待 => "等待",
            跳出 => "跳出", 为 => "为", 类 => "类", 继续 => "继续",
            定义 => "定义", 删除 => "删除", 或如 => "或如", 否则 => "否则", 捕获 => "捕获",
            假 => "False", 最终 => "最终", 循环 => "循环", From => "从",
            全局 => "全局", 如果 => "如果", 导入 => "导入", 在 => "在", 是 => "是",
            匿名函数 => "匿名", 匹配 => "匹配", None => "空", 非局部 => "外层",
            非 => "非", 或 => "或", 空语句 => "无操作", 抛出 => "抛出", 返回 => "返回",
            真 => "True", 尝试 => "尝试", 当 => "当", 使用 => "使用", 让出 => "让出",
            不是 => "不是", 不在 => "不在",
        }
    }
}

/// 英文关键字 → `关键字种类`。
pub fn 从英文关键字(s: &str) -> Option<关键字种类> {
    use 关键字种类::*;
    Some(match s {
        "and" => 与, "as" => As, "assert" => 断言, "async" => 异步, "await" => 等待,
        "break" => 跳出, "case" => 为, "class" => 类, "continue" => 继续,
        "def" => 定义, "del" => 删除, "elif" => 或如, "else" => 否则, "except" => 捕获,
        "False" => 假, "finally" => 最终, "for" => 循环, "from" => From,
        "global" => 全局, "if" => 如果, "import" => 导入, "in" => 在, "is" => 是,
        "lambda" => 匿名函数, "match" => 匹配, "None" => None, "nonlocal" => 非局部,
        "not" => 非, "or" => 或, "pass" => 空语句, "raise" => 抛出, "return" => 返回,
        "True" => 真, "try" => 尝试, "while" => 当, "with" => 使用, "yield" => 让出,
        "is not" => 不是, "not in" => 不在,
        // 注意：`use 关键字种类::*` 会把 `关键字种类::None` 遮蔽掉 prelude 的 `Option::None`，
        // 这里必须写全 `Option::None`，否则类型不匹配。
        _ => return Option::None,
    })
}

/// 中文关键字 → `关键字种类`。
pub fn 从中文关键字(s: &str) -> Option<关键字种类> {
    关键字表
        .iter()
        .find(|(中文值, _)| *中文值 == s)
        .and_then(|(_, 英文值)| 从英文关键字(英文值))
}

/// 源语言关键字（只有中文写法）→ `关键字种类`。
///
/// 英文关键字（`if`/`for`/`def`/`真`/`None` 等）已移除：这些单词现在
/// 只是普通标识符。`从英文关键字` 仅作内部映射（中文表 → 关键字种类）使用。
pub fn 关键字自(s: &str) -> Option<关键字种类> {
    从中文关键字(s)
}

/// 中文魔术方法 → 英文魔术方法。
pub fn 双下划线英文(中文值: &str) -> Option<&'static str> {
    双下划线表.iter().find(|(z, _)| *z == 中文值).map(|(_, e)| *e)
}

/// 英文魔术方法 → 中文魔术方法。
pub fn 双下划线中文(英文值: &str) -> Option<&'static str> {
    双下划线表.iter().find(|(_, e)| *e == 英文值).map(|(z, _)| *z)
}

/// 异常类英文名 → 中文名。
pub fn 异常中文名(英文值: &str) -> Option<&'static str> {
    异常表.iter().find(|(e, _)| *e == 英文值).map(|(_, z)| *z)
}

/// 异常类中文名 → 英文名。
pub fn 异常英文名(中文值: &str) -> Option<&'static str> {
    异常表.iter().find(|(_, z)| *z == 中文值).map(|(e, _)| *e)
}

// ——— 中文别名提示：英文名 → 中文名（错误诊断用） ———

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static 中文别名: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

/// 登记「英文名 → 中文名」，供「没有属性/没有定义/模块未找到」等错误提示用。
pub fn 登记中文别名(英文值: &str, 中文值2: &str) {
    if 英文值.is_empty() || 中文值2.is_empty() || 英文值 == 中文值2 {
        return;
    }
    let m = 中文别名.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut g) = m.lock() {
        g.entry(英文值.to_string()).or_insert_with(|| 中文值2.to_string());
    }
}

/// 查英文名对应的中文名。
pub fn 取中文别名(英文值: &str) -> Option<String> {
    let m = 中文别名.get()?;
    m.lock().ok()?.get(英文值).cloned()
}

/// 全部「英文名 → 中文名」对照（语言服务要拿英文内建名当「已定义」用）。
pub fn 全部中文别名() -> Vec<(String, String)> {
    let mut 结果 = Vec::new();
    if let Some(m) = 中文别名.get() {
        if let Ok(g) = m.lock() {
            结果 = g.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        }
    }
    结果.sort();
    结果
}

/// 错误信息后缀：`（中文名是 “大写”）`；没有对应中文名时为空串。
pub fn 提示后缀(名称: &str) -> String {
    match 取中文别名(名称) {
        Some(中文值2) if 中文值2 != 名称 => format!("（中文名是 “{}”）", 中文值2),
        _ => String::new(),
    }
}

/// 内建模块的 CPython 英文名 → 源语言模块名（导入失败提示用）。
pub const 模块提示: &[(&str, &str)] = &[
    ("性能", "性能分析"),
    ("cProfile", "性能分析"),
    ("http.server", "网络服务"),
    ("html", "标记"),
    ("xml.etree.ElementTree", "标记"),
    ("字符串", "文本模板"),
    ("urllib.request", "网络请求"),
    ("math", "数学"),
    ("time", "时间"),
    ("random", "随机"),
    ("io", "文件"),
    ("path", "路径"),
    ("sys", "系统"),
    ("json", "数据交换"),
    ("JSON", "数据交换"),
    ("datetime", "日期"),
    ("itertools", "迭代工具"),
    ("collections", "集合工具"),
    ("re", "正则"),
    ("functools", "函数工具"),
    ("csv", "表格"),
    ("CSV", "表格"),
    ("pathlib", "路径库"),
    ("statistics", "统计"),
    ("calendar", "日历"),
    ("base64", "编码"),
    ("binascii", "编码"),
    ("hashlib", "哈希"),
    ("struct", "结构化"),
    ("copy", "复制"),
    ("pickle", "序列化"),
    ("configparser", "配置"),
    ("textwrap", "文本包装"),
    ("pprint", "美化打印"),
    ("字符串", "字符串常量"),
    ("queue", "队列"),
    ("enum", "枚举"),
    ("dataclasses", "数据类"),
    ("urllib", "网络请求"),
    ("urllib.request", "网络请求"),
    ("sched", "调度"),
    ("selectors", "选择器"),
    ("dis", "反汇编"),
    ("venv", "虚拟环境"),
    ("enum", "枚举"),
    ("dataclasses", "数据类"),
    ("urllib", "网络请求"),
    ("urllib.request", "网络请求"),
    ("sched", "调度"),
    ("selectors", "选择器"),
    ("ctypes", "动态库"),
];

/// 模块名提示：英文模块名 → 中文模块名。
pub fn 模块中文提示(英文值: &str) -> Option<&'static str> {
    模块提示.iter().find(|(e, _)| *e == 英文值).map(|(_, z)| *z)
}

/// 启动时把静态表里的英文名灌进别名表（关键字/异常/魔术方法/模块）。
pub fn 植入中文别名() {
    for (中文值2, 英文值) in 关键字表 {
        登记中文别名(英文值, 中文值2);
    }
    for (英文值, 中文值2) in 异常表 {
        登记中文别名(英文值, 中文值2);
    }
    for (中文值2, 英文值) in 双下划线表 {
        登记中文别名(英文值, 中文值2);
    }
    for (英文值, 中文值2) in 模块提示 {
        登记中文别名(英文值, 中文值2);
    }
}

