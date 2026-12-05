// ———————————————————————————————————————————————————————————
// 正则引擎（回溯匹配 + 捕获组 + 命名组 + 前后环视 + 懒惰量词）
// ———————————————————————————————————————————————————————————

#[derive(Clone)]
enum Rx {
    Empty,
    Char(char),
    CharCi(char),
    Any,
    Class(Vec<(char, char)>, bool, bool),
    Word(bool),
    Start(bool),
    End(bool),
    WordBoundary(bool),
    Group(usize, Box<Rx>),
    Concat(Vec<Rx>),
    Alt(Vec<Rx>),
    Repeat(Box<Rx>, usize, Option<usize>, bool),
    Atomic(Box<Rx>),
    Possessive(Box<Rx>),
    Ahead(Box<Rx>, bool),
    Behind(Box<Rx>, bool),
    BackRef(usize),
    Cond(usize, Box<Rx>, Box<Rx>),
}

struct RxParser {
    chars: Vec<char>,
    pos: usize,
    icase: bool,
    multiline: bool,
    groups: usize,
    names: Vec<(String, usize)>,
}

impl RxParser {
    fn new(pattern: &str) -> Self {
        RxParser {
            chars: pattern.chars().collect(),
            pos: 0,
            icase: false,
            multiline: false,
            groups: 0,
            names: Vec::new(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next_char(&mut self) -> Result<char, RuntimeError> {
        let c = self
            .peek()
            .ok_or_else(|| RuntimeError::new("RegexError", "正则表达式意外结束"))?;
        self.pos += 1;
        Ok(c)
    }

    fn parse(mut self) -> Result<(Rx, usize, Vec<(String, usize)>), RuntimeError> {
        if self.peek() == Some('^') {
            // 保留 `^` 作为锚点，不当作前缀。
        }
        let node = self.parse_alt()?;
        if self.pos < self.chars.len() {
            return Err(RuntimeError::new("RegexError", "正则表达式有多余的字符"));
        }
        Ok((node, self.groups, self.names))
    }

    fn parse_alt(&mut self) -> Result<Rx, RuntimeError> {
        let mut alts = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            alts.push(self.parse_concat()?);
        }
        if alts.len() == 1 {
            Ok(alts.pop().unwrap())
        } else {
            Ok(Rx::Alt(alts))
        }
    }

    fn parse_concat(&mut self) -> Result<Rx, RuntimeError> {
        let mut parts: Vec<Rx> = Vec::new();
        loop {
            match self.peek() {
                None | Some('|') | Some(')') => break,
                _ => {}
            }
            let atom = self.parse_atom()?;
            let atom = self.parse_repeat(atom)?;
            parts.push(atom);
        }
        if parts.is_empty() {
            Ok(Rx::Empty)
        } else if parts.len() == 1 {
            Ok(parts.pop().unwrap())
        } else {
            Ok(Rx::Concat(parts))
        }
    }

    fn parse_repeat(&mut self, atom: Rx) -> Result<Rx, RuntimeError> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0usize, None)
            }
            Some('+') => {
                self.pos += 1;
                (1usize, None)
            }
            Some('?') => {
                self.pos += 1;
                (0usize, Some(1))
            }
            Some('{') => {
                // 读 `{m}` / `{m,}` / `{m,n}`，读不成就当普通字符。
                let save = self.pos;
                self.pos += 1;
                let mut lo = String::new();
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        lo.push(c);
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                if lo.is_empty() {
                    self.pos = save;
                    return Ok(atom);
                }
                let lo_n: usize = lo.parse().unwrap_or(0);
                let mut hi_n: Option<usize> = Some(lo_n);
                if self.peek() == Some(',') {
                    self.pos += 1;
                    let mut hi = String::new();
                    while let Some(c) = self.peek() {
                        if c.is_ascii_digit() {
                            hi.push(c);
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    hi_n = if hi.is_empty() { None } else { hi.parse().ok() };
                }
                if self.peek() != Some('}') {
                    self.pos = save;
                    return Ok(atom);
                }
                self.pos += 1;
                (lo_n, hi_n)
            }
            _ => return Ok(atom),
        };
        let lazy = self.peek() == Some('?');
        if lazy {
            self.pos += 1;
        }
        let node = Rx::Repeat(Box::new(atom), min, max, lazy);
        if self.peek() == Some('+') {
            self.pos += 1;
            return Ok(Rx::Possessive(Box::new(node)));
        }
        Ok(node)
    }

