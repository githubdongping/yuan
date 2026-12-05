// 标记：html 转义（html.escape/unescape）+ XML 元素树最小子集（xml.etree.ElementTree）。
// 文本模板：string.Template 的 `$名` / `${名}` / `$$` 子集。
// 注意：本文件由 stdlib.rs 用 include! 展开，父模块已导入
// RuntimeError / Value / PyDict / Vm / ModBuilder / string，不要重复 use。

// ---------------------------------------------------------------- 取值工具

fn 取文本(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        _ => String::new(),
    }
}

fn 取字段(v: &Value, name: &str) -> Option<Value> {
    if let Value::Dict(d) = v {
        let k = Value::Str(name.into());
        let out = d.borrow().get(&k).cloned();
        out
    } else {
        None
    }
}

fn 建字典(项: &[(&str, Value)]) -> Value {
    let mut d = PyDict::new();
    for (k, v) in 项 {
        d.insert(Value::Str((*k).into()), v.clone());
    }
    Value::Dict(std::rc::Rc::new(std::cell::RefCell::new(d)))
}

// ---------------------------------------------------------------- html 转义

fn mk_escape(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    Ok(Value::Str(out.into()))
}

fn mk_unescape(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            while j < chars.len() && j - i < 12 && chars[j] != ';' {
                j += 1;
            }
            if j < chars.len() && chars[j] == ';' {
                let ent: String = chars[i + 1..j].iter().collect();
                let rep = match ent.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => {
                        if let Some(num) = ent.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()) {
                            char::from_u32(num)
                        } else if let Some(num) = ent.strip_prefix('#').and_then(|h| h.parse::<u32>().ok()) {
                            char::from_u32(num)
                        } else {
                            None
                        }
                    }
                };
                if let Some(c) = rep {
                    out.push(c);
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    Ok(Value::Str(out.into()))
}

// ---------------------------------------------------------------- XML 解析

struct 元素 {
    标签: String,
    属性: Vec<(String, String)>,
    文本: String,
    子: Vec<元素>,
}

fn 解析元素(ch: &[char], pos: &mut usize) -> Result<元素, String> {
    *pos += 1; // '<'
    let mut 标签 = String::new();
    while *pos < ch.len() {
        let c = ch[*pos];
        if c == '>' || c == '/' || c.is_whitespace() {
            break;
        }
        标签.push(c);
        *pos += 1;
    }
    if 标签.is_empty() {
        return Err("缺少元素名".into());
    }
    let mut 属性 = Vec::new();
    loop {
        while *pos < ch.len() && ch[*pos].is_whitespace() {
            *pos += 1;
        }
        if *pos >= ch.len() {
            return Err("元素未闭合".into());
        }
        if ch[*pos] == '/' {
            *pos += 1;
            if *pos < ch.len() && ch[*pos] == '>' {
                *pos += 1;
            }
            return Ok(元素 { 标签, 属性, 文本: String::new(), 子: Vec::new() });
        }
        if ch[*pos] == '>' {
            *pos += 1;
            break;
        }
        let mut 名 = String::new();
        while *pos < ch.len() && ch[*pos] != '=' && ch[*pos] != '>' && !ch[*pos].is_whitespace() {
            名.push(ch[*pos]);
            *pos += 1;
        }
        while *pos < ch.len() && ch[*pos].is_whitespace() {
            *pos += 1;
        }
        let mut 值 = String::new();
        if *pos < ch.len() && ch[*pos] == '=' {
            *pos += 1;
            while *pos < ch.len() && ch[*pos].is_whitespace() {
                *pos += 1;
            }
            let quote = if *pos < ch.len() { ch[*pos] } else { '"' };
            *pos += 1;
            while *pos < ch.len() && ch[*pos] != quote {
                值.push(ch[*pos]);
                *pos += 1;
            }
            if *pos < ch.len() {
                *pos += 1;
            }
        }
        属性.push((名, 值));
    }
    let mut 文本 = String::new();
    let mut 子 = Vec::new();
    loop {
        if *pos >= ch.len() {
            return Err("元素内容未闭合".into());
        }
        if ch[*pos] == '<' {
            if ch.get(*pos + 1) == Some(&'/') {
                *pos += 2;
                while *pos < ch.len() && ch[*pos] != '>' {
                    *pos += 1;
                }
                if *pos < ch.len() {
                    *pos += 1;
                }
                break;
            }
            if ch.get(*pos + 1) == Some(&'!') {
                // 注释或 CDATA
                if ch.get(*pos + 2) == Some(&'-') {
                    while *pos + 2 < ch.len()
                        && !(ch[*pos] == '-' && ch[*pos + 1] == '-' && ch[*pos + 2] == '>')
                    {
                        *pos += 1;
                    }
                    *pos = (*pos + 3).min(ch.len());
                } else {
                    *pos += 2;
                    while *pos < ch.len() && ch[*pos] != '>' {
                        *pos += 1;
                    }
                    if *pos < ch.len() {
                        *pos += 1;
                    }
                }
                continue;
            }
            if ch.get(*pos + 1) == Some(&'?') {
                while *pos + 1 < ch.len() && !(ch[*pos] == '?' && ch[*pos + 1] == '>') {
                    *pos += 1;
                }
                *pos = (*pos + 2).min(ch.len());
                continue;
            }
            子.push(解析元素(ch, pos)?);
            continue;
        }
        文本.push(ch[*pos]);
        *pos += 1;
    }
    Ok(元素 { 标签, 属性, 文本: 文本.trim().to_string(), 子 })
}

