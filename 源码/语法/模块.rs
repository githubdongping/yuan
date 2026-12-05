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
    And, As, Assert, Async, Await, Break, Case, Class, Continue, Def, Del,
    Elif, Else, Except, False, Finally, For, From, Global, If, Import,
    In, Is, Lambda, Match, None, Nonlocal, Not, Or, Pass, Raise, Return,
    True, Try, While, With, Yield, IsNot, NotIn,
}

impl 关键字种类 {
    /// 英文写法（用于 `__name__` 之类的自省与 `dis` 输出）。
    pub fn english(self) -> &'static str {
        use 关键字种类::*;
        match self {
            And => "and", As => "as", Assert => "assert", Async => "async", Await => "await",
            Break => "break", Case => "case", Class => "class", Continue => "continue",
            Def => "def", Del => "del", Elif => "elif", Else => "else", Except => "except",
            False => "False", Finally => "finally", For => "for", From => "from",
            Global => "global", If => "if", Import => "import", In => "in", Is => "is",
            Lambda => "lambda", Match => "match", None => "None", Nonlocal => "nonlocal",
            Not => "not", Or => "or", Pass => "pass", Raise => "raise", Return => "return",
            True => "True", Try => "try", While => "while", With => "with", Yield => "yield",
            IsNot => "is not", NotIn => "not in",
        }
    }

    /// 中文写法。
    pub fn chinese(self) -> &'static str {
        use 关键字种类::*;
        match self {
            And => "与", As => "作为", Assert => "断言", Async => "异步", Await => "等待",
            Break => "跳出", Case => "为", Class => "类", Continue => "继续",
            Def => "定义", Del => "删除", Elif => "或如", Else => "否则", Except => "捕获",
            False => "假", Finally => "最终", For => "循环", From => "从",
            Global => "全局", If => "如果", Import => "导入", In => "在", Is => "是",
            Lambda => "匿名", Match => "匹配", None => "空", Nonlocal => "外层",
            Not => "非", Or => "或", Pass => "无操作", Raise => "抛出", Return => "返回",
            True => "真", Try => "尝试", While => "当", With => "使用", Yield => "让出",
            IsNot => "不是", NotIn => "不在",
        }
    }
}

/// 英文关键字 → `关键字种类`。
pub fn kw_from_english(s: &str) -> Option<关键字种类> {
    use 关键字种类::*;
    Some(match s {
        "and" => And, "as" => As, "assert" => Assert, "async" => Async, "await" => Await,
        "break" => Break, "case" => Case, "class" => Class, "continue" => Continue,
        "def" => Def, "del" => Del, "elif" => Elif, "else" => Else, "except" => Except,
        "False" => False, "finally" => Finally, "for" => For, "from" => From,
        "global" => Global, "if" => If, "import" => Import, "in" => In, "is" => Is,
        "lambda" => Lambda, "match" => Match, "None" => None, "nonlocal" => Nonlocal,
        "not" => Not, "or" => Or, "pass" => Pass, "raise" => Raise, "return" => Return,
        "True" => True, "try" => Try, "while" => While, "with" => With, "yield" => Yield,
        "is not" => IsNot, "not in" => NotIn,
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

