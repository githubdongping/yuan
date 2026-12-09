// -- 通配符（glob，支持多级目录与 `**`） ----------------------------------

/// 把 `*`、`?`、`[...]` 转成正则（只做基础通配）。
use super::*;

pub(crate) fn 通配符_模式正则(模式值: &str) -> String {
    let mut 输出 = String::new();
    let chars: Vec<char> = 模式值.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '*' => {
                输出.push_str(".*");
                i += 1;
            }
            '?' => {
                输出.push('.');
                i += 1;
            }
            '[' => {
                // 找匹配的 ']'
                let mut j = i + 1;
                let mut 负值 = false;
                if j < chars.len() && (chars[j] == '!' || chars[j] == '^') {
                    负值 = true;
                    j += 1;
                }
                let 起点 = j;
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j >= chars.len() {
                    // 没有闭合的 ']'，当成普通字符。
                    输出.push_str("\\[");
                    i += 1;
                    continue;
                }
                let 主体: String = chars[起点..j].iter().collect();
                输出.push('[');
                if 负值 {
                    输出.push('^');
                }
                输出.push_str(&主体);
                输出.push(']');
                i = j + 1;
            }
            _ => {
                输出.push_str(&正则_字符转义(c));
                i += 1;
            }
        }
    }
    输出
}

/// 正则里要转义的字符。
pub(crate) fn 正则_字符转义(c: char) -> String {
    if "\\.+*?()|[]{}^$#&-~".contains(c) {
        format!("\\{}", c)
    } else {
        c.to_string()
    }
}

/// 通配符匹配（`fnmatch`）。
pub(crate) fn 通配符_是否匹配(模式值: &str, 名称: &str) -> bool {
    let 正则值来源 = format!("^{}$", 通配符_模式正则(模式值));
    match 正则_编译(&正则值来源) {
        Ok(节点) => {
            let chars: Vec<char> = 名称.chars().collect();
            正则_查找(&节点, &chars, 0).is_some()
        }
        Err(_) => 模式值 == 名称,
    }
}

/// 这一小段里有没有通配符（`*`、`?`、`[`）。
fn 段有通配(段: &str) -> bool {
    段.contains('*') || 段.contains('?') || 段.contains('[')
}

/// 把模式拆成「根前缀 + 各段」。Windows 盘符（`D:\`）与开头的分隔符都算根前缀。
pub(crate) fn 拆段(模式值: &str) -> (String, Vec<String>) {
    let mut 根 = String::new();
    let mut 余下 = 模式值;
    let chars: Vec<char> = 模式值.chars().collect();
    if chars.len() >= 3 && chars[1] == ':' && (chars[2] == '/' || chars[2] == '\\') {
        let 驱动: String = chars[..2].iter().collect();
        根 = format!("{}/", 驱动);
        let 起步: usize = chars[..3].iter().map(|c| c.len_utf8()).sum();
        余下 = &模式值[起步..];
    } else if 模式值.starts_with('/') || 模式值.starts_with('\\') {
        根 = "/".to_string();
        余下 = &模式值[1..];
    }
    let 段: Vec<String> = 余下
        .split(['/', '\\'])
        .filter(|x| !x.is_empty() && *x != ".")
        .map(|x| x.to_string())
        .collect();
    (根, 段)
}

/// 拼一个显示用路径：根前缀 + 各段用 `/` 连接。
fn 拼路径(根: &str, 段: &[String]) -> String {
    let mut 输出 = String::from(根);
    for (序号, 段值) in 段.iter().enumerate() {
        if 序号 > 0 {
            输出.push('/');
        }
        输出.push_str(段值);
    }
    输出
}

/// 读一个目录下的条目（读不到就当空）。
fn 读目录(路径: &std::path::Path) -> Vec<(String, std::path::PathBuf, bool)> {
    let mut 结果 = Vec::new();
    if let Ok(entries) = std::fs::read_dir(路径) {
        for 条目 in entries.flatten() {
            let 名称 = 条目.file_name().to_string_lossy().to_string();
            let 路径值 = 条目.path();
            let 是目录 = 路径值.is_dir();
            结果.push((名称, 路径值, 是目录));
        }
    }
    结果.sort_by(|甲, 乙| 甲.0.cmp(&乙.0));
    结果
}

