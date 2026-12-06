// —— 数学补齐（math 的其余常用函数） ——

use super::*;
pub(crate) fn 数学_相等近似(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    let 相对值 = if 实参.len() > 2 { 数值实参(&实参, 2)? } else { 1e-9 };
    let abs = if 实参.len() > 3 { 数值实参(&实参, 3)? } else { 0.0 };
    if a == b {
        return Ok(值::布尔(true));
    }
    let 差集值 = (a - b).abs();
    let 容差值 = (相对值 * a.abs()).max(相对值 * b.abs()).max(abs);
    Ok(值::布尔(差集值 <= 容差值))
}

pub(crate) fn 数学_整数开方(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    if n < 0 {
        return Err(文本错误("isqrt() argument must be nonnegative"));
    }
    let mut r = (n as f64).sqrt() as i64;
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n && r < 3037000499 {
        r += 1;
    }
    Ok(值::整数(r))
}

pub(crate) fn 组合数计算(n: i64, k: i64) -> Result<i64, 运行时错误> {
    if n < 0 || k < 0 || k > n {
        return Err(文本错误("组合数/排列数的参数非法"));
    }
    let mut 结果: i128 = 1;
    for i in 0..k {
        结果 = 结果 * (n - i) as i128 / (i + 1) as i128;
    }
    if 结果 > i64::MAX as i128 {
        return Err(文本错误("结果超出 64 位整数范围"));
    }
    Ok(结果 as i64)
}

pub(crate) fn 数学_组合数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    let k = 整数实参(&实参, 1)?;
    if n < 0 || k < 0 {
        return Err(文本错误("组合数 的参数不能为负"));
    }
    if k > n {
        return Ok(值::整数(0));
    }
    Ok(值::整数(组合数计算(n, k.min(n - k))?))
}

pub(crate) fn 数学_排列数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    let k = match 实参.get(1) {
        Some(v) => v.取整数().unwrap_or(n),
        None => n,
    };
    if n < 0 || k < 0 {
        return Err(文本错误("排列数 的参数不能为负"));
    }
    if k > n {
        return Ok(值::整数(0));
    }
    let mut 结果: i128 = 1;
    for i in 0..k {
        结果 *= (n - i) as i128;
        if 结果 > i64::MAX as i128 {
            return Err(文本错误("结果超出 64 位整数范围"));
        }
    }
    Ok(值::整数(结果 as i64))
}

pub(crate) fn 数学_连乘(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut 累加器 = 值::整数(1);
    for 迭代项 in 项目 {
        累加器 = 虚拟机.二元运算(二元运算::乘, &累加器, &迭代项)?;
    }
    Ok(累加器)
}

pub(crate) fn 数学_浮点余数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    if b == 0.0 {
        return Err(文本错误("math fmod: 除数为零"));
    }
    Ok(浮点值(a % b))
}

pub(crate) fn 数学_复制符号(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    Ok(浮点值(a.copysign(b)))
}

pub(crate) fn 数学_欧几里得距离(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let q = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    if p.len() != q.len() {
        return Err(文本错误("dist: 两个点必须维数相同"));
    }
    let mut 求和值 = 0.0;
    for i in 0..p.len() {
        let a = match &p[i] {
            值::整数(n) => *n as f64,
            值::浮点(f) => *f,
            其他 => return Err(文本错误(format!("dist: 坐标必须是数，得到「{}」", 其他.类型名()))),
        };
        let b = match &q[i] {
            值::整数(n) => *n as f64,
            值::浮点(f) => *f,
            其他 => return Err(文本错误(format!("dist: 坐标必须是数，得到「{}」", 其他.类型名()))),
        };
        求和值 += (a - b) * (a - b);
    }
    Ok(浮点值(求和值.sqrt()))
}

pub(crate) fn 数学_最小公倍数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 整数实参(&实参, 0)?.abs();
    let b = 整数实参(&实参, 1)?.abs();
    if a == 0 || b == 0 {
        return Ok(值::整数(0));
    }
    fn 最大公因数(mut a: i64, mut b: i64) -> i64 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a.abs()
    }
    Ok(值::整数(a / 最大公因数(a, b) * b))
}

