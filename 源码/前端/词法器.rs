//! 词法分析器 —— 对应 CPython 的 `解析器对象/tokenizer.c`。
//!
//! 与英文 Python 相比有三处不同，这三处决定了本文件的大部分设计：
//!
//! 1. **关键字只有中文**：词法层直接查中文关键字表得到 [`关键字种类`]；英文关键字
//!    （`if`/`for`/`def`/`真`/`None` ……）已移除，按普通标识符处理。
//! 2. **符号只认半角**：`（`、`，`、`：` 等全角标点在代码里按非法字符报错
//!    （`全角提示` 只用于给出「请改用半角」的提示）；**字符串字面量
//!    内部原样保留**（`"，"` 仍是全角逗号）。
//! 3. **f-字符串**：替换字段 `{表达式}` 里的代码用**同一个词法器**递归
//!    处理，因此字段内部同样支持中文关键字、嵌套 f-字符串 等一切特性。

use std::rc::Rc;

use crate::错误::编译错误;
use crate::语法规范::{self, 关键字种类};

// ---------------------------------------------------------------------------
// 公共类型
// ---------------------------------------------------------------------------

/// 记号种类。
#[derive(Clone, Debug, PartialEq)]
pub enum 记号种类 {
    /// 标识符（允许 Unicode 汉字，例如 `矩形`）。
    名字(String),
    /// 关键字（只有中文写法）。
    关键字实参(关键字种类),
    /// 整数字面量。
    整数(i64),
    /// 超出 i64 范围的整数字面量（十进制文本，正数）。
    大整数文本(String),
    /// 浮点数字面量。
    浮点(f64),
    /// 虚数字面量（`2j`，等价于 `复数(0, 2)`）。
    虚数(f64),
    /// 字符串字面量（已完成转义解码）。
    文本(String),
    /// f-字符串 字面量。
    格式文本(Vec<格式化段>),
    /// 运算符与分隔符。
    操作(String),
    /// 逻辑行结束。
    换行,
    /// 缩进层级增加。
    缩进,
    /// 缩进层级减少。
    取消缩进,
    /// 文件结束标记。
    结束标记,
}

/// 一个词法记号。
#[derive(Clone, Debug, PartialEq)]
pub struct 记号 {
    /// 记号种类。
    pub 种类: 记号种类,
    /// 行号（1 起）。
    pub 行: u32,
    /// 列号（1 起）。
    pub 列: u32,
}

/// f-字符串 片段的种类。
#[derive(Clone, Debug, PartialEq)]
pub enum 格式化段种类 {
    /// 字面文本（`{{`/`}}` 已还原成单个大括号）。
    字面(String),
    /// 替换字段 `{表达式}`。
    表达式 {
        /// 表达式词法分析的结果，可直接交给语法分析器。
        记号表: Vec<记号>,
        /// 转换符：`r` / `s` / `a`。
        转换: Option<char>,
        /// 格式规格 `{表达式:>10}`，同样按嵌套规则切分。
        说明: Option<Vec<格式化段>>,
    },
}

/// f-字符串 的一个片段。
#[derive(Clone, Debug, PartialEq)]
pub struct 格式化段 {
    /// 片段内容。
    pub 种类: 格式化段种类,
}

// ---------------------------------------------------------------------------
// 规格表
// ---------------------------------------------------------------------------

/// 制表符展开宽度（CPython 规则：一个 Tab 推进到下一个 8 的倍数）。
const 制表符宽度: u32 = 8;

/// 常见全角符号 → 半角符号的对照表。
///
/// 代码里的符号只接受半角；这张表只用来在报错时提示「请改用半角」，
/// **不会**把全角符号折叠成半角（字符串字面量内部的字符也一律原样保留）。
const 全角提示: &[(char, char)] = &[
    // 中文常用标点
    ('，', ','),
    ('；', ';'),
    ('：', ':'),
    ('（', '('),
    ('）', ')'),
    ('【', '['),
    ('】', ']'),
    ('、', ','),
    // 全角运算符
    ('＝', '='),
    ('．', '.'),
    ('－', '-'),
    ('＋', '+'),
    ('＊', '*'),
    ('／', '/'),
    ('％', '%'),
    ('＜', '<'),
    ('＞', '>'),
    ('｜', '|'),
    ('＆', '&'),
    ('＾', '^'),
    ('～', '~'),
    ('＠', '@'),
    ('！', '!'),
    ('？', '?'),
    ('［', '['),
    ('］', ']'),
    ('｛', '{'),
    ('｝', '}'),
    ('＃', '#'),
];

