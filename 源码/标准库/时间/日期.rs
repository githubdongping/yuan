use super::*;
pub(crate) fn 数据交换_可选关键字(虚拟机: &mut 虚拟机, 中文值2: &str, 英文值: &str) -> Option<值> {
    虚拟机.线程.待定关键字
        .iter()
        .find(|(k, _)| k == 中文值2 || k == 英文值)
        .map(|(_, v)| v.clone())
}

pub(crate) fn 数据交换_仅ASCII(虚拟机: &mut 虚拟机) -> bool {
    match 数据交换_可选关键字(虚拟机, "保证ASCII", "ensure_ascii") {
        Some(v) => v.为真(),
        None => true,
    }
}

pub(crate) fn 数据交换_缩进宽度(虚拟机: &mut 虚拟机) -> Option<usize> {
    match 数据交换_可选关键字(虚拟机, "缩进", "indent") {
        Some(值::空) => None,
        Some(v) => v.取整数().map(|n| n.max(0) as usize),
        None => None,
    }
}

fn 数据交换_键串(k: &值) -> String {
    match k {
        值::文本(s) => s.to_string(),
        其他 => format!("{:?}", 其他),
    }
}

pub(crate) fn 数据交换_要排序键(虚拟机: &mut 虚拟机) -> bool {
    match 数据交换_可选关键字(虚拟机, "排序键", "sort_keys") {
        Some(值::布尔(b)) => b,
        Some(值::整数(n)) => n != 0,
        _ => false,
    }
}

pub(crate) fn 数据交换_转文本(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参.first().cloned().unwrap_or(值::空);
    let ASCII值 = 数据交换_仅ASCII(虚拟机);
    let 缩进 = 数据交换_缩进宽度(虚拟机).unwrap_or(0);
    let 排序 = 数据交换_要排序键(虚拟机);
    数据交换ASCII.with(|c| c.set(ASCII值));
    数据交换缩进宽.with(|c| c.set(缩进));
    数据交换排序键.with(|c| c.set(排序));
    let r = 数据交换_编码(&v, 0, 缩进 > 0);
    数据交换缩进宽.with(|c| c.set(0));
    数据交换排序键.with(|c| c.set(false));
    Ok(文本值(r?))
}

pub(crate) fn 数据交换_美化(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参.first().cloned().unwrap_or(值::空);
    数据交换ASCII.with(|c| c.set(true));
    数据交换缩进宽.with(|c| c.set(2));
    let r = 数据交换_编码(&v, 0, true);
    数据交换缩进宽.with(|c| c.set(0));
    Ok(文本值(r?))
}

pub(crate) fn 数据交换_从文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        Some(值::字节串(b)) => match String::from_utf8(b.as_ref().clone()) {
            Ok(s) => s,
            Err(_) => {
                return Err(运行时错误::新建(
                    "ValueError",
                    "JSON.解析：字节串不是合法的 UTF-8",
                ))
            }
        },
        _ => return Err(运行时错误::新建("TypeError", "JSON.解析 需要一个文本参数")),
    };
    let mut p = 数据交换解析器 {
        chars: 来源值.chars().collect(),
        位置: 0,
    };
    p.跳过空白();
    let v = p.值()?;
    p.跳过空白();
    if p.位置 < p.chars.len() {
        return Err(运行时错误::新建(
            "ValueError",
            format!("JSON 解析失败：第 {} 个字符之后还有多余内容", p.位置),
        ));
    }
    Ok(v)
}

