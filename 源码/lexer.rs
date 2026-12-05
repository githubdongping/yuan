//! 词法分析器 —— 对应 CPython 的 `Parser/tokenizer.c`。
//!
//! 与英文 Python 相比有三处不同，这三处决定了本文件的大部分设计：
//!
//! 1. **关键字只有中文**：词法层直接查中文关键字表得到 [`Kw`]；英文关键字
//!    （`if`/`for`/`def`/`True`/`None` ……）已移除，按普通标识符处理。
//! 2. **符号只认半角**：`（`、`，`、`：` 等全角标点在代码里按非法字符报错
//!    （`FULLWIDTH_HINTS` 只用于给出「请改用半角」的提示）；**字符串字面量
//!    内部原样保留**（`"，"` 仍是全角逗号）。
//! 3. **f-string**：替换字段 `{表达式}` 里的代码用**同一个词法器**递归
//!    处理，因此字段内部同样支持中文关键字、嵌套 f-string 等一切特性。

use std::rc::Rc;

use crate::error::CompileError;
use crate::spec::{self, Kw};

// ---------------------------------------------------------------------------
// 公共类型
// ---------------------------------------------------------------------------

/// 记号种类。
#[derive(Clone, Debug, PartialEq)]
pub enum TokKind {
    /// 标识符（允许 Unicode 汉字，例如 `矩形`）。
    Name(String),
    /// 关键字（只有中文写法）。
    Keyword(Kw),
    /// 整数字面量。
    Int(i64),
    /// 浮点数字面量。
    Float(f64),
    /// 字符串字面量（已完成转义解码）。
    Str(String),
    /// f-string 字面量。
    FStr(Vec<FStrSeg>),
    /// 运算符与分隔符。
    Op(String),
    /// 逻辑行结束。
    Newline,
    /// 缩进层级增加。
    Indent,
    /// 缩进层级减少。
    Dedent,
    /// 文件结束标记。
    EndMarker,
}

/// 一个词法记号。
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// 记号种类。
    pub kind: TokKind,
    /// 行号（1 起）。
    pub line: u32,
    /// 列号（1 起）。
    pub col: u32,
}

/// f-string 片段的种类。
#[derive(Clone, Debug, PartialEq)]
pub enum FStrSegKind {
    /// 字面文本（`{{`/`}}` 已还原成单个大括号）。
    Lit(String),
    /// 替换字段 `{表达式}`。
    Expr {
        /// 表达式词法分析的结果，可直接交给语法分析器。
        tokens: Vec<Token>,
        /// 转换符：`r` / `s` / `a`。
        conv: Option<char>,
        /// 格式规格 `{表达式:>10}`，同样按嵌套规则切分。
        spec: Option<Vec<FStrSeg>>,
    },
}