pub(crate) fn 数学_对数1加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.ln_1p()))
}

pub(crate) fn 数学_自然幂减一(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.exp_m1()))
}

// —— 正则（不依赖第三方 crate 的小型引擎） ——
//
// 支持的语法：字面量、`.`、字符类 `[abc]`/`[a-z]`/`[^…]`、`\d \D \w \W \s \S`、
// 转义 `\n \t \r \\`、锚点 `^ $`、分组 `( … )`（只分组不捕获）、交替 `|`、
// 量词 `* + ?`（贪婪）。不支持 `{m,n}`、反向引用、环视和非贪婪量词。

#[derive(Clone, Debug)]
pub(crate) enum 正则节点 {
    字符(char),
    字符忽略大小写(char),
    任意,
    类(Vec<(char, char)>, bool, bool),
    开头(bool),
    结尾(bool),
    词边界(bool),
    分组(Box<正则节点>),
    连接(Vec<正则节点>),
    选择(Vec<正则节点>),
    重复(Box<正则节点>, usize, Option<usize>),
}

pub(crate) struct 正则解析器 {
    chars: Vec<char>,
    位置: usize,
    忽略大小写: bool,
    多行模式: bool,
}

impl 正则解析器 {
    fn 预看(&self) -> Option<char> {
        self.chars.get(self.位置).copied()
    }

    fn 下一个字符(&mut self) -> Result<char, 运行时错误> {
        match self.预看() {
            Some(c) => {
                self.位置 += 1;
                Ok(c)
            }
            None => Err(文本错误("正则表达式意外结束")),
        }
    }

    fn 解析为(&mut self) -> Result<正则节点, 运行时错误> {
        self.解析备选()
    }

    fn 解析备选(&mut self) -> Result<正则节点, 运行时错误> {
        let mut 备选集 = vec![self.解析连接()?];
        while self.预看() == Some('|') {
            self.位置 += 1;
            备选集.push(self.解析连接()?);
        }
        Ok(if 备选集.len() == 1 {
            备选集.pop().unwrap()
        } else {
            正则节点::选择(备选集)
        })
    }

    fn 解析连接(&mut self) -> Result<正则节点, 运行时错误> {
        let mut 片段 = Vec::new();
        while let Some(c) = self.预看() {
            if c == '|' || c == ')' {
                break;
            }
            片段.push(self.解析重复()?);
        }
        Ok(if 片段.len() == 1 {
            片段.pop().unwrap()
        } else {
            正则节点::连接(片段)
        })
    }

    fn 解析重复(&mut self) -> Result<正则节点, 运行时错误> {
        let 原子值 = self.解析原子()?;
        let (min, max) = match self.预看() {
            Some('*') => {
                self.位置 += 1;
                (0, None)
            }
            Some('+') => {
                self.位置 += 1;
                (1, None)
            }
            Some('?') => {
                self.位置 += 1;
                (0, Some(1))
            }
            Some('{') => {
                self.位置 += 1;
                let min = self.解析数字()?;
                let max = if self.预看() == Some(',') {
                    self.位置 += 1;
                    if self.预看() == Some('}') {
                        None
                    } else {
                        Some(self.解析数字()?)
                    }
                } else {
                    Some(min)
                };
                if self.下一个字符()? != '}' {
                    return Err(文本错误("正则表达式缺少右花括号"));
                }
                (min, max)
            }
            _ => return Ok(原子值),
        };
        Ok(正则节点::重复(Box::new(原子值), min, max))
    }

    fn 解析数字(&mut self) -> Result<usize, 运行时错误> {
        let mut n: usize = 0;
        let mut any = false;
        while let Some(c) = self.预看() {
            if c.is_ascii_digit() {
                self.位置 += 1;
                any = true;
                n = n.saturating_mul(10).saturating_add(c as usize - '0' as usize);
            } else {
                break;
            }
        }
        if !any {
            return Err(文本错误("正则表达式量词缺少数字"));
        }
        Ok(n)
    }