/// 运算符表。
///
/// 按长度降序排列，保证最长匹配优先：`**=` 必须先于 `**` 匹配，
/// `//=` 必须先于 `//` 匹配，否则 `a **= b` 会被切成 `*` `*= b`。
const 运算符: &[&str] = &[
    // 三字符
    "**=", "//=", "<<=", ">>=",
    // 两字符
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "@=", "&=", "|=", "^=", ":=", "->", "**", "//", "<<", ">>",
    // 单字符
    "+", "-", "*", "/", "%", "@", "&", "|", "^", "~", "<", ">", "=", ".", ",", ":", ";", "(", ")", "[", "]", "{", "}",
];

/// 合法的字符串前缀组合（`r`/`b`/`u`/`f` 及其合法搭配）。
const 文本前缀: &[&str] = &[
    "", "r", "R", "b", "B", "u", "U", "f", "F", //
    "rb", "rB", "Rb", "RB", "br", "bR", "Br", "BR", //
    "rf", "rF", "Rf", "RF", "fr", "fR", "Fr", "FR",
];

// ---------------------------------------------------------------------------
// 词法分析器
// ---------------------------------------------------------------------------

/// 字符串前缀。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct 文本前缀 {
    /// 原始字符串：不处理转义。
    原文: bool,
    /// 字节串字面量。
    字节: bool,
    /// f-字符串。
    格式化串: bool,
}

/// 词法分析器内部状态。
struct 词法分析器 {
    /// 报错时使用的文件名。
    文件名: Rc<str>,
    /// 源码字符（已把 `\r\n` / `\r` 统一成 `\n`）。
    chars: Vec<char>,
    /// 当前游标。
    位置: usize,
    /// 当前行号（1 起，相对 `line_base`）。
    行: u32,
    /// 当前列号（1 起）。
    列: u32,
    /// 记号流。
    记号表: Vec<记号>,
    /// 缩进栈，栈底恒为 0。
    缩进表: Vec<u32>,
    /// 括号深度：大于 0 时换行不产生任何记号。
    括号深度: u32,
    /// 是否位于物理行首（用于计算缩进）。
    行首: bool,
    /// 行号基准：嵌套词法分析（f-字符串 字段）时用来把行号对齐回原文件。
    行基址: u32,
    /// 当前记号的起始行（相对 `line_base`）。
    记号行: u32,
    /// 当前记号的起始列（1 起）。
    记号列: u32,
}

impl 词法分析器 {
    /// 新建词法分析器。
    fn 新建(来源: &str, 文件名值: &str) -> Self {
        // 先把换行统一成 `\n`，否则 Windows 的 `\r\n` 会让列号错位。
        let mut chars: Vec<char> = Vec::with_capacity(来源.len());
        let mut 迭代项 = 来源.chars().peekable();
        while let Some(c) = 迭代项.next() {
            if c == '\r' {
                if 迭代项.peek() == Some(&'\n') {
                    let _ = 迭代项.next();
                }
                chars.push('\n');
            } else {
                chars.push(c);
            }
        }
        词法分析器 {
            文件名: Rc::from(文件名值),
            chars,
            位置: 0,
            行: 1,
            列: 1,
            记号表: Vec::new(),
            缩进表: vec![0],
            括号深度: 0,
            行首: true,
            行基址: 1,
            记号行: 1,
            记号列: 1,
        }
    }

    // -- 基础游标操作 ---------------------------------------------------

    /// 当前字符。
    fn 当前(&self) -> Option<char> {
        self.chars.get(self.位置).copied()
    }

    /// 从当前位置往后第 `n` 个字符。
    fn 在位置预看(&self, n: usize) -> Option<char> {
        self.chars.get(self.位置 + n).copied()
    }

    /// 前进一个字符并更新行列。
    fn 前进(&mut self) -> Option<char> {
        let c = self.chars.get(self.位置).copied()?;
        self.位置 += 1;
        if c == '\n' {
            self.行 += 1;
            self.列 = 1;
        } else {
            self.列 += 1;
        }
        Some(c)
    }

    /// 构造编译期错误。
    fn 错误(&self, 消息值: impl Into<String>) -> 编译错误 {
        编译错误 {
            消息: 消息值.into(),
            文件: self.文件名.clone(),
            行: self.行 + self.行基址 - 1,
            列: self.列,
        }
    }

    /// 压入一个记号。
    ///
    /// 行列取**记号起点**（`tok_line` / `tok_col`），而不是扫描完之后的
    /// 游标位置——否则 `x` 这样的单字符记号会被记到第 2 列。
    fn 压入(&mut self, 种类2: 记号种类) {
        let 记号值 = 记号 {
            种类: 种类2,
            行: self.记号行 + self.行基址 - 1,
            列: self.记号列,
        };
        self.记号表.push(记号值);
    }

    // -- 主循环 ---------------------------------------------------------

