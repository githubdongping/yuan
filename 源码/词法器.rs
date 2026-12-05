//! 词法分析器 —— 对应 CPython 的 `解析器对象/tokenizer.c`。
//!
//! 与英文 Python 相比有三处不同，这三处决定了本文件的大部分设计：
//!
//! 1. **关键字只有中文**：词法层直接查中文关键字表得到 [`关键字种类`]；英文关键字
//!    （`if`/`for`/`def`/`True`/`None` ……）已移除，按普通标识符处理。
//! 2. **符号只认半角**：`（`、`，`、`：` 等全角标点在代码里按非法字符报错
//!    （`FULLWIDTH_HINTS` 只用于给出「请改用半角」的提示）；**字符串字面量
//!    内部原样保留**（`"，"` 仍是全角逗号）。
//! 3. **f-string**：替换字段 `{表达式}` 里的代码用**同一个词法器**递归
//!    处理，因此字段内部同样支持中文关键字、嵌套 f-string 等一切特性。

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
    /// 浮点数字面量。
    浮点(f64),
    /// 字符串字面量（已完成转义解码）。
    文本(String),
    /// f-string 字面量。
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

/// f-string 片段的种类。
#[derive(Clone, Debug, PartialEq)]
pub enum 格式化段种类 {
    /// 字面文本（`{{`/`}}` 已还原成单个大括号）。
    字面(String),
    /// 替换字段 `{表达式}`。
    表达式 {
        /// 表达式词法分析的结果，可直接交给语法分析器。
        tokens: Vec<记号>,
        /// 转换符：`r` / `s` / `a`。
        conv: Option<char>,
        /// 格式规格 `{表达式:>10}`，同样按嵌套规则切分。
        spec: Option<Vec<格式化段>>,
    },
}

/// f-string 的一个片段。
#[derive(Clone, Debug, PartialEq)]
pub struct 格式化段 {
    /// 片段内容。
    pub 种类: 格式化段种类,
}

// ---------------------------------------------------------------------------
// 规格表
// ---------------------------------------------------------------------------

/// 制表符展开宽度（CPython 规则：一个 Tab 推进到下一个 8 的倍数）。
const TAB_WIDTH: u32 = 8;

