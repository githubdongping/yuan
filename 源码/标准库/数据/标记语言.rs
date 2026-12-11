//! `标记语言` 包：一个够用的 XML 解析器（不依赖任何第三方库）。
//!
//! 一个元素用**字典**表示，结构固定：
//!
//! ```text
//! { "标签": "名称", "属性": {…}, "文本": "直接文本", "子元素": [元素, …] }
//! ```
//!
//! 支持：XML 声明、注释、CDATA、自闭合标签、单双引号属性、五种预定义实体与
//! 数字实体（`&#10;` / `&#x41;`）。
//!
//! 不支持：命名空间解析（`xmlns` 只是普通属性）、DTD、外部实体、`xml.etree` 的
//! XPath 子集、写回（序列化）。

use super::*;

/// 解开五个预定义实体与数字实体。
fn 解实体(文本: &str) -> String {
    let mut 结果 = String::new();
    let 字符: Vec<char> = 文本.chars().collect();
    let mut i = 0usize;
    while i < 字符.len() {
        if 字符[i] != '&' {
            结果.push(字符[i]);
            i += 1;
            continue;
        }
        // 找分号
        let mut j = i + 1;
        while j < 字符.len() && j - i <= 12 && 字符[j] != ';' {
            j += 1;
        }
        if j >= 字符.len() || 字符[j] != ';' {
            结果.push('&');
            i += 1;
            continue;
        }
        let 名: String = 字符[i + 1..j].iter().collect();
        let 替换 = match 名.as_str() {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                if let Some(数) = 名.strip_prefix('#') {
                    let 码 = if let Some(h) = 数.strip_prefix('x').or_else(|| 数.strip_prefix('X')) {
                        u32::from_str_radix(h, 16).ok()
                    } else {
                        数.parse::<u32>().ok()
                    };
                    码.and_then(char::from_u32)
                } else {
                    None
                }
            }
        };
        match 替换 {
            Some(c) => {
                结果.push(c);
                i = j + 1;
            }
            None => {
                结果.push('&');
                i += 1;
            }
        }
    }
    结果
}

struct 解析器 {
    字符: Vec<char>,
    位置: usize,
}

impl 解析器 {
    fn 新建(文本: &str) -> Self {
        解析器 {
            字符: 文本.chars().collect(),
            位置: 0,
        }
    }

    fn 看(&self, 偏移: usize) -> Option<char> {
        self.字符.get(self.位置 + 偏移).copied()
    }

    fn 是(&self, 前缀: &str) -> bool {
        前缀
            .chars()
            .enumerate()
            .all(|(k, c)| self.看(k) == Some(c))
    }

    fn 跳过(&mut self, 前缀: &str) {
        for _ in 0..前缀.chars().count() {
            self.位置 += 1;
        }
    }

    fn 跳过空白(&mut self) {
        while let Some(c) = self.看(0) {
            if c.is_whitespace() {
                self.位置 += 1;
            } else {
                break;
            }
        }
    }

    /// 跳过注释、声明、DOCTYPE 这类不产生元素的东西。
    fn 跳过装饰(&mut self) -> Result<(), 运行时错误> {
        loop {
            self.跳过空白();
            if self.是("<!--") {
                let 起 = self.位置;
                self.跳过("<!--");
                while self.位置 < self.字符.len() && !self.是("-->") {
                    self.位置 += 1;
                }
                if self.位置 >= self.字符.len() {
                    return Err(运行时错误::新建("ValueError", "标记语言：注释没有结束"));
                }
                self.跳过("-->");
                let _ = 起;
                continue;
            }
            if self.是("<?") {
                self.跳过("<?");
                while self.位置 < self.字符.len() && !self.是("?>") {
                    self.位置 += 1;
                }
                if self.位置 >= self.字符.len() {
                    return Err(运行时错误::新建("ValueError", "标记语言：处理指令没有结束"));
                }
                self.跳过("?>");
                continue;
            }
            if self.是("<!DOCTYPE") {
                while self.位置 < self.字符.len() && self.看(0) != Some('>') {
                    self.位置 += 1;
                }
                if self.位置 < self.字符.len() {
                    self.位置 += 1;
                }
                continue;
            }
            return Ok(());
        }
    }