    /// 执行完整的词法分析。
    fn 运行(&mut self) -> Result<(), 编译错误> {
        loop {
            // 物理行首：先算缩进，再决定这一行是否真的开始一条语句。
            if self.括号深度 == 0 && self.行首 {
                let 宽度 = self.测量缩进();
                match self.当前() {
                    // 文件结束
                    None => break,
                    // 纯注释行：整行忽略
                    Some('#') => {
                        self.跳过注释();
                        self.跳过行尾();
                        continue;
                    }
                    // 空行：整行忽略
                    Some('\n') => {
                        self.前进();
                        continue;
                    }
                    _ => {}
                }
                self.记号行 = self.行;
                self.记号列 = self.列;
                self.处理缩进(宽度)?;
                self.行首 = false;
            }

            // 记号起点：随后所有 `push` 都用它作为行列。
            self.记号行 = self.行;
            self.记号列 = self.列;

            let c = match self.当前() {
                None => break,
                Some(c) => c,
            };

            match c {
                // 行内空白
                ' ' | '\t' | '\x0c' => {
                    self.前进();
                }
                // 换行
                '\n' => {
                    self.前进();
                    if self.括号深度 > 0 {
                        // 括号内的隐式续行：不产生任何记号
                    } else {
                        self.压入(记号种类::换行);
                        self.行首 = true;
                    }
                }
                // 注释
                '#' => self.跳过注释(),
                // 显式续行
                '\\' => self.行延续()?,
                // 字符串（可能带前缀）
                '\'' | '"' => {
                    let 记号值 = self.词法字符串(文本前缀::default())?;
                    self.压入(记号值.种类);
                }
                // 数字
                '0'..='9' => self.词法数字()?,
                // 前导小数点，例如 `.5`
                '.' if matches!(self.在位置预看(1), Some(c) if c.is_ascii_digit()) => self.词法数字()?,
                // 标识符 / 关键字 / 带前缀的字符串
                c if 是标识符开头(c) => {
                    if let Some((前缀, len)) = self.尝试字符串前缀() {
                        let 记号值 = self.带前缀词法字符串(前缀, len)?;
                        self.压入(记号值.种类);
                    } else {
                        self.词法名字或关键字();
                    }
                }
                // 运算符
                _ => self.词法运算符()?,
            }
        }
        self.完成();
        Ok(())
    }

    /// 收尾：补 换行、补齐 取消缩进、压入 结束标记。
    fn 完成(&mut self) {
        let 结束集使用值换行值 = matches!(self.记号表.last().map(|t| &t.种类), Some(记号种类::换行));
        // 只有注释或空白的文件不产生任何语句行，也就不能有换行记号，
        // 否则解析器会把它当成一条空语句。
        if !结束集使用值换行值 && !self.记号表.is_empty() {
            self.压入(记号种类::换行);
        }
        // 栈底恒为 0，所以这里弹出的个数就是缩进层数。
        while self.缩进表.len() > 1 {
            self.缩进表.pop();
            self.压入(记号种类::取消缩进);
        }
        self.压入(记号种类::结束标记);
    }

    // -- 缩进 -----------------------------------------------------------

    /// 计算当前物理行的缩进宽度（以空格为单位，Tab 展开为 8）。
    fn 测量缩进(&mut self) -> u32 {
        let mut 宽度 = 0u32;
        while let Some(c) = self.当前() {
            match c {
                ' ' => {
                    宽度 += 1;
                    self.前进();
                }
                '\t' => {
                    宽度 = (宽度 / 制表符宽度 + 1) * 制表符宽度;
                    self.前进();
                }
                // 换页符按 CPython 规则重置列计数
                '\x0c' => {
                    宽度 = 0;
                    self.前进();
                }
                _ => break,
            }
        }
        宽度
    }

    /// 根据缩进宽度发出 缩进 / 取消缩进。
    fn 处理缩进(&mut self, 宽度: u32) -> Result<(), 编译错误> {
        let 栈顶 = self.缩进表.last().copied().unwrap_or(0);
        if 宽度 > 栈顶 {
            self.缩进表.push(宽度);
            self.压入(记号种类::缩进);
        } else if 宽度 < 栈顶 {
            while self.缩进表.last().copied().unwrap_or(0) > 宽度 {
                self.缩进表.pop();
                self.压入(记号种类::取消缩进);
            }
            if self.缩进表.last().copied().unwrap_or(0) != 宽度 {
                return Err(self.错误(format!(
                    "缩进不一致：第 {} 列的缩进与任何外层缩进层级都不匹配",
                    宽度 + 1
                )));
            }
        }
        Ok(())
    }

    /// 跳过注释（不吞掉行尾换行）。
    fn 跳过注释(&mut self) {
        while let Some(c) = self.当前() {
            if c == '\n' {
                break;
            }
            self.前进();
        }
    }

