// 标记：html 转义（html.escape/unescape）+ XML 元素树最小子集（xml.etree.ElementTree）。
// 文本模板：字符串.Template 的 `$名` / `${名}` / `$$` 子集。
// 注意：本文件由 stdlib.rs 用 include! 展开，父模块已导入
// 运行时错误 / 值 / 字典 / 虚拟机 / 模块构建器 / 字符串，不要重复 use。

// ---------------------------------------------------------------- 取值工具

use super::*;
pub(crate) fn 取文本(v: &值) -> String {
    match v {
        值::文本(s) => s.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn 取字段(v: &值, 名称: &str) -> Option<值> {
    if let 值::字典(d) = v {
        let k = 值::文本(名称.into());
        let 输出 = d.borrow().取(&k).cloned();
        输出
    } else {
        None
    }
}

pub(crate) fn 建字典(项: &[(&str, 值)]) -> 值 {
    let mut d = 字典::新建();
    for (k, v) in 项 {
        d.插入(值::文本((*k).into()), v.clone());
    }
    值::字典(std::rc::Rc::new(std::cell::RefCell::new(d)))
}

// ---------------------------------------------------------------- html 转义

pub(crate) fn 标记转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let mut 输出 = String::new();
    for c in 文本错误.chars() {
        match c {
            '&' => 输出.push_str("&amp;"),
            '<' => 输出.push_str("&lt;"),
            '>' => 输出.push_str("&gt;"),
            '"' => 输出.push_str("&quot;"),
            '\'' => 输出.push_str("&#x27;"),
            _ => 输出.push(c),
        }
    }
    Ok(值::文本(输出.into()))
}

pub(crate) fn 标记反转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let mut 输出 = String::new();
    let chars: Vec<char> = 文本错误.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            while j < chars.len() && j - i < 12 && chars[j] != ';' {
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let 条目值2: String = chars[i + 1..j].iter().collect();
                let 重复值 = match 条目值2.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => {
                        if let Some(数值实参) = 条目值2.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()) {
                            char::from_u32(数值实参)
                        } else if let Some(数值实参) = 条目值2.strip_prefix('#').and_then(|h| h.parse::<u32>().ok()) {
                            char::from_u32(数值实参)
                        } else {
                            None
                        }
                    }
                };
                if let Some(c) = 重复值 {
                    输出.push(c);
                    i = j + 1;
                    continue;
                }
            }
        }
        输出.push(chars[i]);
        i += 1;
    }
    Ok(值::文本(输出.into()))
}

// ---------------------------------------------------------------- XML 解析

pub(crate) struct 元素 {
    标签: String,
    属性: Vec<(String, String)>,
    文本: String,
    子: Vec<元素>,
}