    fn 解析原子(&mut self) -> Result<正则节点, 运行时错误> {
        let c = self.下一个字符()?;
        match c {
            '(' => {
                let 内部 = self.解析备选()?;
                if self.下一个字符().ok() != Some(')') {
                    return Err(文本错误("正则表达式缺少右括号"));
                }
                Ok(正则节点::分组(Box::new(内部)))
            }
            '[' => self.解析字符类(),
            '.' => Ok(正则节点::任意),
            '^' => Ok(正则节点::开头(self.多行模式)),
            '$' => Ok(正则节点::结尾(self.多行模式)),
            '\\' => self.解析转义(),
            c => Ok(if self.忽略大小写 { 正则节点::字符忽略大小写(c) } else { 正则节点::字符(c) }),
        }
    }

    fn 解析转义(&mut self) -> Result<正则节点, 运行时错误> {
        let c = self.下一个字符()?;
        Ok(match c {
            'd' => 正则节点::类(vec![('0', '9')], false, self.忽略大小写),
            'D' => 正则节点::类(vec![('0', '9')], true, self.忽略大小写),
            'w' => 正则节点::类(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], false, self.忽略大小写),
            'W' => 正则节点::类(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], true, self.忽略大小写),
            's' => 正则节点::类(vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')], false, self.忽略大小写),
            'S' => 正则节点::类(vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')], true, self.忽略大小写),
            'n' => 正则节点::字符('\n'),
            't' => 正则节点::字符('\t'),
            'r' => 正则节点::字符('\r'),
            'b' => 正则节点::词边界(true),
            'B' => 正则节点::词边界(false),
            'A' => 正则节点::开头(false),
            'Z' => 正则节点::结尾(false),
            其他 => {
                if self.忽略大小写 {
                    正则节点::字符忽略大小写(其他)
                } else {
                    正则节点::字符(其他)
                }
            }
        })
    }

    fn 解析字符类(&mut self) -> Result<正则节点, 运行时错误> {
        let mut 负值 = false;
        if self.预看() == Some('^') {
            self.位置 += 1;
            负值 = true;
        }
        let mut 范围集: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            let c = self.下一个字符()?;
            if c == ']' && !first {
                break;
            }
            first = false;
            if c == '\\' {
                let 转义值 = self.下一个字符()?;
                match 转义值 {
                    'd' => 范围集.push(('0', '9')),
                    'w' => {
                        范围集.push(('a', 'z'));
                        范围集.push(('A', 'Z'));
                        范围集.push(('0', '9'));
                        范围集.push(('_', '_'));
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
                    其他 => 范围集.push((其他, 其他)),
                }
                continue;
            }
            if self.预看() == Some('-') && self.chars.get(self.位置 + 1).copied() != Some(']') {
                self.位置 += 1;
                let 高位值 = self.下一个字符()?;
                范围集.push((c, 高位值));
            } else {
                范围集.push((c, c));
            }
        }
        Ok(正则节点::类(范围集, 负值, self.忽略大小写))
    }
}

