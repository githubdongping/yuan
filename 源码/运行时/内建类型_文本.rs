use super::*;

pub(crate) fn 文本_转大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取文本(&实参, 0, "upper")?.to_uppercase()))
}

pub(crate) fn 文本_转小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取文本(&实参, 0, "lower")?.to_lowercase()))
}

pub(crate) fn 文本_大小写折叠(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // casefold：先小写，再做常见的一对多展开（ß→ss、ﬁ→fi、ﬄ→ffl 等拉丁连字）。
    // 完整 Unicode casefold 表暂未内置，已知差异只出现在少数连字/特殊字母上。
    let mut s = 取文本(&实参, 0, "casefold")?.to_lowercase();
    for (源, 替换) in [
        ('\u{00DF}', "ss"), // ß
        ('\u{00E6}', "ae"), // æ
        ('\u{0153}', "oe"), // œ
        ('\u{FB00}', "ff"),
        ('\u{FB01}', "fi"),
        ('\u{FB02}', "fl"),
        ('\u{FB03}', "ffi"),
        ('\u{FB04}', "ffl"),
    ] {
        if s.contains(源) {
            s = s.replace(源, 替换);
        }
    }
    Ok(文本值(s))
}

pub(crate) fn 文本_首字母大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "capitalize")?;
    let mut 迭代项 = s.chars();
    let 输出 = match 迭代项.next() {
        Some(c) => c.to_uppercase().collect::<String>() + &迭代项.as_str().to_lowercase(),
        None => String::new(),
    };
    Ok(文本值(输出))
}

pub(crate) fn 文本_标题化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "title")?;
    let mut 输出 = String::new();
    let mut 上一项值字母值 = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            if 上一项值字母值 {
                输出.extend(c.to_lowercase());
            } else {
                输出.extend(c.to_uppercase());
            }
            上一项值字母值 = true;
        } else {
            输出.push(c);
            上一项值字母值 = false;
        }
    }
    Ok(文本值(输出))
}

pub(crate) fn 文本_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "strip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "strip")?;
        Ok(文本值(s.trim_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim().to_string()))
    }
}

pub(crate) fn 文本_去左空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "lstrip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "lstrip")?;
        Ok(文本值(s.trim_start_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim_start().to_string()))
    }
}

pub(crate) fn 文本_去右空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rstrip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "rstrip")?;
        Ok(文本值(s.trim_end_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim_end().to_string()))
    }
}

pub(crate) fn 文本_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "split")?;
    let 片段: Vec<String> = if 实参.len() > 1 && !matches!(实参[1], 值::空) {
        let 分隔符 = 取文本(&实参, 1, "split")?;
        let 最大值集 = if 实参.len() > 2 && !matches!(实参[2], 值::空) {
            取整数(&实参, 2, "split")?
        } else {
            -1
        };
        if 分隔符.is_empty() {
            return Err(运行时错误::新建("ValueError", "分割：分隔符不能为空"));
        }
        if 最大值集 < 0 {
            s.split(分隔符.as_str()).map(|x| x.to_string()).collect()
        } else {
            s.splitn(最大值集 as usize + 1, 分隔符.as_str())
                .map(|x| x.to_string())
                .collect()
        }
    } else {
        s.split_whitespace().map(|x| x.to_string()).collect()
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        片段.into_iter().map(文本值).collect(),
    ))))
}

pub(crate) fn 文本_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rsplit")?;
    let 最大值集 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 合并值: Vec<String> = if 实参.len() > 1 && !matches!(实参[1], 值::空) {
        let 分隔符 = 取文本(&实参, 1, "rsplit")?;
        if 分隔符.is_empty() {
            return Err(运行时错误::新建("ValueError", "右分割：分隔符不能为空"));
        }
        let 片段集: Vec<String> = s.split(分隔符.as_str()).map(|x| x.to_string()).collect();
        if 最大值集 < 0 {
            片段集
        } else {
            let 保留值 = (最大值集 + 1) as usize;
            if 片段集.len() <= 保留值 {
                片段集
            } else {
                let 截断值 = 片段集.len() - 保留值;
                let 头部 = 片段集[..=截断值].join(分隔符.as_str());
                let mut 输出 = vec![头部];
                输出.extend(片段集[截断值 + 1..].iter().cloned());
                输出
            }
        }
    } else {
        let 片段集: Vec<String> = s.split_whitespace().map(|x| x.to_string()).collect();
        if 最大值集 < 0 {
            片段集
        } else {
            let 保留值 = (最大值集 + 1) as usize;
            if 片段集.len() <= 保留值 {
                片段集
            } else {
                let 截断值 = 片段集.len() - 保留值;
                let 头部 = 片段集[..=截断值].join(" ");
                let mut 输出 = vec![头部];
                输出.extend(片段集[截断值 + 1..].iter().cloned());
                输出
            }
        }
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        合并值.into_iter().map(文本值).collect(),
    ))))
}

