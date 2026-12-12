// ———————————————————————————————————————————————————————————
// 正则引擎（回溯匹配 + 捕获组 + 命名组 + 前后环视 + 懒惰量词）
// ———————————————————————————————————————————————————————————

use super::*;
#[derive(Clone)]
pub(crate) enum 正则式 {
    Empty,
    Char(char),
    CharCi(char),
    Any,
    类(Vec<(char, char)>, bool, bool),
    Word(bool),
    Start(bool),
    End(bool),
    WordBoundary(bool),
    Group(usize, Box<正则式>),
    Concat(Vec<正则式>),
    Alt(Vec<正则式>),
    Repeat(Box<正则式>, usize, Option<usize>, bool),
    Atomic(Box<正则式>),
    Possessive(Box<正则式>),
    Ahead(Box<正则式>, bool),
    Behind(Box<正则式>, bool),
    BackRef(usize),
    条件(usize, Box<正则式>, Box<正则式>),
}

pub(crate) struct 正则式解析器 {
    chars: Vec<char>,
    位置: usize,
    忽略大小写: bool,
    多行模式: bool,
    分组: usize,
    名称表: Vec<(String, usize)>,
}

impl 正则式解析器 {
    fn 新建(模式: &str) -> Self {
        正则式解析器 {
            chars: 模式.chars().collect(),
            位置: 0,
            忽略大小写: false,
            多行模式: false,
            分组: 0,
            名称表: Vec::new(),
        }
    }

    fn 预看(&self) -> Option<char> {
        self.chars.get(self.位置).copied()
    }

    fn 下一个字符(&mut self) -> Result<char, 运行时错误> {
        let c = self
            .预看()
            .ok_or_else(|| 运行时错误::新建("RegexError", "正则表达式意外结束"))?;
        self.位置 += 1;
        Ok(c)
    }

    fn 解析为(mut self) -> Result<(正则式, usize, Vec<(String, usize)>), 运行时错误> {
        if self.预看() == Some('^') {
            // 保留 `^` 作为锚点，不当作前缀。
        }
        let 节点 = self.解析备选()?;
        if self.位置 < self.chars.len() {
            return Err(运行时错误::新建("RegexError", "正则表达式有多余的字符"));
        }
        Ok((节点, self.分组, self.名称表))
    }

    fn 解析备选(&mut self) -> Result<正则式, 运行时错误> {
        let mut 备选集 = vec![self.解析连接()?];
        while self.预看() == Some('|') {
            self.位置 += 1;
            备选集.push(self.解析连接()?);
        }
        if 备选集.len() == 1 {
            Ok(备选集.pop().unwrap())
        } else {
            Ok(正则式::Alt(备选集))
        }
    }

    fn 解析连接(&mut self) -> Result<正则式, 运行时错误> {
        let mut 片段: Vec<正则式> = Vec::new();
        loop {
            match self.预看() {
                None | Some('|') | Some(')') => break,
                _ => {}
            }
            let 原子值 = self.解析原子()?;
            let 原子值 = self.解析重复(原子值)?;
            片段.push(原子值);
        }
        if 片段.is_empty() {
            Ok(正则式::Empty)
        } else if 片段.len() == 1 {
            Ok(片段.pop().unwrap())
        } else {
            Ok(正则式::Concat(片段))
        }
    }

    fn 解析重复(&mut self, 原子值: 正则式) -> Result<正则式, 运行时错误> {
        let (min, max) = match self.预看() {
            Some('*') => {
                self.位置 += 1;
                (0usize, None)
            }
            Some('+') => {
                self.位置 += 1;
                (1usize, None)
            }
            Some('?') => {
                self.位置 += 1;
                (0usize, Some(1))
            }
            Some('{') => {
                // 读 `{m}` / `{m,}` / `{m,n}`，读不成就当普通字符。
                let 保存值 = self.位置;
                self.位置 += 1;
                let mut 低值 = String::new();
                while let Some(c) = self.预看() {
                    if c.is_ascii_digit() {
                        低值.push(c);
                        self.位置 += 1;
                    } else {
                        break;
                    }
                }
                if 低值.is_empty() {
                    self.位置 = 保存值;
                    return Ok(原子值);
                }
                let 低值数量: usize = 低值.parse().unwrap_or(0);
                let mut 高值数量: Option<usize> = Some(低值数量);
                if self.预看() == Some(',') {
                    self.位置 += 1;
                    let mut 高位值 = String::new();
                    while let Some(c) = self.预看() {
                        if c.is_ascii_digit() {
                            高位值.push(c);
                            self.位置 += 1;
                        } else {
                            break;
                        }
                    }
                    高值数量 = if 高位值.is_empty() { None } else { 高位值.parse().ok() };
                }
                if self.预看() != Some('}') {
                    self.位置 = 保存值;
                    return Ok(原子值);
                }
                self.位置 += 1;
                (低值数量, 高值数量)
            }
            _ => return Ok(原子值),
        };
        let 惰性值 = self.预看() == Some('?');
        if 惰性值 {
            self.位置 += 1;
        }
        let 节点 = 正则式::Repeat(Box::new(原子值), min, max, 惰性值);
        if self.预看() == Some('+') {
            self.位置 += 1;
            return Ok(正则式::Possessive(Box::new(节点)));
        }
        Ok(节点)
    }