thread_local! {
    static 数据交换缩进宽: std::cell::Cell<usize> = std::cell::Cell::new(0);
    static 数据交换ASCII: std::cell::Cell<bool> = std::cell::Cell::new(true);
    static 数据交换排序键: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

pub(crate) fn 数据交换_缩进(深度值: usize) -> String {
    let w = 数据交换缩进宽.with(|c| c.get());
    " ".repeat(w * 深度值)
}

pub(crate) fn 数据交换_编码(v: &值, 深度值: usize, pretty: bool) -> Result<String, 运行时错误> {
    let 换行 = |d: usize| -> String {
        if pretty {
            format!("\n{}", 数据交换_缩进(d))
        } else {
            String::new()
        }
    };
    Ok(match v {
        值::空 => "null".to_string(),
        值::布尔(true) => "true".to_string(),
        值::布尔(false) => "false".to_string(),
        值::整数(i) => i.to_string(),
        值::浮点(f) => {
            if !f.is_finite() {
                return Err(运行时错误::新建(
                    "ValueError",
                    "JSON 无法表示 非数值 / 无穷",
                ));
            }
            crate::内建类型::格式化浮点(*f)
        }
        值::文本(s) => 数据交换_转义(s),
        值::列表(项目) => {
            let l = 项目.borrow();
            if l.is_empty() {
                "[]".to_string()
            } else {
                let mut 输出 = String::from("[");
                for (i, 条目值) in l.iter().enumerate() {
                    if i > 0 {
                        输出.push(',');
                    }
                    输出.push_str(&换行(深度值 + 1));
                    输出.push_str(&数据交换_编码(条目值, 深度值 + 1, pretty)?);
                }
                输出.push_str(&换行(深度值));
                输出.push(']');
                输出
            }
        }
        值::元组(项目) => {
            let l: Vec<值> = 项目.as_ref().clone();
            数据交换_编码(&值::列表(Rc::new(std::cell::RefCell::new(l))), 深度值, pretty)?
        }
        值::字典(d) => {
            let mut 项目 = d.borrow().项();
            if 数据交换排序键.with(|c| c.get()) {
                项目.sort_by(|a, b| 数据交换_键串(&a.0).cmp(&数据交换_键串(&b.0)));
            }
            if 项目.is_empty() {
                "{}".to_string()
            } else {
                let mut 输出 = String::from("{");
                for (i, (k, 值项2)) in 项目.iter().enumerate() {
                    if i > 0 {
                        输出.push(',');
                    }
                    输出.push_str(&换行(深度值 + 1));
                    let 键值 = match k {
                        值::文本(s) => s.to_string(),
                        其他 => format!("{:?}", 其他),
                    };
                    输出.push_str(&数据交换_转义(&键值));
                    输出.push(':');
                    if pretty {
                        输出.push(' ');
                    }
                    输出.push_str(&数据交换_编码(值项2, 深度值 + 1, pretty)?);
                }
                输出.push_str(&换行(深度值));
                输出.push('}');
                输出
            }
        }
        其他 => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("JSON 无法序列化 {} 类型的值", 其他.类型名()),
            ))
        }
    })
}