pub(crate) fn 文本_右索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本_右查找(虚机, 实参.clone())? {
        值::整数(n) if n >= 0 => Ok(值::整数(n)),
        _ => Err(运行时错误::新建("ValueError", "子串未找到")),
    }
}

pub(crate) fn 文本_分割行(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "splitlines")?;
    let 保留 = match 实参.get(1) {
        Some(v) => 虚机.为真(&v)?,
        None => false,
    };
    let 片段 = 按行切割(s.as_str(), 保留);
    let 值集: Vec<值> = 片段.into_iter().map(文本值).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(值集))))
}

/// 按 CPython `str.splitlines` 的语义切行：识别 `\r\n`、`\r`、`\n`、
/// `\v`、`\f`、`\x1c`、`\x1d`、`\x1e`、`\x85`、`\u{2028}`、`\u{2029}`。
fn 按行切割(s: &str, 保留: bool) -> Vec<String> {
    let 字符集: Vec<char> = s.chars().collect();
    let mut 出: Vec<String> = Vec::new();
    let mut 当前 = String::new();
    let mut i = 0;
    while i < 字符集.len() {
        let c = 字符集[i];
        let 分隔长度 = if c == '\r' {
            if i + 1 < 字符集.len() && 字符集[i + 1] == '\n' {
                2
            } else {
                1
            }
        } else if c == '\n'
            || c == '\x0b'
            || c == '\x0c'
            || c == '\u{1c}'
            || c == '\u{1d}'
            || c == '\u{1e}'
            || c == '\u{85}'
            || c == '\u{2028}'
            || c == '\u{2029}'
        {
            1
        } else {
            0
        };
        if 分隔长度 == 0 {
            当前.push(c);
            i += 1;
            continue;
        }
        if 保留 {
            for j in 0..分隔长度 {
                当前.push(字符集[i + j]);
            }
        }
        出.push(当前);
        当前 = String::new();
        i += 分隔长度;
    }
    if !当前.is_empty() {
        出.push(当前);
    }
    出
}

pub(crate) fn 文本_连接(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取文本(&实参, 0, "join")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "join")?)?;
    let mut 输出: Vec<String> = Vec::with_capacity(项目.len());
    for 迭代项 in &项目 {
        match 迭代项 {
            值::文本(s) => 输出.push(s.to_string()),
            其他 => {
                return Err(类型错误(
                    "join",
                    format!("序列元素应当是文本，而得到「{}」", 其他.类型名()),
                ))
            }
        }
    }
    Ok(文本值(输出.join(分隔符.as_str())))
}

pub(crate) fn 文本_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "startswith")?;
    let 群 = 取文本群(&实参, 1, "startswith")?;
    let (片, _, _) = 文本范围(&s, &实参, "startswith")?;
    Ok(值::布尔(群.iter().any(|p| 片.starts_with(p.as_str()))))
}

pub(crate) fn 文本_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "endswith")?;
    let 群 = 取文本群(&实参, 1, "endswith")?;
    let (片, _, _) = 文本范围(&s, &实参, "endswith")?;
    Ok(值::布尔(群.iter().any(|p| 片.ends_with(p.as_str()))))
}

pub(crate) fn 文本_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "find")?, &实参, "find", false)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Ok(值::整数(-1)),
    }
}

pub(crate) fn 文本_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "rfind")?, &实参, "rfind", true)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Ok(值::整数(-1)),
    }
}

pub(crate) fn 文本_索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "index")?, &实参, "index", false)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Err(运行时错误::新建("ValueError", "索引：子串未找到")),
    }
}

pub(crate) fn 文本_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "count")?;
    let p = 取文本(&实参, 1, "count")?;
    let (片, _, _) = 文本范围(&s, &实参, "count")?;
    if p.is_empty() {
        return Ok(值::整数(片.chars().count() as i64 + 1));
    }
    Ok(值::整数(片.matches(p.as_str()).count() as i64))
}