    fn parse_atom(&mut self) -> Result<Rx, RuntimeError> {
        let c = self.next_char()?;
        match c {
            '(' => {
                if self.peek() == Some('?') {
                    self.pos += 1;
                    match self.peek() {
                        Some(':') => {
                            self.pos += 1;
                            let inner = self.parse_alt()?;
                            self.expect(')')?;
                            return Ok(inner);
                        }
                        Some('=') => {
                            self.pos += 1;
                            let inner = self.parse_alt()?;
                            self.expect(')')?;
                            return Ok(Rx::Ahead(Box::new(inner), false));
                        }
                        Some('!') => {
                            self.pos += 1;
                            let inner = self.parse_alt()?;
                            self.expect(')')?;
                            return Ok(Rx::Ahead(Box::new(inner), true));
                        }
                        Some('<') => {
                            self.pos += 1;
                            match self.peek() {
                                Some('=') => {
                                    self.pos += 1;
                                    let inner = self.parse_alt()?;
                                    self.expect(')')?;
                                    return Ok(Rx::Behind(Box::new(inner), false));
                                }
                                Some('!') => {
                                    self.pos += 1;
                                    let inner = self.parse_alt()?;
                                    self.expect(')')?;
                                    return Ok(Rx::Behind(Box::new(inner), true));
                                }
                                _ => {
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.next_char()?;
                                        if ch == '>' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    self.groups += 1;
                                    let idx = self.groups;
                                    self.names.push((name, idx));
                                    let inner = self.parse_alt()?;
                                    self.expect(')')?;
                                    return Ok(Rx::Group(idx, Box::new(inner)));
                                }
                            }
                        }
                        Some('>') => {
                            self.pos += 1;
                            let inner = self.parse_alt()?;
                            self.expect(')')?;
                            return Ok(Rx::Atomic(Box::new(inner)));
                        }
                        Some('P') => {
                            self.pos += 1;
                            match self.peek() {
                                Some('<') => {
                                    self.pos += 1;
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.next_char()?;
                                        if ch == '>' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    self.groups += 1;
                                    let idx = self.groups;
                                    self.names.push((name, idx));
                                    let inner = self.parse_alt()?;
                                    self.expect(')')?;
                                    return Ok(Rx::Group(idx, Box::new(inner)));
                                }
                                Some('=') => {
                                    self.pos += 1;
                                    let mut name = String::new();
                                    loop {
                                        let ch = self.next_char()?;
                                        if ch == ')' {
                                            break;
                                        }
                                        name.push(ch);
                                    }
                                    let idx = self
                                        .names
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == name)
                                        .map(|(_, i)| *i)
                                        .ok_or_else(|| {
                                            RuntimeError::new("RegexError", "未知的命名分组")
                                        })?;
                                    return Ok(Rx::BackRef(idx));
                                }
                                _ => {
                                    return Err(RuntimeError::new(
                                        "RegexError",
                                        "不支持的正则分组语法",
                                    ))
                                }
                            }
                        }
                        Some('(') => {
                            self.pos += 1;
                            let mut token = String::new();
                            loop {
                                let ch = self.next_char()?;
                                if ch == ')' {
                                    break;
                                }
                                token.push(ch);
                            }
                            let idx = if let Ok(n) = token.parse::<usize>() {
                                n
                            } else {
                                self.names
                                    .iter()
                                    .rev()
                                    .find(|(n, _)| *n == token)
                                    .map(|(_, i)| *i)
                                    .ok_or_else(|| {
                                        RuntimeError::new("RegexError", "未知的命名分组")
                                    })?
                            };
                            let yes = self.parse_concat()?;
                            let no = if self.peek() == Some('|') {
                                self.pos += 1;
                                Some(self.parse_concat()?)
                            } else {
                                None
                            };
                            self.expect(')')?;
                            return Ok(Rx::Cond(
                                idx,
                                Box::new(yes),
                                Box::new(no.unwrap_or(Rx::Empty)),
                            ));
                        }
                        _ => {
                            return Err(RuntimeError::new("RegexError", "不支持的正则分组语法"));
                        }
                    }
                }
                self.groups += 1;
                let idx = self.groups;
                let inner = self.parse_alt()?;
                self.expect(')')?;
                Ok(Rx::Group(idx, Box::new(inner)))
            }
            '[' => self.parse_class(),
            '.' => Ok(Rx::Any),
            '^' => Ok(Rx::Start(self.multiline)),
            '$' => Ok(Rx::End(self.multiline)),
            '\\' => self.parse_escape(false),
            c => Ok(self.lit(c)),
        }
    }

    fn lit(&self, c: char) -> Rx {
        if self.icase {
            Rx::CharCi(c)
        } else {
            Rx::Char(c)
        }
    }

    fn expect(&mut self, c: char) -> Result<(), RuntimeError> {
        if self.next_char()? == c {
            Ok(())
        } else {
            Err(RuntimeError::new("RegexError", "正则表达式括号不匹配"))
        }
    }

    fn parse_escape(&mut self, in_class: bool) -> Result<Rx, RuntimeError> {
        let c = self.next_char()?;
        Ok(match c {
            'd' => Rx::Class(vec![('0', '9')], false, self.icase),
            'D' => Rx::Class(vec![('0', '9')], true, self.icase),
            'w' => Rx::Word(false),
            'W' => Rx::Word(true),
            's' => Rx::Class(
                vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')],
                false,
                self.icase,
            ),
            'S' => Rx::Class(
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
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Rx::BackRef(n)
            }
            'b' if !in_class => Rx::WordBoundary(true),
            'B' if !in_class => Rx::WordBoundary(false),
            'A' => Rx::Start(false),
            'Z' => Rx::End(false),
            other => self.lit(other),
        })
    }

    fn skip_escape(&mut self) -> Result<char, RuntimeError> {
        let c = self.next_char()?;
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            other => other,
        })
    }

    fn class_escape(&mut self, ranges: &mut Vec<(char, char)>) -> Result<(), RuntimeError> {
        let c = self.next_char()?;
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

    fn parse_class(&mut self) -> Result<Rx, RuntimeError> {
        let mut neg = false;
        if self.peek() == Some('^') {
            self.pos += 1;
            neg = true;
        }
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            match self.peek() {
                None => break,
                Some(']') if !first => {
                    self.pos += 1;
                    break;
                }
                _ => {}
            }
            first = false;
            let c = self.next_char()?;
            if c == '\\' {
                self.class_escape(&mut ranges)?;
                continue;
            }
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).copied() != Some(']') {
                self.pos += 1;
                let hi = self.skip_escape()?;
                ranges.push((c, hi));
            } else {
                ranges.push((c, c));
            }
        }
        Ok(Rx::Class(ranges, neg, self.icase))
    }
}