    /// 跳过行尾换行（如果有）。
    fn 跳过行尾(&mut self) {
        if self.当前() == Some('\n') {
            self.前进();
        }
    }

    /// 处理反斜杠续行。
    fn 行延续(&mut self) -> Result<(), 编译错误> {
        self.前进(); // 反斜杠
        // 允许换行前有尾随空白
        while matches!(self.当前(), Some(' ') | Some('\t')) {
            self.前进();
        }
        match self.当前() {
            Some('\n') => {
                self.前进();
                Ok(())
            }
            None => Err(self.错误("反斜杠续行之后缺少换行")),
            Some(c) => Err(self.错误(format!("反斜杠之后必须是换行，却遇到 '{}'", c))),
        }
    }

    // -- 标识符与关键字 -------------------------------------------------

    /// 扫描标识符；恰好是中文关键字则产出 `关键字实参`（英文关键字已移除）。
    fn 词法名字或关键字(&mut self) {
        let 起点 = self.位置;
        while let Some(c) = self.当前() {
            if 是标识符延续(c) {
                self.前进();
            } else {
                break;
            }
        }
        let 文本错误: String = self.chars[起点..self.位置].iter().collect();
        match 语法规范::关键字自(&文本错误) {
            Some(kw) => self.压入(记号种类::关键字实参(kw)),
            None => self.压入(记号种类::名字(文本错误)),
        }
    }

    // -- 运算符 ---------------------------------------------------------

    /// 第 `n` 个字符（不做任何归一化：符号必须是半角）。
    fn 在位置归一(&self, n: usize) -> Option<char> {
        self.chars.get(self.位置 + n).copied()
    }

    /// 从当前位置开始是否匹配给定运算符。
    fn 在位置匹配(&self, 操作: &str) -> bool {
        for (i, oc) in 操作.chars().enumerate() {
            match self.在位置归一(i) {
                Some(c) if c == oc => {}
                _ => return false,
            }
        }
        true
    }

    /// 扫描一个运算符或分隔符。
    fn 词法运算符(&mut self) -> Result<(), 编译错误> {
        for 操作 in 运算符 {
            if self.在位置匹配(操作) {
                for _ in 0..操作.chars().count() {
                    self.前进();
                }
                // 括号深度：括号内的换行不产生 换行/缩进/取消缩进。
                match *操作 {
                    "(" | "[" | "{" => self.括号深度 += 1,
                    ")" | "]" | "}" => self.括号深度 = self.括号深度.saturating_sub(1),
                    _ => {}
                }
                self.压入(记号种类::操作((*操作).to_string()));
                return Ok(());
            }
        }
        let c = self.当前().unwrap_or('?');
        if let Some(half) = 全角转半角(c) {
            return Err(self.错误(format!(
                "非法的全角符号 '{}'，请改用半角符号 '{}'",
                c, half
            )));
        }
        Err(self.错误(format!("非法字符 '{}'", c)))
    }

    // -- 数字 -----------------------------------------------------------