pub(crate) fn 文本_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "replace")?;
    let from = 取文本(&实参, 1, "replace")?;
    let 终点 = 取文本(&实参, 2, "replace")?;
    if 实参.len() > 3 && !matches!(实参[3], 值::空) {
        let n = 取整数(&实参, 3, "replace")?;
        if n < 0 {
            return Ok(文本值(s.replace(from.as_str(), 终点.as_str())));
        }
        Ok(文本值(s.replacen(from.as_str(), 终点.as_str(), n as usize)))
    } else {
        Ok(文本值(s.replace(from.as_str(), 终点.as_str())))
    }
}

pub(crate) fn 文本_编码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "encode")?;
    let 编码 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None | Some(值::空) => "utf-8".to_string(),
        _ => "utf-8".to_string(),
    };
    let 字节 = 文本_编码按名(&s, &编码)?;
    Ok(值::字节串(Rc::new(字节)))
}

pub(crate) fn 文本_编码按名(s: &str, 编码: &str) -> Result<Vec<u8>, 运行时错误> {
    let 名 = 编码名归一(编码);
    match 名.as_str() {
        "utf8" | "u8" | "utf" => Ok(s.as_bytes().to_vec()),
        "ascii" | "usascii" | "646" => {
            if s.is_ascii() {
                Ok(s.as_bytes().to_vec())
            } else {
                Err(运行时错误::新建(
                    "Unicode编码错误",
                    "编码：字符不在 ASCII 范围内",
                ))
            }
        }
        "latin1" | "iso88591" | "8859" => {
            let mut 出: Vec<u8> = Vec::with_capacity(s.len());
            for 字 in s.chars() {
                let 码 = 字 as u32;
                if 码 > 255 {
                    return Err(运行时错误::新建(
                        "Unicode编码错误",
                        "编码：字符不在 Latin-1 范围内",
                    ));
                }
                出.push(码 as u8);
            }
            Ok(出)
        }
        "utf16le" => Ok(s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()),
        "utf16be" => Ok(s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()),
        _ => Err(运行时错误::新建(
            "查找错误",
            &format!("未知编码：{}", 编码),
        )),
    }
}

pub(crate) fn 文本_格式化(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 支持 `{}`、`{0}`、`{0.属性}`、`{!r}`、`{:.2f}`、`{0:>{1}}` 等常见写法。
    let s = 取文本(&实参, 0, "format")?;
    // 关键字占位符 `"{名}".格式化(名="值")` 走待定关键字。
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    let chars: Vec<char> = s.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    let mut 自动值 = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                输出.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                字段.push(chars[j]);
                j += 1;
            }
            let mut 转换: Option<char> = None;
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    转换 = Some(chars[j]);
                    j += 1;
                }
            }
            let mut 说明 = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                let mut 嵌套 = 0usize;
                while j < chars.len() {
                    if chars[j] == '{' {
                        嵌套 += 1;
                    } else if chars[j] == '}' {
                        if 嵌套 == 0 {
                            break;
                        }
                        嵌套 -= 1;
                    }
                    说明.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() {
                return Err(运行时错误::新建("ValueError", "格式化：缺少右花括号"));
            }
            // `j` 现在指向 `}`。
            let mut v = 解析格式字段(虚机, &实参, &关键字, &字段, &mut 自动值)?;
            if let Some(cv) = 转换 {
                let 文本2 = match cv {
                    'r' => 虚机.表示(&v)?,
                    's' => 虚机.转文本(&v)?,
                    'a' => 虚机.表示(&v)?,
                    其他 => {
                        return Err(运行时错误::新建(
                            "ValueError",
                            format!("格式化：不支持的转换符「!{}」", 其他),
                        ))
                    }
                };
                v = 值::文本(Rc::from(文本2.as_str()));
            }
            let 说明 = 展开嵌套说明(虚机, &实参, &关键字, &说明, &mut 自动值)?;
            输出.push_str(&应用格式说明(虚机, &v, &说明)?);
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                输出.push('}');
                i += 2;
                continue;
            }
            return Err(运行时错误::新建("ValueError", "格式化：多余的右花括号"));
        } else {
            输出.push(c);
            i += 1;
        }
    }
    Ok(值::文本(Rc::from(输出.as_str())))
}