fn 元素到值(e: &元素) -> Value {
    let 属性 = {
        let mut d = PyDict::new();
        for (k, v) in &e.属性 {
            d.insert(Value::Str(k.as_str().into()), Value::Str(v.as_str().into()));
        }
        Value::Dict(std::rc::Rc::new(std::cell::RefCell::new(d)))
    };
    let 子 = Value::List(std::rc::Rc::new(std::cell::RefCell::new(
        e.子.iter().map(元素到值).collect(),
    )));
    建字典(&[
        ("标签", Value::Str(e.标签.as_str().into())),
        ("属性", 属性),
        ("文本", Value::Str(e.文本.as_str().into())),
        ("子元素", 子),
    ])
}

fn mk_fromstring(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let ch: Vec<char> = text.chars().collect();
    let mut pos = 0;
    while pos < ch.len() && ch[pos] != '<' {
        pos += 1;
    }
    if pos >= ch.len() {
        return Err(RuntimeError::new("ValueError", "没有找到元素"));
    }
    let root = 解析元素(&ch, &mut pos).map_err(|m| RuntimeError::new("ValueError", &m))?;
    Ok(元素到值(&root))
}

fn 查找(v: &Value, name: &str) -> Option<Value> {
    let 标签 = 取字段(v, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    if 标签 == name {
        return Some(v.clone());
    }
    if let Some(Value::List(kids)) = 取字段(v, "子元素") {
        let list = kids.borrow().clone();
        for k in &list {
            if let Some(x) = 查找(k, name) {
                return Some(x);
            }
        }
    }
    None
}

fn 收集(v: &Value, name: &str, out: &mut Vec<Value>) {
    let 标签 = 取字段(v, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    if 标签 == name {
        out.push(v.clone());
    }
    if let Some(Value::List(kids)) = 取字段(v, "子元素") {
        let list = kids.borrow().clone();
        for k in &list {
            收集(k, name, out);
        }
    }
}

fn mk_find(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let tree = args.get(0).cloned().ok_or_else(|| RuntimeError::new("TypeError", "查找 需要两个参数（元素, 标签）"))?;
    let name = string(&args, 1)?;
    Ok(查找(&tree, &name).unwrap_or(Value::None))
}

fn mk_findall(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let tree = args.get(0).cloned().ok_or_else(|| RuntimeError::new("TypeError", "查找全部 需要两个参数（元素, 标签）"))?;
    let name = string(&args, 1)?;
    let mut out = Vec::new();
    收集(&tree, &name, &mut out);
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(out))))
}

fn mk_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let elem = args.get(0).cloned().ok_or_else(|| RuntimeError::new("TypeError", "取属性 需要两个参数（元素, 属性名）"))?;
    let name = string(&args, 1)?;
    if let Some(attrs) = 取字段(&elem, "属性") {
        if let Value::Dict(d) = &attrs {
            let k = Value::Str(name.as_str().into());
            if let Some(v) = d.borrow().get(&k).cloned() {
                return Ok(v);
            }
        }
    }
    if let Some(default) = args.get(2) {
        return Ok(default.clone());
    }
    Err(RuntimeError::new("KeyError", &format!("元素没有属性 “{}”", name)))
}

fn mk_findtext(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let tree = args
        .get(0)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "找文本 需要至少两个参数（元素, 标签）"))?;
    let name = string(&args, 1)?;
    let default = match args.get(2) {
        Some(v) => v.clone(),
        None => Value::Str("".into()),
    };
    match 查找(&tree, &name) {
        Some(e) => match 取字段(&e, "文本") {
            Some(t) => Ok(t),
            None => Ok(default),
        },
        None => Ok(default),
    }
}

fn 收集文本(v: &Value, out: &mut Vec<Value>) {
    if let Some(t) = 取字段(v, "文本") {
        if let Value::Str(s) = &t {
            if !s.is_empty() {
                out.push(t.clone());
            }
        }
    }
    if let Some(Value::List(kids)) = 取字段(v, "子元素") {
        let list = kids.borrow().clone();
        for k in &list {
            收集文本(k, out);
        }
    }
}

fn mk_itertext(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let tree = args
        .get(0)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "遍历文本 需要一个元素"))?;
    let mut out = Vec::new();
    收集文本(&tree, &mut out);
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(out))))
}


