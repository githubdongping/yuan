use super::*;
/// `pprint.pformat(对象, 宽度)` 的宽度参数：和 CPython 一样，
/// 非整数报 `TypeError`，`<= 0` 报 `ValueError: invalid width`。
pub(crate) fn 美化打印_宽度(实参: &[值], i: usize) -> Result<usize, 运行时错误> {
    match 实参.get(i) {
        None => Ok(80),
        Some(值::布尔(_)) => Ok(1),
        Some(值::整数(n)) => {
            if *n <= 0 {
                return Err(运行时错误::新建("ValueError", "invalid width"));
            }
            Ok(*n as usize)
        }
        Some(其他) => Err(运行时错误::新建(
            "TypeError",
            format!("width 必须是整数，得到 {}", 其他.类型名()),
        )),
    }
}

pub(crate) fn 文本包装_宽度(实参: &[值], i: usize, default: usize) -> usize {
    match 实参.get(i) {
        Some(值::整数(n)) => (*n).max(1) as usize,
        Some(值::布尔(b)) => (if *b { 1 } else { 1 }) as usize,
        _ => default,
    }
}

pub(crate) fn 文本包装_断词(文本错误: &str, 宽度值: usize) -> Vec<String> {
    let 宽度值 = 宽度值.max(1);
    let mut 输出: Vec<String> = Vec::new();
    let mut 行 = String::new();
    let mut 行值长度 = 0usize;
    let 刷新值长值 = |输出: &mut Vec<String>, 词: &str| {
        let chars: Vec<char> = 词.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let take = 宽度值.min(chars.len() - i);
            输出.push(chars[i..i + take].iter().collect());
            i += take;
        }
    };
    for 词 in 文本错误.split_whitespace() {
        let 宽长度 = 词.chars().count();
        if 行值长度 == 0 {
            if 宽长度 <= 宽度值 {
                行.push_str(词);
                行值长度 = 宽长度;
            } else {
                刷新值长值(&mut 输出, 词);
            }
            continue;
        }
        if 行值长度 + 1 + 宽长度 <= 宽度值 {
            行.push(' ');
            行.push_str(词);
            行值长度 += 1 + 宽长度;
            continue;
        }
        输出.push(std::mem::take(&mut 行));
        行值长度 = 0;
        if 宽长度 <= 宽度值 {
            行.push_str(词);
            行值长度 = 宽长度;
        } else {
            刷新值长值(&mut 输出, 词);
        }
    }
    if 行值长度 > 0 {
        输出.push(行);
    }
    输出
}

pub(crate) fn 文本包装_换行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 宽度值 = 文本包装_宽度(&实参, 1, 70);
    let lines = 文本包装_断词(&文本错误, 宽度值);
    Ok(值::新建列表(lines.into_iter().map(文本值).collect()))
}

pub(crate) fn 文本包装_填充(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 宽度值 = 文本包装_宽度(&实参, 1, 70);
    Ok(文本值(文本包装_断词(&文本错误, 宽度值).join("\n")))
}

pub(crate) fn 文本包装_缩进函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 前缀 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => "  ".to_string(),
    };
    let 输出: Vec<String> = 文本错误
        .split('\n')
        .map(|l| {
            if l.trim().is_empty() {
                l.to_string()
            } else {
                format!("{}{}", 前缀, l)
            }
        })
        .collect();
    Ok(文本值(输出.join("\n")))
}

pub(crate) fn 文本包装_去缩进函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let lines: Vec<&str> = 文本错误.split('\n').collect();
    let mut 最小值缩进: Option<usize> = None;
    for l in &lines {
        if l.trim().is_empty() {
            continue;
        }
        let n = l.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        最小值缩进 = Some(match 最小值缩进 {
            Some(m) => m.min(n),
            None => n,
        });
    }
    let n = 最小值缩进.unwrap_or(0);
    let 输出: Vec<String> = lines
        .iter()
        .map(|l| l.chars().skip(n).collect::<String>())
        .collect();
    Ok(文本值(输出.join("\n")))
}

pub(crate) fn 文本包装_缩短(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 宽度值 = 文本包装_宽度(&实参, 1, 70);
    let 占位符值 = match 实参.get(2) {
        Some(值::文本(s)) => s.to_string(),
        _ => " [...]".to_string(),
    };
    let 已折叠 = 文本错误.split_whitespace().collect::<Vec<_>>().join(" ");
    let 合计 = 已折叠.chars().count();
    if 合计 <= 宽度值 {
        return Ok(文本值(已折叠));
    }
    let 占位符 = 占位符值.chars().count();
    if 宽度值 <= 占位符 {
        return Ok(文本值(""));
    }
    // 与 CPython 一致：按词边界断开；第一个词就放不下时只回占位符（去掉前导空格）。
    let 词集: Vec<&str> = 已折叠.split(' ').collect();
    let 首值长度 = 词集.first().map(|w| w.chars().count()).unwrap_or(0);
    if 首值长度 > 宽度值 - 占位符 {
        return Ok(文本值(占位符值.trim_start()));
    }
    let mut 行 = String::new();
    let mut 行值长度 = 0usize;
    for w in &词集 {
        let 宽长度 = w.chars().count();
        if 行值长度 == 0 {
            行.push_str(w);
            行值长度 = 宽长度;
            continue;
        }
        if 行值长度 + 1 + 宽长度 <= 宽度值 - 占位符 {
            行.push(' ');
            行.push_str(w);
            行值长度 += 1 + 宽长度;
        } else {
            break;
        }
    }
    Ok(文本值(format!("{}{}", 行, 占位符值)))
}

// ———————————————————————————————————————————————————————————
// 美化打印（pprint 子集）
// ———————————————————————————————————————————————————————————

pub(crate) fn 建美化打印() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("格式", "pformat", 美化打印_格式)
        .函数("美化", "pprint", 美化打印_美化);
    b.完成("美化打印")
}