    fn 解析原子(&mut self) -> Result<正则式, 运行时错误> {
        let c = self.下一个字符()?;
        match c {
            '(' => {
                if self.预看() == Some('?') {
                    self.位置 += 1;
                    match self.预看() {
                        Some(':') => {
                            self.位置 += 1;
                            let 内部 = self.解析备选()?;
                            self.期待(')')?;
                            return Ok(内部);
                        }
                        Some('=') => {
                            self.位置 += 1;
                            let 内部 = self.解析备选()?;
                            self.期待(')')?;
                            return Ok(正则式::Ahead(Box::new(内部), false));
                        }
                        Some('!') => {
                            self.位置 += 1;
                            let 内部 = self.解析备选()?;
                            self.期待(')')?;
                            return Ok(正则式::Ahead(Box::new(内部), true));
                        }
                        Some('<') => {
                            self.位置 += 1;
                            match self.预看() {
                                Some('=') => {
                                    self.位置 += 1;
                                    let 内部 = self.解析备选()?;
                                    self.期待(')')?;
                                    return Ok(正则式::Behind(Box::new(内部), false));
                                }
                                Some('!') => {
                                    self.位置 += 1;
                                    let 内部 = self.解析备选()?;
                                    self.期待(')')?;
                                    return Ok(正则式::Behind(Box::new(内部), true));
                                }
                                _ => {
                                    let mut 名称 = String::new();
                                    loop {
                                        let 字符 = self.下一个字符()?;
                                        if 字符 == '>' {
                                            break;
                                        }
                                        名称.push(字符);
                                    }
                                    self.分组 += 1;
                                    let 下标 = self.分组;
                                    self.名称表.push((名称, 下标));
                                    let 内部 = self.解析备选()?;
                                    self.期待(')')?;
                                    return Ok(正则式::Group(下标, Box::new(内部)));
                                }
                            }
                        }
                        Some('>') => {
                            self.位置 += 1;
                            let 内部 = self.解析备选()?;
                            self.期待(')')?;
                            return Ok(正则式::Atomic(Box::new(内部)));
                        }
                        Some('P') => {
                            self.位置 += 1;
                            match self.预看() {
                                Some('<') => {
                                    self.位置 += 1;
                                    let mut 名称 = String::new();
                                    loop {
                                        let 字符 = self.下一个字符()?;
                                        if 字符 == '>' {
                                            break;
                                        }
                                        名称.push(字符);
                                    }
                                    self.分组 += 1;
                                    let 下标 = self.分组;
                                    self.名称表.push((名称, 下标));
                                    let 内部 = self.解析备选()?;
                                    self.期待(')')?;
                                    return Ok(正则式::Group(下标, Box::new(内部)));
                                }
                                Some('=') => {
                                    self.位置 += 1;
                                    let mut 名称 = String::new();
                                    loop {
                                        let 字符 = self.下一个字符()?;
                                        if 字符 == ')' {
                                            break;
                                        }
                                        名称.push(字符);
                                    }
                                    let 下标 = self
                                        .名称表
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == 名称)
                                        .map(|(_, i)| *i)
                                        .ok_or_else(|| {
                                            运行时错误::新建("RegexError", "未知的命名分组")
                                        })?;
                                    return Ok(正则式::BackRef(下标));
                                }
                                _ => {
                                    return Err(运行时错误::新建(
                                        "RegexError",
                                        "不支持的正则分组语法",
                                    ))
                                }
                            }
                        }
                        Some('(') => {
                            self.位置 += 1;
                            let mut 记号 = String::new();
                            loop {
                                let 字符 = self.下一个字符()?;
                                if 字符 == ')' {
                                    break;
                                }
                                记号.push(字符);
                            }
                            let 下标 = if let Ok(n) = 记号.parse::<usize>() {
                                n
                            } else {
                                self.名称表
                                    .iter()
                                    .rev()
                                    .find(|(n, _)| *n == 记号)
                                    .map(|(_, i)| *i)
                                    .ok_or_else(|| {
                                        运行时错误::新建("RegexError", "未知的命名分组")
                                    })?
                            };
                            let 是值 = self.解析连接()?;
                            let 无值 = if self.预看() == Some('|') {
                                self.位置 += 1;
                                Some(self.解析连接()?)
                            } else {
                                None
                            };
                            self.期待(')')?;
                            return Ok(正则式::条件(
                                下标,
                                Box::new(是值),
                                Box::new(无值.unwrap_or(正则式::Empty)),
                            ));
                        }
                        _ => {
                            return Err(运行时错误::新建("RegexError", "不支持的正则分组语法"));
                        }
                    }
                }
                self.分组 += 1;
                let 下标 = self.分组;
                let 内部 = self.解析备选()?;
                self.期待(')')?;
                Ok(正则式::Group(下标, Box::new(内部)))
            }
            '[' => self.解析字符类(),
            '.' => Ok(正则式::Any),
            '^' => Ok(正则式::Start(self.多行模式)),
            '$' => Ok(正则式::End(self.多行模式)),
            '\\' => self.解析转义(false),
            c => Ok(self.字面量(c)),
        }
    }

    fn 字面量(&self, c: char) -> 正则式 {
        if self.忽略大小写 {
            正则式::CharCi(c)
        } else {
            正则式::Char(c)
        }
    }

    fn 期待(&mut self, c: char) -> Result<(), 运行时错误> {
        if self.下一个字符()? == c {
            Ok(())
        } else {
            Err(运行时错误::新建("RegexError", "正则表达式括号不匹配"))
        }
    }

    /// 读十六进制数字（`\xHH` 两位、`\uHHHH` 四位）。
    fn 读十六进制(&mut self, 位数: usize) -> Result<u32, 运行时错误> {
        let mut 值 = 0u32;
        for _ in 0..位数 {
            let c = self.下一个字符()?;
            let 数字 = c.to_digit(16).ok_or_else(|| {
                运行时错误::新建("RegexError", format!("不完整的十六进制转义：\\{}", c))
            })?;
            值 = 值 * 16 + 数字;
        }
        Ok(值)
    }

    /// `\xHH` / `\uHHHH` 转义出来的字符。
    fn 十六进制字符(&mut self, 位数: usize) -> Result<char, 运行时错误> {
        let 值 = self.读十六进制(位数)?;
        char::from_u32(值).ok_or_else(|| {
            运行时错误::新建("RegexError", format!("十六进制转义越界：\\x{:02X}", 值))
        })
    }

    fn 解析转义(&mut self, in_class: bool) -> Result<正则式, 运行时错误> {
        let c = self.下一个字符()?;
        Ok(match c {
            'd' => 正则式::类(vec![('0', '9')], false, self.忽略大小写),
            'D' => 正则式::类(vec![('0', '9')], true, self.忽略大小写),
            'w' => 正则式::Word(false),
            'W' => 正则式::Word(true),
            's' => 正则式::类(
                vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')],
                false,
                self.忽略大小写,
            ),
            'S' => 正则式::类(
                vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')],
                true,
                self.忽略大小写,
            ),
            'n' => self.字面量('\n'),
            't' => self.字面量('\t'),
            'r' => self.字面量('\r'),
            '0' if !in_class => self.字面量('\0'),
            d if !in_class && d.is_ascii_digit() => {
                let mut n = d.to_digit(10).unwrap() as usize;
                while let Some(字符) = self.预看() {
                    if 字符.is_ascii_digit() {
                        n = n * 10 + 字符.to_digit(10).unwrap() as usize;
                        self.位置 += 1;
                    } else {
                        break;
                    }
                }
                正则式::BackRef(n)
            }
            'b' if !in_class => 正则式::WordBoundary(true),
            'B' if !in_class => 正则式::WordBoundary(false),
            'A' => 正则式::Start(false),
            'Z' => 正则式::End(false),
            'x' => {
                let c = self.十六进制字符(2)?;
                self.字面量(c)
            }
            'u' => {
                let c = self.十六进制字符(4)?;
                self.字面量(c)
            }
            其他 => self.字面量(其他),
        })
    }

    fn 跳过转义(&mut self) -> Result<char, 运行时错误> {
        let c = self.下一个字符()?;
        if c != '\\' {
            return Ok(match c {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                其他 => 其他,
            });
        }
        // 区间端点本身是转义（`[\x62-\x64]`）：再读一个字符才是转义种类。
        let 码 = self.下一个字符()?;
        Ok(match 码 {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'x' => self.十六进制字符(2)?,
            'u' => self.十六进制字符(4)?,
            其他 => 其他,
        })
    }

    fn 正则_类转义(&mut self, 范围集: &mut Vec<(char, char)>) -> Result<(), 运行时错误> {
        let c = self.下一个字符()?;
        match c {
            'd' => 范围集.push(('0', '9')),
            'w' => {
                范围集.push(('a', 'z'));
                范围集.push(('A', 'Z'));
                范围集.push(('0', '9'));
                范围集.push(('_', '_'));
                范围集.push(('\u{00c0}', '\u{024f}'));
                范围集.push(('\u{3040}', '\u{30ff}'));
                范围集.push(('\u{4e00}', '\u{9fff}'));
                范围集.push(('\u{ac00}', '\u{d7af}'));
            }
            's' => {
                范围集.push((' ', ' '));
                范围集.push(('\t', '\t'));
                范围集.push(('\n', '\n'));
                范围集.push(('\r', '\r'));
            }
            'n' => 范围集.push(('\n', '\n')),
            't' => 范围集.push(('\t', '\t')),
            'r' => 范围集.push(('\r', '\r')),
            'x' => {
                let c = self.十六进制字符(2)?;
                范围集.push((c, c));
            }
            'u' => {
                let c = self.十六进制字符(4)?;
                范围集.push((c, c));
            }
            其他 => 范围集.push((其他, 其他)),
        }
        Ok(())
    }

    /// 字符类里的单字符转义（`\n` `\t` `\r` `\xHH` `\uHHHH`）。
    ///
    /// 这类转义能当区间端点用（`[\x62-\x64]`），所以单独拎出来。
    /// 不是单字符转义（比如 `\d` `\w` `\s`）就返回 `None`，交回调用方处理；
    /// 此时**不消费**任何字符。
    fn 类单字符转义(&mut self) -> Result<Option<char>, 运行时错误> {
        let c = match self.预看() {
            Some(c) => c,
            None => return Ok(None),
        };
        match c {
            'n' => {
                self.位置 += 1;
                Ok(Some('\n'))
            }
            't' => {
                self.位置 += 1;
                Ok(Some('\t'))
            }
            'r' => {
                self.位置 += 1;
                Ok(Some('\r'))
            }
            'x' => {
                self.位置 += 1;
                Ok(Some(self.十六进制字符(2)?))
            }
            'u' => {
                self.位置 += 1;
                Ok(Some(self.十六进制字符(4)?))
            }
            _ => Ok(None),
        }
    }

    fn 解析字符类(&mut self) -> Result<正则式, 运行时错误> {
        let mut 负值 = false;
        if self.预看() == Some('^') {
            self.位置 += 1;
            负值 = true;
        }
        let mut 范围集: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            match self.预看() {
                None => break,
                Some(']') if !first => {
                    self.位置 += 1;
                    break;
                }
                _ => {}
            }
            first = false;
            let c = self.下一个字符()?;
            if c == '\\' {
                // 单字符转义可以当区间端点：`[\x62-\x64]`。
                if let Some(单字符) = self.类单字符转义()? {
                    if self.预看() == Some('-') && self.chars.get(self.位置 + 1).copied() != Some(']') {
                        self.位置 += 1;
                        let 高位值 = self.跳过转义()?;
                        范围集.push((单字符, 高位值));
                    } else {
                        范围集.push((单字符, 单字符));
                    }
                    continue;
                }
                self.正则_类转义(&mut 范围集)?;
                continue;
            }
            if self.预看() == Some('-') && self.chars.get(self.位置 + 1).copied() != Some(']') {
                self.位置 += 1;
                let 高位值 = self.跳过转义()?;
                范围集.push((c, 高位值));
            } else {
                范围集.push((c, c));
            }
        }
        Ok(正则式::类(范围集, 负值, self.忽略大小写))
    }
}