fn 转义文本(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

fn 转义属性(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn 序列化(e: &Value, out: &mut String) {
    let 标签 = 取字段(e, "标签").map(|x| 取文本(&x)).unwrap_or_default();
    out.push('<');
    out.push_str(&标签);
    if let Some(Value::Dict(d)) = 取字段(e, "属性") {
        let d = d.borrow();
        for (k, v) in d.items() {
            out.push(' ');
            out.push_str(&取文本(&k));
            out.push_str("=\"");
            out.push_str(&转义属性(&取文本(&v)));
            out.push('"');
        }
    }
    let 文本 = 取字段(e, "文本").map(|x| 取文本(&x)).unwrap_or_default();
    let 子列表 = match 取字段(e, "子元素") {
        Some(Value::List(l)) => l.borrow().clone(),
        _ => Vec::new(),
    };
    if 文本.is_empty() && 子列表.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    out.push_str(&转义文本(&文本));
    for k in &子列表 {
        序列化(k, out);
    }
    out.push_str("</");
    out.push_str(&标签);
    out.push('>');
}

fn mk_tostring(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let tree = args
        .get(0)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "转文本 需要一个元素"))?;
    let mut out = String::new();
    序列化(&tree, &mut out);
    Ok(Value::Str(out.into()))
}

fn mk_append(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let parent = args
        .get(0)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "添加子元素 需要两个参数（父元素, 子元素）"))?;
    let child = args
        .get(1)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "添加子元素 需要两个参数（父元素, 子元素）"))?;
    if let Some(Value::List(l)) = 取字段(&parent, "子元素") {
        l.borrow_mut().push(child);
    }
    Ok(parent)
}

pub fn build_markup() -> Value {
    let mut b = ModBuilder::new();
    b.func("转义", "escape", mk_escape)
        .func("反转义", "unescape", mk_unescape)
        .func("解析树", "fromstring", mk_fromstring)
        .func("查找", "find", mk_find)
        .func("查找全部", "findall", mk_findall)
        .func("取属性", "get", mk_get)
        .func("找文本", "findtext", mk_findtext)
        .func("遍历文本", "itertext", mk_itertext)
        .func("转文本", "tostring", mk_tostring)
        .func("添加子元素", "append", mk_append);
    b.finish("标记")
}

// ---------------------------------------------------------------- 文本模板

fn 模板文本(v: &Value) -> Option<String> {
    if let Value::Dict(_) = v {
        取字段(v, "文本").map(|x| 取文本(&x))
    } else {
        None
    }
}

fn mk_template(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    Ok(建字典(&[("文本", Value::Str(text.into()))]))
}

fn 替换核心(_vm: &mut Vm, args: Vec<Value>, safe: bool) -> Result<Value, RuntimeError> {
    let tmpl = args.get(0).cloned().ok_or_else(|| RuntimeError::new("TypeError", "替换 需要两个参数（模板, 映射）"))?;
    let text = 模板文本(&tmpl).or_else(|| match &tmpl { Value::Str(s) => Some(s.to_string()), _ => None })
        .ok_or_else(|| RuntimeError::new("TypeError", "替换 的第一个参数必须是模板或文本"))?;
    let mapping = args.get(1).cloned().ok_or_else(|| RuntimeError::new("TypeError", "替换 需要映射"))?;
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '$' {
            out.push(c);
            i += 1;
            continue;
        }
        if i + 1 >= chars.len() {
            out.push('$');
            break;
        }
        let n = chars[i + 1];
        if n == '$' {
            out.push('$');
            i += 2;
            continue;
        }
        let (name, next) = if n == '{' {
            let mut j = i + 2;
            let mut name = String::new();
            while j < chars.len() && chars[j] != '}' {
                name.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return Err(RuntimeError::new("ValueError", "无效的占位符：缺少 “}”"));
            }
            (name, j + 1)
        } else {
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                name.push(chars[j]);
                j += 1;
            }
            (name, j)
        };
        if name.is_empty() {
            out.push('$');
            i += 1;
            continue;
        }
        let v = if let Value::Dict(d) = &mapping {
            let k = Value::Str(name.as_str().into());
            d.borrow().get(&k).cloned()
        } else {
            None
        };
        match v {
            Some(v) => out.push_str(&_vm.to_str(&v)?),
            None => {
                if safe {
                    out.extend(chars[i..next].iter());
                } else {
                    return Err(RuntimeError::new(
                        "KeyError",
                        &format!("映射里没有键 “{}”", name),
                    ));
                }
            }
        }
        i = next;
    }
    Ok(Value::Str(out.into()))
}

fn mk_substitute(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    替换核心(vm, args, false)
}

fn mk_safe_substitute(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    替换核心(vm, args, true)
}

pub fn build_template() -> Value {
    let mut b = ModBuilder::new();
    b.func("模板", "Template", mk_template)
        .func("替换", "substitute", mk_substitute)
        .func("安全替换", "safe_substitute", mk_safe_substitute);
    b.finish("文本模板")
}
