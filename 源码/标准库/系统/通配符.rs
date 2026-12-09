// -- 通配符（glob 轻量） -------------------------------------------------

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

/// 在目录里按通配符找文件（`glob`）。
pub(crate) fn 通配符_匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    // 拆成「目录部分」和「文件名模式」。
    let p = std::path::Path::new(&模式值);
    let 目录 = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
    let 名称模式值 = p
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| "*".to_string());
    let mut 输出: Vec<String> = Vec::new();
    if 目录.as_os_str().is_empty() {
        if let Ok(entries) = std::fs::read_dir(".") {
            for 条目 in entries.flatten() {
                let 名称 = 条目.file_name().to_string_lossy().to_string();
                if 通配符_是否匹配(&名称模式值, &名称) {
                    输出.push(名称);
                }
            }
        }
    } else if let Ok(entries) = std::fs::read_dir(&目录) {
        for 条目 in entries.flatten() {
            let 名称 = 条目.file_name().to_string_lossy().to_string();
            if 通配符_是否匹配(&名称模式值, &名称) {
                输出.push(目录.join(&名称).to_string_lossy().into_owned());
            }
        }
    }
    输出.sort();
    Ok(序列迭代(输出.into_iter().map(文本值).collect()))
}

/// 通配符匹配（`fnmatch`）。
pub(crate) fn 通配符_文件名匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let 名称 = 字符串(&实参, 1)?;
    Ok(值::布尔(通配符_是否匹配(&模式值, &名称)))
}

/// 递归通配（`glob` 的 `**` 简版：目录部分逐层展开）。
pub(crate) fn 通配符_递归匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 模式值 = 字符串(&实参, 0)?;
    let mut 输出: Vec<String> = Vec::new();
    通配符_递归遍历(std::path::Path::new("."), &模式值, &mut 输出);
    输出.sort();
    Ok(序列迭代(输出.into_iter().map(文本值).collect()))
}

/// 递归通配的内部实现。
pub(crate) fn 通配符_递归遍历(目录: &std::path::Path, 模式值: &str, 输出: &mut Vec<String>) {
    let entries = match std::fs::read_dir(目录) {
        Ok(x) => x,
        Err(_) => return,
    };
    for 条目 in entries.flatten() {
        let path = 条目.path();
        let 名称 = 条目.file_name().to_string_lossy().to_string();
        if 通配符_是否匹配(模式值, &名称) {
            输出.push(path.to_string_lossy().into_owned());
        }
        if path.is_dir() {
            通配符_递归遍历(&path, 模式值, 输出);
        }
    }
}

pub(crate) fn 建通配符() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("通配", "glob", 通配符_匹配)
        .函数("递归通配", "rglob", 通配符_递归匹配)
        .函数("匹配", "fnmatch", 通配符_文件名匹配);
    b.完成("通配符")
}