pub(crate) fn 文本_交换大小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "swapcase")?;
    let 输出: String = s
        .chars()
        .map(|c| {
            if c.is_uppercase() {
                c.to_lowercase().collect::<String>()
            } else if c.is_lowercase() {
                c.to_uppercase().collect::<String>()
            } else {
                c.to_string()
            }
        })
        .collect();
    Ok(文本值(输出))
}

pub(crate) fn 文本_居中(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "center")?;
    let w = 取整数(&实参, 1, "center")?.max(0) as usize;
    let 填充字符 = if 实参.len() > 2 {
        取文本(&实参, 2, "center")?
    } else {
        " ".to_string()
    };
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 合计 = w - 当前;
    // CPython：left = 合计/2 + (合计 & w & 1)，右侧取剩余
    let 左侧值 = 合计 / 2 + ((合计 & w) & 1);
    let 右侧值 = 合计 - 左侧值;
    let 文件计数: String = 填充字符.chars().take(1).collect();
    let 文件计数 = if 文件计数.is_empty() { " ".to_string() } else { 文件计数 };
    Ok(文本值(format!(
        "{}{}{}",
        文件计数.repeat(左侧值),
        s,
        文件计数.repeat(右侧值)
    )))
}

pub(crate) fn 文本_左对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "ljust")?;
    let w = 取整数(&实参, 1, "ljust")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 填充 = if 实参.len() > 2 {
        取文本(&实参, 2, "ljust")?
    } else {
        " ".to_string()
    };
    let 填充字符: String = 填充.chars().take(1).collect();
    let 填充字符 = if 填充字符.is_empty() { " ".to_string() } else { 填充字符 };
    Ok(文本值(format!("{}{}", s, 填充字符.repeat(w - 当前))))
}

pub(crate) fn 文本_右对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rjust")?;
    let w = 取整数(&实参, 1, "rjust")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 填充 = if 实参.len() > 2 {
        取文本(&实参, 2, "rjust")?
    } else {
        " ".to_string()
    };
    let 填充字符: String = 填充.chars().take(1).collect();
    let 填充字符 = if 填充字符.is_empty() { " ".to_string() } else { 填充字符 };
    Ok(文本值(format!("{}{}", 填充字符.repeat(w - 当前), s)))
}

pub(crate) fn 文本_补零(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "zfill")?;
    let w = 取整数(&实参, 1, "zfill")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let (符号值, 主体) = match s.chars().next() {
        Some(c) if c == '+' || c == '-' => (c.to_string(), s[c.len_utf8()..].to_string()),
        _ => (String::new(), s.clone()),
    };
    Ok(文本值(format!("{}{}{}", 符号值, "0".repeat(w - 当前), 主体)))
}

pub(crate) fn 文本_展开制表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "expandtabs")?;
    let n = if 实参.len() > 1 {
        取整数(&实参, 1, "expandtabs")?.max(1) as usize
    } else {
        8
    };
    let mut 输出 = String::new();
    let mut 列 = 0usize;
    for c in s.chars() {
        if c == '\t' {
            let 填充值 = n - (列 % n);
            输出.push_str(&" ".repeat(填充值));
            列 += 填充值;
        } else if c == '\n' || c == '\r' {
            输出.push(c);
            列 = 0;
        } else {
            输出.push(c);
            列 += 1;
        }
    }
    Ok(文本值(输出))
}

pub(crate) fn 文本_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "partition")?;
    let 分隔符 = 取文本(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：空的分隔符"));
    }
    let 片段: Vec<值> = match s.find(分隔符.as_str()) {
        Some(i) => vec![
            文本值(s[..i].to_string()),
            文本值(分隔符.clone()),
            文本值(s[i + 分隔符.len()..].to_string()),
        ],
        None => vec![文本值(s), 文本值(""), 文本值("")],
    };
    Ok(值::元组(Rc::new(片段)))
}

pub(crate) fn 文本_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rpartition")?;
    let 分隔符 = 取文本(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：空的分隔符"));
    }
    let 片段: Vec<值> = match s.rfind(分隔符.as_str()) {
        Some(i) => vec![
            文本值(s[..i].to_string()),
            文本值(分隔符.clone()),
            文本值(s[i + 分隔符.len()..].to_string()),
        ],
        None => vec![文本值(""), 文本值(""), 文本值(s)],
    };
    Ok(值::元组(Rc::new(片段)))
}

pub(crate) fn 文本_移除前缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "removeprefix")?;
    let p = 取文本(&实参, 1, "removeprefix")?;
    Ok(文本值(s.strip_prefix(p.as_str()).unwrap_or(&s).to_string()))
}

