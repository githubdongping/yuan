// ———————————————————————————————————————————————————————————
// 正则引擎（回溯匹配 + 捕获组 + 命名组 + 前后环视 + 懒惰量词）
// ———————————————————————————————————————————————————————————

#[derive(Clone)]
enum 正则式 {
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

struct 正则式解析器 {
    chars: Vec<char>,
    位置: usize,
    icase: bool,
    multiline: bool,
    groups: usize,
    名称表: Vec<(String, usize)>,
}

impl 正则式解析器 {
    fn 新建(pattern: &str) -> Self {
        正则式解析器 {
            chars: pattern.chars().collect(),
            位置: 0,
            icase: false,
            multiline: false,
            groups: 0,
            名称表: Vec::new(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.位置).copied()
    }

    fn 下一个字符(&mut self) -> Result<char, 运行时错误> {
        let c = self
            .peek()
            .ok_or_else(|| 运行时错误::新建("RegexError", "正则表达式意外结束"))?;
        self.位置 += 1;
        Ok(c)
    }

    fn parse(mut self) -> Result<(正则式, usize, Vec<(String, usize)>), 运行时错误> {
        if self.peek() == Some('^') {
            // 保留 `^` 作为锚点，不当作前缀。
        }
        let node = self.解析备选()?;
        if self.位置 < self.chars.len() {
            return Err(运行时错误::新建("RegexError", "正则表达式有多余的字符"));
        }
        Ok((node, self.groups, self.名称表))
    }

    fn 解析备选(&mut self) -> Result<正则式, 运行时错误> {
        let mut alts = vec![self.解析连接()?];
        while self.peek() == Some('|') {
            self.位置 += 1;
            alts.push(self.解析连接()?);
        }
        if alts.len() == 1 {
            Ok(alts.pop().unwrap())
        } else {
            Ok(正则式::Alt(alts))
        }
    }

    fn 解析连接(&mut self) -> Result<正则式, 运行时错误> {
        let mut parts: Vec<正则式> = Vec::new();
        loop {
            match self.peek() {
                None | Some('|') | Some(')') => break,
                _ => {}
            }
            let atom = self.解析原子()?;
            let atom = self.解析重复(atom)?;
            parts.push(atom);
        }
        if parts.is_empty() {
            Ok(正则式::Empty)
        } else if parts.len() == 1 {
            Ok(parts.pop().unwrap())
        } else {
            Ok(正则式::Concat(parts))
        }
    }

    fn 解析重复(&mut self, atom: 正则式) -> Result<正则式, 运行时错误> {
        let (min, max) = match self.peek() {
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
                let save = self.位置;
                self.位置 += 1;
                let mut lo = String::new();
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        lo.push(c);
                        self.位置 += 1;
                    } else {
                        break;
                    }
                }
                if lo.is_empty() {
                    self.位置 = save;
                    return Ok(atom);
                }
                let lo_n: usize = lo.parse().unwrap_or(0);
                let mut hi_n: Option<usize> = Some(lo_n);
                if self.peek() == Some(',') {
                    self.位置 += 1;
                    let mut hi = String::new();
                    while let Some(c) = self.peek() {
                        if c.is_ascii_digit() {
                            hi.push(c);
                            self.位置 += 1;
                        } else {
                            break;
                        }
                    }
                    hi_n = if hi.is_empty() { None } else { hi.parse().ok() };
                }
                if self.peek() != Some('}') {
                    self.位置 = save;
                    return Ok(atom);
                }
                self.位置 += 1;
                (lo_n, hi_n)
            }
            _ => return Ok(atom),
        };
        let lazy = self.peek() == Some('?');
        if lazy {
            self.位置 += 1;
        }
        let node = 正则式::Repeat(Box::new(atom), min, max, lazy);
        if self.peek() == Some('+') {
            self.位置 += 1;
            return Ok(正则式::Possessive(Box::new(node)));
        }
        Ok(node)
    }

    fn 解析原子(&mut self) -> Result<正则式, 运行时错误> {
        let c = self.下一个字符()?;
        match c {
            '(' => {
                if self.peek() == Some('?') {
                    self.位置 += 1;
                    match self.peek() {
                        Some(':') => {
                            self.位置 += 1;
                            let inner = self.解析备选()?;
                            self.expect(')')?;
                            return Ok(inner);
                        }
                        Some('=') => {
                            self.位置 += 1;
                            let inner = self.解析备选()?;
                            self.expect(')')?;
                            return Ok(正则式::Ahead(Box::new(inner), false));
                        }
                        Some('!') => {
                            self.位置 += 1;
                            let inner = self.解析备选()?;
                            self.expect(')')?;
                            return Ok(正则式::Ahead(Box::new(inner), true));
                        }
                        Some('<') => {
                            self.位置 += 1;
                            match self.peek() {
                                Some('=') => {
                                    self.位置 += 1;
                                    let inner = self.解析备选()?;
                                    self.expect(')')?;
                                    return Ok(正则式::Behind(Box::new(inner), false));
                                }
                                Some('!') => {
                                    self.位置 += 1;
                                    let inner = self.解析备选()?;
                                    self.expect(')')?;
                                    return Ok(正则式::Behind(Box::new(inner), true));
                                }
                                _ => {
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.下一个字符()?;
                                        if ch == '>' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    self.groups += 1;
                                    let idx = self.groups;
                                    self.名称表.push((name, idx));
                                    let inner = self.解析备选()?;
                                    self.expect(')')?;
                                    return Ok(正则式::Group(idx, Box::new(inner)));
                                }
                            }
                        }
                        Some('>') => {
                            self.位置 += 1;
                            let inner = self.解析备选()?;
                            self.expect(')')?;
                            return Ok(正则式::Atomic(Box::new(inner)));
                        }
                        Some('P') => {
                            self.位置 += 1;
                            match self.peek() {
                                Some('<') => {
                                    self.位置 += 1;
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.下一个字符()?;
                                        if ch == '>' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    self.groups += 1;
                                    let idx = self.groups;
                                    self.名称表.push((name, idx));
                                    let inner = self.解析备选()?;
                                    self.expect(')')?;
                                    return Ok(正则式::Group(idx, Box::new(inner)));
                                }
                                Some('=') => {
                                    self.位置 += 1;
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.下一个字符()?;
                                        if ch == ')' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    let idx = self
                                        .名称表
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == name)
                                        .map(|(_, i)| *i)
                                        .ok_or_else(|| {
                                            运行时错误::新建("RegexError", "未知的命名分组")
                                        })?;
                                    return Ok(正则式::BackRef(idx));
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
                            let mut token = String::new();
                            loop {
                                let ch = self.下一个字符()?;
                                if ch == ')' {
                                    break;
                                }
                                token.push(ch);
                            }
                            let idx = if let Ok(n) = token.parse::<usize>() {
                                n
                            } else {
                                self.名称表
                                    .iter()
                                    .rev()
                                    .find(|(n, _)| *n == token)
                                    .map(|(_, i)| *i)
                                    .ok_or_else(|| {
                                        运行时错误::新建("RegexError", "未知的命名分组")
                                    })?
                            };
                            let yes = self.解析连接()?;
                            let no = if self.peek() == Some('|') {
                                self.位置 += 1;
                                Some(self.解析连接()?)
                            } else {
                                None
                            };
                            self.expect(')')?;
                            return Ok(正则式::条件(
                                idx,
                                Box::new(yes),
                                Box::new(no.unwrap_or(正则式::Empty)),
                            ));
                        }
                        _ => {
                            return Err(运行时错误::新建("RegexError", "不支持的正则分组语法"));
                        }
                    }
                }
                self.groups += 1;
                let idx = self.groups;
                let inner = self.解析备选()?;
                self.expect(')')?;
                Ok(正则式::Group(idx, Box::new(inner)))
            }
            '[' => self.解析字符类(),
            '.' => Ok(正则式::Any),
            '^' => Ok(正则式::Start(self.multiline)),
            '$' => Ok(正则式::End(self.multiline)),
            '\\' => self.解析转义(false),
            c => Ok(self.lit(c)),
        }
    }

    fn lit(&self, c: char) -> 正则式 {
        if self.icase {
            正则式::CharCi(c)
        } else {
            正则式::Char(c)
        }
    }

    fn expect(&mut self, c: char) -> Result<(), 运行时错误> {
        if self.下一个字符()? == c {
            Ok(())
        } else {
            Err(运行时错误::新建("RegexError", "正则表达式括号不匹配"))
        }
    }

    fn 解析转义(&mut self, in_class: bool) -> Result<正则式, 运行时错误> {
        let c = self.下一个字符()?;
        Ok(match c {
            'd' => 正则式::类(vec![('0', '9')], false, self.icase),
            'D' => 正则式::类(vec![('0', '9')], true, self.icase),
            'w' => 正则式::Word(false),
            'W' => 正则式::Word(true),
            's' => 正则式::类(
                vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')],
                false,
                self.icase,
            ),
            'S' => 正则式::类(
                vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')],
                true,
                self.icase,
            ),
            'n' => self.lit('\n'),
            't' => self.lit('\t'),
            'r' => self.lit('\r'),
            '0' if !in_class => self.lit('\0'),
            d if !in_class && d.is_ascii_digit() => {
                let mut n = d.to_digit(10).unwrap() as usize;
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_digit() {
                        n = n * 10 + ch.to_digit(10).unwrap() as usize;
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
            other => self.lit(other),
        })
    }

    fn skip_escape(&mut self) -> Result<char, 运行时错误> {
        let c = self.下一个字符()?;
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            other => other,
        })
    }

    fn 正则_类转义(&mut self, ranges: &mut Vec<(char, char)>) -> Result<(), 运行时错误> {
        let c = self.下一个字符()?;
        match c {
            'd' => ranges.push(('0', '9')),
            'w' => {
                ranges.push(('a', 'z'));
                ranges.push(('A', 'Z'));
                ranges.push(('0', '9'));
                ranges.push(('_', '_'));
                ranges.push(('\u{00c0}', '\u{024f}'));
                ranges.push(('\u{3040}', '\u{30ff}'));
                ranges.push(('\u{4e00}', '\u{9fff}'));
                ranges.push(('\u{ac00}', '\u{d7af}'));
            }
            's' => {
                ranges.push((' ', ' '));
                ranges.push(('\t', '\t'));
                ranges.push(('\n', '\n'));
                ranges.push(('\r', '\r'));
            }
            'n' => ranges.push(('\n', '\n')),
            't' => ranges.push(('\t', '\t')),
            'r' => ranges.push(('\r', '\r')),
            other => ranges.push((other, other)),
        }
        Ok(())
    }

    fn 解析字符类(&mut self) -> Result<正则式, 运行时错误> {
        let mut neg = false;
        if self.peek() == Some('^') {
            self.位置 += 1;
            neg = true;
        }
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            match self.peek() {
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
                self.正则_类转义(&mut ranges)?;
                continue;
            }
            if self.peek() == Some('-') && self.chars.get(self.位置 + 1).copied() != Some(']') {
                self.位置 += 1;
                let hi = self.skip_escape()?;
                ranges.push((c, hi));
            } else {
                ranges.push((c, c));
            }
        }
        Ok(正则式::类(ranges, neg, self.icase))
    }
}

