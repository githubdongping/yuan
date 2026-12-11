/// 日志配置：设定级别（CPython 的 `basicConfig(level=…)`）。
/// 参数可以是级别文本（`"信息"` / `"INFO"`），也可以是数字（20）。
use super::*;
pub(crate) fn 日志_基础配置(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 级别 = match 实参.first() {
        None => 30,
        Some(值::整数(n)) => {
            if !(0..=100).contains(n) {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("未知的日志级别：{}", n),
                ));
            }
            *n
        }
        Some(_) => {
            let 名 = 字符串(&实参, 0)?;
            match 级别数(&名) {
                Some(n) => n,
                None => {
                    return Err(运行时错误::新建(
                        "ValueError",
                        format!("未知的日志级别：{}", 名),
                    ))
                }
            }
        }
    };
    日志等级.with(|l| *l.borrow_mut() = 级别);
    if let Some(值::文本(路径)) = 实参.get(1) {
        let 路径 = 路径.to_string();
        if 路径.is_empty() {
            日志文件.with(|f| *f.borrow_mut() = None);
        } else {
            日志文件.with(|f| *f.borrow_mut() = Some(路径));
        }
    }
    Ok(值::空)
}

/// 级别名（中文或 CPython 英文名）转数字；认不出返回 `None`。
fn 级别数(名: &str) -> Option<i64> {
    match 名.trim() {
        "调试" | "DEBUG" | "debug" | "Debug" => Some(10),
        "信息" | "INFO" | "info" | "Info" => Some(20),
        "警告" | "WARNING" | "warning" | "Warning" | "WARN" => Some(30),
        "错误" | "ERROR" | "error" | "Error" => Some(40),
        "严重" | "CRITICAL" | "critical" | "FATAL" => Some(50),
        _ => None,
    }
}

/// 级别值转名字。
pub(crate) fn 日志_级别名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    let 名称 = match n {
        10 => "调试",
        20 => "信息",
        30 => "警告",
        40 => "错误",
        50 => "严重",
        _ => "级别",
    };
    Ok(文本值(名称))
}

/// 当前日志级别（数字）。
pub(crate) fn 日志_级别() -> i64 {
    日志等级.with(|l| *l.borrow())
}

/// 写一条日志记录。
/// 低于当前配置级别就**直接丢弃**（返回 `空值`，与 CPython 的 `logger.info()` 一致），
/// 否则打印并把整行存进记录列表，返回这一行文本。
pub(crate) fn 日志_输出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 通过「记录器.记录(…)」调用时，第一个实参是记录器自身，要去掉。
    let 实参: &[值] = if matches!(实参.first(), Some(值::实例(_))) {
        &实参[1..]
    } else {
        &实参[..]
    };
    let 层级值 = if 实参.is_empty() {
        "信息".to_string()
    } else {
        字符串(实参, 0)?
    };
    let 本条级别 = match 级别数(&层级值) {
        Some(n) => n,
        None => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("未知的日志级别：{}", 层级值),
            ))
        }
    };
    if 本条级别 < 日志_级别() {
        return Ok(值::空);
    }
    // 消息用「转文本」语义：文本原样，其它走 repr（CPython 的 %s 也是这样）。
    let 消息 = if 实参.len() > 1 {
        let v = 取实参(实参, 1)?;
        match &v {
            值::文本(s) => s.to_string(),
            _ => 虚拟机.表示(&v)?,
        }
    } else {
        String::new()
    };
    let 行 = format!("{}:{}", 层级值, 消息);
    日志_追加(文本值(行.clone()));
    let 目标 = 日志文件.with(|f| f.borrow().clone());
    match 目标 {
        Some(路径) => {
            use std::io::Write as _;
            let 结果 = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&路径);
            match 结果 {
                Ok(mut 文件) => {
                    if 文件.write_all(行.as_bytes()).is_err()
                        || 文件.write_all(b"\n").is_err()
                    {
                        return Err(运行时错误::新建(
                            "OSError",
                            format!("写日志失败：{路径}"),
                        ));
                    }
                }
                Err(e) => {
                    return Err(运行时错误::新建(
                        "OSError",
                        format!("打不开日志文件 {路径}：{e}"),
                    ));
                }
            }
        }
        None => println!("{}", 行),
    }
    Ok(文本值(行))
}