pub(crate) fn 数据交换_转义(s: &str) -> String {
    let ASCII值 = 数据交换ASCII.with(|c| c.get());
    let mut 输出 = String::with_capacity(s.len() + 2);
    输出.push('"');
    for 字符值 in s.chars() {
        match 字符值 {
            '"' => 输出.push_str("\\\""),
            '\\' => 输出.push_str("\\\\"),
            '\n' => 输出.push_str("\\n"),
            '\r' => 输出.push_str("\\r"),
            '\t' => 输出.push_str("\\t"),
            c if (c as u32) < 0x20 => 输出.push_str(&format!("\\u{:04x}", c as u32)),
            c if ASCII值 && (c as u32) > 0x7e => {
                let u = c as u32;
                if u > 0xFFFF {
                    let v = u - 0x10000;
                    输出.push_str(&format!("\\u{:04x}\\u{:04x}", 0xD800 + (v >> 10), 0xDC00 + (v & 0x3FF)));
                } else {
                    输出.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => 输出.push(c),
        }
    }
    输出.push('"');
    输出
}

pub(crate) struct 数据交换解析器 {
    chars: Vec<char>,
    位置: usize,
}

impl 数据交换解析器 {
    fn 跳过空白(&mut self) {
        while let Some(c) = self.chars.get(self.位置) {
            if *c == ' ' || *c == '\n' || *c == '\r' || *c == '\t' {
                self.位置 += 1;
            } else {
                break;
            }
        }
    }

    fn 预看(&self) -> Option<char> {
        self.chars.get(self.位置).copied()
    }

    fn 错误(&self, what: &str) -> 运行时错误 {
        运行时错误::新建(
            "ValueError",
            format!("JSON 解析失败：第 {} 个字符处 {}", self.位置, what),
        )
    }

    fn 值(&mut self) -> Result<值, 运行时错误> {
        self.跳过空白();
        match self.预看() {
            Some('n') => {
                self.期待词("null")?;
                Ok(值::空)
            }
            Some('t') => {
                self.期待词("true")?;
                Ok(值::布尔(true))
            }
            Some('f') => {
                self.期待词("false")?;
                Ok(值::布尔(false))
            }
            Some('"') => self.字符串().map(值::文本),
            Some('[') => self.数组(),
            Some('{') => self.对象(),
            Some(c) if c == '-' || c.is_ascii_digit() => self.数字(),
            Some(c) => Err(self.错误(&format!("遇到意外字符「{}」", c))),
            None => Err(self.错误("意外结束")),
        }
    }

    fn 期待词(&mut self, w: &str) -> Result<(), 运行时错误> {
        for 字符值 in w.chars() {
            if self.预看() != Some(字符值) {
                return Err(self.错误(&format!("期望「{}」", w)));
            }
            self.位置 += 1;
        }
        Ok(())
    }

    fn 字符串(&mut self) -> Result<Rc<str>, 运行时错误> {
        if self.预看() != Some('"') {
            return Err(self.错误("期望字符串"));
        }
        self.位置 += 1;
        let mut 输出 = String::new();
        loop {
            let c = match self.预看() {
                Some(c) => c,
                None => return Err(self.错误("字符串未结束")),
            };
            self.位置 += 1;
            match c {
                '"' => break,
                '\\' => {
                    let e = self.预看().ok_or_else(|| self.错误("转义未结束"))?;
                    self.位置 += 1;
                    match e {
                        '"' => 输出.push('"'),
                        '\\' => 输出.push('\\'),
                        '/' => 输出.push('/'),
                        'b' => 输出.push('\u{8}'),
                        'f' => 输出.push('\u{c}'),
                        'n' => 输出.push('\n'),
                        'r' => 输出.push('\r'),
                        't' => 输出.push('\t'),
                        'u' => {
                            let mut 代码值 = 0u32;
                            for _ in 0..4 {
                                let h = self.预看().ok_or_else(|| self.错误("\\u 未结束"))?;
                                self.位置 += 1;
                                let d = h
                                    .to_digit(16)
                                    .ok_or_else(|| self.错误("\\u 后面不是十六进制"))?;
                                代码值 = 代码值 * 16 + d;
                            }
                            // 代理对：高代理后面必须跟 \uDC00..DFFF。
                            if (0xD800..0xDC00).contains(&代码值) {
                                if self.预看() == Some('\\') {
                                    self.位置 += 1;
                                    if self.预看() == Some('u') {
                                        self.位置 += 1;
                                        let mut 低值 = 0u32;
                                        for _ in 0..4 {
                                            let h = self
                                                .预看()
                                                .ok_or_else(|| self.错误("\\u 未结束"))?;
                                            self.位置 += 1;
                                            let d = h.to_digit(16).ok_or_else(|| {
                                                self.错误("\\u 后面不是十六进制")
                                            })?;
                                            低值 = 低值 * 16 + d;
                                        }
                                        let 复制值 =
                                            0x10000 + ((代码值 - 0xD800) << 10) + (低值 - 0xDC00);
                                        输出.push(char::from_u32(复制值).unwrap_or('\u{fffd}'));
                                        continue;
                                    }
                                }
                                输出.push('\u{fffd}');
                            } else {
                                输出.push(char::from_u32(代码值).unwrap_or('\u{fffd}'));
                            }
                        }
                        其他 => return Err(self.错误(&format!("未知转义「\\{}」", 其他))),
                    }
                }
                c => 输出.push(c),
            }
        }
        Ok(Rc::from(输出.as_str()))
    }

    fn 数字(&mut self) -> Result<值, 运行时错误> {
        let 起点 = self.位置;
        if self.预看() == Some('-') {
            self.位置 += 1;
        }
        let mut 是否浮点 = false;
        while let Some(c) = self.预看() {
            if c.is_ascii_digit() {
                self.位置 += 1;
            } else if c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-' {
                if c == '.' || c == 'e' || c == 'E' {
                    是否浮点 = true;
                }
                self.位置 += 1;
            } else {
                break;
            }
        }
        let 文本错误: String = self.chars[起点..self.位置].iter().collect();
        if 是否浮点 {
            文本错误.parse::<f64>()
                .map(值::浮点)
                .map_err(|_| self.错误(&format!("不是合法数字「{}」", 文本错误)))
        } else {
            文本错误.parse::<i64>()
                .map(值::整数)
                .map_err(|_| self.错误(&format!("不是合法数字「{}」", 文本错误)))
        }
    }

    fn 数组(&mut self) -> Result<值, 运行时错误> {
        self.位置 += 1; // [
        let mut 项目: Vec<值> = Vec::new();
        self.跳过空白();
        if self.预看() == Some(']') {
            self.位置 += 1;
            return Ok(值::列表(Rc::new(std::cell::RefCell::new(项目))));
        }
        loop {
            项目.push(self.值()?);
            self.跳过空白();
            match self.预看() {
                Some(',') => {
                    self.位置 += 1;
                }
                Some(']') => {
                    self.位置 += 1;
                    break;
                }
                _ => return Err(self.错误("数组里期望「,」或「]」")),
            }
        }
        Ok(值::列表(Rc::new(std::cell::RefCell::new(项目))))
    }

    fn 对象(&mut self) -> Result<值, 运行时错误> {
        self.位置 += 1; // {
        let mut d = crate::值模块::字典::新建();
        self.跳过空白();
        if self.预看() == Some('}') {
            self.位置 += 1;
            return Ok(值::字典(Rc::new(std::cell::RefCell::new(d))));
        }
        loop {
            self.跳过空白();
            let k = self.字符串()?;
            self.跳过空白();
            if self.预看() != Some(':') {
                return Err(self.错误("对象里期望「:」"));
            }
            self.位置 += 1;
            let v = self.值()?;
            d.插入(值::文本(k), v);
            self.跳过空白();
            match self.预看() {
                Some(',') => {
                    self.位置 += 1;
                }
                Some('}') => {
                    self.位置 += 1;
                    break;
                }
                _ => return Err(self.错误("对象里期望「,」或「}」")),
            }
        }
        Ok(值::字典(Rc::new(std::cell::RefCell::new(d))))
    }
}

// ———————————————————————————————————————————————————————————
// 日期
// ———————————————————————————————————————————————————————————

pub(crate) fn 建日期() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("现在", "now", 日期_现在)
        .函数("今天", "today", 日期_今天)
        .函数("构造", "创建", 日期_构造)
        .函数("格式化", "format", 日期_格式化)
        .函数("解析", "解析为", 日期_解析)
        .函数("年", "year", 日期_年)
        .函数("月", "month", 日期_月)
        .函数("日", "day", 日期_日)
        .函数("时", "hour", 日期_时)
        .函数("分", "minute", 日期_分)
        .函数("秒", "second", 日期_秒)
        .函数("星期", "weekday", 日期_星期)
        .函数("星期名", "weekday_name", 日期_星期名)
        .函数("相差", "diff", 日期_差)
        .函数("加天", "add_days", 日期_加天)
        .函数("加秒", "add_seconds", 日期_加秒)
        .函数("是闰年", "is_leap", 日期_是否闰年);
    b.完成("日期")
}