pub(crate) fn 解析元素(字符: &[char], 位置: &mut usize) -> Result<元素, String> {
    *位置 += 1; // '<'
    let mut 标签 = String::new();
    while *位置 < 字符.len() {
        let c = 字符[*位置];
        if c == '>' || c == '/' || c.is_whitespace() {
            break;
        }
        标签.push(c);
        *位置 += 1;
    }
    if 标签.is_empty() {
        return Err("缺少元素名".into());
    }
    let mut 属性 = Vec::new();
    loop {
        while *位置 < 字符.len() && 字符[*位置].is_whitespace() {
            *位置 += 1;
        }
        if *位置 >= 字符.len() {
            return Err("元素未闭合".into());
        }
        if 字符[*位置] == '/' {
            *位置 += 1;
            if *位置 < 字符.len() && 字符[*位置] == '>' {
                *位置 += 1;
            }
            return Ok(元素 { 标签, 属性, 文本: String::new(), 子: Vec::new() });
        }
        if 字符[*位置] == '>' {
            *位置 += 1;
            break;
        }
        let mut 名 = String::new();
        while *位置 < 字符.len() && 字符[*位置] != '=' && 字符[*位置] != '>' && !字符[*位置].is_whitespace() {
            名.push(字符[*位置]);
            *位置 += 1;
        }
        while *位置 < 字符.len() && 字符[*位置].is_whitespace() {
            *位置 += 1;
        }
        let mut 值 = String::new();
        if *位置 < 字符.len() && 字符[*位置] == '=' {
            *位置 += 1;
            while *位置 < 字符.len() && 字符[*位置].is_whitespace() {
                *位置 += 1;
            }
            let 引号 = if *位置 < 字符.len() { 字符[*位置] } else { '"' };
            *位置 += 1;
            while *位置 < 字符.len() && 字符[*位置] != 引号 {
                值.push(字符[*位置]);
                *位置 += 1;
            }
            if *位置 < 字符.len() {
                *位置 += 1;
            }
        }
        属性.push((名, 值));
    }
    let mut 文本 = String::new();
    let mut 子 = Vec::new();
    loop {
        if *位置 >= 字符.len() {
            return Err("元素内容未闭合".into());
        }
        if 字符[*位置] == '<' {
            if 字符.get(*位置 + 1) == Some(&'/') {
                *位置 += 2;
                while *位置 < 字符.len() && 字符[*位置] != '>' {
                    *位置 += 1;
                }
                if *位置 < 字符.len() {
                    *位置 += 1;
                }
                break;
            }
            if 字符.get(*位置 + 1) == Some(&'!') {
                // 注释或 CDATA
                if 字符.get(*位置 + 2) == Some(&'-') {
                    while *位置 + 2 < 字符.len()
                        && !(字符[*位置] == '-' && 字符[*位置 + 1] == '-' && 字符[*位置 + 2] == '>')
                    {
                        *位置 += 1;
                    }
                    *位置 = (*位置 + 3).min(字符.len());
                } else {
                    *位置 += 2;
                    while *位置 < 字符.len() && 字符[*位置] != '>' {
                        *位置 += 1;
                    }
                    if *位置 < 字符.len() {
                        *位置 += 1;
                    }
                }
                continue;
            }
            if 字符.get(*位置 + 1) == Some(&'?') {
                while *位置 + 1 < 字符.len() && !(字符[*位置] == '?' && 字符[*位置 + 1] == '>') {
                    *位置 += 1;
                }
                *位置 = (*位置 + 2).min(字符.len());
                continue;
            }
            子.push(解析元素(字符, 位置)?);
            continue;
        }
        文本.push(字符[*位置]);
        *位置 += 1;
    }
    Ok(元素 { 标签, 属性, 文本: 文本.trim().to_string(), 子 })
}

pub(crate) fn 元素到值(e: &元素) -> 值 {
    let 属性 = {
        let mut d = 字典::新建();
        for (k, v) in &e.属性 {
            d.插入(值::文本(k.as_str().into()), 值::文本(v.as_str().into()));
        }
        值::字典(std::rc::Rc::new(std::cell::RefCell::new(d)))
    };
    let 子 = 值::列表(std::rc::Rc::new(std::cell::RefCell::new(
        e.子.iter().map(元素到值).collect(),
    )));
    建字典(&[
        ("标签", 值::文本(e.标签.as_str().into())),
        ("属性", 属性),
        ("文本", 值::文本(e.文本.as_str().into())),
        ("子元素", 子),
    ])
}

pub(crate) fn 标记解析(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 字符: Vec<char> = 文本错误.chars().collect();
    let mut 位置 = 0;
    while 位置 < 字符.len() && 字符[位置] != '<' {
        位置 += 1;
    }
    if 位置 >= 字符.len() {
        return Err(运行时错误::新建("ValueError", "没有找到元素"));
    }
    let 根 = 解析元素(&字符, &mut 位置).map_err(|m| 运行时错误::新建("ValueError", &m))?;
    Ok(元素到值(&根))
}