    /// 扫描数字字面量。
    fn 词法数字(&mut self) -> Result<(), 编译错误> {
        let 起点 = self.位置;
        // 0x / 0o / 0b 前缀
        if self.当前() == Some('0') {
            let 进制 = match self.在位置预看(1) {
                Some('x') | Some('X') => Some(16),
                Some('o') | Some('O') => Some(8),
                Some('b') | Some('B') => Some(2),
                _ => None,
            };
            if let Some(进制) = 进制 {
                self.前进();
                self.前进();
                let 数据起点 = self.位置;
                while let Some(c) = self.当前() {
                    if c == '_' || c.is_ascii_alphanumeric() {
                        self.前进();
                    } else {
                        break;
                    }
                }
                let 数字集: String = self.chars[数据起点..self.位置]
                    .iter()
                    .copied()
                    .filter(|c| *c != '_')
                    .collect();
                if 数字集.is_empty() {
                    return Err(self.错误("数字字面量缺少有效数字"));
                }
                if !数字集.chars().all(|c| c.is_digit(进制)) {
                    return Err(self.错误("数字字面量的数字与进制不匹配"));
                }
                match i64::from_str_radix(&数字集, 进制) {
                    Ok(值) => self.压入(记号种类::整数(值)),
                    Err(_) => match crate::大整数::大整数::从文本基数(&数字集, 进制 as u32) {
                        Some(大) => self.压入(记号种类::大整数文本(大.到文本())),
                        None => return Err(self.错误("整数字面量超出 64 位有符号整数范围")),
                    },
                }
                return Ok(());
            }
        }

        let mut 是否浮点 = false;
        while let Some(c) = self.当前() {
            if c.is_ascii_digit() || c == '_' {
                self.前进();
            } else {
                break;
            }
        }
        if self.当前() == Some('.') {
            是否浮点 = true;
            self.前进();
            while let Some(c) = self.当前() {
                if c.is_ascii_digit() || c == '_' {
                    self.前进();
                } else {
                    break;
                }
            }
        }
        if matches!(self.当前(), Some('e') | Some('E')) {
            是否浮点 = true;
            self.前进();
            if matches!(self.当前(), Some('+') | Some('-')) {
                self.前进();
            }
            let mut any = false;
            while let Some(c) = self.当前() {
                if c.is_ascii_digit() || c == '_' {
                    any = true;
                    self.前进();
                } else {
                    break;
                }
            }
            if !any {
                return Err(self.错误("浮点数指数部分缺少数字"));
            }
        }

        let 文本错误: String = self.chars[起点..self.位置]
            .iter()
            .copied()
            .filter(|c| *c != '_')
            .collect();
        if 文本错误.is_empty() {
            return Err(self.错误("数字字面量缺少有效数字"));
        }
        if matches!(self.当前(), Some('j') | Some('J')) {
            self.前进();
            let 幅值: f64 = 文本错误
                .parse()
                .map_err(|_| self.错误("虚数字面量无效"))?;
            self.压入(记号种类::虚数(幅值));
            return Ok(());
        }
        if 是否浮点 {
            let 值: f64 = 文本错误.parse().map_err(|_| self.错误("浮点数字面量无效"))?;
            self.压入(记号种类::浮点(值));
        } else {
            match 文本错误.parse::<i64>() {
                Ok(值) => self.压入(记号种类::整数(值)),
                Err(_) => self.压入(记号种类::大整数文本(文本错误.clone())),
            }
        }
        Ok(())
    }

    // -- 字符串 ---------------------------------------------------------

    /// 判断当前位置是否是字符串前缀，返回前缀与它占用的字符数。
    fn 尝试字符串前缀(&self) -> Option<(文本前缀, usize)> {
        let 计数零 = self.在位置归一(0)?;
        if !matches!(计数零, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
            return None;
        }
        let mut 文本错误 = String::new();
        文本错误.push(计数零);
        if let Some(c1) = self.在位置归一(1) {
            if matches!(c1, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
                文本错误.push(c1);
            }
        }
        // 非法组合（例如 `fb`）不当作前缀，退回标识符处理。
        if !文本前缀.contains(&文本错误.as_str()) {
            return None;
        }
        // 前缀必须紧跟引号。
        match self.在位置归一(文本错误.chars().count()) {
            Some(q) if q == '\'' || q == '"' => {}
            _ => return None,
        }
        let 前缀 = 文本前缀 {
            原文: 文本错误.contains('r') || 文本错误.contains('R'),
            字节: 文本错误.contains('b') || 文本错误.contains('B'),
            格式化串: 文本错误.contains('f') || 文本错误.contains('F'),
        };
        Some((前缀, 文本错误.chars().count()))
    }

    /// 扫描一个不带前缀的字符串。
    fn 词法字符串(&mut self, 前缀: 文本前缀) -> Result<记号, 编译错误> {
        self.带前缀词法字符串(前缀, 0)
    }

    /// 扫描一个字符串（含前缀）。
    fn 带前缀词法字符串(&mut self, 前缀: 文本前缀, prefix_len: usize) -> Result<记号, 编译错误> {
        let 行号 = self.行;
        let 列2 = self.列;
        for _ in 0..prefix_len {
            self.前进();
        }
        let 引号 = match self.当前() {
            Some(q) => q,
            None => return Err(self.错误("未闭合的字符串字面量")),
        };
        self.前进();
        // 三引号
        let 三重 = self.当前() == Some(引号) && self.在位置预看(1) == Some(引号);
        if 三重 {
            self.前进();
            self.前进();
        }

        let 种类2 = if 前缀.格式化串 {
            let 段集 = self.词法f字符串主体(前缀.原文, 三重, 引号)?;
            记号种类::格式文本(段集)
        } else {
            if 前缀.字节 {
                // TODO(bytes)：字节串字面量目前按普通字符串处理并解码成文本，
                // 等 `值::字节串` 就绪后应改为保存原始字节。
            }
            let 文本错误 = self.词法字符串主体(前缀.原文, 三重, 引号)?;
            记号种类::文本(文本错误)
        };
        Ok(记号 {
            种类: 种类2,
            行: 行号 + self.行基址 - 1,
            列: 列2,
        })
    }