pub(crate) fn 正则_结束位置(节点: &正则节点, t: &[char], 位置: usize) -> Vec<usize> {
    match 节点 {
        正则节点::字符忽略大小写(c) => {
            if 位置 < t.len() && t[位置].to_lowercase().eq(c.to_lowercase()) {
                vec![位置 + 1]
            } else {
                Vec::new()
            }
        }
        正则节点::字符(c) => {
            if t.get(位置) == Some(c) {
                vec![位置 + 1]
            } else {
                Vec::new()
            }
        }
        正则节点::任意 => {
            if 位置 < t.len() {
                vec![位置 + 1]
            } else {
                Vec::new()
            }
        }
        正则节点::类(范围集, 负值, ci) => {
            if 位置 < t.len() {
                let c = t[位置];
                let mut 命中 = 范围集.iter().any(|(a, b)| *a <= c && c <= *b);
                if !命中 && *ci {
                    for 小写值 in c.to_lowercase() {
                        命中 = 命中 || 范围集.iter().any(|(a, b)| *a <= 小写值 && 小写值 <= *b);
                    }
                    for 上界值 in c.to_uppercase() {
                        命中 = 命中 || 范围集.iter().any(|(a, b)| *a <= 上界值 && 上界值 <= *b);
                    }
                }
                if 命中 != *负值 {
                    return vec![位置 + 1];
                }
            }
            Vec::new()
        }
        正则节点::开头(多行模式) => {
            if 位置 == 0 || (*多行模式 && 位置 > 0 && t[位置 - 1] == '\n') {
                vec![位置]
            } else {
                Vec::new()
            }
        }
        正则节点::结尾(多行模式) => {
            if 位置 == t.len() || (*多行模式 && 位置 < t.len() && t[位置] == '\n') {
                vec![位置]
            } else {
                Vec::new()
            }
        }
        正则节点::词边界(外部值) => {
            let 是否词值 = |c: char| c.is_alphanumeric() || c == '_';
            let 之前值 = 位置 > 0 && 是否词值(t[位置 - 1]);
            let 之后值 = 位置 < t.len() && 是否词值(t[位置]);
            if (之前值 != 之后值) == *外部值 {
                vec![位置]
            } else {
                Vec::new()
            }
        }
        正则节点::分组(内部) => 正则_结束位置(内部, t, 位置),
        正则节点::选择(备选集) => {
            let mut 输出 = Vec::new();
            for a in 备选集 {
                输出.extend(正则_结束位置(a, t, 位置));
            }
            输出
        }
        正则节点::连接(片段) => {
            let mut 当前 = vec![位置];
            for 片段值 in 片段 {
                let mut next = Vec::new();
                for q in &当前 {
                    next.extend(正则_结束位置(片段值, t, *q));
                }
                next.sort_unstable();
                next.dedup();
                当前 = next;
                if 当前.is_empty() {
                    break;
                }
            }
            当前
        }
        正则节点::重复(内部, min, max) => {
            let 限制 = max.unwrap_or(t.len() + 1);
            let mut 结果 = Vec::new();
            let mut 层级值 = vec![位置];
            let mut 计数 = 0usize;
            loop {
                if 计数 >= *min {
                    结果.extend(层级值.iter().copied());
                }
                if 计数 >= 限制 {
                    break;
                }
                let mut next = Vec::new();
                for q in &层级值 {
                    for e in 正则_结束位置(内部, t, *q) {
                        if e > *q {
                            next.push(e);
                        }
                    }
                }
                next.sort_unstable();
                next.dedup();
                if next.is_empty() {
                    break;
                }
                层级值 = next;
                计数 += 1;
            }
            结果
        }
    }
}

pub(crate) fn 正则_编译(模式: &str) -> Result<正则节点, 运行时错误> {
    let mut 模式值 = 模式.to_string();
    let mut 忽略大小写 = false;
    let mut 多行模式 = false;
    loop {
        if let Some(其余) = 模式值.strip_prefix("(?i)") {
            忽略大小写 = true;
            模式值 = 其余.to_string();
        } else if let Some(其余) = 模式值.strip_prefix("(?m)") {
            多行模式 = true;
            模式值 = 其余.to_string();
        } else {
            break;
        }
    }
    let mut p = 正则解析器 {
        chars: 模式值.chars().collect(),
        位置: 0,
        忽略大小写,
        多行模式,
    };
    p.解析为()
}

/// 从 `from` 开始找最左匹配（贪婪：取最远结束位置）。
pub(crate) fn 正则_查找(模式值: &正则节点, t: &[char], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    while i <= t.len() {
        if let Some(结束) = 正则_结束位置(模式值, t, i).into_iter().max() {
            return Some((i, 结束));
        }
        i += 1;
    }
    None
}

pub(crate) fn 正则_搜索(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    match 正则_查找(&模式值, &chars, 0) {
        Some((s, e)) => Ok(文本值(chars[s..e].iter().collect::<String>())),
        None => Ok(值::空),
    }
}