    fn 读名字(&mut self) -> String {
        let mut 名 = String::new();
        while let Some(c) = self.看(0) {
            if c.is_whitespace() || c == '>' || c == '/' || c == '=' {
                break;
            }
            名.push(c);
            self.位置 += 1;
        }
        名
    }

    fn 读引号内容(&mut self) -> Result<String, 运行时错误> {
        let 引号 = match self.看(0) {
            Some(c) if c == '"' || c == '\'' => c,
            _ => return Err(运行时错误::新建("ValueError", "标记语言：属性值必须带引号")),
        };
        self.位置 += 1;
        let mut 值文本 = String::new();
        while let Some(c) = self.看(0) {
            if c == 引号 {
                self.位置 += 1;
                return Ok(解实体(&值文本));
            }
            值文本.push(c);
            self.位置 += 1;
        }
        Err(运行时错误::新建("ValueError", "标记语言：属性值的引号没有闭合"))
    }

    fn 造元素(标签: String, 属性: crate::值模块::字典) -> 值 {
        let mut d = crate::值模块::字典::新建();
        d.插入(值::文本("标签".into()), 文本值(&标签));
        d.插入(
            值::文本("属性".into()),
            值::字典(Rc::new(RefCell::new(属性))),
        );
        d.插入(值::文本("文本".into()), 文本值(""));
        d.插入(
            值::文本("子元素".into()),
            值::列表(Rc::new(RefCell::new(Vec::new()))),
        );
        值::字典(Rc::new(RefCell::new(d)))
    }

    fn 取字段(元素: &值, 名: &str) -> Option<值> {
        if let 值::字典(d) = 元素 {
            return d.borrow().取(&值::文本(名.into())).map(|v| v.clone());
        }
        None
    }

    fn 追加文本(元素: &值, 文本: &str) {
        if let 值::字典(d) = 元素 {
            let mut 借 = d.borrow_mut();
            let 键 = 值::文本("文本".into());
            let 旧 = match 借.取(&键) {
                Some(值::文本(t)) => t.to_string(),
                _ => String::new(),
            };
            借.插入(键, 文本值(&format!("{旧}{文本}")));
        }
    }

    fn 追加子元素(元素: &值, 子: 值) {
        if let 值::字典(d) = 元素 {
            let 借 = d.borrow_mut();
            let 键 = 值::文本("子元素".into());
            if let Some(值::列表(项)) = 借.取(&键) {
                项.borrow_mut().push(子);
            }
        }
    }