pub(crate) type 分组表 = Vec<Option<(usize, usize)>>;

pub(crate) fn 新正则_结束位置(节点: &正则式, t: &[char], 位置: usize, 捕获: &分组表) -> Vec<(usize, 分组表)> {
    match 节点 {
        正则式::Empty => vec![(位置, 捕获.clone())],
        正则式::Char(c) => {
            if t.get(位置) == Some(c) {
                vec![(位置 + 1, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::CharCi(c) => {
            if let Some(字符) = t.get(位置) {
                if 字符.to_lowercase().eq(c.to_lowercase()) {
                    return vec![(位置 + 1, 捕获.clone())];
                }
            }
            Vec::new()
        }
        正则式::Any => {
            if 位置 < t.len() && t[位置] != '\n' {
                vec![(位置 + 1, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Word(负值) => {
            if 位置 < t.len() {
                let c = t[位置];
                let 命中2 = c.is_alphanumeric() || c == '_';
                if 命中2 != *负值 {
                    vec![(位置 + 1, 捕获.clone())]
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        }
        正则式::类(范围集, 负值, ci) => {
            if 位置 >= t.len() {
                return Vec::new();
            }
            let c = t[位置];
            let mut 命中2 = 范围集.iter().any(|(a, b)| *a <= c && c <= *b);
            if !命中2 && *ci {
                for 小写值 in c.to_lowercase() {
                    命中2 = 命中2 || 范围集.iter().any(|(a, b)| *a <= 小写值 && 小写值 <= *b);
                }
                for 上界值 in c.to_uppercase() {
                    命中2 = 命中2 || 范围集.iter().any(|(a, b)| *a <= 上界值 && 上界值 <= *b);
                }
            }
            if 命中2 != *负值 {
                vec![(位置 + 1, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Start(多行模式) => {
            if 位置 == 0 || (*多行模式 && 位置 > 0 && t[位置 - 1] == '\n') {
                vec![(位置, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::End(多行模式) => {
            if 位置 == t.len() || (*多行模式 && 位置 < t.len() && t[位置] == '\n') {
                vec![(位置, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::WordBoundary(outer) => {
            let 是否词值 = |c: char| c.is_alphanumeric() || c == '_';
            let 之前值 = 位置 > 0 && 是否词值(t[位置 - 1]);
            let 之后值 = 位置 < t.len() && 是否词值(t[位置]);
            if (之前值 != 之后值) == *outer {
                vec![(位置, 捕获.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Group(下标, 内部) => {
            let mut 输出 = Vec::new();
            for (e, mut c) in 新正则_结束位置(内部, t, 位置, 捕获) {
                if *下标 < c.len() {
                    c[*下标] = Some((位置, e));
                }
                输出.push((e, c));
            }
            输出
        }
        正则式::Alt(备选集) => {
            let mut 输出 = Vec::new();
            for a in 备选集 {
                输出.extend(新正则_结束位置(a, t, 位置, 捕获));
            }
            输出
        }
        正则式::BackRef(下标) => match 捕获.get(*下标).and_then(|c| *c) {
            Some((s, e)) => {
                let len = e.saturating_sub(s);
                if 位置 + len <= t.len() && t[位置..位置 + len] == t[s..e] {
                    vec![(位置 + len, 捕获.clone())]
                } else {
                    Vec::new()
                }
            }
            None => Vec::new(),
        },
        正则式::条件(下标, 是值, 无值) => {
            let 已取出 = 捕获.get(*下标).map(|c| c.is_some()).unwrap_or(false);
            if 已取出 {
                新正则_结束位置(是值, t, 位置, 捕获)
            } else {
                新正则_结束位置(无值, t, 位置, 捕获)
            }
        }
        正则式::Concat(片段) => {
            let mut 当前 = vec![(位置, 捕获.clone())];
            for 部分 in 片段 {
                let mut next: Vec<(usize, 分组表)> = Vec::new();
                for (p, c) in 当前 {
                    next.extend(新正则_结束位置(部分, t, p, &c));
                }
                当前 = next;
                if 当前.is_empty() {
                    break;
                }
            }
            当前
        }
        正则式::Repeat(内部, min, max, 惰性值) => {
            let 限制 = max.unwrap_or(t.len() + 1);
            let mut 层级集: Vec<Vec<(usize, 分组表)>> = vec![vec![(位置, 捕获.clone())]];
            let mut 计数 = 1usize;
            while 计数 <= 限制 {
                let mut next: Vec<(usize, 分组表)> = Vec::new();
                for (p, c) in 层级集.last().unwrap() {
                    for (e, c2) in 新正则_结束位置(内部, t, *p, c) {
                        if e > *p {
                            next.push((e, c2));
                        }
                    }
                }
                if next.is_empty() {
                    break;
                }
                层级集.push(next);
                计数 += 1;
            }
            let mut 输出: Vec<(usize, 分组表)> = Vec::new();
            if *惰性值 {
                for (i, 层级值) in 层级集.iter().enumerate() {
                    if i < *min {
                        continue;
                    }
                    输出.extend(层级值.iter().cloned());
                }
            } else {
                for (i, 层级值) in 层级集.iter().enumerate().rev() {
                    if i < *min {
                        continue;
                    }
                    输出.extend(层级值.iter().cloned());
                }
            }
            输出
        }
        正则式::Atomic(内部) | 正则式::Possessive(内部) => {
            // 原子组/占有量词：只保留第一个（最长）结束位置，后续不再回溯进入。
            let mut r = 新正则_结束位置(内部, t, 位置, 捕获);
            r.truncate(1);
            r
        }
        正则式::Ahead(内部, 负值) => {
            let 结果集 = 新正则_结束位置(内部, t, 位置, 捕获);
            let 命中2 = !结果集.is_empty();
            if 命中2 != *负值 {
                if *负值 {
                    vec![(位置, 捕获.clone())]
                } else {
                    // 正向环视匹配成功：把环视内部捕获组的结果带出来（CPython 语义）。
                    结果集.into_iter().map(|(_, c)| (位置, c)).collect()
                }
            } else {
                Vec::new()
            }
        }
        正则式::Behind(内部, 负值) => {
            let mut 结果2: Vec<(usize, 分组表)> = Vec::new();
            for s in 0..=位置 {
                for (e, c) in 新正则_结束位置(内部, t, s, 捕获) {
                    if e == 位置 {
                        结果2.push((位置, c));
                    }
                }
            }
            if !结果2.is_empty() != *负值 {
                if *负值 {
                    vec![(位置, 捕获.clone())]
                } else {
                    结果2
                }
            } else {
                Vec::new()
            }
        }
    }
}

pub(crate) struct 正则编译体 {
    节点: 正则式,
    分组: usize,
    名称表: Vec<(String, usize)>,
}

pub(crate) struct 正则命中 {
    起点: usize,
    终点: usize,
    捕获: 分组表,
}

pub(crate) fn 新正则_编译(模式: &str) -> Result<正则编译体, 运行时错误> {
    let mut 模式值 = 模式.to_string();
    let mut 忽略大小写 = false;
    let mut 多行模式 = false;
    loop {
        if let Some(rest) = 模式值.strip_prefix("(?i)") {
            忽略大小写 = true;
            模式值 = rest.to_string();
        } else if let Some(rest) = 模式值.strip_prefix("(?m)") {
            多行模式 = true;
            模式值 = rest.to_string();
        } else {
            break;
        }
    }
    let mut p = 正则式解析器::新建(&模式值);
    p.忽略大小写 = 忽略大小写;
    p.多行模式 = 多行模式;
    let (节点, 分组, 名称集) = p.解析为()?;
    Ok(正则编译体 {
        节点,
        分组,
        名称表: 名称集,
    })
}

pub(crate) fn 新正则_查找(c: &正则编译体, t: &[char], from: usize) -> Option<正则命中> {
    for s in from..=t.len() {
        let 捕获: 分组表 = vec![None; c.分组 + 1];
        if let Some((e, caps2)) = 新正则_结束位置(&c.节点, t, s, &捕获).into_iter().next() {
            return Some(正则命中 {
                起点: s,
                终点: e,
                捕获: caps2,
            });
        }
    }
    None
}

pub(crate) fn 新正则_查找全部位置(c: &正则编译体, t: &[char]) -> Vec<正则命中> {
    let mut 输出: Vec<正则命中> = Vec::new();
    let mut from = 0usize;
    while let Some(h) = 新正则_查找(c, t, from) {
        let next = if h.终点 == h.起点 { h.终点 + 1 } else { h.终点 };
        输出.push(h);
        if next > t.len() {
            break;
        }
        from = next;
    }
    输出
}

pub(crate) fn 捕获组文本(t: &[char], 跨度: Option<(usize, usize)>) -> String {
    match 跨度 {
        Some((s, e)) => t[s..e].iter().collect(),
        None => String::new(),
    }
}

pub(crate) fn 正则文本(t: &[char], h: &正则命中) -> String {
    t[h.起点..h.终点].iter().collect()
}

pub(crate) fn 正则串(v: &值, 英文值: &str) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        _ => Err(运行时错误::新建("TypeError", format!("{} 需要文本", 英文值))),
    }
}

pub(crate) fn 新正则_计数参数(实参: &[值]) -> Option<usize> {
    match 实参.get(3) {
        Some(值::整数(n)) => Some((*n).max(0) as usize),
        _ => None,
    }
}

pub(crate) fn 构建正则() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("搜索", "search", 新正则_搜索)
        .函数("全部匹配", "findall", 新正则_全部匹配)
        .函数("替换", "sub", 正则替换)
        .函数("分割", "split", 正则分割)
        .函数("是否匹配", "ismatch", 正则是否匹配)
        .函数("全匹配", "fullmatch", 新正则_全匹配)
        .函数("替换计数", "subn", 正则替换计数)
        .函数("查找全部", "finditer", 新正则_查找全部)
    .函数("匹配", "match", 正则_起始匹配)
        .函数("搜索组", "search_groups", 新正则_搜索组)
        .函数("全部匹配组", "findall_groups", 新正则_全部匹配组)
        .函数("分组字典", "groupdict", 新正则_分组字典)
        .函数("搜索对象", "search_object", 新正则_搜索对象)
        .函数("转义", "escape", 新正则_转义);
    b.完成("正则")
}

/// 把可选标志参数（`忽略大小写`/`i`/`多行`/`m`，可用 `|`、`,`、空格分隔）
/// 转成内联前缀 `(?i)(?m)`，`新正则_编译` 会识别并消掉。
pub(crate) fn 正则_标志前缀(实参: &[值], 下标: usize) -> String {
    let Some(值::文本(t)) = 实参.get(下标) else {
        return String::new();
    };
    let mut 前缀 = String::new();
    let mut 忽略 = false;
    let mut 多行 = false;
    for 项 in t.split(['|', ',', ' ', '，', '+']) {
        match 项.trim().to_lowercase().as_str() {
            "i" | "忽略大小写" | "大小写不敏感" | "忽略大写" => 忽略 = true,
            "m" | "多行" => 多行 = true,
            _ => {}
        }
    }
    if 忽略 {
        前缀.push_str("(?i)");
    }
    if 多行 {
        前缀.push_str("(?m)");
    }
    前缀
}

pub(crate) fn 正则_起始匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "匹配")?);
    let 文本 = 正则串(&取实参(&实参, 1)?, "匹配")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本.chars().collect();
    Ok(值::布尔(
        新正则_查找(&c, &t, 0)
            .map(|h| h.起点 == 0)
            .unwrap_or(false),
    ))
}

pub(crate) fn 新正则_搜索(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "搜索")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "搜索")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    match 新正则_查找(&c, &t, 0) {
        Some(h) => Ok(文本值(正则文本(&t, &h))),
        None => Ok(值::空),
    }
}

pub(crate) fn 新正则_全部匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "全部匹配")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "全部匹配")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let 输出: Vec<值> = 新正则_查找全部位置(&c, &t)
        .iter()
        .map(|h| {
            if c.分组 == 0 {
                文本值(正则文本(&t, h))
            } else if c.分组 == 1 {
                文本值(捕获组文本(&t, h.捕获.get(1).and_then(|x| *x)))
            } else {
                let 项目: Vec<值> = (1..=c.分组)
                    .map(|i| 文本值(捕获组文本(&t, h.捕获.get(i).and_then(|x| *x))))
                    .collect();
                值::元组(std::rc::Rc::new(项目))
            }
        })
        .collect();
    Ok(值::新建列表(输出))
}

pub(crate) fn 正则替换串(
    虚机: &mut 虚拟机,
    编译体: &正则编译体,
    交互解释器: &值,
    原串: &[char],
    命中: &正则命中,
) -> Result<String, 运行时错误> {
    match 交互解释器 {
        值::文本(s) => {
            let mut 输出 = String::new();
            let mut chars = s.chars().peekable();
            while let Some(字符) = chars.next() {
                if 字符 == '\\' {
                    match chars.next() {
                        Some(d) if d.is_ascii_digit() => {
                            let mut n = d.to_digit(10).unwrap() as usize;
                            while let Some(next) = chars.peek().copied() {
                                if next.is_ascii_digit() {
                                    n = n * 10 + (next as u8 - b'0') as usize;
                                    chars.next();
                                } else {
                                    break;
                                }
                            }
                            if n == 0 {
                                输出.push_str(&正则文本(原串, 命中));
                            } else if let Some(Some(跨度)) = 命中.捕获.get(n) {
                                输出.push_str(&捕获组文本(原串, Some(*跨度)));
                            }
                        }
                        Some('g') => {
                            let mut 记号 = String::new();
                            if chars.next() == Some('<') {
                                loop {
                                    match chars.next() {
                                        Some('>') | None => break,
                                        Some(x) => 记号.push(x),
                                    }
                                }
                                let 下标 = if let Ok(n) = 记号.parse::<usize>() {
                                    Some(n)
                                } else {
                                    编译体.名称表
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == 记号)
                                        .map(|(_, i)| *i)
                                };
                                if let Some(下标) = 下标 {
                                    if 下标 == 0 {
                                        输出.push_str(&正则文本(原串, 命中));
                                    } else if let Some(Some(跨度)) = 命中.捕获.get(下标) {
                                        输出.push_str(&捕获组文本(原串, Some(*跨度)));
                                    }
                                }
                            }
                        }
                        Some('n') => 输出.push('\n'),
                        Some('t') => 输出.push('\t'),
                        Some(其他) => 输出.push(其他),
                        None => 输出.push('\\'),
                    }
                } else {
                    输出.push(字符);
                }
            }
            Ok(输出)
        }
        函数 => {
            let m = 文本值(正则文本(原串, 命中));
            let r = 虚机.调用值(函数, vec![m], vec![])?;
            Ok(正则串(&r, "替换")?)
        }
    }
}

pub(crate) fn 正则替换实现(
    虚机: &mut 虚拟机,
    实参: Vec<值>,
    _含计数: bool,
) -> Result<(String, usize), 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 3), 正则串(&取实参(&实参, 0)?, "替换")?);
    let 交互解释器 = 取实参(&实参, 1)?;
    let 文本错误 = 正则串(&取实参(&实参, 2)?, "替换")?;
    let 限制 = 新正则_计数参数(&实参).unwrap_or(usize::MAX);
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出 = String::new();
    let mut last = 0usize;
    let mut n = 0usize;
    for h in 新正则_查找全部位置(&c, &t) {
        if n >= 限制 {
            break;
        }
        输出.extend(&t[last..h.起点]);
        输出.push_str(&正则替换串(虚机, &c, &交互解释器, &t, &h)?);
        last = h.终点;
        n += 1;
    }
    输出.extend(&t[last..]);
    Ok((输出, n))
}

pub(crate) fn 正则替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (s, _) = 正则替换实现(虚机, 实参, false)?;
    Ok(文本值(s))
}

pub(crate) fn 正则替换计数(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (s, n) = 正则替换实现(虚机, 实参, true)?;
    Ok(值::元组(std::rc::Rc::new(vec![文本值(s), 值::整数(n as i64)])))
}

pub(crate) fn 正则分割(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "分割")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "分割")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出: Vec<值> = Vec::new();
    let mut last = 0usize;
    for h in 新正则_查找全部位置(&c, &t) {
        输出.push(文本值(t[last..h.起点].iter().collect::<String>()));
        // CPython 的 re.split 会把捕获组内容插进结果里。
        for 分组索引 in 1..=c.分组 {
            输出.push(文本值(捕获组文本(&t, h.捕获.get(分组索引).and_then(|x| *x))));
        }
        last = h.终点;
    }
    输出.push(文本值(t[last..].iter().collect::<String>()));
    Ok(值::新建列表(输出))
}

pub(crate) fn 正则是否匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "是否匹配")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "是否匹配")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    Ok(值::布尔(新正则_查找(&c, &t, 0).is_some()))
}

pub(crate) fn 新正则_全匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "全匹配")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "全匹配")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let 捕获: 分组表 = vec![None; c.分组 + 1];
    let 成功值 = 新正则_结束位置(&c.节点, &t, 0, &捕获)
        .iter()
        .any(|(e, _)| *e == t.len());
    Ok(值::布尔(成功值))
}

pub(crate) fn 新正则_查找全部(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "查找全部")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "查找全部")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let 输出: Vec<值> = 新正则_查找全部位置(&c, &t)
        .iter()
        .map(|h| 文本值(正则文本(&t, h)))
        .collect();
    Ok(值::新建列表(输出))
}