pub(crate) fn 查找(v: &值, 名称: &str) -> Option<值> {
    let 标签 = 取字段(v, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    if 标签 == 名称 {
        return Some(v.clone());
    }
    if let Some(值::列表(kids)) = 取字段(v, "子元素") {
        let 列表值 = kids.borrow().clone();
        for k in &列表值 {
            if let Some(x) = 查找(k, 名称) {
                return Some(x);
            }
        }
    }
    None
}

pub(crate) fn 收集(v: &值, 名称: &str, 输出: &mut Vec<值>) {
    let 标签 = 取字段(v, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    if 标签 == 名称 {
        输出.push(v.clone());
    }
    if let Some(值::列表(kids)) = 取字段(v, "子元素") {
        let 列表值 = kids.borrow().clone();
        for k in &列表值 {
            收集(k, 名称, 输出);
        }
    }
}

pub(crate) fn 标记查找(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 树 = 实参.get(0).cloned().ok_or_else(|| 运行时错误::新建("TypeError", "查找 需要两个参数（元素, 标签）"))?;
    let 名称 = 字符串(&实参, 1)?;
    Ok(查找(&树, &名称).unwrap_or(值::空))
}

pub(crate) fn 标记查找全部(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 树 = 实参.get(0).cloned().ok_or_else(|| 运行时错误::新建("TypeError", "查找全部 需要两个参数（元素, 标签）"))?;
    let 名称 = 字符串(&实参, 1)?;
    let mut 输出 = Vec::new();
    收集(&树, &名称, &mut 输出);
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 标记取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 元素值 = 实参.get(0).cloned().ok_or_else(|| 运行时错误::新建("TypeError", "取属性 需要两个参数（元素, 属性名）"))?;
    let 名称 = 字符串(&实参, 1)?;
    if let Some(attrs) = 取字段(&元素值, "属性") {
        if let 值::字典(d) = &attrs {
            let k = 值::文本(名称.as_str().into());
            if let Some(v) = d.borrow().取(&k).cloned() {
                return Ok(v);
            }
        }
    }
    if let Some(default) = 实参.get(2) {
        return Ok(default.clone());
    }
    Err(运行时错误::新建("KeyError", &format!("元素没有属性 “{}”", 名称)))
}

pub(crate) fn 标记找文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 树 = 实参
        .get(0)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "找文本 需要至少两个参数（元素, 标签）"))?;
    let 名称 = 字符串(&实参, 1)?;
    let default = match 实参.get(2) {
        Some(v) => v.clone(),
        None => 值::文本("".into()),
    };
    match 查找(&树, &名称) {
        Some(e) => match 取字段(&e, "文本") {
            Some(t) => Ok(t),
            None => Ok(default),
        },
        None => Ok(default),
    }
}

pub(crate) fn 收集文本(v: &值, 输出: &mut Vec<值>) {
    if let Some(t) = 取字段(v, "文本") {
        if let 值::文本(s) = &t {
            if !s.is_empty() {
                输出.push(t.clone());
            }
        }
    }
    if let Some(值::列表(kids)) = 取字段(v, "子元素") {
        let 列表值 = kids.borrow().clone();
        for k in &列表值 {
            收集文本(k, 输出);
        }
    }
}

pub(crate) fn 标记遍历文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 树 = 实参
        .get(0)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "遍历文本 需要一个元素"))?;
    let mut 输出 = Vec::new();
    收集文本(&树, &mut 输出);
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
}


pub(crate) fn 转义文本(s: &str) -> String {
    let mut 输出 = String::new();
    for c in s.chars() {
        match c {
            '&' => 输出.push_str("&amp;"),
            '<' => 输出.push_str("&lt;"),
            '>' => 输出.push_str("&gt;"),
            _ => 输出.push(c),
        }
    }
    输出
}

pub(crate) fn 转义属性(s: &str) -> String {
    let mut 输出 = String::new();
    for c in s.chars() {
        match c {
            '&' => 输出.push_str("&amp;"),
            '<' => 输出.push_str("&lt;"),
            '>' => 输出.push_str("&gt;"),
            '"' => 输出.push_str("&quot;"),
            _ => 输出.push(c),
        }
    }
    输出
}

pub(crate) fn 序列化(e: &值, 输出: &mut String) {
    let 标签 = 取字段(e, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    输出.push('<');
    输出.push_str(&标签);
    if let Some(值::字典(d)) = 取字段(e, "属性") {
        let d = d.borrow();
        for (k, v) in d.项() {
            输出.push(' ');
            输出.push_str(&取文本(&k));
            输出.push_str("=\"");
            输出.push_str(&转义属性(&取文本(&v)));
            输出.push('"');
        }
    }
    let 文本 = 取字段(e, "文本").map(|x| 取文本(&x)).unwrap_or_default();
    let 子列表 = match 取字段(e, "子元素") {
        Some(值::列表(l)) => l.borrow().clone(),
        _ => Vec::new(),
    };
    if 文本.is_empty() && 子列表.is_empty() {
        输出.push_str(" />");
        return;
    }
    输出.push('>');
    输出.push_str(&转义文本(&文本));
    for k in &子列表 {
        序列化(k, 输出);
    }
    输出.push_str("</");
    输出.push_str(&标签);
    输出.push('>');
}

pub(crate) fn 标记转文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 树 = 实参
        .get(0)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "转文本 需要一个元素"))?;
    let mut 输出 = String::new();
    序列化(&树, &mut 输出);
    Ok(值::文本(输出.into()))
}

