//! 语言规格 —— 关键字、魔术方法、内建方法名、异常名。
//!
//! 全部数据来自用户既有的 CPython fork 成果（`python.gram` / `ast_opt.c` /
//! `Objects/*.c` / `sitecustomize.py`），由 `gen_tables.py` 生成到 `tables.rs`。
//!
//! 本模块提供**编译期**的枚举与查找表，避免运行期字符串比较。

#[path = "表.rs"]
pub mod 表;

pub use 表::{DUNDER, EXCEPTIONS, KEYWORDS};

/// 关键字枚举。中文与英文各占一个 `关键字种类`，二者语义完全等价。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum 关键字种类 {
    与, As, 断言, Async, 等待, 跳出, Case, 类, 继续, Def, Del,
    Elif, Else, Except, False, Finally, 循环, From, 全局, 如果, 导入,
    在, 是, 匿名函数, 匹配, None, 非局部, 非, 或, 空语句, 抛出, 返回,
    True, 尝试, 当, 使用, 让出, 不是, 不在,
}

impl 关键字种类 {
    /// 英文写法（用于 `__name__` 之类的自省与 `dis` 输出）。
    pub fn english(self) -> &'static str {
        use 关键字种类::*;
        match self {
            与 => "and", As => "as", 断言 => "assert", Async => "async", 等待 => "await",
            跳出 => "break", Case => "case", 类 => "class", 继续 => "continue",
            Def => "def", Del => "del", Elif => "elif", Else => "else", Except => "except",
            False => "False", Finally => "finally", 循环 => "for", From => "from",
            全局 => "global", 如果 => "if", 导入 => "import", 在 => "in", 是 => "is",
            匿名函数 => "lambda", 匹配 => "match", None => "None", 非局部 => "nonlocal",
            非 => "not", 或 => "or", 空语句 => "pass", 抛出 => "raise", 返回 => "return",
            True => "True", 尝试 => "try", 当 => "while", 使用 => "with", 让出 => "yield",
            不是 => "is not", 不在 => "not in",
        }
    }

    /// 中文写法。
    pub fn chinese(self) -> &'static str {
        use 关键字种类::*;
        match self {
            与 => "与", As => "作为", 断言 => "断言", Async => "异步", 等待 => "等待",
            跳出 => "跳出", Case => "为", 类 => "类", 继续 => "继续",
            Def => "定义", Del => "删除", Elif => "或如", Else => "否则", Except => "捕获",
            False => "假", Finally => "最终", 循环 => "循环", From => "从",
            全局 => "全局", 如果 => "如果", 导入 => "导入", 在 => "在", 是 => "是",
            匿名函数 => "匿名", 匹配 => "匹配", None => "空", 非局部 => "外层",
            非 => "非", 或 => "或", 空语句 => "无操作", 抛出 => "抛出", 返回 => "返回",
            True => "真", 尝试 => "尝试", 当 => "当", 使用 => "使用", 让出 => "让出",
            不是 => "不是", 不在 => "不在",
        }
    }
}

/// 英文关键字 → `关键字种类`。
pub fn kw_from_english(s: &str) -> Option<关键字种类> {
    use 关键字种类::*;
    Some(match s {
        "and" => 与, "as" => As, "assert" => 断言, "async" => Async, "await" => 等待,
        "break" => 跳出, "case" => Case, "class" => 类, "continue" => 继续,
        "def" => Def, "del" => Del, "elif" => Elif, "else" => Else, "except" => Except,
        "False" => False, "finally" => Finally, "for" => 循环, "from" => From,
        "global" => 全局, "if" => 如果, "import" => 导入, "in" => 在, "is" => 是,
        "lambda" => 匿名函数, "match" => 匹配, "None" => None, "nonlocal" => 非局部,
        "not" => 非, "or" => 或, "pass" => 空语句, "raise" => 抛出, "return" => 返回,
        "True" => True, "try" => 尝试, "while" => 当, "with" => 使用, "yield" => 让出,
        "is not" => 不是, "not in" => 不在,
        // 注意：`use 关键字种类::*` 会把 `关键字种类::None` 遮蔽掉 prelude 的 `Option::None`，
        // 这里必须写全 `Option::None`，否则类型不匹配。
        _ => return Option::None,
    })
}