pub(crate) fn 新正则_搜索组(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "搜索组")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "搜索组")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let h = 新正则_查找(&c, &t, 0)
        .ok_or_else(|| 运行时错误::新建("RegexError", "没有匹配"))?;
    let mut 输出: Vec<值> = vec![文本值(正则文本(&t, &h))];
    for 分组索引 in 1..=c.分组 {
        输出.push(文本值(捕获组文本(&t, h.捕获.get(分组索引).copied().flatten())));
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 新正则_全部匹配组(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "全部匹配组")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "全部匹配组")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出: Vec<值> = Vec::new();
    for h in 新正则_查找全部位置(&c, &t) {
        let mut 分组: Vec<值> = Vec::new();
        for 分组索引 in 1..=c.分组 {
            分组.push(文本值(捕获组文本(&t, h.捕获.get(分组索引).copied().flatten())));
        }
        输出.push(值::新建列表(分组));
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 新正则_分组字典(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "分组字典")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "分组字典")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut d = crate::值模块::字典::新建();
    if let Some(h) = 新正则_查找(&c, &t, 0) {
        for (名称, 下标) in &c.名称表 {
            d.插入(
                文本值(名称.clone()),
                文本值(捕获组文本(&t, h.捕获.get(*下标).copied().flatten())),
            );
        }
    }
    Ok(值::新建字典(d))
}