/// 递归匹配：这是 `通配` 的核心。
fn 走(
    文件系统路径: &std::path::Path,
    显示前缀: &str,
    段: &[String],
    输出: &mut Vec<String>,
    深度: usize,
) {
    if 深度 > 64 {
        return;
    }
    if 段.is_empty() {
        输出.push(显示前缀.to_string());
        return;
    }
    let 首 = &段[0];
    let 其余 = &段[1..];
    if 首 == "**" {
        // `**` 的两种形态：结尾的 `**` 匹配「本层及以下所有条目」；
        // 中间的 `**` 匹配「零层或多层目录」。
        if 段.len() == 1 {
            for (名称, 路径值, _) in 读目录(文件系统路径) {
                let 显示 = if 显示前缀.is_empty() {
                    名称.clone()
                } else {
                    format!("{}/{}", 显示前缀, 名称)
                };
                输出.push(显示.clone());
                if 路径值.is_dir() {
                    走(&路径值, &显示, 段, 输出, 深度 + 1);
                }
            }
            return;
        }
        // 零层：直接拿下一段去匹配本层条目
        走(文件系统路径, 显示前缀, 其余, 输出, 深度 + 1);
        // 一层或更多：钻进每个子目录
        for (名称, 路径值, 是目录) in 读目录(文件系统路径) {
            if !是目录 {
                continue;
            }
            let 显示 = if 显示前缀.is_empty() {
                名称.clone()
            } else {
                format!("{}/{}", 显示前缀, 名称)
            };
            走(&路径值, &显示, 段, 输出, 深度 + 1);
        }
        return;
    }
    if 段有通配(首) {
        for (名称, 路径值, _) in 读目录(文件系统路径) {
            if !通配符_是否匹配(首, &名称) {
                continue;
            }
            let 显示 = if 显示前缀.is_empty() {
                名称.clone()
            } else {
                format!("{}/{}", 显示前缀, 名称)
            };
            走(&路径值, &显示, 其余, 输出, 深度 + 1);
        }
        return;
    }
    // 字面量段：直接往下走，不做目录列举
    let 新路径 = 文件系统路径.join(首);
    let 新显示 = if 显示前缀.is_empty() {
        首.to_string()
    } else {
        format!("{}/{}", 显示前缀, 首)
    };
    走(&新路径, &新显示, 其余, 输出, 深度 + 1);
}

/// 按模式找文件（`glob`）。支持 `*`、`?`、`[...]`，以及 `**`（任意层目录）。
pub(crate) fn 通配符_匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let (根, 段) = 拆段(&模式值);
    let 起点 = if 根.is_empty() {
        std::path::PathBuf::from(".")
    } else {
        std::path::PathBuf::from(&根)
    };
    let mut 输出: Vec<String> = Vec::new();
    走(&起点, "", &段, &mut 输出, 0);
    输出.sort();
    输出.dedup();
    let _ = 拼路径;
    Ok(序列迭代(输出.into_iter().map(文本值).collect()))
}

/// 通配符匹配（`fnmatch`）。
pub(crate) fn 通配符_文件名匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let 名称 = 字符串(&实参, 1)?;
    Ok(值::布尔(通配符_是否匹配(&模式值, &名称)))
}

/// `fnmatch.filter`：用模式批量过滤一批名字。
pub(crate) fn 通配符_过滤(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 1)?;
    let 项目: Vec<值> = match 实参.get(0) {
        Some(值::列表(x)) => x.borrow().clone(),
        Some(值::元组(x)) => x.as_ref().clone(),
        Some(值::集合(x)) => x.borrow().条目.clone(),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "filter() 的第一个参数得是列表、元组或集合",
            ))
        }
    };
    let mut 输出: Vec<值> = Vec::new();
    for 项 in 项目 {
        if let 值::文本(t) = &项 {
            if 通配符_是否匹配(&模式值, t) {
                输出.push(项.clone());
            }
        }
    }
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
}

/// `glob.escape`：把模式里的 `*`、`?`、`[` 转义成字面量。
pub(crate) fn 通配符_转义(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let mut 输出 = String::new();
    for c in 模式值.chars() {
        match c {
            '*' | '?' | '[' => {
                输出.push('[');
                输出.push(c);
                输出.push(']');
            }
            _ => 输出.push(c),
        }
    }
    Ok(文本值(&输出))
}

/// 递归通配（等价于 `通配("**/<模式>")`，返回相对当前目录的路径）。
pub(crate) fn 通配符_递归匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let 全模式 = format!("**/{}", 模式值);
    let (根, 段) = 拆段(&全模式);
    let 起点 = if 根.is_empty() {
        std::path::PathBuf::from(".")
    } else {
        std::path::PathBuf::from(&根)
    };
    let mut 输出: Vec<String> = Vec::new();
    走(&起点, "", &段, &mut 输出, 0);
    输出.sort();
    输出.dedup();
    Ok(序列迭代(输出.into_iter().map(文本值).collect()))
}

pub(crate) fn 建通配符() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("通配", "glob", 通配符_匹配)
        .函数("递归通配", "rglob", 通配符_递归匹配)
        .函数("匹配", "fnmatch", 通配符_文件名匹配)
        .函数("过滤", "filter", 通配符_过滤)
        .函数("转义", "escape", 通配符_转义);
    b.完成("通配符")
}