type Caps = Vec<Option<(usize, usize)>>;

fn rx_ends(node: &Rx, t: &[char], pos: usize, caps: &Caps) -> Vec<(usize, Caps)> {
    match node {
        Rx::Empty => vec![(pos, caps.clone())],
        Rx::Char(c) => {
            if t.get(pos) == Some(c) {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::CharCi(c) => {
            if let Some(ch) = t.get(pos) {
                if ch.to_lowercase().eq(c.to_lowercase()) {
                    return vec![(pos + 1, caps.clone())];
                }
            }
            Vec::new()
        }
        Rx::Any => {
            if pos < t.len() && t[pos] != '\n' {
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::Word(neg) => {
            if pos < t.len() {
                let c = t[pos];
                let hit = c.is_alphanumeric() || c == '_';
                if hit != *neg {
                    vec![(pos + 1, caps.clone())]
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        }
        Rx::Class(ranges, neg, ci) => {
            if pos >= t.len() {
                return Vec::new();
            }
            let c = t[pos];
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
                vec![(pos + 1, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::Start(multiline) => {
            if pos == 0 || (*multiline && pos > 0 && t[pos - 1] == '\n') {
                vec![(pos, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::End(multiline) => {
            if pos == t.len() || (*multiline && pos < t.len() && t[pos] == '\n') {
                vec![(pos, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::WordBoundary(outer) => {
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            let before = pos > 0 && is_word(t[pos - 1]);
            let after = pos < t.len() && is_word(t[pos]);
            if (before != after) == *outer {
                vec![(pos, caps.clone())]
            } else {
                Vec::new()
            }
        }
        Rx::Group(idx, inner) => {
            let mut out = Vec::new();
            for (e, mut c) in rx_ends(inner, t, pos, caps) {
                if *idx < c.len() {
                    c[*idx] = Some((pos, e));
                }
                out.push((e, c));
            }
            out
        }
        Rx::Alt(alts) => {
            let mut out = Vec::new();
            for a in alts {
                out.extend(rx_ends(a, t, pos, caps));
            }
            out
        }
        Rx::BackRef(idx) => match caps.get(*idx).and_then(|c| *c) {
            Some((s, e)) => {
                let len = e.saturating_sub(s);
                if pos + len <= t.len() && t[pos..pos + len] == t[s..e] {
                    vec![(pos + len, caps.clone())]
                } else {
                    Vec::new()
                }
            }
            None => Vec::new(),
        },
        Rx::Cond(idx, yes, no) => {
            let taken = caps.get(*idx).map(|c| c.is_some()).unwrap_or(false);
            if taken {
                rx_ends(yes, t, pos, caps)
            } else {
                rx_ends(no, t, pos, caps)
            }
        }
        Rx::Concat(parts) => {
            let mut cur = vec![(pos, caps.clone())];
            for part in parts {
                let mut next: Vec<(usize, Caps)> = Vec::new();
                for (p, c) in cur {
                    next.extend(rx_ends(part, t, p, &c));
                }
                cur = next;
                if cur.is_empty() {
                    break;
                }
            }
            cur
        }
        Rx::Repeat(inner, min, max, lazy) => {
            let limit = max.unwrap_or(t.len() + 1);
            let mut levels: Vec<Vec<(usize, Caps)>> = vec![vec![(pos, caps.clone())]];
            let mut count = 1usize;
            while count <= limit {
                let mut next: Vec<(usize, Caps)> = Vec::new();
                for (p, c) in levels.last().unwrap() {
                    for (e, c2) in rx_ends(inner, t, *p, c) {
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
            let mut out: Vec<(usize, Caps)> = Vec::new();
            if *lazy {
                for (i, level) in levels.iter().enumerate() {
                    if i < *min {
                        continue;
                    }
                    out.extend(level.iter().cloned());
                }
            } else {
                for (i, level) in levels.iter().enumerate().rev() {
                    if i < *min {
                        continue;
                    }
                    out.extend(level.iter().cloned());
                }
            }
            out
        }
        Rx::Atomic(inner) | Rx::Possessive(inner) => {
            // 原子组/占有量词：只保留第一个（最长）结束位置，后续不再回溯进入。
            let mut r = rx_ends(inner, t, pos, caps);
            r.truncate(1);
            r
        }
        Rx::Ahead(inner, neg) => {
            let results = rx_ends(inner, t, pos, caps);
            let hit = !results.is_empty();
            if hit != *neg {
                if *neg {
                    vec![(pos, caps.clone())]
                } else {
                    // 正向环视匹配成功：把环视内部捕获组的结果带出来（CPython 语义）。
                    results.into_iter().map(|(_, c)| (pos, c)).collect()
                }
            } else {
                Vec::new()
            }
        }
        Rx::Behind(inner, neg) => {
            let mut res: Vec<(usize, Caps)> = Vec::new();
            for s in 0..=pos {
                for (e, c) in rx_ends(inner, t, s, caps) {
                    if e == pos {
                        res.push((pos, c));
                    }
                }
            }
            if !res.is_empty() != *neg {
                if *neg {
                    vec![(pos, caps.clone())]
                } else {
                    res
                }
            } else {
                Vec::new()
            }
        }
    }
}

struct RxCompiled {
    node: Rx,
    groups: usize,
    names: Vec<(String, usize)>,
}

struct RxHit {
    start: usize,
    end: usize,
    caps: Caps,
}

fn rx_compile(pattern: &str) -> Result<RxCompiled, RuntimeError> {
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
    let mut p = RxParser::new(&pat);
    p.icase = icase;
    p.multiline = multiline;
    let (node, groups, names) = p.parse()?;
    Ok(RxCompiled {
        node,
        groups,
        names,
    })
}

fn rx_find(c: &RxCompiled, t: &[char], from: usize) -> Option<RxHit> {
    for s in from..=t.len() {
        let caps: Caps = vec![None; c.groups + 1];
        if let Some((e, caps2)) = rx_ends(&c.node, t, s, &caps).into_iter().next() {
            return Some(RxHit {
                start: s,
                end: e,
                caps: caps2,
            });
        }
    }
    None
}

fn rx_find_all(c: &RxCompiled, t: &[char]) -> Vec<RxHit> {
    let mut out: Vec<RxHit> = Vec::new();
    let mut from = 0usize;
    while let Some(h) = rx_find(c, t, from) {
        let next = if h.end == h.start { h.end + 1 } else { h.end };
        out.push(h);
        if next > t.len() {
            break;
        }
        from = next;
    }
    out
}

fn caps_text(t: &[char], span: Option<(usize, usize)>) -> String {
    match span {
        Some((s, e)) => t[s..e].iter().collect(),
        None => String::new(),
    }
}

fn rx_text(t: &[char], h: &RxHit) -> String {
    t[h.start..h.end].iter().collect()
}

fn rx_str(v: &Value, en: &str) -> Result<String, RuntimeError> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        _ => Err(RuntimeError::new("TypeError", format!("{} 需要文本", en))),
    }
}

fn rx_count_arg(args: &[Value]) -> Option<usize> {
    match args.get(3) {
        Some(Value::Int(n)) => Some((*n).max(0) as usize),
        _ => None,
    }
}

fn build_re() -> Value {
    let mut b = ModBuilder::new();
    b.func("搜索", "search", rx_search)
        .func("全部匹配", "findall", rx_findall)
        .func("替换", "sub", rx_sub)
        .func("分割", "split", rx_split)
        .func("是否匹配", "ismatch", rx_is_match)
        .func("全匹配", "fullmatch", rx_fullmatch)
        .func("替换计数", "subn", rx_subn)
        .func("查找全部", "finditer", rx_finditer)
        .func("搜索组", "search_groups", rx_search_groups)
        .func("全部匹配组", "findall_groups", rx_findall_groups)
        .func("分组字典", "groupdict", rx_groupdict)
        .func("搜索对象", "search_object", rx_search_object)
        .func("转义", "escape", rx_escape);
    b.finish("正则")
}

fn rx_search(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "搜索")?;
    let text = rx_str(&want(&args, 1)?, "搜索")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    match rx_find(&c, &t, 0) {
        Some(h) => Ok(text_value(rx_text(&t, &h))),
        None => Ok(Value::None),
    }
}

fn rx_findall(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "全部匹配")?;
    let text = rx_str(&want(&args, 1)?, "全部匹配")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let out: Vec<Value> = rx_find_all(&c, &t)
        .iter()
        .map(|h| {
            if c.groups == 0 {
                text_value(rx_text(&t, h))
            } else if c.groups == 1 {
                text_value(caps_text(&t, h.caps.get(1).and_then(|x| *x)))
            } else {
                let items: Vec<Value> = (1..=c.groups)
                    .map(|i| text_value(caps_text(&t, h.caps.get(i).and_then(|x| *x))))
                    .collect();
                Value::Tuple(std::rc::Rc::new(items))
            }
        })
        .collect();
    Ok(Value::new_list(out))
}

fn rx_replacement(
    vm: &mut Vm,
    c: &RxCompiled,
    repl: &Value,
    t: &[char],
    h: &RxHit,
) -> Result<String, RuntimeError> {
    match repl {
        Value::Str(s) => {
            let mut out = String::new();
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
                                out.push_str(&rx_text(t, h));
                            } else if let Some(Some(span)) = h.caps.get(n) {
                                out.push_str(&caps_text(t, Some(*span)));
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
                                    c.names
                                        .iter()
                                        .rev()
                                        .find(|(n, _)| *n == token)
                                        .map(|(_, i)| *i)
                                };
                                if let Some(idx) = idx {
                                    if idx == 0 {
                                        out.push_str(&rx_text(t, h));
                                    } else if let Some(Some(span)) = h.caps.get(idx) {
                                        out.push_str(&caps_text(t, Some(*span)));
                                    }
                                }
                            }
                        }
                        Some('n') => out.push('\n'),
                        Some('t') => out.push('\t'),
                        Some(other) => out.push(other),
                        None => out.push('\\'),
                    }
                } else {
                    out.push(ch);
                }
            }
            Ok(out)
        }
        func => {
            let m = text_value(rx_text(t, h));
            let r = vm.call_value(func, vec![m], vec![])?;
            Ok(rx_str(&r, "替换")?)
        }
    }
}

fn rx_sub_impl(
    vm: &mut Vm,
    args: Vec<Value>,
    with_count: bool,
) -> Result<(String, usize), RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "替换")?;
    let repl = want(&args, 1)?;
    let text = rx_str(&want(&args, 2)?, "替换")?;
    let limit = rx_count_arg(&args).unwrap_or(usize::MAX);
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut last = 0usize;
    let mut n = 0usize;
    for h in rx_find_all(&c, &t) {
        if n >= limit {
            break;
        }
        out.extend(&t[last..h.start]);
        out.push_str(&rx_replacement(vm, &c, &repl, &t, &h)?);
        last = h.end;
        n += 1;
    }
    out.extend(&t[last..]);
    Ok((out, n))
}

fn rx_sub(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (s, _) = rx_sub_impl(vm, args, false)?;
    Ok(text_value(s))
}

fn rx_subn(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (s, n) = rx_sub_impl(vm, args, true)?;
    Ok(Value::Tuple(std::rc::Rc::new(vec![text_value(s), Value::Int(n as i64)])))
}

fn rx_split(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "分割")?;
    let text = rx_str(&want(&args, 1)?, "分割")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let mut out: Vec<Value> = Vec::new();
    let mut last = 0usize;
    for h in rx_find_all(&c, &t) {
        out.push(text_value(t[last..h.start].iter().collect::<String>()));
        // CPython 的 re.split 会把捕获组内容插进结果里。
        for gi in 1..=c.groups {
            out.push(text_value(caps_text(&t, h.caps.get(gi).and_then(|x| *x))));
        }
        last = h.end;
    }
    out.push(text_value(t[last..].iter().collect::<String>()));
    Ok(Value::new_list(out))
}

fn rx_is_match(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "是否匹配")?;
    let text = rx_str(&want(&args, 1)?, "是否匹配")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    Ok(Value::Bool(rx_find(&c, &t, 0).is_some()))
}

fn rx_fullmatch(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "全匹配")?;
    let text = rx_str(&want(&args, 1)?, "全匹配")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let caps: Caps = vec![None; c.groups + 1];
    let ok = rx_ends(&c.node, &t, 0, &caps)
        .iter()
        .any(|(e, _)| *e == t.len());
    Ok(Value::Bool(ok))
}

fn rx_finditer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "查找全部")?;
    let text = rx_str(&want(&args, 1)?, "查找全部")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let out: Vec<Value> = rx_find_all(&c, &t)
        .iter()
        .map(|h| text_value(rx_text(&t, h)))
        .collect();
    Ok(Value::new_list(out))
}

fn rx_search_groups(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "搜索组")?;
    let text = rx_str(&want(&args, 1)?, "搜索组")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let h = rx_find(&c, &t, 0)
        .ok_or_else(|| RuntimeError::new("RegexError", "没有匹配"))?;
    let mut out: Vec<Value> = vec![text_value(rx_text(&t, &h))];
    for gi in 1..=c.groups {
        out.push(text_value(caps_text(&t, h.caps.get(gi).copied().flatten())));
    }
    Ok(Value::new_list(out))
}

fn rx_findall_groups(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "全部匹配组")?;
    let text = rx_str(&want(&args, 1)?, "全部匹配组")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let mut out: Vec<Value> = Vec::new();
    for h in rx_find_all(&c, &t) {
        let mut groups: Vec<Value> = Vec::new();
        for gi in 1..=c.groups {
            groups.push(text_value(caps_text(&t, h.caps.get(gi).copied().flatten())));
        }
        out.push(Value::new_list(groups));
    }
    Ok(Value::new_list(out))
}

fn rx_groupdict(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "分组字典")?;
    let text = rx_str(&want(&args, 1)?, "分组字典")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let mut d = crate::value::PyDict::new();
    if let Some(h) = rx_find(&c, &t, 0) {
        for (name, idx) in &c.names {
            d.insert(
                text_value(name.clone()),
                text_value(caps_text(&t, h.caps.get(*idx).copied().flatten())),
            );
        }
    }
    Ok(Value::new_dict(d))
}

fn rx_search_object(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = rx_str(&want(&args, 0)?, "搜索对象")?;
    let text = rx_str(&want(&args, 1)?, "搜索对象")?;
    let c = rx_compile(&pat)?;
    let t: Vec<char> = text.chars().collect();
    let Some(h) = rx_find(&c, &t, 0) else {
        return Ok(Value::None);
    };
    let mut d = crate::value::PyDict::new();
    d.insert(text_value("文本"), text_value(rx_text(&t, &h)));
    d.insert(text_value("起始"), Value::Int(h.start as i64));
    d.insert(text_value("结束"), Value::Int(h.end as i64));
    let mut groups: Vec<Value> = Vec::new();
    for gi in 1..=c.groups {
        groups.push(text_value(caps_text(&t, h.caps.get(gi).copied().flatten())));
    }
    d.insert(text_value("分组"), Value::new_list(groups));
    Ok(Value::new_dict(d))
}

fn rx_escape(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = rx_str(&want(&args, 0)?, "转义")?;
    let mut out = String::new();
    for ch in text.chars() {
        if "\\^$.|?*+()[]{}".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    Ok(text_value(out))
}