pub(crate) fn 新正则_搜索对象(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = format!("{}{}", 正则_标志前缀(&实参, 2), 正则串(&取实参(&实参, 0)?, "搜索对象")?);
    let 文本错误 = 正则串(&取实参(&实参, 1)?, "搜索对象")?;
    let c = 新正则_编译(&模式值)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let Some(h) = 新正则_查找(&c, &t, 0) else {
        return Ok(值::空);
    };
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("文本"), 文本值(正则文本(&t, &h)));
    d.插入(文本值("起始"), 值::整数(h.起点 as i64));
    d.插入(文本值("结束"), 值::整数(h.终点 as i64));
    let mut 分组: Vec<值> = Vec::new();
    for 分组索引 in 1..=c.分组 {
        分组.push(文本值(捕获组文本(&t, h.捕获.get(分组索引).copied().flatten())));
    }
    d.插入(文本值("分组"), 值::新建列表(分组));
    Ok(值::新建字典(d))
}

pub(crate) fn 新正则_转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 正则串(&取实参(&实参, 0)?, "转义")?;
    let mut 输出 = String::new();
    for 字符 in 文本错误.chars() {
        if "\\^$.|?*+()[]{}".contains(字符) {
            输出.push('\\');
        }
        输出.push(字符);
    }
    Ok(文本值(输出))
}