pub(crate) fn 标记添加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 父 = 实参
        .get(0)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "添加子元素 需要两个参数（父元素, 子元素）"))?;
    let 子项 = 实参
        .get(1)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "添加子元素 需要两个参数（父元素, 子元素）"))?;
    if let Some(值::列表(l)) = 取字段(&父, "子元素") {
        l.borrow_mut().push(子项);
    }
    Ok(父)
}

pub fn 建标记() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("转义", "escape", 标记转义)
        .函数("反转义", "unescape", 标记反转义)
        .函数("解析树", "fromstring", 标记解析)
        .函数("查找", "find", 标记查找)
        .函数("查找全部", "findall", 标记查找全部)
        .函数("取属性", "get", 标记取)
        .函数("找文本", "findtext", 标记找文本)
        .函数("遍历文本", "itertext", 标记遍历文本)
        .函数("转文本", "tostring", 标记转文本)
        .函数("添加子元素", "append", 标记添加);
    b.完成("标记")
}

// ---------------------------------------------------------------- 文本模板

pub(crate) fn 模板文本(v: &值) -> Option<String> {
    if let 值::字典(_) = v {
        取字段(v, "文本").map(|x| 取文本(&x))
    } else {
        None
    }
}

pub(crate) fn 标记模板(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    Ok(建字典(&[("文本", 值::文本(文本错误.into()))]))
}

pub(crate) fn 替换核心(_虚拟机: &mut 虚拟机, 实参: Vec<值>, safe: bool) -> Result<值, 运行时错误> {
    let 模板 = 实参.get(0).cloned().ok_or_else(|| 运行时错误::新建("TypeError", "替换 需要两个参数（模板, 映射）"))?;
    let 文本错误 = 模板文本(&模板).or_else(|| match &模板 { 值::文本(s) => Some(s.to_string()), _ => None })
        .ok_or_else(|| 运行时错误::新建("TypeError", "替换 的第一个参数必须是模板或文本"))?;
    let 映射值2 = 实参.get(1).cloned().ok_or_else(|| 运行时错误::新建("TypeError", "替换 需要映射"))?;
    let chars: Vec<char> = 文本错误.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '$' {
            输出.push(c);
            i += 1;
            continue;
        }
        if i + 1 >= chars.len() {
            输出.push('$');
            break;
        }
        let n = chars[i + 1];
        if n == '$' {
            输出.push('$');
            i += 2;
            continue;
        }
        let (名称, next) = if n == '{' {
            let mut j = i + 2;
            let mut 名称 = String::new();
            while j < chars.len() && chars[j] != '}' {
                名称.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return Err(运行时错误::新建("ValueError", "无效的占位符：缺少 “}”"));
            }
            (名称, j + 1)
        } else {
            let mut j = i + 1;
            let mut 名称 = String::new();
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                名称.push(chars[j]);
                j += 1;
            }
            (名称, j)
        };
        if 名称.is_empty() {
            输出.push('$');
            i += 1;
            continue;
        }
        let v = if let 值::字典(d) = &映射值2 {
            let k = 值::文本(名称.as_str().into());
            d.borrow().取(&k).cloned()
        } else {
            None
        };
        match v {
            Some(v) => 输出.push_str(&_虚拟机.转文本(&v)?),
            None => {
                if safe {
                    输出.extend(chars[i..next].iter());
                } else {
                    return Err(运行时错误::新建(
                        "KeyError",
                        &format!("映射里没有键 “{}”", 名称),
                    ));
                }
            }
        }
        i = next;
    }
    Ok(值::文本(输出.into()))
}

pub(crate) fn 标记替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    替换核心(虚机, 实参, false)
}

pub(crate) fn 标记安全替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    替换核心(虚机, 实参, true)
}

pub fn 建文本模板() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("模板", "Template", 标记模板)
        .函数("替换", "substitute", 标记替换)
        .函数("安全替换", "safe_substitute", 标记安全替换);
    b.完成("文本模板")
}