    /// 读取固定位数的十六进制数字（用于 `\xNN`、`\uNNNN`）。
    fn 读十六进制(&mut self, n: usize) -> Result<char, 编译错误> {
        let mut 值: u32 = 0;
        for _ in 0..n {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的字符串字面量")),
                Some(c) => c,
            };
            let 数字 = match c.to_digit(16) {
                Some(d) => d,
                None => return Err(self.错误("无效的十六进制转义序列")),
            };
            值 = 值 * 16 + 数字;
            self.前进();
        }
        Ok(char::from_u32(值).unwrap_or('\u{fffd}'))
    }

    /// 处理一个转义序列并追加到 `out`。
    ///
    /// 调用时当前字符是反斜杠；返回 `false` 表示这是一个续行转义（不产生字符）。
    fn 推入转义(&mut self, 输出: &mut String) -> Result<bool, 编译错误> {
        self.前进(); // 反斜杠
        let e = match self.当前() {
            None => return Err(self.错误("未闭合的字符串字面量")),
            Some(e) => e,
        };
        self.前进();
        match e {
            'n' => 输出.push('\n'),
            't' => 输出.push('\t'),
            'r' => 输出.push('\r'),
            '\\' => 输出.push('\\'),
            '\'' => 输出.push('\''),
            '"' => 输出.push('"'),
            '0' => 输出.push('\0'),
            'a' => 输出.push('\x07'),
            'b' => 输出.push('\x08'),
            'f' => 输出.push('\x0c'),
            'v' => 输出.push('\x0b'),
            '\n' => return Ok(false), // 续行
            'x' => 输出.push(self.读十六进制(2)?),
            'u' => 输出.push(self.读十六进制(4)?),
            'U' => 输出.push(self.读十六进制(8)?),
            其他 => {
                // 未知转义：与 CPython 一致，原样保留反斜杠
                输出.push('\\');
                输出.push(其他);
            }
        }
        Ok(true)
    }

    /// 扫描普通字符串的正文（不含引号）。
    fn 词法字符串主体(&mut self, 原文: bool, 三重: bool, 引号: char) -> Result<String, 编译错误> {
        let mut 输出 = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的字符串字面量")),
                Some(c) => c,
            };
            if c == 引号 {
                if 三重 {
                    if self.当前() == Some(引号) && self.在位置预看(1) == Some(引号) {
                        self.前进();
                        self.前进();
                        self.前进();
                        return Ok(输出);
                    }
                    // 三引号内部的单个引号只是内容
                    输出.push(引号);
                    self.前进();
                    continue;
                }
                self.前进();
                return Ok(输出);
            }
            if c == '\\' {
                if 原文 {
                    // 原始字符串：反斜杠与其后的字符都原样保留
                    输出.push('\\');
                    self.前进();
                    if let Some(c2) = self.当前() {
                        输出.push(c2);
                        self.前进();
                    }
                    continue;
                }
                self.推入转义(&mut 输出)?;
                continue;
            }
            if c == '\n' && !三重 {
                return Err(self.错误("未闭合的字符串字面量"));
            }
            输出.push(c);
            self.前进();
        }
    }

    // -- f-字符串 --------------------------------------------------------

    /// 扫描 f-字符串 正文，返回片段序列。
    fn 词法f字符串主体(&mut self, 原文: bool, 三重: bool, 引号: char) -> Result<Vec<格式化段>, 编译错误> {
        let mut 段集: Vec<格式化段> = Vec::new();
        let mut 字面量值 = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-字符串 字面量")),
                Some(c) => c,
            };
            // 结束引号
            if c == 引号 {
                if 三重 {
                    if self.当前() == Some(引号) && self.在位置预看(1) == Some(引号) {
                        self.前进();
                        self.前进();
                        self.前进();
                        break;
                    }
                    // 三引号内部的单个引号只是内容
                    字面量值.push(引号);
                    self.前进();
                    continue;
                }
                self.前进();
                break;
            }
            match c {
                // 转义
                '\\' => {
                    if 原文 {
                        字面量值.push('\\');
                        self.前进();
                        if let Some(c2) = self.当前() {
                            字面量值.push(c2);
                            self.前进();
                        }
                    } else {
                        self.推入转义(&mut 字面量值)?;
                    }
                }
                // 转义大括号
                '{' if self.在位置预看(1) == Some('{') => {
                    字面量值.push('{');
                    self.前进();
                    self.前进();
                }
                '}' if self.在位置预看(1) == Some('}') => {
                    字面量值.push('}');
                    self.前进();
                    self.前进();
                }
                // 替换字段
                '{' => {
                    let (seg, 自身值文档) = self.词法f字符串字段(原文)?;
                    if !字面量值.is_empty() {
                        段集.push(格式化段 {
                            种类: 格式化段种类::字面(std::mem::take(&mut 字面量值)),
                        });
                    }
                    if let Some(前缀) = 自身值文档 {
                        段集.push(格式化段 {
                            种类: 格式化段种类::字面(前缀),
                        });
                    }
                    段集.push(seg);
                }
                // 单独的右大括号是语法错误
                '}' => return Err(self.错误("f-字符串 中出现多余的 '}'")),
                '\n' if !三重 => return Err(self.错误("未闭合的 f-字符串 字面量")),
                _ => {
                    字面量值.push(c);
                    self.前进();
                }
            }
        }
        if !字面量值.is_empty() {
            段集.push(格式化段 {
                种类: 格式化段种类::字面(字面量值),
            });
        }
        Ok(段集)
    }

    /// 解析一个 `{...}` 替换字段。
    ///
    /// 返回 `(字段, 自文档化前缀)`：后者只在 `f"{x=}"` 这种写法下非空，
    /// 此时 `x=` 这段字面量需要插到表达式结果之前。
    fn 词法f字符串字段(&mut self, 原文: bool) -> Result<(格式化段, Option<String>), 编译错误> {
        let 字段行值 = self.行;
        self.前进(); // '{'
        let 表达式起点 = self.位置;
        let mut 表达式结束: Option<usize> = None;
        let mut 深度值: u32 = 0;
        let mut 转换: Option<char> = None;
        let mut 说明: Option<Vec<格式化段>> = None;
        // `f"{x=}"` 这种自文档化写法：等号前的内容要作为字面量输出。
        let mut 自身值文档 = false;
        let mut 文档尾随 = String::new();

        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-字符串 替换字段")),
                Some(c) => c,
            };
            match c {
                // 字段里可以出现字符串字面量，跳过它以免其中的符号被误判
                '\'' | '"' => self.跳过嵌入字符串()?,
                '(' | '[' | '{' => {
                    深度值 += 1;
                    self.前进();
                }
                ')' | ']' => {
                    深度值 = 深度值.saturating_sub(1);
                    self.前进();
                }
                '}' => {
                    if 深度值 == 0 {
                        if 表达式结束.is_none() {
                            表达式结束 = Some(self.位置);
                        }
                        self.前进();
                        break;
                    }
                    深度值 -= 1;
                    self.前进();
                }
                // 转换符 `!r` / `!s` / `!a`（`!=` 是比较运算符，不算转换符）
                '!' if 深度值 == 0 && self.在位置预看(1) != Some('=') => {
                    if 表达式结束.is_none() {
                        表达式结束 = Some(self.位置);
                    }
                    self.前进(); // '!'
                    let 计数集 = match self.当前() {
                        None => return Err(self.错误("未闭合的 f-字符串 替换字段")),
                        Some(c) => c,
                    };
                    self.前进();
                    match 计数集 {
                        'r' | 's' | 'a' => 转换 = Some(计数集),
                        _ => return Err(self.错误(format!("未知的 f-字符串 转换符 '{}'", 计数集))),
                    }
                    match self.当前() {
                        Some('}') => {
                            self.前进();
                            break;
                        }
                        Some(':') => {} // 交给下面的 ':' 分支
                        _ => return Err(self.错误("f-字符串 转换符之后只允许 ':' 或 '}'")),
                    }
                }
                // 格式规格
                ':' if 深度值 == 0 => {
                    if 表达式结束.is_none() {
                        表达式结束 = Some(self.位置);
                    }
                    说明 = Some(self.词法f字符串规格(原文)?);
                    break;
                }
                // 自文档化等号 `f"{x=}"` / `f"{x = }"`（等号后可跟空白）
                '=' if 深度值 == 0 && {
                    let mut 窥视 = 1usize;
                    while matches!(self.在位置预看(窥视), Some(' ')) {
                        窥视 += 1;
                    }
                    matches!(self.在位置预看(窥视), Some('}') | Some('!') | Some(':'))
                } =>
                {
                    if 表达式结束.is_none() {
                        表达式结束 = Some(self.位置);
                    }
                    自身值文档 = true;
                    self.前进();
                }
                // 自文档化等号后的空白也要原样保留（`f"{x = }"` → `x = 42`）
                ' ' if 自身值文档 && 深度值 == 0 => {
                    文档尾随.push(' ');
                    self.前进();
                }
                _ => {
                    self.前进();
                }
            }
        }

        let 表达式结束 = 表达式结束.unwrap_or(self.位置);
        let 表达式来源: String = self.chars[表达式起点..表达式结束].iter().collect();
        // 递归调用同一个词法器：字段内部因此支持中文关键字与嵌套 f-字符串。
        let mut 记号表 = 在位置词法分析(&表达式来源, &self.文件名, 字段行值 + self.行基址 - 1)?;
        if matches!(记号表.last().map(|t| &t.种类), Some(记号种类::结束标记)) {
            记号表.pop();
        }
        let 自身值文档前缀 = if 自身值文档 {
            // `f"{x=}"`：把 "x=" 作为字面量插到表达式之前；等号后的空白也保留。
            Some(format!("{}={}", 表达式来源, 文档尾随))
        } else {
            None
        };
        // CPython 语义：`f"{x=}"` 等价于 `f"x={x!r}"`（未显式给出转换符或格式规格时）。
        if 自身值文档 && 转换.is_none() && 说明.is_none() {
            转换 = Some('r');
        }
        Ok((
            格式化段 {
                种类: 格式化段种类::表达式 {
                    记号表,
                    转换,
                    说明,
                },
            },
            自身值文档前缀,
        ))
    }

    /// 解析格式规格 `{表达式:>10}` 中的 `:...` 部分。
    fn 词法f字符串规格(&mut self, 原文: bool) -> Result<Vec<格式化段>, 编译错误> {
        self.前进(); // ':'
        let mut 段集: Vec<格式化段> = Vec::new();
        let mut 字面量值 = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-字符串 格式规格")),
                Some(c) => c,
            };
            match c {
                // 规格里的 `{{` / `}}` 是字面大括号
                '{' if self.在位置预看(1) == Some('{') => {
                    字面量值.push('{');
                    self.前进();
                    self.前进();
                }
                '}' if self.在位置预看(1) == Some('}') => {
                    字面量值.push('}');
                    self.前进();
                    self.前进();
                }
                // 嵌套字段，例如 `f"{x:{宽度}}"`
                '{' => {
                    let (seg, 自身值文档) = self.词法f字符串字段(原文)?;
                    if !字面量值.is_empty() {
                        段集.push(格式化段 {
                            种类: 格式化段种类::字面(std::mem::take(&mut 字面量值)),
                        });
                    }
                    if let Some(前缀) = 自身值文档 {
                        段集.push(格式化段 {
                            种类: 格式化段种类::字面(前缀),
                        });
                    }
                    段集.push(seg);
                }
                // 规格结束
                '}' => {
                    self.前进();
                    if !字面量值.is_empty() {
                        段集.push(格式化段 {
                            种类: 格式化段种类::字面(字面量值),
                        });
                    }
                    return Ok(段集);
                }
                '\\' => {
                    if 原文 {
                        字面量值.push('\\');
                        self.前进();
                        if let Some(c2) = self.当前() {
                            字面量值.push(c2);
                            self.前进();
                        }
                    } else {
                        self.推入转义(&mut 字面量值)?;
                    }
                }
                _ => {
                    字面量值.push(c);
                    self.前进();
                }
            }
        }
    }

    /// 跳过 f-字符串 表达式内部的一段字符串字面量。
    fn 跳过嵌入字符串(&mut self) -> Result<(), 编译错误> {
        let 引号 = match self.当前() {
            None => return Err(self.错误("未闭合的字符串字面量")),
            Some(q) => q,
        };
        self.前进();
        loop {
            match self.当前() {
                None => return Err(self.错误("未闭合的字符串字面量")),
                Some('\\') => {
                    self.前进();
                    self.前进();
                }
                Some(c) if c == 引号 => {
                    self.前进();
                    return Ok(());
                }
                Some('\n') => return Err(self.错误("未闭合的字符串字面量")),
                Some(_) => {
                    self.前进();
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 公共函数与辅助
// ---------------------------------------------------------------------------

/// 对整段源码做词法分析。文件名用于错误信息。
pub fn 词法分析(来源: &str, 文件名值: &str) -> Result<Vec<记号>, 编译错误> {
    // 容忍文件开头的 UTF-8 BOM（Windows 记事本/PowerShell 常见）。
    在位置词法分析(来源.strip_prefix('\u{feff}').unwrap_or(来源), 文件名值, 1)
}

/// 词法分析，并指定源码首行对应的原始行号（f-字符串 嵌套时用）。
fn 在位置词法分析(来源: &str, 文件名值: &str, 行基址: u32) -> Result<Vec<记号>, 编译错误> {
    let mut 低位值 = 词法分析器::新建(来源, 文件名值);
    低位值.行基址 = 行基址;
    低位值.运行()?;
    Ok(低位值.记号表)
}

/// 标识符首字符：Unicode 字母或下划线。
///
/// 用 `is_alphabetic` 而不是 `is_alphanumeric`，是为了排除以数字开头的
/// 标识符；汉字属于 Unicode 的 `Alphabetic`，因此天然可用。
fn 是标识符开头(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// 标识符后续字符：Unicode 字母、数字或下划线。
fn 是标识符延续(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 全角标点折叠成 ASCII。
fn 全角转半角(c: char) -> Option<char> {
    全角提示.iter().find(|(from, _)| *from == c).map(|(_, to)| *to)
}