pub(crate) fn 正则_全部匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    let mut 输出 = Vec::new();
    let mut from = 0usize;
    while from <= chars.len() {
        match 正则_查找(&模式值, &chars, from) {
            Some((s, e)) => {
                输出.push(文本值(chars[s..e].iter().collect::<String>()));
                from = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    Ok(值::列表(Rc::new(RefCell::new(输出))))
}

pub(crate) fn 正则_替换(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 交互解释器 = 字符串(&实参, 1)?;
    let 主体文本 = 字符串(&实参, 2)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    let mut 输出 = String::new();
    let mut last = 0usize;
    let mut 位置 = 0usize;
    while 位置 <= chars.len() {
        match 正则_查找(&模式值, &chars, 位置) {
            Some((s, e)) => {
                输出.extend(chars[last..s].iter());
                输出.push_str(&交互解释器);
                last = e;
                位置 = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    输出.extend(chars[last..].iter());
    Ok(文本值(输出))
}

pub(crate) fn 正则_分割(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    let mut 输出 = Vec::new();
    let mut last = 0usize;
    let mut 位置 = 0usize;
    while 位置 <= chars.len() {
        match 正则_查找(&模式值, &chars, 位置) {
            Some((s, e)) => {
                输出.push(文本值(chars[last..s].iter().collect::<String>()));
                last = e;
                位置 = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    输出.push(文本值(chars[last..].iter().collect::<String>()));
    Ok(值::列表(Rc::new(RefCell::new(输出))))
}

pub(crate) fn 正则_是否匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    Ok(值::布尔(正则_查找(&模式值, &chars, 0).is_some()))
}

pub(crate) fn 正则_全匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    Ok(值::布尔(
        正则_结束位置(&模式值, &chars, 0).into_iter().any(|e| e == chars.len()),
    ))
}

/// `正则.转义(文本错误)`：把正则元字符转义，返回可直接当字面量用的模式。
pub(crate) fn 正则_转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let mut 输出 = String::new();
    for c in 文本错误.chars() {
        if "\\.^$*+?{}[]|()".contains(c) {
            输出.push('\\');
        }
        输出.push(c);
    }
    Ok(文本值(输出))
}

pub(crate) fn 正则_替换计数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 交互解释器 = 字符串(&实参, 1)?;
    let 主体文本 = 字符串(&实参, 2)?;
    let 模式值 = 正则_编译(&模式)?;
    let _替换值字符集: Vec<char> = 交互解释器.chars().collect();
    let chars: Vec<char> = 主体文本.chars().collect();
    let 限制 = match 实参.get(3) {
        Some(v) => v.取整数().unwrap_or(0),
        None => 0,
    };
    let mut 完成值 = 0i64;
    let mut 输出 = String::new();
    let mut last = 0usize;
    let mut 位置 = 0usize;
    while 位置 <= chars.len() {
        if 限制 > 0 && 完成值 >= 限制 {
            break;
        }
        match 正则_查找(&模式值, &chars, 位置) {
            Some((s, e)) => {
                完成值 += 1;
                输出.extend(chars[last..s].iter());
                输出.push_str(&交互解释器);
                last = e;
                位置 = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    输出.extend(chars[last..].iter());
    Ok(值::列表(Rc::new(RefCell::new(vec![
        文本值(输出),
        值::整数(完成值),
    ]))))
}

pub(crate) fn 正则_查找全部(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式 = 字符串(&实参, 0)?;
    let 主体文本 = 字符串(&实参, 1)?;
    let 模式值 = 正则_编译(&模式)?;
    let chars: Vec<char> = 主体文本.chars().collect();
    let mut 输出 = Vec::new();
    let mut 位置 = 0usize;
    while 位置 <= chars.len() {
        match 正则_查找(&模式值, &chars, 位置) {
            Some((s, e)) => {
                输出.push(文本值(chars[s..e].iter().collect::<String>()));
                位置 = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    Ok(值::列表(Rc::new(RefCell::new(输出))))
}

#[allow(dead_code)]
pub(crate) fn 建正则_旧() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("搜索", "search", 正则_搜索);
    b.函数("全部匹配", "findall", 正则_全部匹配);
    b.函数("替换", "sub", 正则_替换);
    b.函数("分割", "split", 正则_分割);
    b.函数("是否匹配", "ismatch", 正则_是否匹配);
    b.函数("全匹配", "fullmatch", 正则_全匹配);
    b.函数("替换计数", "subn", 正则_替换计数);
    b.函数("查找全部", "finditer", 正则_查找全部);
    b.完成("正则")
}
