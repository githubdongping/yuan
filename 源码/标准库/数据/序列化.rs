// —— 序列化（Python 字面量文本） ——

use super::*;
pub(crate) fn 引号(s: &str, 引号2: char) -> String {
    let mut 输出 = String::new();
    输出.push(引号2);
    for 字符值 in s.chars() {
        match 字符值 {
            '\\' => 输出.push_str("\\\\"),
            c if c == 引号2 => { 输出.push('\\'); 输出.push(c); }
            '\n' => 输出.push_str("\\n"),
            '\t' => 输出.push_str("\\t"),
            '\r' => 输出.push_str("\\r"),
            c if (c as u32) < 0x20 => 输出.push_str(&format!("\\x{:02x}", c as u32)),
            c => 输出.push(c),
        }
    }
    输出.push(引号2);
    输出
}

pub(crate) fn 表示文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::空 => Ok("None".to_string()),
        值::布尔(b) => Ok(if *b { "真" } else { "假" }.to_string()),
        值::整数(i) => Ok(i.to_string()),
        值::浮点(f) => {
            if f.fract() == 0.0 && f.is_finite() { Ok(format!("{:.1}", f)) } else { Ok(format!("{}", f)) }
        }
        值::文本(s) => {
            let 引号2 = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
            Ok(引号(s, 引号2))
        }
        值::字节串(b) => Ok(format!("b{}", 引号(&String::from_utf8_lossy(b), '\''))),
        值::字节数组(b) => Ok(format!("bytearray(b{})", 引号(&String::from_utf8_lossy(&b.borrow()), '\''))),
        值::列表(项目) => {
            let 片段: Result<Vec<String>, 运行时错误> = 项目.borrow().iter().map(表示文本).collect();
            Ok(format!("[{}]", 片段?.join(", ")))
        }
        值::元组(项目) => {
            let 片段: Result<Vec<String>, 运行时错误> = 项目.iter().map(表示文本).collect();
            let 片段 = 片段?;
            if 片段.len() == 1 { Ok(format!("({},)", 片段[0])) } else { Ok(format!("({})", 片段.join(", "))) }
        }
        值::字典(d) => {
            let mut 片段 = Vec::new();
            for (k, 值项2) in d.borrow().项() {
                if k == 值::空 { continue; }
                片段.push(format!("{}: {}", 表示文本(&k)?, 表示文本(&值项2)?));
            }
            Ok(format!("{{{}}}", 片段.join(", ")))
        }
        _ => Err(运行时错误::新建("TypeError", "序列化 无法转文本的类型")),
    }
}

pub(crate) struct 字面量解析器 {
    chars: Vec<char>,
    位置: usize,
}