pub(crate) fn 文本_移除后缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "removesuffix")?;
    let p = 取文本(&实参, 1, "removesuffix")?;
    Ok(文本值(s.strip_suffix(p.as_str()).unwrap_or(&s).to_string()))
}

/// 十进制数字（Unicode Nd 类别）：ASCII、全角、阿拉伯-印度、梵文、泰文。
fn 是十进制数字(c: char) -> bool {
    c.is_ascii_digit()
        || matches!(c,
            '\u{FF10}'..='\u{FF19}'
            | '\u{0660}'..='\u{0669}'
            | '\u{06F0}'..='\u{06F9}'
            | '\u{0966}'..='\u{096F}'
            | '\u{0E50}'..='\u{0E59}')
}

/// 「数字」字符（Unicode 带 digit 属性的）：十进制 + 上标下标 + 带圈数字。
fn 是数字字符(c: char) -> bool {
    是十进制数字(c)
        || matches!(c,
            '\u{00B2}' | '\u{00B3}' | '\u{00B9}'
            | '\u{2070}' | '\u{2074}'..='\u{2079}'
            | '\u{2080}'..='\u{2089}'
            | '\u{2460}'..='\u{249B}'
            | '\u{24EA}'
            | '\u{2776}'..='\u{2793}')
}

/// 汉字数字（Unicode 只给「数值」不给「数字」）。
fn 是汉字数字(c: char) -> bool {
    matches!(c, '〇' | '零' | '一' | '二' | '两' | '三' | '四' | '五' | '六' | '七' | '八' | '九'
        | '十' | '百' | '千' | '万' | '亿' | '廿' | '卅')
}

pub(crate) fn 文本_只含数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isdigit")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(是数字字符)))
}

pub(crate) fn 文本_只含十进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isdecimal")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(是十进制数字)))
}

pub(crate) fn 文本_只含数值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isnumeric")?;
    Ok(值::布尔(
        !s.is_empty() && s.chars().all(|c| 是数字字符(c) || 是汉字数字(c) || c.is_numeric()),
    ))
}

pub(crate) fn 文本_只含字母(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isalpha")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(|c| c.is_alphabetic())))
}

pub(crate) fn 文本_只含字母数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isalnum")?;
    Ok(值::布尔(
        !s.is_empty() && s.chars().all(|c| c.is_alphanumeric()),
    ))
}

pub(crate) fn 文本_小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "islower")?;
    Ok(值::布尔(!s.is_empty() && s.chars().any(|c| c.is_lowercase()) && s == s.to_lowercase()))
}

pub(crate) fn 文本_大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isupper")?;
    Ok(值::布尔(!s.is_empty() && s.chars().any(|c| c.is_uppercase()) && s == s.to_uppercase()))
}

pub(crate) fn 文本_只含空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isspace")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(|c| c.is_whitespace())))
}

pub(crate) fn 文本_可打印(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isprintable")?;
    Ok(值::布尔(!s.chars().any(|c| c.is_control())))
}

pub(crate) fn 文本_是标识符(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isidentifier")?;
    let mut 迭代项 = s.chars();
    let 成功值 = match 迭代项.next() {
        Some(c) => (c.is_alphabetic() || c == '_')
            && 迭代项.all(|c| c.is_alphanumeric() || c == '_')
            && crate::语法规范::关键字自(&s).is_none(),
        None => false,
    };
    Ok(值::布尔(成功值))
}

pub(crate) fn 文本_仅ascii(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isascii")?;
    Ok(值::布尔(s.is_ascii()))
}

pub(crate) fn 文本_翻译(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "translate")?;
    let 表 = 取实参(&实参, 1, "translate")?;
    let mut 输出 = String::new();
    for c in s.chars() {
        let 键值 = 值::整数(c as i64);
        let 已映射 = match 表 {
            值::字典(d) => d.borrow().取(&键值).cloned(),
            _ => None,
        };
        match 已映射 {
            Some(值::空) => {}
            Some(值::文本(t)) => 输出.push_str(&t),
            Some(值::整数(n)) => {
                if let Some(字符) = char::from_u32(n as u32) {
                    输出.push(字符);
                }
            }
            Some(_) | None => 输出.push(c),
        }
    }
    Ok(文本值(输出))
}