/// f-string 的一个片段。
#[derive(Clone, Debug, PartialEq)]
pub struct FStrSeg {
    /// 片段内容。
    pub kind: FStrSegKind,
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
struct StrPrefix {
    /// 原始字符串：不处理转义。
    raw: bool,
    /// 字节串字面量。
    bytes: bool,
    /// f-string。
    fstring: bool,
}

/// 词法分析器内部状态。
struct Lexer {
    /// 报错时使用的文件名。
    filename: Rc<str>,
    /// 源码字符（已把 `\r\n` / `\r` 统一成 `\n`）。
    chars: Vec<char>,
    /// 当前游标。
    pos: usize,
    /// 当前行号（1 起，相对 `line_base`）。
    line: u32,
    /// 当前列号（1 起）。
    col: u32,
    /// 记号流。
    tokens: Vec<Token>,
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

impl Lexer {
    /// 新建词法分析器。
    fn new(src: &str, filename: &str) -> Self {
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
        Lexer {
            filename: Rc::from(filename),
            chars,
            pos: 0,
            line: 1,
            col: 1,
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
    fn cur(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// 从当前位置往后第 `n` 个字符。
    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    /// 前进一个字符并更新行列。
    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    /// 构造编译期错误。
    fn err(&self, message: impl Into<String>) -> CompileError {
        CompileError {
            message: message.into(),
            file: self.filename.clone(),
            line: self.line + self.line_base - 1,
            col: self.col,
        }
    }

    /// 压入一个记号。
    ///
    /// 行列取**记号起点**（`tok_line` / `tok_col`），而不是扫描完之后的
    /// 游标位置——否则 `x` 这样的单字符记号会被记到第 2 列。
    fn push(&mut self, kind: TokKind) {
        let tok = Token {
            kind,
            line: self.tok_line + self.line_base - 1,
            col: self.tok_col,
        };
        self.tokens.push(tok);
    }

    // -- 主循环 ---------------------------------------------------------

    /// 执行完整的词法分析。
    fn run(&mut self) -> Result<(), CompileError> {
        loop {
            // 物理行首：先算缩进，再决定这一行是否真的开始一条语句。
            if self.paren_depth == 0 && self.at_line_start {
                let width = self.measure_indent();
                match self.cur() {
                    // 文件结束
                    None => break,
                    // 纯注释行：整行忽略
                    Some('#') => {
                        self.skip_comment();
                        self.skip_eol();
                        continue;
                    }
                    // 空行：整行忽略
                    Some('\n') => {
                        self.bump();
                        continue;
                    }
                    _ => {}
                }
                self.tok_line = self.line;
                self.tok_col = self.col;
                self.apply_indent(width)?;
                self.at_line_start = false;
            }

            // 记号起点：随后所有 `push` 都用它作为行列。
            self.tok_line = self.line;
            self.tok_col = self.col;

            let c = match self.cur() {
                None => break,
                Some(c) => c,
            };

            match c {
                // 行内空白
                ' ' | '\t' | '\x0c' => {
                    self.bump();
                }
                // 换行
                '\n' => {
                    self.bump();
                    if self.paren_depth > 0 {
                        // 括号内的隐式续行：不产生任何记号
                    } else {
                        self.push(TokKind::Newline);
                        self.at_line_start = true;
                    }
                }
                // 注释
                '#' => self.skip_comment(),
                // 显式续行
                '\\' => self.line_continuation()?,
                // 字符串（可能带前缀）
                '\'' | '"' => {
                    let tok = self.lex_string(StrPrefix::default())?;
                    self.push(tok.kind);
                }
                // 数字
                '0'..='9' => self.lex_number()?,
                // 前导小数点，例如 `.5`
                '.' if matches!(self.peek_at(1), Some(c) if c.is_ascii_digit()) => self.lex_number()?,
                // 标识符 / 关键字 / 带前缀的字符串
                c if is_ident_start(c) => {
                    if let Some((prefix, len)) = self.try_str_prefix() {
                        let tok = self.lex_string_with_prefix(prefix, len)?;
                        self.push(tok.kind);
                    } else {
                        self.lex_name_or_keyword();
                    }
                }
                // 运算符
                _ => self.lex_operator()?,
            }
        }
        self.finish();
        Ok(())
    }

    /// 收尾：补 Newline、补齐 Dedent、压入 EndMarker。
    fn finish(&mut self) {
        let ends_with_newline = matches!(self.tokens.last().map(|t| &t.kind), Some(TokKind::Newline));
        // 只有注释或空白的文件不产生任何语句行，也就不能有换行记号，
        // 否则解析器会把它当成一条空语句。
        if !ends_with_newline && !self.tokens.is_empty() {
            self.push(TokKind::Newline);
        }
        // 栈底恒为 0，所以这里弹出的个数就是缩进层数。
        while self.indents.len() > 1 {
            self.indents.pop();
            self.push(TokKind::Dedent);
        }
        self.push(TokKind::EndMarker);
    }

    // -- 缩进 -----------------------------------------------------------

    /// 计算当前物理行的缩进宽度（以空格为单位，Tab 展开为 8）。
    fn measure_indent(&mut self) -> u32 {
        let mut width = 0u32;
        while let Some(c) = self.cur() {
            match c {
                ' ' => {
                    width += 1;
                    self.bump();
                }
                '\t' => {
                    width = (width / TAB_WIDTH + 1) * TAB_WIDTH;
                    self.bump();
                }
                // 换页符按 CPython 规则重置列计数
                '\x0c' => {
                    width = 0;
                    self.bump();
                }
                _ => break,
            }
        }
        width
    }

    /// 根据缩进宽度发出 Indent / Dedent。
    fn apply_indent(&mut self, width: u32) -> Result<(), CompileError> {
        let top = self.indents.last().copied().unwrap_or(0);
        if width > top {
            self.indents.push(width);
            self.push(TokKind::Indent);
        } else if width < top {
            while self.indents.last().copied().unwrap_or(0) > width {
                self.indents.pop();
                self.push(TokKind::Dedent);
            }
            if self.indents.last().copied().unwrap_or(0) != width {
                return Err(self.err(format!(
                    "缩进不一致：第 {} 列的缩进与任何外层缩进层级都不匹配",
                    width + 1
                )));
            }
        }
        Ok(())
    }

    /// 跳过注释（不吞掉行尾换行）。
    fn skip_comment(&mut self) {
        while let Some(c) = self.cur() {
            if c == '\n' {
                break;
            }
            self.bump();
        }
    }

    /// 跳过行尾换行（如果有）。
    fn skip_eol(&mut self) {
        if self.cur() == Some('\n') {
            self.bump();
        }
    }

    /// 处理反斜杠续行。
    fn line_continuation(&mut self) -> Result<(), CompileError> {
        self.bump(); // 反斜杠
        // 允许换行前有尾随空白
        while matches!(self.cur(), Some(' ') | Some('\t')) {
            self.bump();
        }
        match self.cur() {
            Some('\n') => {
                self.bump();
                Ok(())
            }
            None => Err(self.err("反斜杠续行之后缺少换行")),
            Some(c) => Err(self.err(format!("反斜杠之后必须是换行，却遇到 '{}'", c))),
        }
    }

    // -- 标识符与关键字 -------------------------------------------------

    /// 扫描标识符；恰好是中文关键字则产出 `Keyword`（英文关键字已移除）。
    fn lex_name_or_keyword(&mut self) {
        let start = self.pos;
        while let Some(c) = self.cur() {
            if is_ident_continue(c) {
                self.bump();
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        match spec::kw_of(&text) {
            Some(kw) => self.push(TokKind::Keyword(kw)),
            None => self.push(TokKind::Name(text)),
        }
    }

    // -- 运算符 ---------------------------------------------------------

    /// 第 `n` 个字符（不做任何归一化：符号必须是半角）。
    fn norm_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    /// 从当前位置开始是否匹配给定运算符。
    fn matches_at(&self, op: &str) -> bool {
        for (i, oc) in op.chars().enumerate() {
            match self.norm_at(i) {
                Some(c) if c == oc => {}
                _ => return false,
            }
        }
        true
    }

    /// 扫描一个运算符或分隔符。
    fn lex_operator(&mut self) -> Result<(), CompileError> {
        for op in OPERATORS {
            if self.matches_at(op) {
                for _ in 0..op.chars().count() {
                    self.bump();
                }
                // 括号深度：括号内的换行不产生 Newline/Indent/Dedent。
                match *op {
                    "(" | "[" | "{" => self.paren_depth += 1,
                    ")" | "]" | "}" => self.paren_depth = self.paren_depth.saturating_sub(1),
                    _ => {}
                }
                self.push(TokKind::Op((*op).to_string()));
                return Ok(());
            }
        }
        let c = self.cur().unwrap_or('?');
        if let Some(half) = fullwidth_half(c) {
            return Err(self.err(format!(
                "非法的全角符号 '{}'，请改用半角符号 '{}'",
                c, half
            )));
        }
        Err(self.err(format!("非法字符 '{}'", c)))
    }

    // -- 数字 -----------------------------------------------------------

    /// 扫描数字字面量。
    fn lex_number(&mut self) -> Result<(), CompileError> {
        let start = self.pos;
        // 0x / 0o / 0b 前缀
        if self.cur() == Some('0') {
            let radix = match self.peek_at(1) {
                Some('x') | Some('X') => Some(16),
                Some('o') | Some('O') => Some(8),
                Some('b') | Some('B') => Some(2),
                _ => None,
            };
            if let Some(radix) = radix {
                self.bump();
                self.bump();
                let dstart = self.pos;
                while let Some(c) = self.cur() {
                    if c == '_' || c.is_ascii_alphanumeric() {
                        self.bump();
                    } else {
                        break;
                    }
                }
                let digits: String = self.chars[dstart..self.pos]
                    .iter()
                    .copied()
                    .filter(|c| *c != '_')
                    .collect();
                if digits.is_empty() {
                    return Err(self.err("数字字面量缺少有效数字"));
                }
                if !digits.chars().all(|c| c.is_digit(radix)) {
                    return Err(self.err("数字字面量的数字与进制不匹配"));
                }
                let value = i64::from_str_radix(&digits, radix)
                    .map_err(|_| self.err("整数字面量超出 64 位有符号整数范围"))?;
                self.push(TokKind::Int(value));
                return Ok(());
            }
        }

        let mut is_float = false;
        while let Some(c) = self.cur() {
            if c.is_ascii_digit() || c == '_' {
                self.bump();
            } else {
                break;
            }
        }
        if self.cur() == Some('.') {
            is_float = true;
            self.bump();
            while let Some(c) = self.cur() {
                if c.is_ascii_digit() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        if matches!(self.cur(), Some('e') | Some('E')) {
            is_float = true;
            self.bump();
            if matches!(self.cur(), Some('+') | Some('-')) {
                self.bump();
            }
            let mut any = false;
            while let Some(c) = self.cur() {
                if c.is_ascii_digit() || c == '_' {
                    any = true;
                    self.bump();
                } else {
                    break;
                }
            }
            if !any {
                return Err(self.err("浮点数指数部分缺少数字"));
            }
        }

        let text: String = self.chars[start..self.pos]
            .iter()
            .copied()
            .filter(|c| *c != '_')
            .collect();
        if text.is_empty() {
            return Err(self.err("数字字面量缺少有效数字"));
        }
        if is_float {
            let value: f64 = text.parse().map_err(|_| self.err("浮点数字面量无效"))?;
            self.push(TokKind::Float(value));
        } else {
            let value: i64 = text.parse().map_err(|_| self.err("整数字面量超出 64 位有符号整数范围"))?;
            self.push(TokKind::Int(value));
        }
        Ok(())
    }

    // -- 字符串 ---------------------------------------------------------

    /// 判断当前位置是否是字符串前缀，返回前缀与它占用的字符数。
    fn try_str_prefix(&self) -> Option<(StrPrefix, usize)> {
        let c0 = self.norm_at(0)?;
        if !matches!(c0, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
            return None;
        }
        let mut text = String::new();
        text.push(c0);
        if let Some(c1) = self.norm_at(1) {
            if matches!(c1, 'r' | 'R' | 'b' | 'B' | 'u' | 'U' | 'f' | 'F') {
                text.push(c1);
            }
        }
        // 非法组合（例如 `fb`）不当作前缀，退回标识符处理。
        if !STR_PREFIXES.contains(&text.as_str()) {
            return None;
        }
        // 前缀必须紧跟引号。
        match self.norm_at(text.chars().count()) {
            Some(q) if q == '\'' || q == '"' => {}
            _ => return None,
        }
        let prefix = StrPrefix {
            raw: text.contains('r') || text.contains('R'),
            bytes: text.contains('b') || text.contains('B'),
            fstring: text.contains('f') || text.contains('F'),
        };
        Some((prefix, text.chars().count()))
    }

    /// 扫描一个不带前缀的字符串。
    fn lex_string(&mut self, prefix: StrPrefix) -> Result<Token, CompileError> {
        self.lex_string_with_prefix(prefix, 0)
    }

    /// 扫描一个字符串（含前缀）。
    fn lex_string_with_prefix(&mut self, prefix: StrPrefix, prefix_len: usize) -> Result<Token, CompileError> {
        let line = self.line;
        let col = self.col;
        for _ in 0..prefix_len {
            self.bump();
        }
        let quote = match self.cur() {
            Some(q) => q,
            None => return Err(self.err("未闭合的字符串字面量")),
        };
        self.bump();
        // 三引号
        let triple = self.cur() == Some(quote) && self.peek_at(1) == Some(quote);
        if triple {
            self.bump();
            self.bump();
        }

        let kind = if prefix.fstring {
            let segs = self.lex_fstring_body(prefix.raw, triple, quote)?;
            TokKind::FStr(segs)
        } else {
            if prefix.bytes {
                // TODO(bytes)：字节串字面量目前按普通字符串处理并解码成文本，
                // 等 `Value::Bytes` 就绪后应改为保存原始字节。
            }
            let text = self.lex_str_body(prefix.raw, triple, quote)?;
            TokKind::Str(text)
        };
        Ok(Token {
            kind,
            line: line + self.line_base - 1,
            col,
        })
    }

    /// 读取固定位数的十六进制数字（用于 `\xNN`、`\uNNNN`）。
    fn read_hex(&mut self, n: usize) -> Result<char, CompileError> {
        let mut value: u32 = 0;
        for _ in 0..n {
            let c = match self.cur() {
                None => return Err(self.err("未闭合的字符串字面量")),
                Some(c) => c,
            };
            let digit = match c.to_digit(16) {
                Some(d) => d,
                None => return Err(self.err("无效的十六进制转义序列")),
            };
            value = value * 16 + digit;
            self.bump();
        }
        Ok(char::from_u32(value).unwrap_or('\u{fffd}'))
    }

    /// 处理一个转义序列并追加到 `out`。
    ///
    /// 调用时当前字符是反斜杠；返回 `false` 表示这是一个续行转义（不产生字符）。
    fn push_escape(&mut self, out: &mut String) -> Result<bool, CompileError> {
        self.bump(); // 反斜杠
        let e = match self.cur() {
            None => return Err(self.err("未闭合的字符串字面量")),
            Some(e) => e,
        };
        self.bump();
        match e {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '0' => out.push('\0'),
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'f' => out.push('\x0c'),
            'v' => out.push('\x0b'),
            '\n' => return Ok(false), // 续行
            'x' => out.push(self.read_hex(2)?),
            'u' => out.push(self.read_hex(4)?),
            'U' => out.push(self.read_hex(8)?),
            other => {
                // 未知转义：与 CPython 一致，原样保留反斜杠
                out.push('\\');
                out.push(other);
            }
        }
        Ok(true)
    }

    /// 扫描普通字符串的正文（不含引号）。
    fn lex_str_body(&mut self, raw: bool, triple: bool, quote: char) -> Result<String, CompileError> {
        let mut out = String::new();
        loop {
            let c = match self.cur() {
                None => return Err(self.err("未闭合的字符串字面量")),
                Some(c) => c,
            };
            if c == quote {
                if triple {
                    if self.cur() == Some(quote) && self.peek_at(1) == Some(quote) {
                        self.bump();
                        self.bump();
                        self.bump();
                        return Ok(out);
                    }
                    // 三引号内部的单个引号只是内容
                    out.push(quote);
                    self.bump();
                    continue;
                }
                self.bump();
                return Ok(out);
            }
            if c == '\\' {
                if raw {
                    // 原始字符串：反斜杠与其后的字符都原样保留
                    out.push('\\');
                    self.bump();
                    if let Some(c2) = self.cur() {
                        out.push(c2);
                        self.bump();
                    }
                    continue;
                }
                self.push_escape(&mut out)?;
                continue;
            }
            if c == '\n' && !triple {
                return Err(self.err("未闭合的字符串字面量"));
            }
            out.push(c);
            self.bump();
        }
    }

    // -- f-string --------------------------------------------------------

    /// 扫描 f-string 正文，返回片段序列。
    fn lex_fstring_body(&mut self, raw: bool, triple: bool, quote: char) -> Result<Vec<FStrSeg>, CompileError> {
        let mut segs: Vec<FStrSeg> = Vec::new();
        let mut lit = String::new();
        loop {
            let c = match self.cur() {
                None => return Err(self.err("未闭合的 f-string 字面量")),
                Some(c) => c,
            };
            // 结束引号
            if c == quote {
                if triple {
                    if self.cur() == Some(quote) && self.peek_at(1) == Some(quote) {
                        self.bump();
                        self.bump();
                        self.bump();
                        break;
                    }
                    // 三引号内部的单个引号只是内容
                    lit.push(quote);
                    self.bump();
                    continue;
                }
                self.bump();
                break;
            }
            match c {
                // 转义
                '\\' => {
                    if raw {
                        lit.push('\\');
                        self.bump();
                        if let Some(c2) = self.cur() {
                            lit.push(c2);
                            self.bump();
                        }
                    } else {
                        self.push_escape(&mut lit)?;
                    }
                }
                // 转义大括号
                '{' if self.peek_at(1) == Some('{') => {
                    lit.push('{');
                    self.bump();
                    self.bump();
                }
                '}' if self.peek_at(1) == Some('}') => {
                    lit.push('}');
                    self.bump();
                    self.bump();
                }
                // 替换字段
                '{' => {
                    let (seg, self_doc) = self.lex_fstring_field(raw)?;
                    if !lit.is_empty() {
                        segs.push(FStrSeg {
                            kind: FStrSegKind::Lit(std::mem::take(&mut lit)),
                        });
                    }
                    if let Some(prefix) = self_doc {
                        segs.push(FStrSeg {
                            kind: FStrSegKind::Lit(prefix),
                        });
                    }
                    segs.push(seg);
                }
                // 单独的右大括号是语法错误
                '}' => return Err(self.err("f-string 中出现多余的 '}'")),
                '\n' if !triple => return Err(self.err("未闭合的 f-string 字面量")),
                _ => {
                    lit.push(c);
                    self.bump();
                }
            }
        }
        if !lit.is_empty() {
            segs.push(FStrSeg {
                kind: FStrSegKind::Lit(lit),
            });
        }
        Ok(segs)
    }

    /// 解析一个 `{...}` 替换字段。
    ///
    /// 返回 `(字段, 自文档化前缀)`：后者只在 `f"{x=}"` 这种写法下非空，
    /// 此时 `x=` 这段字面量需要插到表达式结果之前。
    fn lex_fstring_field(&mut self, raw: bool) -> Result<(FStrSeg, Option<String>), CompileError> {
        let field_line = self.line;
        self.bump(); // '{'
        let expr_start = self.pos;
        let mut expr_end: Option<usize> = None;
        let mut depth: u32 = 0;
        let mut conv: Option<char> = None;
        let mut spec: Option<Vec<FStrSeg>> = None;
        // `f"{x=}"` 这种自文档化写法：等号前的内容要作为字面量输出。
        let mut self_doc = false;

        loop {
            let c = match self.cur() {
                None => return Err(self.err("未闭合的 f-string 替换字段")),
                Some(c) => c,
            };
            match c {
                // 字段里可以出现字符串字面量，跳过它以免其中的符号被误判
                '\'' | '"' => self.skip_embedded_string()?,
                '(' | '[' | '{' => {
                    depth += 1;
                    self.bump();
                }
                ')' | ']' => {
                    depth = depth.saturating_sub(1);
                    self.bump();
                }
                '}' => {
                    if depth == 0 {
                        if expr_end.is_none() {
                            expr_end = Some(self.pos);
                        }
                        self.bump();
                        break;
                    }
                    depth -= 1;
                    self.bump();
                }
                // 转换符 `!r` / `!s` / `!a`（`!=` 是比较运算符，不算转换符）
                '!' if depth == 0 && self.peek_at(1) != Some('=') => {
                    if expr_end.is_none() {
                        expr_end = Some(self.pos);
                    }
                    self.bump(); // '!'
                    let cc = match self.cur() {
                        None => return Err(self.err("未闭合的 f-string 替换字段")),
                        Some(c) => c,
                    };
                    self.bump();
                    match cc {
                        'r' | 's' | 'a' => conv = Some(cc),
                        _ => return Err(self.err(format!("未知的 f-string 转换符 '{}'", cc))),
                    }
                    match self.cur() {
                        Some('}') => {
                            self.bump();
                            break;
                        }
                        Some(':') => {} // 交给下面的 ':' 分支
                        _ => return Err(self.err("f-string 转换符之后只允许 ':' 或 '}'")),
                    }
                }
                // 格式规格
                ':' if depth == 0 => {
                    if expr_end.is_none() {
                        expr_end = Some(self.pos);
                    }
                    spec = Some(self.lex_fstring_spec(raw)?);
                    break;
                }
                // 自文档化等号 `f"{x=}"`
                '=' if depth == 0 && matches!(self.peek_at(1), Some('}') | Some('!') | Some(':')) => {
                    if expr_end.is_none() {
                        expr_end = Some(self.pos);
                    }
                    self_doc = true;
                    self.bump();
                }
                _ => {
                    self.bump();
                }
            }
        }

        let expr_end = expr_end.unwrap_or(self.pos);
        let expr_src: String = self.chars[expr_start..expr_end].iter().collect();
        // 递归调用同一个词法器：字段内部因此支持中文关键字与嵌套 f-string。
        let mut tokens = lex_at(&expr_src, &self.filename, field_line + self.line_base - 1)?;
        if matches!(tokens.last().map(|t| &t.kind), Some(TokKind::EndMarker)) {
            tokens.pop();
        }
        let self_doc_prefix = if self_doc {
            // `f"{x=}"`：把 "x=" 作为字面量插到表达式之前
            Some(format!("{}=", expr_src.trim()))
        } else {
            None
        };
        Ok((
            FStrSeg {
                kind: FStrSegKind::Expr {
                    tokens,
                    conv,
                    spec,
                },
            },
            self_doc_prefix,
        ))
    }

    /// 解析格式规格 `{表达式:>10}` 中的 `:...` 部分。
    fn lex_fstring_spec(&mut self, raw: bool) -> Result<Vec<FStrSeg>, CompileError> {
        self.bump(); // ':'
        let mut segs: Vec<FStrSeg> = Vec::new();
        let mut lit = String::new();
        loop {
            let c = match self.cur() {
                None => return Err(self.err("未闭合的 f-string 格式规格")),
                Some(c) => c,
            };
            match c {
                // 规格里的 `{{` / `}}` 是字面大括号
                '{' if self.peek_at(1) == Some('{') => {
                    lit.push('{');
                    self.bump();
                    self.bump();
                }
                '}' if self.peek_at(1) == Some('}') => {
                    lit.push('}');
                    self.bump();
                    self.bump();
                }
                // 嵌套字段，例如 `f"{x:{宽度}}"`
                '{' => {
                    let (seg, self_doc) = self.lex_fstring_field(raw)?;
                    if !lit.is_empty() {
                        segs.push(FStrSeg {
                            kind: FStrSegKind::Lit(std::mem::take(&mut lit)),
                        });
                    }
                    if let Some(prefix) = self_doc {
                        segs.push(FStrSeg {
                            kind: FStrSegKind::Lit(prefix),
                        });
                    }
                    segs.push(seg);
                }
                // 规格结束
                '}' => {
                    self.bump();
                    if !lit.is_empty() {
                        segs.push(FStrSeg {
                            kind: FStrSegKind::Lit(lit),
                        });
                    }
                    return Ok(segs);
                }
                '\\' => {
                    if raw {
                        lit.push('\\');
                        self.bump();
                        if let Some(c2) = self.cur() {
                            lit.push(c2);
                            self.bump();
                        }
                    } else {
                        self.push_escape(&mut lit)?;
                    }
                }
                _ => {
                    lit.push(c);
                    self.bump();
                }
            }
        }
    }

    /// 跳过 f-string 表达式内部的一段字符串字面量。
    fn skip_embedded_string(&mut self) -> Result<(), CompileError> {
        let quote = match self.cur() {
            None => return Err(self.err("未闭合的字符串字面量")),
            Some(q) => q,
        };
        self.bump();
        loop {
            match self.cur() {
                None => return Err(self.err("未闭合的字符串字面量")),
                Some('\\') => {
                    self.bump();
                    self.bump();
                }
                Some(c) if c == quote => {
                    self.bump();
                    return Ok(());
                }
                Some('\n') => return Err(self.err("未闭合的字符串字面量")),
                Some(_) => {
                    self.bump();
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 公共函数与辅助
// ---------------------------------------------------------------------------

/// 对整段源码做词法分析。文件名用于错误信息。
pub fn lex(src: &str, filename: &str) -> Result<Vec<Token>, CompileError> {
    // 容忍文件开头的 UTF-8 BOM（Windows 记事本/PowerShell 常见）。
    lex_at(src.strip_prefix('\u{feff}').unwrap_or(src), filename, 1)
}

/// 词法分析，并指定源码首行对应的原始行号（f-string 嵌套时用）。
fn lex_at(src: &str, filename: &str, line_base: u32) -> Result<Vec<Token>, CompileError> {
    let mut lx = Lexer::new(src, filename);
    lx.line_base = line_base;
    lx.run()?;
    Ok(lx.tokens)
}

/// 标识符首字符：Unicode 字母或下划线。
///
/// 用 `is_alphabetic` 而不是 `is_alphanumeric`，是为了排除以数字开头的
/// 标识符；汉字属于 Unicode 的 `Alphabetic`，因此天然可用。
fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// 标识符后续字符：Unicode 字母、数字或下划线。
fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 全角标点折叠成 ASCII。
fn fullwidth_half(c: char) -> Option<char> {
    FULLWIDTH_HINTS.iter().find(|(from, _)| *from == c).map(|(_, to)| *to)
}