type Caps = Vec<Option<(usize, usize)>>;

fn 新正则_结束位置(node: &正则式, t: &[char], 位置: usize, caps: &Caps) -> Vec<(usize, Caps)> {
    match node {
        正则式::Empty => vec![(位置, caps.clone())],
        正则式::Char(c) => {
            if t.get(位置) == Some(c) {
                vec![(位置 + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::CharCi(c) => {
            if let Some(ch) = t.get(位置) {
                if ch.to_lowercase().eq(c.to_lowercase()) {
                    return vec![(位置 + 1, caps.clone())];
                }
            }
            Vec::new()
        }
        正则式::Any => {
            if 位置 < t.len() && t[位置] != '\n' {
                vec![(位置 + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Word(neg) => {
            if 位置 < t.len() {
                let c = t[位置];
                let hit = c.is_alphanumeric() || c == '_';
                if hit != *neg {
                    vec![(位置 + 1, caps.clone())]
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        }
        正则式::类(ranges, neg, ci) => {
            if 位置 >= t.len() {
                return Vec::new();
            }
            let c = t[位置];
            let mut hit = ranges.iter().any(|(a, b)| *a <= c && c <= *b);
            if !hit && *ci {
                for lc in c.to_lowercase() {
                    hit = hit || ranges.iter().any(|(a, b)| *a <= lc && lc <= *b);
                }
                for uc in c.to_uppercase() {
                    hit = hit || ranges.iter().any(|(a, b)| *a <= uc && uc <= *b);
                }
            }
            if hit != *neg {
                vec![(位置 + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Start(multiline) => {
            if 位置 == 0 || (*multiline && 位置 > 0 && t[位置 - 1] == '\n') {
                vec![(位置, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::End(multiline) => {
            if 位置 == t.len() || (*multiline && 位置 < t.len() && t[位置] == '\n') {
                vec![(位置, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::WordBoundary(outer) => {
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            let before = 位置 > 0 && is_word(t[位置 - 1]);
            let after = 位置 < t.len() && is_word(t[位置]);
            if (before != after) == *outer {
                vec![(位置, caps.clone())]
            } else {
                Vec::new()
            }
        }
        正则式::Group(idx, inner) => {
            let mut 输出 = Vec::new();
            for (e, mut c) in 新正则_结束位置(inner, t, 位置, caps) {
                if *idx < c.len() {
                    c[*idx] = Some((位置, e));
                }
                输出.push((e, c));
            }
            输出
        }
        正则式::Alt(alts) => {
            let mut 输出 = Vec::new();
            for a in alts {
                输出.extend(新正则_结束位置(a, t, 位置, caps));
            }
            输出
        }
        正则式::BackRef(idx) => match caps.get(*idx).and_then(|c| *c) {
            Some((s, e)) => {
                let len = e.saturating_sub(s);
                if 位置 + len <= t.len() && t[位置..位置 + len] == t[s..e] {
                    vec![(位置 + len, caps.clone())]
                } else {
                    Vec::new()
                }
            }
            None => Vec::new(),
        },
        正则式::条件(idx, yes, no) => {
            let taken = caps.get(*idx).map(|c| c.is_some()).unwrap_or(false);
            if taken {
                新正则_结束位置(yes, t, 位置, caps)
            } else {
                新正则_结束位置(no, t, 位置, caps)
            }
        }
        正则式::Concat(parts) => {
            let mut cur = vec![(位置, caps.clone())];
            for part in parts {
                let mut next: Vec<(usize, Caps)> = Vec::new();
                for (p, c) in cur {
                    next.extend(新正则_结束位置(part, t, p, &c));
                }
                cur = next;
                if cur.is_empty() {
                    break;
                }
            }
            cur
        }
        正则式::Repeat(inner, min, max, lazy) => {
            let limit = max.unwrap_or(t.len() + 1);
            let mut levels: Vec<Vec<(usize, Caps)>> = vec![vec![(位置, caps.clone())]];
            let mut count = 1usize;
            while count <= limit {
                let mut next: Vec<(usize, Caps)> = Vec::new();
                for (p, c) in levels.last().unwrap() {
                    for (e, c2) in 新正则_结束位置(inner, t, *p, c) {
                        if e > *p {
                            next.push((e, c2));
                        }
                    }
                }
                if next.is_empty() {
                    break;
                }
                levels.push(next);
                count += 1;
            }
            let mut 输出: Vec<(usize, Caps)> = Vec::new();
            if *lazy {
                for (i, level) in levels.iter().enumerate() {
                    if i < *min {
                        continue;
                    }
                    输出.extend(level.iter().cloned());
                }
            } else {
                for (i, level) in levels.iter().enumerate().rev() {
                    if i < *min {
                        continue;
                    }
                    输出.extend(level.iter().cloned());
                }
            }
            输出
        }
        正则式::Atomic(inner) | 正则式::Possessive(inner) => {
            // 原子组/占有量词：只保留第一个（最长）结束位置，后续不再回溯进入。
            let mut r = 新正则_结束位置(inner, t, 位置, caps);
            r.truncate(1);
            r
        }
        正则式::Ahead(inner, neg) => {
            let results = 新正则_结束位置(inner, t, 位置, caps);
            let hit = !results.is_empty();
            if hit != *neg {
                if *neg {
                    vec![(位置, caps.clone())]
                } else {
                    // 正向环视匹配成功：把环视内部捕获组的结果带出来（CPython 语义）。
                    results.into_iter().map(|(_, c)| (位置, c)).collect()
                }
            } else {
                Vec::new()
            }
        }
        正则式::Behind(inner, neg) => {
            let mut res: Vec<(usize, Caps)> = Vec::new();
            for s in 0..=位置 {
                for (e, c) in 新正则_结束位置(inner, t, s, caps) {
                    if e == 位置 {
                        res.push((位置, c));
                    }
                }
            }
            if !res.is_empty() != *neg {
                if *neg {
                    vec![(位置, caps.clone())]
                } else {
                    res
                }
            } else {
                Vec::new()
            }
        }
    }
}

struct 正则编译体 {
    node: 正则式,
    groups: usize,
    名称表: Vec<(String, usize)>,
}

struct 正则命中 {
    start: usize,
    end: usize,
    caps: Caps,
}

fn 新正则_编译(pattern: &str) -> Result<正则编译体, 运行时错误> {
    let mut pat = pattern.to_string();
    let mut icase = false;
    let mut multiline = false;
    loop {
        if let Some(rest) = pat.strip_prefix("(?i)") {
            icase = true;
            pat = rest.to_string();
        } else if let Some(rest) = pat.strip_prefix("(?m)") {
            multiline = true;
            pat = rest.to_string();
        } else {
            break;
        }
    }
    let mut p = 正则式解析器::新建(&pat);
    p.icase = icase;
    p.multiline = multiline;
    let (node, groups, names) = p.parse()?;
    Ok(正则编译体 {
        node,
        groups,
        名称表: names,
    })
}

fn 新正则_查找(c: &正则编译体, t: &[char], from: usize) -> Option<正则命中> {
    for s in from..=t.len() {
        let caps: Caps = vec![None; c.groups + 1];
        if let Some((e, caps2)) = 新正则_结束位置(&c.node, t, s, &caps).into_iter().next() {
            return Some(正则命中 {
                start: s,
                end: e,
                caps: caps2,
            });
        }
    }
    None
}

fn 新正则_查找全部位置(c: &正则编译体, t: &[char]) -> Vec<正则命中> {
    let mut 输出: Vec<正则命中> = Vec::new();
    let mut from = 0usize;
    while let Some(h) = 新正则_查找(c, t, from) {
        let next = if h.end == h.start { h.end + 1 } else { h.end };
        输出.push(h);
        if next > t.len() {
            break;
        }
        from = next;
    }
    输出
}

fn 捕获组文本(t: &[char], span: Option<(usize, usize)>) -> String {
    match span {
        Some((s, e)) => t[s..e].iter().collect(),
        None => String::new(),
    }
}

fn rx_text(t: &[char], h: &正则命中) -> String {
    t[h.start..h.end].iter().collect()
}

fn rx_str(v: &值, en: &str) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        _ => Err(运行时错误::新建("TypeError", format!("{} 需要文本", en))),
    }
}

fn 新正则_计数参数(实参: &[值]) -> Option<usize> {
    match 实参.get(3) {
        Some(值::整数(n)) => Some((*n).max(0) as usize),
        _ => None,
    }
}

fn build_re() -> 值 {
    let mut b = 模块构建器::新建();
    b.func("搜索", "search", 新正则_搜索)
        .func("全部匹配", "findall", 新正则_全部匹配)
        .func("替换", "sub", rx_sub)
        .func("分割", "split", rx_split)
        .func("是否匹配", "ismatch", rx_is_match)
        .func("全匹配", "fullmatch", 新正则_全匹配)
        .func("替换计数", "subn", rx_subn)
        .func("查找全部", "finditer", 新正则_查找全部)
        .func("搜索组", "search_groups", 新正则_搜索组)
        .func("全部匹配组", "findall_groups", 新正则_全部匹配组)
        .func("分组字典", "groupdict", 新正则_分组字典)
        .func("搜索对象", "search_object", 新正则_搜索对象)
        .func("转义", "escape", 新正则_转义);
    b.finish("正则")
}

fn 新正则_搜索(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "搜索")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "搜索")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    match 新正则_查找(&c, &t, 0) {
        Some(h) => Ok(文本值(rx_text(&t, &h))),
        None => Ok(值::空),
    }
}

fn 新正则_全部匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "全部匹配")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "全部匹配")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let 输出: Vec<值> = 新正则_查找全部位置(&c, &t)
        .iter()
        .map(|h| {
            if c.groups == 0 {
                文本值(rx_text(&t, h))
            } else if c.groups == 1 {
                文本值(捕获组文本(&t, h.caps.get(1).and_then(|x| *x)))
            } else {
                let items: Vec<值> = (1..=c.groups)
                    .map(|i| 文本值(捕获组文本(&t, h.caps.get(i).and_then(|x| *x))))
                    .collect();
                值::元组(std::rc::Rc::new(items))
            }
        })
        .collect();
    Ok(值::new_list(输出))
}

fn rx_replacement(
    vm: &mut 虚拟机,
    c: &正则编译体,
    交互解释器: &值,
    t: &[char],
    h: &正则命中,
) -> Result<String, 运行时错误> {
    match 交互解释器 {
        值::文本(s) => {
            let mut 输出 = String::new();
            let mut chars = s.chars().peekable();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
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
                                输出.push_str(&rx_text(t, h));
                            } else if let Some(Some(span)) = h.caps.get(n) {
                                输出.push_str(&捕获组文本(t, Some(*span)));
                            }
                        }
                        Some('g') => {
                            let mut token = String::new();
                            if chars.next() == Some('<') {
                                loop {
                                    match chars.next() {
                                        Some('>') | None => break,
                                        Some(x) => token.push(x),
                                    }
                                }
                                let idx = if let Ok(n) = token.parse::<usize>() {
                                    Some(n)
                                } else {
                                    c.名称表
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == token)
                                        .map(|(_, i)| *i)
                                };
                                if let Some(idx) = idx {
                                    if idx == 0 {
                                        输出.push_str(&rx_text(t, h));
                                    } else if let Some(Some(span)) = h.caps.get(idx) {
                                        输出.push_str(&捕获组文本(t, Some(*span)));
                                    }
                                }
                            }
                        }
                        Some('n') => 输出.push('\n'),
                        Some('t') => 输出.push('\t'),
                        Some(other) => 输出.push(other),
                        None => 输出.push('\\'),
                    }
                } else {
                    输出.push(ch);
                }
            }
            Ok(输出)
        }
        func => {
            let m = 文本值(rx_text(t, h));
            let r = vm.调用值(func, vec![m], vec![])?;
            Ok(rx_str(&r, "替换")?)
        }
    }
}

fn rx_sub_impl(
    vm: &mut 虚拟机,
    实参: Vec<值>,
    with_count: bool,
) -> Result<(String, usize), 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "替换")?;
    let 交互解释器 = 取实参(&实参, 1)?;
    let 文本错误 = rx_str(&取实参(&实参, 2)?, "替换")?;
    let limit = 新正则_计数参数(&实参).unwrap_or(usize::MAX);
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出 = String::new();
    let mut last = 0usize;
    let mut n = 0usize;
    for h in 新正则_查找全部位置(&c, &t) {
        if n >= limit {
            break;
        }
        输出.extend(&t[last..h.start]);
        输出.push_str(&rx_replacement(vm, &c, &交互解释器, &t, &h)?);
        last = h.end;
        n += 1;
    }
    输出.extend(&t[last..]);
    Ok((输出, n))
}

fn rx_sub(vm: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (s, _) = rx_sub_impl(vm, 实参, false)?;
    Ok(文本值(s))
}

fn rx_subn(vm: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (s, n) = rx_sub_impl(vm, 实参, true)?;
    Ok(值::元组(std::rc::Rc::new(vec![文本值(s), 值::整数(n as i64)])))
}

fn rx_split(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "分割")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "分割")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出: Vec<值> = Vec::new();
    let mut last = 0usize;
    for h in 新正则_查找全部位置(&c, &t) {
        输出.push(文本值(t[last..h.start].iter().collect::<String>()));
        // CPython 的 re.split 会把捕获组内容插进结果里。
        for gi in 1..=c.groups {
            输出.push(文本值(捕获组文本(&t, h.caps.get(gi).and_then(|x| *x))));
        }
        last = h.end;
    }
    输出.push(文本值(t[last..].iter().collect::<String>()));
    Ok(值::new_list(输出))
}

fn rx_is_match(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "是否匹配")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "是否匹配")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    Ok(值::布尔(新正则_查找(&c, &t, 0).is_some()))
}

fn 新正则_全匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "全匹配")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "全匹配")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let caps: Caps = vec![None; c.groups + 1];
    let ok = 新正则_结束位置(&c.node, &t, 0, &caps)
        .iter()
        .any(|(e, _)| *e == t.len());
    Ok(值::布尔(ok))
}

