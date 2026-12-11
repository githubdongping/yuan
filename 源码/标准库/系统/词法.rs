//! `词法` 包：CPython `shlex` 的最小可用子集（只做 POSIX 分割/引用/拼接）。
//!
//! - `分割(text)`：按 POSIX 规则切成词（支持单引号、双引号、反斜杠转义）；
//! - `引号(text)`：给一段文本加上安全的单引号；
//! - `拼接(词列表)`：逐个加引号再用空格连起来。
//!
//! 与 CPython 的差别：没有 `shlex` 类、没有注释模式（`comments=True`）、
//! 没做 `punctuation_chars`，`拼接` 里对「安全字符」的判断也只认字母数字与几个符号。

use super::*;

/// POSIX 规则切词。返回 `(切出来的词, 是否是空白分隔)`。
fn 切(文本: &str) -> Result<Vec<String>, 运行时错误> {
    let 字符: Vec<char> = 文本.chars().collect();
    let mut 结果 = Vec::new();
    let mut 当前 = String::new();
    let mut 有词 = false;
    let mut 单引号 = false;
    let mut 双引号 = false;
    let mut 转义 = false;
    let mut i = 0usize;
    while i < 字符.len() {
        let c = 字符[i];
        if 转义 {
            当前.push(c);
            有词 = true;
            转义 = false;
            i += 1;
            continue;
        }
        if c == '\\' && !单引号 {
            if 双引号 {
                // 双引号里只有 `\` 与 `"` 需要转义，其余反斜杠原样保留。
                if i + 1 < 字符.len() && (字符[i + 1] == '"' || 字符[i + 1] == '\\') {
                    转义 = true;
                    i += 1;
                    continue;
                }
                当前.push(c);
                有词 = true;
            } else {
                转义 = true;
            }
            i += 1;
            continue;
        }
        if c == '\'' && !双引号 {
            单引号 = !单引号;
            有词 = true;
            i += 1;
            continue;
        }
        if c == '"' && !单引号 {
            双引号 = !双引号;
            有词 = true;
            i += 1;
            continue;
        }
        if !单引号 && !双引号 && c.is_whitespace() {
            if 有词 {
                结果.push(std::mem::take(&mut 当前));
                有词 = false;
            }
            i += 1;
            continue;
        }
        当前.push(c);
        有词 = true;
        i += 1;
    }
    if 单引号 {
        return Err(运行时错误::新建("ValueError", "没有闭合的单引号"));
    }
    if 双引号 {
        return Err(运行时错误::新建("ValueError", "没有闭合的双引号"));
    }
    if 转义 {
        return Err(运行时错误::新建("ValueError", "文本末尾的反斜杠后面没有字符"));
    }
    if 有词 {
        结果.push(当前);
    }
    Ok(结果)
}

/// 判断一个词是否可以直接拼进命令行（不需要加引号）。
fn 是安全词(词: &str) -> bool {
    !词.is_empty()
        && 词
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-+=/:,.@%^".contains(c))
}

pub(crate) fn 词法_分割(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    let 词 = 切(&文本)?;
    Ok(值::列表(Rc::new(RefCell::new(
        词.into_iter().map(|s| 文本值(&s)).collect(),
    ))))
}

pub(crate) fn 词法_引号(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    if 是安全词(&文本) {
        return Ok(文本值(&文本));
    }
    // 单引号里唯一的特殊字符就是单引号本身：闭合、转义、再打开。
    let 内 = 文本.replace('\'', "'\\''");
    Ok(文本值(&format!("'{内}'")))
}

pub(crate) fn 词法_拼接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = match 实参.first() {
        Some(值::列表(l)) => l.borrow().clone(),
        Some(值::文本(_)) => vec![实参[0].clone()],
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("拼接() 需要词列表，而得到「{}」", 其他.类型名()),
            ))
        }
        None => return Err(运行时错误::新建("TypeError", "拼接() 至少要给一个词列表")),
    };
    let mut 段 = Vec::new();
    for 项 in 列表 {
        let 文本 = match &项 {
            值::文本(t) => t.to_string(),
            其他 => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("拼接() 的每个词都得是文本，而得到「{}」", 其他.类型名()),
                ))
            }
        };
        if 是安全词(&文本) {
            段.push(文本);
        } else {
            段.push(format!("'{}'", 文本.replace('\'', "'\\''")));
        }
    }
    Ok(文本值(&段.join(" ")))
}

pub(crate) fn 建词法() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("分割", "split", 词法_分割)
        .函数("引号", "quote", 词法_引号)
        .函数("拼接", "join", 词法_拼接);
    b.完成("词法")
}