impl 字面量解析器 {
    fn 空白(&mut self) {
        while self.位置 < self.chars.len() && self.chars[self.位置].is_whitespace() { self.位置 += 1; }
    }
    fn 预看(&mut self) -> Option<char> {
        self.空白();
        self.chars.get(self.位置).copied()
    }
    fn 吃掉(&mut self, c: char) -> bool {
        if self.预看() == Some(c) { self.位置 += 1; true } else { false }
    }
    fn 解析为(&mut self) -> Result<值, 运行时错误> {
        let c = self.预看().ok_or_else(|| 运行时错误::新建("ValueError", "从文本: 意外的结尾"))?;
        if c == '[' {
            self.位置 += 1;
            let mut 项目 = Vec::new();
            loop {
                if self.吃掉(']') { break; }
                项目.push(self.解析为()?);
                if !self.吃掉(',') { self.吃掉(']'); break; }
            }
            return Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(项目))));
        }
        if c == '(' {
            self.位置 += 1;
            let mut 项目 = Vec::new();
            loop {
                if self.吃掉(')') { break; }
                项目.push(self.解析为()?);
                if !self.吃掉(',') { self.吃掉(')'); break; }
            }
            return Ok(值::元组(std::rc::Rc::new(项目)));
        }
        if c == '{' {
            self.位置 += 1;
            let mut d = crate::值模块::字典::新建();
            loop {
                if self.吃掉('}') { break; }
                let k = self.解析为()?;
                if !self.吃掉(':') { return Err(运行时错误::新建("ValueError", "从文本: 字典缺少冒号")); }
                let v = self.解析为()?;
                d.插入(k, v);
                if !self.吃掉(',') { self.吃掉('}'); break; }
            }
            return Ok(值::字典(std::rc::Rc::new(std::cell::RefCell::new(d))));
        }
        if c == '\'' || c == '"' {
            self.位置 += 1;
            return self.解析字符串(c);
        }
        if c.is_ascii_digit() || c == '-' || c == '+' {
            let 起点 = self.位置;
            self.位置 += 1;
            while self.位置 < self.chars.len()
                && (self.chars[self.位置].is_ascii_digit()
                    || self.chars[self.位置] == '.'
                    || self.chars[self.位置] == 'e'
                    || self.chars[self.位置] == 'E'
                    || ((self.chars[self.位置] == '-' || self.chars[self.位置] == '+')
                        && (self.chars[self.位置 - 1] == 'e' || self.chars[self.位置 - 1] == 'E')))
            {
                self.位置 += 1;
            }
            let 原文: String = self.chars[起点..self.位置].iter().collect();
            if 原文.contains('.') || 原文.contains('e') || 原文.contains('E') {
                return 原文.parse::<f64>().map(值::浮点).map_err(|_| 运行时错误::新建("ValueError", "从文本: 浮点数不合法"));
            }
            return 原文.parse::<i64>().map(值::整数).map_err(|_| 运行时错误::新建("ValueError", "从文本: 整数不合法"));
        }
        if c.is_alphabetic() {
            let 起点 = self.位置;
            while self.位置 < self.chars.len() && self.chars[self.位置].is_alphanumeric() { self.位置 += 1; }
            let 词: String = self.chars[起点..self.位置].iter().collect();
            return match 词.as_str() {
                "真" => Ok(值::布尔(true)),
                "假" => Ok(值::布尔(false)),
                "None" | "空" | "空值" => Ok(值::空),
                "bytearray" => {
                    if !self.吃掉('(') { return Err(运行时错误::新建("ValueError", "从文本: bytearray 缺少括号")); }
                    let 内部 = self.解析为()?;
                    self.吃掉(')');
                    Ok(内部)
                }
                其他 => Err(运行时错误::新建("ValueError", format!("从文本: 不认识的词 {}", 其他))),
            };
        }
        Err(运行时错误::新建("ValueError", "从文本: 无法解析的字符"))
    }
    fn 解析字符串(&mut self, 引号2: char) -> Result<值, 运行时错误> {
        let mut 输出 = String::new();
        while self.位置 < self.chars.len() {
            let c = self.chars[self.位置];
            self.位置 += 1;
            if c == 引号2 { return Ok(值::文本(std::rc::Rc::from(输出.as_str()))); }
            if c == '\\' {
                if self.位置 >= self.chars.len() { break; }
                let 转义值 = self.chars[self.位置];
                self.位置 += 1;
                match 转义值 {
                    'n' => 输出.push('\n'),
                    't' => 输出.push('\t'),
                    'r' => 输出.push('\r'),
                    '\\' => 输出.push('\\'),
                    '\'' => 输出.push('\''),
                    '"' => 输出.push('"'),
                    'x' => {
                        let mut 十六进制值 = String::new();
                        for _ in 0..2 {
                            if self.位置 < self.chars.len() { 十六进制值.push(self.chars[self.位置]); self.位置 += 1; }
                        }
                        if let Ok(n) = u8::from_str_radix(&十六进制值, 16) { 输出.push(n as char); }
                    }
                    其他 => 输出.push(其他),
                }
            } else {
                输出.push(c);
            }
        }
        Err(运行时错误::新建("ValueError", "从文本: 字符串没有闭合"))
    }
}

pub(crate) fn 序列化文本(v: &值) -> String {
    match v {
        值::空 => "空".to_string(),
        值::布尔(true) => "真".to_string(),
        值::布尔(false) => "假".to_string(),
        值::整数(i) => i.to_string(),
        值::浮点(f) => crate::内建类型::格式化浮点(*f),
        值::文本(t) => format!("{:?}", t).replace('\'', "\""),
        值::列表(项目) => {
            let 片段: Vec<String> = 项目.borrow().iter().map(序列化文本).collect();
            format!("[{}]", 片段.join(", "))
        }
        值::元组(项目) => {
            let 片段: Vec<String> = 项目.iter().map(序列化文本).collect();
            if 片段.len() == 1 {
                format!("({},)", 片段[0])
            } else {
                format!("({})", 片段.join(", "))
            }
        }
        值::字典(d) => {
            let 片段: Vec<String> = d
                .borrow()
                .项()
                .into_iter()
                .map(|(k, 值项2)| format!("{}: {}", 序列化文本(&k), 序列化文本(&值项2)))
                .collect();
            format!("{{{}}}", 片段.join(", "))
        }
        其他 => format!("{:?}", 其他),
    }
}

pub(crate) fn 序列化转文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    Ok(文本值(序列化文本(&v)))
}

pub(crate) fn 序列化从文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 字符串(&实参, 0)?;
    let mut p = 字面量解析器 { chars: t.chars().collect(), 位置: 0 };
    p.解析为()
}

pub(crate) fn 序列化写文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    let 路径 = 字符串(&实参, 1)?;
    match std::fs::write(&路径, 序列化文本(&v)) {
        Ok(()) => Ok(值::空),
        Err(e) => Err(运行时错误::新建(
            "OSError",
            format!("写文件失败 {}：{}", 路径, e),
        )),
    }
}

pub(crate) fn 序列化读文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 字符串(&实参, 0)?;
    let 文本 = match std::fs::read_to_string(&路径) {
        Ok(t) => t,
        Err(e) => {
            return Err(运行时错误::新建(
                "OSError",
                format!("读文件失败 {}：{}", 路径, e),
            ))
        }
    };
    let mut p = 字面量解析器 { chars: 文本.chars().collect(), 位置: 0 };
    p.解析为()
}

pub(crate) fn 建序列化() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("转文本", "dumps", 序列化转文本);
    b.函数("从文本", "loads", 序列化从文本);
    b.函数("写文件", "dump", 序列化写文件);
    b.函数("读文件", "load", 序列化读文件);
    b.完成("序列化")
}