fn 新正则_查找全部(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "查找全部")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "查找全部")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let 输出: Vec<值> = 新正则_查找全部位置(&c, &t)
        .iter()
        .map(|h| 文本值(rx_text(&t, h)))
        .collect();
    Ok(值::new_list(输出))
}

fn 新正则_搜索组(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "搜索组")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "搜索组")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let h = 新正则_查找(&c, &t, 0)
        .ok_or_else(|| 运行时错误::新建("RegexError", "没有匹配"))?;
    let mut 输出: Vec<值> = vec![文本值(rx_text(&t, &h))];
    for gi in 1..=c.groups {
        输出.push(文本值(捕获组文本(&t, h.caps.get(gi).copied().flatten())));
    }
    Ok(值::new_list(输出))
}

fn 新正则_全部匹配组(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "全部匹配组")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "全部匹配组")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut 输出: Vec<值> = Vec::new();
    for h in 新正则_查找全部位置(&c, &t) {
        let mut groups: Vec<值> = Vec::new();
        for gi in 1..=c.groups {
            groups.push(文本值(捕获组文本(&t, h.caps.get(gi).copied().flatten())));
        }
        输出.push(值::new_list(groups));
    }
    Ok(值::new_list(输出))
}

fn 新正则_分组字典(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "分组字典")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "分组字典")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let mut d = crate::值模块::字典::新建();
    if let Some(h) = 新正则_查找(&c, &t, 0) {
        for (name, idx) in &c.名称表 {
            d.插入(
                文本值(name.clone()),
                文本值(捕获组文本(&t, h.caps.get(*idx).copied().flatten())),
            );
        }
    }
    Ok(值::new_dict(d))
}

fn 新正则_搜索对象(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let pat = rx_str(&取实参(&实参, 0)?, "搜索对象")?;
    let 文本错误 = rx_str(&取实参(&实参, 1)?, "搜索对象")?;
    let c = 新正则_编译(&pat)?;
    let t: Vec<char> = 文本错误.chars().collect();
    let Some(h) = 新正则_查找(&c, &t, 0) else {
        return Ok(值::空);
    };
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("文本"), 文本值(rx_text(&t, &h)));
    d.插入(文本值("起始"), 值::整数(h.start as i64));
    d.插入(文本值("结束"), 值::整数(h.end as i64));
    let mut groups: Vec<值> = Vec::new();
    for gi in 1..=c.groups {
        groups.push(文本值(捕获组文本(&t, h.caps.get(gi).copied().flatten())));
    }
    d.插入(文本值("分组"), 值::new_list(groups));
    Ok(值::new_dict(d))
}

fn 新正则_转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = rx_str(&取实参(&实参, 0)?, "转义")?;
    let mut 输出 = String::new();
    for ch in 文本错误.chars() {
        if "\\^$.|?*+()[]{}".contains(ch) {
            输出.push('\\');
        }
        输出.push(ch);
    }
    Ok(文本值(输出))
}