thread_local! {
    static 日志记录: RefCell<Vec<值>> = RefCell::new(Vec::new());
    static 日志等级: RefCell<i64> = RefCell::new(30);
    /// 设了就写这个文件（追加），没设就打印到标准输出。
    static 日志文件: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// 模块级便捷入口的公共实现：把级别名放到实参最前面再走 `日志_输出`。
fn 按级别(
    虚拟机: &mut 虚拟机,
    级别: &str,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    // 通过「记录器.信息(…)」调用时第一个实参是记录器自身，先去掉。
    let 有效: &[值] = if matches!(实参.first(), Some(值::实例(_))) {
        &实参[1..]
    } else {
        &实参[..]
    };
    let mut 全部: Vec<值> = Vec::with_capacity(有效.len() + 1);
    全部.push(文本值(级别));
    全部.extend(有效.iter().cloned());
    日志_输出(虚拟机, 全部)
}

pub(crate) fn 日志_调试(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    按级别(虚拟机, "调试", 实参)
}
pub(crate) fn 日志_信息(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    按级别(虚拟机, "信息", 实参)
}
pub(crate) fn 日志_警告(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    按级别(虚拟机, "警告", 实参)
}
pub(crate) fn 日志_错误(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    按级别(虚拟机, "错误", 实参)
}
pub(crate) fn 日志_严重(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    按级别(虚拟机, "严重", 实参)
}

/// 日志记录列表（返回克隆，避免借用跨越作用域）。
pub(crate) fn 日志_记录快照() -> Vec<值> {
    日志记录.with(|r| r.borrow().clone())
}

/// 追加一条日志记录。
pub(crate) fn 日志_追加(行: 值) {
    日志记录.with(|r| r.borrow_mut().push(行));
}

// -- 命令行参数（argparse 的轻量子集） ----------------------------------

/// 参数解析器：构造时给出「位置参数名」与「选项名」。
pub(crate) fn 命令行解析_构造(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 程序值 = 字符串(&实参, 0)?;
    let mut 仅位置实参集: Vec<值> = Vec::new();
    let mut 选项集: Vec<值> = Vec::new();
    for a in 实参.iter().skip(1) {
        match a {
            值::文本(s) => {
                let t = s.to_string();
                if let Some(stripped) = t.strip_prefix("--") {
                    选项集.push(文本值(stripped.to_string()));
                } else if t.starts_with('-') {
                    选项集.push(文本值(t.trim_start_matches('-').to_string()));
                } else if t.starts_with('@') {
                    // `@名字` 表示这是一个选项（其余都是位置参数）。
                    选项集.push(文本值(t[1..].to_string()));
                } else {
                    仅位置实参集.push(文本值(t));
                }
            }
            其他 => {
                return Err(文本错误(format!(
                    "参数解析器 只接受文本，却得到 {}",
                    其他.类型名()
                )))
            }
        }
    }
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("程序名"), 文本值(程序值));
    d.插入(文本值("位置参数"), 值::新建列表(仅位置实参集));
    d.插入(文本值("选项"), 值::新建列表(选项集));
    d.插入(
        文本值("参数表"),
        值::新建字典(crate::值模块::字典::新建()),
    );
    let _ = 虚拟机;
    Ok(值::新建字典(d))
}