pub(crate) fn 文本_是标题化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "istitle")?;
    let mut 上一项值大小写值 = false;
    let mut 已见大小写值 = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            已见大小写值 = true;
            if 上一项值大小写值 {
                if !c.is_lowercase() {
                    return Ok(值::布尔(false));
                }
            } else if !c.is_uppercase() {
                return Ok(值::布尔(false));
            }
            上一项值大小写值 = true;
        } else {
            上一项值大小写值 = false;
        }
    }
    Ok(值::布尔(已见大小写值))
}

pub(crate) fn 文本_转换表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 实例调用时 args[0] 是 self，跳过它；`x` 是第一个真正的参数。
    let mut d = crate::值模块::字典::新建();
    let x = if 实参.len() > 1 {
        取实参(&实参, 1, "maketrans")?
    } else {
        return Err(类型错误("maketrans", "至少需要一个参数"));
    };
    match x {
        值::字典(src) => {
            for (k, v) in src.borrow().项() {
                d.插入(k, v);
            }
        }
        值::文本(s1) => {
            let 计数一: Vec<char> = s1.chars().collect();
            if 实参.len() > 2 {
                let 序列值2 = 取文本(&实参, 2, "maketrans")?;
                let 计数二: Vec<char> = 序列值2.chars().collect();
                if 计数一.len() != 计数二.len() {
                    return Err(运行时错误::新建(
                        "ValueError",
                        "转换表：两个字符串长度必须相同",
                    ));
                }
                for (a, b) in 计数一.iter().zip(计数二.iter()) {
                    d.插入(值::整数(*a as i64), 值::整数(*b as i64));
                }
            } else {
                for c in 计数一 {
                    d.插入(值::整数(c as i64), 值::整数(c as i64));
                }
            }
            if 实参.len() > 3 {
                let 序列三 = 取文本(&实参, 3, "maketrans")?;
                for c in 序列三.chars() {
                    d.插入(值::整数(c as i64), 值::空);
                }
            }
        }
        _ => return Err(类型错误("maketrans", "参数应当是字符串或字典")),
    }
    Ok(值::新建字典(d))
}

pub(crate) fn 文本_映射格式化(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "format_map")?;
    let 映射值2 = match 取实参(&实参, 1, "format_map")? {
        值::字典(d) => d.clone(),
        其他 => {
            return Err(类型错误(
                "format_map",
                format!("应当传入字典，而得到「{}」", 其他.类型名()),
            ))
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                输出.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                字段.push(chars[j]);
                j += 1;
            }
            let mut 转换 = 's';
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    转换 = chars[j];
                    j += 1;
                }
            }
            let mut 说明 = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                while j < chars.len() && chars[j] != '}' {
                    说明.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() || chars[j] != '}' {
                return Err(运行时错误::新建("ValueError", "映射格式化：花括号不配对"));
            }
            if 字段.is_empty() {
                return Err(运行时错误::新建(
                    "IndexError",
                    "映射格式化不支持位置参数，请写字段名",
                ));
            }
            let 键值 = 值::文本(std::rc::Rc::from(字段.as_str()));
            let v = match 映射值2.borrow().取(&键值) {
                Some(v) => v.clone(),
                None => {
                    return Err(运行时错误::新建("KeyError", format!("键 “{}” 不存在", 字段)))
                }
            };
            let v = match 转换 {
                'r' => 文本值(虚机.表示(&v)?),
                'a' => 文本值(虚机.表示(&v)?),
                _ => v,
            };
            if 说明.is_empty() {
                输出.push_str(&虚机.转文本(&v)?);
            } else {
                输出.push_str(&crate::内建类型::应用格式说明(虚机, &v, &说明)?);
            }
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                输出.push('}');
                i += 2;
                continue;
            }
            return Err(运行时错误::新建("ValueError", "映射格式化：花括号不配对"));
        } else {
            输出.push(c);
            i += 1;
        }
    }
    Ok(文本值(输出))
}

pub(crate) fn 文本_转整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "to_int")?;
    let 基准 = if 实参.len() > 1 { 取整数(&实参, 1, "to_int")? } else { 10 };
    match i64::from_str_radix(s.trim(), 基准 as u32) {
        Ok(n) => Ok(值::整数(n)),
        Err(_) => Err(运行时错误::新建(
            "ValueError",
            format!("无法把「{}」转换成整数", s),
        )),
    }
}

pub(crate) fn 文本_转浮点(虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "to_float")?;
    虚拟机.取浮点(&值::文本(std::rc::Rc::from(s))).map(值::浮点)
}
