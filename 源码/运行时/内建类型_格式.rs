use super::*;

/// 解析一个格式占位符的「字段」部分（`0`、`名`、`0.属性`、`0[键]`），返回取值。
pub(crate) fn 解析格式字段(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: &[值],
    关键字: &[(String, 值)],
    字段: &str,
    自动值: &mut usize,
) -> Result<值, 运行时错误> {
    let (基准, 其余) = match 字段.find(|字符: char| 字符 == '.' || 字符 == '[') {
        Some(k) => (&字段[..k], &字段[k..]),
        None => (字段, ""),
    };
    let mut v = if 基准.is_empty() {
        *自动值 += 1;
        取实参(实参, *自动值, "format")?.clone()
    } else if let Ok(n) = 基准.parse::<usize>() {
        取实参(实参, n + 1, "format")?.clone()
    } else if let Some((_, v)) = 关键字.iter().find(|(名, _)| 名 == 基准) {
        v.clone()
    } else {
        return Err(运行时错误::新建(
            "KeyError",
            format!("格式化：不支持的占位符「{}」", 基准),
        ));
    };
    // 属性与下标：`{0.名字}`、`{0[1]}`。
    let rc: Vec<char> = 其余.chars().collect();
    let mut k = 0usize;
    while k < rc.len() {
        if rc[k] == '.' {
            k += 1;
            let mut 名称 = String::new();
            while k < rc.len() && rc[k] != '.' && rc[k] != '[' {
                名称.push(rc[k]);
                k += 1;
            }
            v = 虚机.取属性(&v, &名称)?;
        } else if rc[k] == '[' {
            k += 1;
            let mut 键值 = String::new();
            while k < rc.len() && rc[k] != ']' {
                键值.push(rc[k]);
                k += 1;
            }
            if k < rc.len() {
                k += 1;
            }
            let 下标 = if let Ok(n) = 键值.parse::<i64>() {
                值::整数(n)
            } else {
                值::文本(Rc::from(键值.as_str()))
            };
            v = 虚机.取项(&v, &下标)?;
        } else {
            k += 1;
        }
    }
    Ok(v)
}

/// 把格式说明里的嵌套字段（`{0:>{1}}`）就地展开成文本。
pub(crate) fn 展开嵌套说明(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: &[值],
    关键字: &[(String, 值)],
    说明: &str,
    自动值: &mut usize,
) -> Result<String, 运行时错误> {
    if !说明.contains('{') {
        return Ok(说明.to_string());
    }
    let chars: Vec<char> = 说明.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' {
                字段.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return Err(运行时错误::新建("ValueError", "格式化：格式说明缺少右花括号"));
            }
            let v = 解析格式字段(虚机, 实参, 关键字, &字段, 自动值)?;
            输出.push_str(&虚机.转文本(&v)?);
            i = j + 1;
        } else {
            输出.push(chars[i]);
            i += 1;
        }
    }
    Ok(输出)
}

/// 按格式规格串渲染一个值。
///
/// 语法：`[[填充]对齐][符号][#][0][宽度][,][.精度][类型]`。
/// 把 Rust 的 `1.00e-5` 改写成 CPython 的 `1.00e-05`（指数至少两位，正数带 `+`）。
pub(crate) fn 指数格式(原: &str, 大写: bool) -> String {
    match 原.split_once(['e', 'E']) {
        Some((尾数, 指数)) => {
            let e: i32 = 指数.parse().unwrap_or(0);
            let (尾数, 指数符) = if 大写 {
                (尾数.to_uppercase(), 'E')
            } else {
                (尾数.to_string(), 'e')
            };
            format!(
                "{}{}{}{:02}",
                尾数,
                指数符,
                if e < 0 { '-' } else { '+' },
                e.abs()
            )
        }
        None => 原.to_string(),
    }
}

pub(crate) fn 去尾零(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let t = s.trim_end_matches('0');
    let t = t.trim_end_matches('.');
    t.to_string()
}

pub(crate) fn 分组数字(s: &str, 分隔符: char) -> String {
    let (int_part, 其余) = match s.find(|c: char| c == '.' || c == 'e' || c == 'E') {
        Some(k) => (&s[..k], &s[k..]),
        None => (s, ""),
    };
    let 数字集: Vec<char> = int_part.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut 输出 = String::new();
    let n = 数字集.len();
    for (i, c) in 数字集.iter().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            输出.push(分隔符);
        }
        输出.push(*c);
    }
    format!("{}{}", 输出, 其余)
}