/// 中文关键字 → `关键字种类`。
pub fn kw_from_chinese(s: &str) -> Option<关键字种类> {
    KEYWORDS
        .iter()
        .find(|(zh, _)| *zh == s)
        .and_then(|(_, en)| kw_from_english(en))
}

/// 源语言关键字（只有中文写法）→ `关键字种类`。
///
/// 英文关键字（`if`/`for`/`def`/`True`/`None` 等）已移除：这些单词现在
/// 只是普通标识符。`kw_from_english` 仅作内部映射（中文表 → 关键字种类）使用。
pub fn kw_of(s: &str) -> Option<关键字种类> {
    kw_from_chinese(s)
}

/// 中文魔术方法 → 英文魔术方法。
pub fn dunder_english(zh: &str) -> Option<&'static str> {
    DUNDER.iter().find(|(z, _)| *z == zh).map(|(_, e)| *e)
}

/// 英文魔术方法 → 中文魔术方法。
pub fn dunder_chinese(en: &str) -> Option<&'static str> {
    DUNDER.iter().find(|(_, e)| *e == en).map(|(z, _)| *z)
}

/// 异常类英文名 → 中文名。
pub fn exception_chinese(en: &str) -> Option<&'static str> {
    EXCEPTIONS.iter().find(|(e, _)| *e == en).map(|(_, z)| *z)
}

/// 异常类中文名 → 英文名。
pub fn exception_english(zh: &str) -> Option<&'static str> {
    EXCEPTIONS.iter().find(|(_, z)| *z == zh).map(|(e, _)| *e)
}

// ——— 中文别名提示：英文名 → 中文名（错误诊断用） ———

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static CHINESE_ALIASES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

/// 登记「英文名 → 中文名」，供「没有属性/没有定义/模块未找到」等错误提示用。
pub fn register_chinese_alias(en: &str, cn: &str) {
    if en.is_empty() || cn.is_empty() || en == cn {
        return;
    }
    let m = CHINESE_ALIASES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut g) = m.lock() {
        g.entry(en.to_string()).or_insert_with(|| cn.to_string());
    }
}

/// 查英文名对应的中文名。
pub fn chinese_alias(en: &str) -> Option<String> {
    let m = CHINESE_ALIASES.get()?;
    m.lock().ok()?.get(en).cloned()
}

/// 错误信息后缀：`（中文名是 “大写”）`；没有对应中文名时为空串。
pub fn hint_suffix(name: &str) -> String {
    match chinese_alias(name) {
        Some(cn) if cn != name => format!("（中文名是 “{}”）", cn),
        _ => String::new(),
    }
}

/// 内建模块的 CPython 英文名 → 源语言模块名（导入失败提示用）。
pub const MODULE_HINTS: &[(&str, &str)] = &[
    ("profile", "性能分析"),
    ("cProfile", "性能分析"),
    ("http.server", "网络服务"),
    ("html", "标记"),
    ("xml.etree.ElementTree", "标记"),
    ("string", "文本模板"),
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
    ("string", "字符串常量"),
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
];

/// 模块名提示：英文模块名 → 中文模块名。
pub fn module_chinese_hint(en: &str) -> Option<&'static str> {
    MODULE_HINTS.iter().find(|(e, _)| *e == en).map(|(_, z)| *z)
}

/// 启动时把静态表里的英文名灌进别名表（关键字/异常/魔术方法/模块）。
pub fn seed_chinese_aliases() {
    for (cn, en) in KEYWORDS {
        register_chinese_alias(en, cn);
    }
    for (en, cn) in EXCEPTIONS {
        register_chinese_alias(en, cn);
    }
    for (cn, en) in DUNDER {
        register_chinese_alias(en, cn);
    }
    for (en, cn) in MODULE_HINTS {
        register_chinese_alias(en, cn);
    }
}