    fn 读元素(&mut self) -> Result<值, 运行时错误> {
        self.跳过装饰()?;
        if self.看(0) != Some('<') {
            return Err(运行时错误::新建(
                "ValueError",
                "标记语言：这里应该是一个元素的开始",
            ));
        }
        self.位置 += 1;
        let 标签 = self.读名字();
        if 标签.is_empty() {
            return Err(运行时错误::新建("ValueError", "标记语言：元素没有名字"));
        }
        let mut 属性 = crate::值模块::字典::新建();
        loop {
            self.跳过空白();
            match self.看(0) {
                Some('>') => {
                    self.位置 += 1;
                    break;
                }
                Some('/') => {
                    if self.看(1) == Some('>') {
                        self.位置 += 2;
                        return Ok(Self::造元素(标签, 属性));
                    }
                    return Err(运行时错误::新建("ValueError", "标记语言：'/ ' 后面应该是 '>'"));
                }
                Some(_) => {
                    let 名 = self.读名字();
                    if 名.is_empty() {
                        return Err(运行时错误::新建("ValueError", "标记语言：属性名是空的"));
                    }
                    self.跳过空白();
                    if self.看(0) != Some('=') {
                        return Err(运行时错误::新建(
                            "ValueError",
                            format!("标记语言：属性 “{名}” 后面缺少 '='"),
                        ));
                    }
                    self.位置 += 1;
                    self.跳过空白();
                    let 值文本 = self.读引号内容()?;
                    属性.插入(值::文本(名.as_str().into()), 文本值(&值文本));
                }
                None => {
                    return Err(运行时错误::新建("ValueError", "标记语言：元素没有闭合"))
                }
            }
        }
        let 元素 = Self::造元素(标签, 属性);
        let 标签名 = match Self::取字段(&元素, "标签") {
            Some(值::文本(t)) => t.to_string(),
            _ => String::new(),
        };
        loop {
            if self.位置 >= self.字符.len() {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("标记语言：元素 “{标签名}” 没有结束标签"),
                ));
            }
            if self.是("</") {
                self.跳过("</");
                let 结束名 = self.读名字();
                if 结束名 != 标签名 {
                    return Err(运行时错误::新建(
                        "ValueError",
                        format!("标记语言：结束标签 “{结束名}” 与开始标签 “{标签名}” 不一致"),
                    ));
                }
                self.跳过空白();
                if self.看(0) == Some('>') {
                    self.位置 += 1;
                }
                return Ok(元素);
            }
            if self.是("<!--") {
                self.跳过装饰()?;
                continue;
            }
            if self.是("<![CDATA[") {
                self.跳过("<![CDATA[");
                let mut 段 = String::new();
                while self.位置 < self.字符.len() && !self.是("]]>") {
                    if let Some(c) = self.看(0) {
                        段.push(c);
                    }
                    self.位置 += 1;
                }
                if self.位置 >= self.字符.len() {
                    return Err(运行时错误::新建("ValueError", "标记语言：CDATA 没有结束"));
                }
                self.跳过("]]>");
                Self::追加文本(&元素, &段);
                continue;
            }
            if self.看(0) == Some('<') {
                let 子 = self.读元素()?;
                Self::追加子元素(&元素, 子);
                continue;
            }
            // 普通文本
            let mut 段 = String::new();
            while let Some(c) = self.看(0) {
                if c == '<' {
                    break;
                }
                段.push(c);
                self.位置 += 1;
            }
            let 段 = 解实体(&段);
            if !段.trim().is_empty() || !段.is_empty() {
                Self::追加文本(&元素, &段);
            }
        }
    }
}

/// 解析整段 XML，返回根元素。
pub fn 解析文本(文本: &str) -> Result<值, 运行时错误> {
    let mut p = 解析器::新建(文本);
    let 根 = p.读元素()?;
    Ok(根)
}

/// 深度优先收集所有标签名相同的元素。
fn 收集(元素: &值, 标签: &str, 结果: &mut Vec<值>) {
    if let Some(值::文本(t)) = 解析器::取字段(元素, "标签") {
        if t.as_ref() == 标签 {
            结果.push(元素.clone());
        }
    }
    if let Some(值::列表(子)) = 解析器::取字段(元素, "子元素") {
        for 项 in 子.borrow().iter() {
            收集(项, 标签, 结果);
        }
    }
}

pub(crate) fn 标记语言_解析(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(解析文本(&文本)?)
}

pub(crate) fn 标记语言_查找(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 元素 = 实参
        .first()
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "查找() 缺少元素参数"))?;
    let 标签 = 字符串(&实参, 1)?;
    let mut 结果 = Vec::new();
    收集(&元素, &标签, &mut 结果);
    Ok(值::列表(Rc::new(RefCell::new(结果))))
}

pub(crate) fn 标记语言_取属性(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 元素 = 实参
        .first()
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "取属性() 缺少元素参数"))?;
    let 名 = 字符串(&实参, 1)?;
    let 缺省 = 实参.get(2).cloned().unwrap_or(值::空);
    if let Some(值::字典(属性)) = 解析器::取字段(&元素, "属性") {
        if let Some(v) = 属性.borrow().取(&值::文本(名.as_str().into())) {
            return Ok(v.clone());
        }
    }
    Ok(缺省)
}

pub(crate) fn 标记语言_元素文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 元素 = 实参
        .first()
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "元素文本() 缺少元素参数"))?;
    match 解析器::取字段(&元素, "文本") {
        Some(值::文本(t)) => Ok(值::文本(t)),
        _ => Ok(文本值("")),
    }
}

pub(crate) fn 建标记语言() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析", "parse", 标记语言_解析)
        .函数("查找", "findall", 标记语言_查找)
        .函数("取属性", "get", 标记语言_取属性)
        .函数("元素文本", "text", 标记语言_元素文本);
    b.完成("标记语言")
}