/// 解析命令行参数：返回字典（位置参数按声明顺序，选项用长名）。
pub(crate) fn 命令行解析_已知参数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 说明 = 取实参(&实参, 0)?;
    let 参数集: Vec<值> = if 实参.len() > 1 {
        match &实参[1] {
            值::列表(l) => l.borrow().clone(),
            其他 => vec![其他.clone()],
        }
    } else {
        std::env::args().skip(1).map(文本值).collect()
    };
    let _d = crate::值模块::字典::新建();
    let mut 仅位置实参集: Vec<值> = Vec::new();
    let mut 选项集: Vec<值> = Vec::new();
    if let 值::字典(specd) = &说明 {
        let 标准差值 = specd.borrow();
        if let Some(值::列表(pl)) = 标准差值.取(&文本值("位置参数")) {
            for p in pl.borrow().iter() {
                仅位置实参集.push(p.clone());
            }
        }
        if let Some(值::列表(ol)) = 标准差值.取(&文本值("选项")) {
            for o in ol.borrow().iter() {
                选项集.push(o.clone());
            }
        }
    }
    let mut 其余: Vec<值> = Vec::new();
    let mut i = 0usize;
    let mut 已见: Vec<(String, 值)> = Vec::new();
    while i < 参数集.len() {
        let a = &参数集[i];
        let 名称 = match a.as_str() {
            Some(s) => s.to_string(),
            None => {
                其余.push(a.clone());
                i += 1;
                continue;
            }
        };
        // 已声明的选项名（可能有 `--` 前缀），用来区分「选项」和「多余参数」。
        let 已知集: Vec<String> = 选项集
            .iter()
            .map(|o| {
                let t = o.as_str().unwrap_or("").to_string();
                t.trim_start_matches("--").to_string()
            })
            .collect();
        if let Some(stripped) = 名称.strip_prefix("--") {
            let 键值 = stripped.to_string();
            // `--名=值` 形式
            if let Some((k, v)) = 键值.split_once('=') {
                已见.push((k.to_string(), 文本值(v.to_string())));
                i += 1;
                continue;
            }
            // 下一个如果是 `--x` 以外的文本，就当作它的值
            let mut 已消耗 = false;
            if i + 1 < 参数集.len() {
                let 下一项值 = 参数集[i + 1].as_str().unwrap_or("");
                if !下一项值.starts_with('-') {
                    已见.push((键值.clone(), 文本值(下一项值.to_string())));
                    i += 2;
                    已消耗 = true;
                }
            }
            if !已消耗 {
                已见.push((键值, 值::布尔(true)));
                i += 1;
            }
        } else if let Some((k, v)) = 名称.split_once('=') {
            // 已声明的选项写成 `名字=值`（未声明的当作多余参数）。
            if 已知集.iter().any(|x| x == k) {
                已见.push((k.to_string(), 文本值(v.to_string())));
                i += 1;
                continue;
            }
            其余.push(a.clone());
            i += 1;
        } else if 名称.starts_with('-') && 名称.len() > 1 {
            let 键值 = 名称.trim_start_matches('-').to_string();
            let mut 已消耗 = false;
            if i + 1 < 参数集.len() {
                let 下一项值 = 参数集[i + 1].as_str().unwrap_or("");
                if !下一项值.starts_with('-') {
                    已见.push((键值.clone(), 文本值(下一项值.to_string())));
                    i += 2;
                    已消耗 = true;
                }
            }
            if !已消耗 {
                已见.push((键值, 值::布尔(true)));
                i += 1;
            }
        } else if !已知集.is_empty() && 已知集.contains(&名称) {
            // 已声明的选项（不带 `--` 的写法）。
            let mut 已消耗 = false;
            if i + 1 < 参数集.len() {
                let 下一项值 = 参数集[i + 1].as_str().unwrap_or("");
                if !下一项值.starts_with('-') {
                    已见.push((名称.clone(), 文本值(下一项值.to_string())));
                    i += 2;
                    已消耗 = true;
                }
            }
            if !已消耗 {
                已见.push((名称, 值::布尔(true)));
                i += 1;
            }
        } else {
            其余.push(a.clone());
            i += 1;
        }
    }
    // 位置参数按顺序填进声明的名字。
    let mut 位置映射: Vec<(String, 值)> = Vec::new();
    for (下标, p) in 仅位置实参集.iter().enumerate() {
        let 名称 = p.as_str().unwrap_or("").to_string();
        let 值项2 = 其余.get(下标).cloned().unwrap_or(值::空);
        位置映射.push((名称, 值项2));
    }
    let mut 输出 = crate::值模块::字典::新建();
    for (k, v) in 位置映射 {
        输出.插入(文本值(k), v);
    }
    for (k, v) in 已见 {
        输出.插入(文本值(k), v);
    }
    // 应用逐参数配置：缺省 → 必需 → 类型 → 选择。
    for (名, 配置) in super::命令行_参数表::参数表(&说明) {
        let 现有 = 输出.取(&文本值(名.clone())).cloned();
        let 结果 = super::命令行_参数表::应用配置(&名, 现有, &配置)?;
        if !matches!(结果, 值::空) {
            输出.插入(文本值(名), 结果);
        }
    }
    let 额外值: Vec<值> = if 其余.len() > 仅位置实参集.len() {
        其余[仅位置实参集.len()..].to_vec()
    } else {
        Vec::new()
    };
    let _ = 虚拟机;
    Ok(值::新建列表(vec![
        值::新建字典(输出),
        值::新建列表(额外值),
    ]))
}

/// 参数解析模块。
pub(crate) fn 建命令行参数() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析器", "ArgumentParser", 命令行解析_构造)
        .函数("添加参数", "add_argument", super::命令行_参数表::命令行解析_添加参数)
        .函数("解析", "parse_known_args", 命令行解析_已知参数)
        .函数("解析全部", "parse_args", 命令行解析_已知参数);
    b.完成("命令行参数")
}