/// 常见全角符号 → 半角符号的对照表。
///
/// 代码里的符号只接受半角；这张表只用来在报错时提示「请改用半角」，
/// **不会**把全角符号折叠成半角（字符串字面量内部的字符也一律原样保留）。
const FULLWIDTH_HINTS: &[(char, char)] = &[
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
const OPERATORS: &[&str] = &[
    // 三字符
    "**=", "//=", "<<=", ">>=",
    // 两字符
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "@=", "&=", "|=", "^=", ":=", "->", "**", "//", "<<", ">>",
    // 单字符
    "+", "-", "*", "/", "%", "@", "&", "|", "^", "~", "<", ">", "=", ".", ",", ":", ";", "(", ")", "[", "]", "{", "}",
];

/// 合法的字符串前缀组合（`r`/`b`/`u`/`f` 及其合法搭配）。
const STR_PREFIXES: &[&str] = &[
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
    raw: bool,
    /// 字节串字面量。
    bytes: bool,
    /// f-string。
    fstring: bool,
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
    tokens: Vec<记号>,
    /// 缩进栈，栈底恒为 0。
    indents: Vec<u32>,
    /// 括号深度：大于 0 时换行不产生任何记号。
    paren_depth: u32,
    /// 是否位于物理行首（用于计算缩进）。
    at_line_start: bool,
    /// 行号基准：嵌套词法分析（f-string 字段）时用来把行号对齐回原文件。
    line_base: u32,
    /// 当前记号的起始行（相对 `line_base`）。
    tok_line: u32,
    /// 当前记号的起始列（1 起）。
    tok_col: u32,
}

impl 词法分析器 {
    /// 新建词法分析器。
    fn 新建(src: &str, filename: &str) -> Self {
        // 先把换行统一成 `\n`，否则 Windows 的 `\r\n` 会让列号错位。
        let mut chars: Vec<char> = Vec::with_capacity(src.len());
        let mut it = src.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\r' {
                if it.peek() == Some(&'\n') {
                    let _ = it.next();
                }
                chars.push('\n');
            } else {
                chars.push(c);
            }
        }
        词法分析器 {
            文件名: Rc::from(filename),
            chars,
            位置: 0,
            行: 1,
            列: 1,
            tokens: Vec::new(),
            indents: vec![0],
            paren_depth: 0,
            at_line_start: true,
            line_base: 1,
            tok_line: 1,
            tok_col: 1,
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
    fn 错误(&self, message: impl Into<String>) -> 编译错误 {
        编译错误 {
            消息: message.into(),
            文件: self.文件名.clone(),
            行: self.行 + self.line_base - 1,
            列: self.列,
        }
    }

    /// 压入一个记号。
    ///
    /// 行列取**记号起点**（`tok_line` / `tok_col`），而不是扫描完之后的
    /// 游标位置——否则 `x` 这样的单字符记号会被记到第 2 列。
    fn 压入(&mut self, kind: 记号种类) {
        let tok = 记号 {
            种类: kind,
            行: self.tok_line + self.line_base - 1,
            列: self.tok_col,
        };
        self.tokens.push(tok);
    }

    // -- 主循环 ---------------------------------------------------------

    /// 执行完整的词法分析。
    fn 运行(&mut self) -> Result<(), 编译错误> {
        loop {
            // 物理行首：先算缩进，再决定这一行是否真的开始一条语句。
            if self.paren_depth == 0 && self.at_line_start {
                let width = self.测量缩进();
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
                self.tok_line = self.行;
                self.tok_col = self.列;
                self.处理缩进(width)?;
                self.at_line_start = false;
            }

            // 记号起点：随后所有 `push` 都用它作为行列。
            self.tok_line = self.行;
            self.tok_col = self.列;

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
                    if self.paren_depth > 0 {
                        // 括号内的隐式续行：不产生任何记号
                    } else {
                        self.压入(记号种类::换行);
                        self.at_line_start = true;
                    }
                }
                // 注释
                '#' => self.跳过注释(),
                // 显式续行
                '\\' => self.行延续()?,
                // 字符串（可能带前缀）
                '\'' | '"' => {
                    let tok = self.词法字符串(文本前缀::default())?;
                    self.压入(tok.种类);
                }
                // 数字
                '0'..='9' => self.词法数字()?,
                // 前导小数点，例如 `.5`
                '.' if matches!(self.在位置预看(1), Some(c) if c.is_ascii_digit()) => self.词法数字()?,
                // 标识符 / 关键字 / 带前缀的字符串
                c if 是标识符开头(c) => {
                    if let Some((prefix, len)) = self.尝试字符串前缀() {
                        let tok = self.带前缀词法字符串(prefix, len)?;
                        self.压入(tok.种类);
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
        let ends_with_newline = matches!(self.tokens.last().map(|t| &t.种类), Some(记号种类::换行));
        // 只有注释或空白的文件不产生任何语句行，也就不能有换行记号，
        // 否则解析器会把它当成一条空语句。
        if !ends_with_newline && !self.tokens.is_empty() {
            self.压入(记号种类::换行);
        }
        // 栈底恒为 0，所以这里弹出的个数就是缩进层数。
        while self.indents.len() > 1 {
            self.indents.pop();
            self.压入(记号种类::取消缩进);
        }
        self.压入(记号种类::结束标记);
    }

    // -- 缩进 -----------------------------------------------------------

    /// 计算当前物理行的缩进宽度（以空格为单位，Tab 展开为 8）。
    fn 测量缩进(&mut self) -> u32 {
        let mut width = 0u32;
        while let Some(c) = self.当前() {
            match c {
                ' ' => {
                    width += 1;
                    self.前进();
                }
                '\t' => {
                    width = (width / TAB_WIDTH + 1) * TAB_WIDTH;
                    self.前进();
                }
                // 换页符按 CPython 规则重置列计数
                '\x0c' => {
                    width = 0;
                    self.前进();
                }
                _ => break,
            }
        }
        width
    }

    /// 根据缩进宽度发出 缩进 / 取消缩进。
    fn 处理缩进(&mut self, width: u32) -> Result<(), 编译错误> {
        let top = self.indents.last().copied().unwrap_or(0);
        if width > top {
            self.indents.push(width);
            self.压入(记号种类::缩进);
        } else if width < top {
            while self.indents.last().copied().unwrap_or(0) > width {
                self.indents.pop();
                self.压入(记号种类::取消缩进);
            }
            if self.indents.last().copied().unwrap_or(0) != width {
                return Err(self.错误(format!(
                    "缩进不一致：第 {} 列的缩进与任何外层缩进层级都不匹配",
                    width + 1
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
        let start = self.位置;
        while let Some(c) = self.当前() {
            if 是标识符延续(c) {
                self.前进();
            } else {
                break;
            }
        }
        let 文本错误: String = self.chars[start..self.位置].iter().collect();
        match 语法规范::kw_of(&文本错误) {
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
    fn 在位置匹配(&self, op: &str) -> bool {
        for (i, oc) in op.chars().enumerate() {
            match self.在位置归一(i) {
                Some(c) if c == oc => {}
                _ => return false,
            }
        }
        true
    }

    /// 扫描一个运算符或分隔符。
    fn 词法运算符(&mut self) -> Result<(), 编译错误> {
        for op in OPERATORS {
            if self.在位置匹配(op) {
                for _ in 0..op.chars().count() {
                    self.前进();
                }
                // 括号深度：括号内的换行不产生 换行/缩进/取消缩进。
                match *op {
                    "(" | "[" | "{" => self.paren_depth += 1,
                    ")" | "]" | "}" => self.paren_depth = self.paren_depth.saturating_sub(1),
                    _ => {}
                }
                self.压入(记号种类::操作((*op).to_string()));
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
        let start = self.位置;
        // 0x / 0o / 0b 前缀
        if self.当前() == Some('0') {
            let radix = match self.在位置预看(1) {
                Some('x') | Some('X') => Some(16),
                Some('o') | Some('O') => Some(8),
                Some('b') | Some('B') => Some(2),
                _ => None,
            };
            if let Some(radix) = radix {
                self.前进();
                self.前进();
                let dstart = self.位置;
                while let Some(c) = self.当前() {
                    if c == '_' || c.is_ascii_alphanumeric() {
                        self.前进();
                    } else {
                        break;
                    }
                }
                let digits: String = self.chars[dstart..self.位置]
                    .iter()
                    .copied()
                    .filter(|c| *c != '_')
                    .collect();
                if digits.is_empty() {
                    return Err(self.错误("数字字面量缺少有效数字"));
                }
                if !digits.chars().all(|c| c.is_digit(radix)) {
                    return Err(self.错误("数字字面量的数字与进制不匹配"));
                }
                let 值 = i64::from_str_radix(&digits, radix)
                    .map_err(|_| self.错误("整数字面量超出 64 位有符号整数范围"))?;
                self.压入(记号种类::整数(值));
                return Ok(());
            }
        }

        let mut is_float = false;
        while let Some(c) = self.当前() {
            if c.is_ascii_digit() || c == '_' {
                self.前进();
            } else {
                break;
            }
        }
        if self.当前() == Some('.') {
            is_float = true;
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
            is_float = true;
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

        let 文本错误: String = self.chars[start..self.位置]
            .iter()
            .copied()
            .filter(|c| *c != '_')
            .collect();
        if 文本错误.is_empty() {
            return Err(self.错误("数字字面量缺少有效数字"));
        }
        if is_float {
            let 值: f64 = 文本错误.parse().map_err(|_| self.错误("浮点数字面量无效"))?;
            self.压入(记号种类::浮点(值));
        } else {
            let 值: i64 = 文本错误.parse().map_err(|_| self.错误("整数字面量超出 64 位有符号整数范围"))?;
            self.压入(记号种类::整数(值));
        }
        Ok(())
    }

    // -- 字符串 ---------------------------------------------------------

    /// 判断当前位置是否是字符串前缀，返回前缀与它占用的字符数。
    fn 尝试字符串前缀(&self) -> Option<(文本前缀, usize)> {
        let c0 = self.在位置归一(0)?;
        if !matches!(c0, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
            return None;
        }
        let mut 文本错误 = String::new();
        文本错误.push(c0);
        if let Some(c1) = self.在位置归一(1) {
            if matches!(c1, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
                文本错误.push(c1);
            }
        }
        // 非法组合（例如 `fb`）不当作前缀，退回标识符处理。
        if !STR_PREFIXES.contains(&文本错误.as_str()) {
            return None;
        }
        // 前缀必须紧跟引号。
        match self.在位置归一(文本错误.chars().count()) {
            Some(q) if q == '\'' || q == '"' => {}
            _ => return None,
        }
        let prefix = 文本前缀 {
            raw: 文本错误.contains('r') || 文本错误.contains('R'),
            bytes: 文本错误.contains('b') || 文本错误.contains('B'),
            fstring: 文本错误.contains('f') || 文本错误.contains('F'),
        };
        Some((prefix, 文本错误.chars().count()))
    }

    /// 扫描一个不带前缀的字符串。
    fn 词法字符串(&mut self, prefix: 文本前缀) -> Result<记号, 编译错误> {
        self.带前缀词法字符串(prefix, 0)
    }

    /// 扫描一个字符串（含前缀）。
    fn 带前缀词法字符串(&mut self, prefix: 文本前缀, prefix_len: usize) -> Result<记号, 编译错误> {
        let line = self.行;
        let col = self.列;
        for _ in 0..prefix_len {
            self.前进();
        }
        let quote = match self.当前() {
            Some(q) => q,
            None => return Err(self.错误("未闭合的字符串字面量")),
        };
        self.前进();
        // 三引号
        let triple = self.当前() == Some(quote) && self.在位置预看(1) == Some(quote);
        if triple {
            self.前进();
            self.前进();
        }

        let kind = if prefix.fstring {
            let segs = self.词法f字符串主体(prefix.raw, triple, quote)?;
            记号种类::格式文本(segs)
        } else {
            if prefix.bytes {
                // TODO(bytes)：字节串字面量目前按普通字符串处理并解码成文本，
                // 等 `值::字节串` 就绪后应改为保存原始字节。
            }
            let 文本错误 = self.词法字符串主体(prefix.raw, triple, quote)?;
            记号种类::文本(文本错误)
        };
        Ok(记号 {
            种类: kind,
            行: line + self.line_base - 1,
            列: col,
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
            let digit = match c.to_digit(16) {
                Some(d) => d,
                None => return Err(self.错误("无效的十六进制转义序列")),
            };
            值 = 值 * 16 + digit;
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
    fn 词法字符串主体(&mut self, raw: bool, triple: bool, quote: char) -> Result<String, 编译错误> {
        let mut 输出 = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的字符串字面量")),
                Some(c) => c,
            };
            if c == quote {
                if triple {
                    if self.当前() == Some(quote) && self.在位置预看(1) == Some(quote) {
                        self.前进();
                        self.前进();
                        self.前进();
                        return Ok(输出);
                    }
                    // 三引号内部的单个引号只是内容
                    输出.push(quote);
                    self.前进();
                    continue;
                }
                self.前进();
                return Ok(输出);
            }
            if c == '\\' {
                if raw {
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
            if c == '\n' && !triple {
                return Err(self.错误("未闭合的字符串字面量"));
            }
            输出.push(c);
            self.前进();
        }
    }

    // -- f-string --------------------------------------------------------

    /// 扫描 f-string 正文，返回片段序列。
    fn 词法f字符串主体(&mut self, raw: bool, triple: bool, quote: char) -> Result<Vec<格式化段>, 编译错误> {
        let mut segs: Vec<格式化段> = Vec::new();
        let mut lit = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-string 字面量")),
                Some(c) => c,
            };
            // 结束引号
            if c == quote {
                if triple {
                    if self.当前() == Some(quote) && self.在位置预看(1) == Some(quote) {
                        self.前进();
                        self.前进();
                        self.前进();
                        break;
                    }
                    // 三引号内部的单个引号只是内容
                    lit.push(quote);
                    self.前进();
                    continue;
                }
                self.前进();
                break;
            }
            match c {
                // 转义
                '\\' => {
                    if raw {
                        lit.push('\\');
                        self.前进();
                        if let Some(c2) = self.当前() {
                            lit.push(c2);
                            self.前进();
                        }
                    } else {
                        self.推入转义(&mut lit)?;
                    }
                }
                // 转义大括号
                '{' if self.在位置预看(1) == Some('{') => {
                    lit.push('{');
                    self.前进();
                    self.前进();
                }
                '}' if self.在位置预看(1) == Some('}') => {
                    lit.push('}');
                    self.前进();
                    self.前进();
                }
                // 替换字段
                '{' => {
                    let (seg, self_doc) = self.词法f字符串字段(raw)?;
                    if !lit.is_empty() {
                        segs.push(格式化段 {
                            种类: 格式化段种类::字面(std::mem::take(&mut lit)),
                        });
                    }
                    if let Some(prefix) = self_doc {
                        segs.push(格式化段 {
                            种类: 格式化段种类::字面(prefix),
                        });
                    }
                    segs.push(seg);
                }
                // 单独的右大括号是语法错误
                '}' => return Err(self.错误("f-string 中出现多余的 '}'")),
                '\n' if !triple => return Err(self.错误("未闭合的 f-string 字面量")),
                _ => {
                    lit.push(c);
                    self.前进();
                }
            }
        }
        if !lit.is_empty() {
            segs.push(格式化段 {
                种类: 格式化段种类::字面(lit),
            });
        }
        Ok(segs)
    }

    /// 解析一个 `{...}` 替换字段。
    ///
    /// 返回 `(字段, 自文档化前缀)`：后者只在 `f"{x=}"` 这种写法下非空，
    /// 此时 `x=` 这段字面量需要插到表达式结果之前。
    fn 词法f字符串字段(&mut self, raw: bool) -> Result<(格式化段, Option<String>), 编译错误> {
        let field_line = self.行;
        self.前进(); // '{'
        let expr_start = self.位置;
        let mut expr_end: Option<usize> = None;
        let mut depth: u32 = 0;
        let mut conv: Option<char> = None;
        let mut spec: Option<Vec<格式化段>> = None;
        // `f"{x=}"` 这种自文档化写法：等号前的内容要作为字面量输出。
        let mut self_doc = false;

        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-string 替换字段")),
                Some(c) => c,
            };
            match c {
                // 字段里可以出现字符串字面量，跳过它以免其中的符号被误判
                '\'' | '"' => self.跳过嵌入字符串()?,
                '(' | '[' | '{' => {
                    depth += 1;
                    self.前进();
                }
                ')' | ']' => {
                    depth = depth.saturating_sub(1);
                    self.前进();
                }
                '}' => {
                    if depth == 0 {
                        if expr_end.is_none() {
                            expr_end = Some(self.位置);
                        }
                        self.前进();
                        break;
                    }
                    depth -= 1;
                    self.前进();
                }
                // 转换符 `!r` / `!s` / `!a`（`!=` 是比较运算符，不算转换符）
                '!' if depth == 0 && self.在位置预看(1) != Some('=') => {
                    if expr_end.is_none() {
                        expr_end = Some(self.位置);
                    }
                    self.前进(); // '!'
                    let cc = match self.当前() {
                        None => return Err(self.错误("未闭合的 f-string 替换字段")),
                        Some(c) => c,
                    };
                    self.前进();
                    match cc {
                        'r' | 's' | 'a' => conv = Some(cc),
                        _ => return Err(self.错误(format!("未知的 f-string 转换符 '{}'", cc))),
                    }
                    match self.当前() {
                        Some('}') => {
                            self.前进();
                            break;
                        }
                        Some(':') => {} // 交给下面的 ':' 分支
                        _ => return Err(self.错误("f-string 转换符之后只允许 ':' 或 '}'")),
                    }
                }
                // 格式规格
                ':' if depth == 0 => {
                    if expr_end.is_none() {
                        expr_end = Some(self.位置);
                    }
                    spec = Some(self.词法f字符串规格(raw)?);
                    break;
                }
                // 自文档化等号 `f"{x=}"`
                '=' if depth == 0 && matches!(self.在位置预看(1), Some('}') | Some('!') | Some(':')) => {
                    if expr_end.is_none() {
                        expr_end = Some(self.位置);
                    }
                    self_doc = true;
                    self.前进();
                }
                _ => {
                    self.前进();
                }
            }
        }

        let expr_end = expr_end.unwrap_or(self.位置);
        let expr_src: String = self.chars[expr_start..expr_end].iter().collect();
        // 递归调用同一个词法器：字段内部因此支持中文关键字与嵌套 f-string。
        let mut tokens = 在位置词法分析(&expr_src, &self.文件名, field_line + self.line_base - 1)?;
        if matches!(tokens.last().map(|t| &t.种类), Some(记号种类::结束标记)) {
            tokens.pop();
        }
        let self_doc_prefix = if self_doc {
            // `f"{x=}"`：把 "x=" 作为字面量插到表达式之前
            Some(format!("{}=", expr_src.trim()))
        } else {
            None
        };
        Ok((
            格式化段 {
                种类: 格式化段种类::表达式 {
                    tokens,
                    conv,
                    spec,
                },
            },
            self_doc_prefix,
        ))
    }

    /// 解析格式规格 `{表达式:>10}` 中的 `:...` 部分。
    fn 词法f字符串规格(&mut self, raw: bool) -> Result<Vec<格式化段>, 编译错误> {
        self.前进(); // ':'
        let mut segs: Vec<格式化段> = Vec::new();
        let mut lit = String::new();
        loop {
            let c = match self.当前() {
                None => return Err(self.错误("未闭合的 f-string 格式规格")),
                Some(c) => c,
            };
            match c {
                // 规格里的 `{{` / `}}` 是字面大括号
                '{' if self.在位置预看(1) == Some('{') => {
                    lit.push('{');
                    self.前进();
                    self.前进();
                }
                '}' if self.在位置预看(1) == Some('}') => {
                    lit.push('}');
                    self.前进();
                    self.前进();
                }
                // 嵌套字段，例如 `f"{x:{宽度}}"`
                '{' => {
                    let (seg, self_doc) = self.词法f字符串字段(raw)?;
                    if !lit.is_empty() {
                        segs.push(格式化段 {
                            种类: 格式化段种类::字面(std::mem::take(&mut lit)),
                        });
                    }
                    if let Some(prefix) = self_doc {
                        segs.push(格式化段 {
                            种类: 格式化段种类::字面(prefix),
                        });
                    }
                    segs.push(seg);
                }
                // 规格结束
                '}' => {
                    self.前进();
                    if !lit.is_empty() {
                        segs.push(格式化段 {
                            种类: 格式化段种类::字面(lit),
                        });
                    }
                    return Ok(segs);
                }
                '\\' => {
                    if raw {
                        lit.push('\\');
                        self.前进();
                        if let Some(c2) = self.当前() {
                            lit.push(c2);
                            self.前进();
                        }
                    } else {
                        self.推入转义(&mut lit)?;
                    }
                }
                _ => {
                    lit.push(c);
                    self.前进();
                }
            }
        }
    }

    /// 跳过 f-string 表达式内部的一段字符串字面量。
    fn 跳过嵌入字符串(&mut self) -> Result<(), 编译错误> {
        let quote = match self.当前() {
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
                Some(c) if c == quote => {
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
pub fn 词法分析(src: &str, filename: &str) -> Result<Vec<记号>, 编译错误> {
    // 容忍文件开头的 UTF-8 BOM（Windows 记事本/PowerShell 常见）。
    在位置词法分析(src.strip_prefix('\u{feff}').unwrap_or(src), filename, 1)
}

/// 词法分析，并指定源码首行对应的原始行号（f-string 嵌套时用）。
fn 在位置词法分析(src: &str, filename: &str, line_base: u32) -> Result<Vec<记号>, 编译错误> {
    let mut lx = 词法分析器::新建(src, filename);
    lx.line_base = line_base;
    lx.运行()?;
    Ok(lx.tokens)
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
    FULLWIDTH_HINTS.iter().find(|(from, _)| *from == c).map(|(_, to)| *to)
}
