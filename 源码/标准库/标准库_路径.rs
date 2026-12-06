use super::*;
pub(crate) fn 文件_读取字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 数据 = std::fs::read(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(值::字节串(std::rc::Rc::new(数据)))
}

pub(crate) fn 文件_写入字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 数据 = match 取实参(&实参, 1)? {
        值::字节串(b) => (*b).clone(),
        值::字节数组(b) => b.borrow().clone(),
        值::文本(s) => s.as_bytes().to_vec(),
        _ => return Err(运行时错误::新建("TypeError", "写入字节 需要一个字节串或字节数组")),
    };
    std::fs::write(&p, &数据).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 路径_绝对路径(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let abs = std::path::Path::new(&p);
    let 输出 = if abs.is_absolute() {
        abs.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(abs))
            .unwrap_or_else(|_| abs.to_path_buf())
    };
    Ok(文本值(输出.to_string_lossy().into_owned()))
}

// -- 路径 ---------------------------------------------------------------

pub(crate) fn 路径_拼接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 缓冲 = std::path::PathBuf::new();
    for i in 0..实参.len() {
        缓冲.push(字符串(&实参, i)?);
    }
    Ok(文本值(缓冲.to_string_lossy().into_owned()))
}

pub(crate) fn 路径_目录名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 输出 = std::path::Path::new(&p)
        .parent()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(文本值(输出))
}

pub(crate) fn 路径_基名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 输出 = std::path::Path::new(&p)
        .file_name()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(文本值(输出))
}

pub(crate) fn 路径_主名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 输出 = std::path::Path::new(&p)
        .file_stem()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(文本值(输出))
}

pub(crate) fn 路径_后缀(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 输出 = std::path::Path::new(&p)
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    Ok(文本值(输出))
}

pub(crate) fn 路径_规范绝对路径(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    match std::path::absolute(std::path::Path::new(&p)) {
        Ok(x) => Ok(文本值(x.to_string_lossy().into_owned())),
        Err(e) => Err(运行时错误::新建("OSError", format!("无法取绝对路径：{}", e.kind()))),
    }
}

pub(crate) fn 路径_是否绝对(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).is_absolute()))
}

pub(crate) fn 路径_规范化(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 分隔符 = std::path::MAIN_SEPARATOR;
    // 词法规范化：去空段与 "."，遇到 ".." 回退一段（不越过根）。
    let mut 片段: Vec<String> = Vec::new();
    let mut 绝对值 = false;
    let mut 前缀 = String::new();
    let bytes: Vec<char> = p.chars().collect();
    // Windows 盘符前缀，例如 C:
    if bytes.len() >= 2 && bytes[1] == ':' && bytes[0].is_ascii_alphabetic() {
        前缀 = format!("{}:", bytes[0]);
    }
    let 其余: String = if 前缀.is_empty() {
        p.clone()
    } else {
        bytes[2..].iter().collect()
    };
    let mut 迭代项 = 其余.chars().peekable();
    if let Some(c) = 迭代项.peek() {
        if *c == '/' || *c == 分隔符 {
            绝对值 = true;
        }
    }
    for 片段值 in 其余.split(|c| c == '/' || c == 分隔符) {
        match 片段值 {
            "" | "." => continue,
            ".." => {
                if !片段.is_empty() {
                    片段.pop();
                }
            }
            x => 片段.push(x.to_string()),
        }
    }
    let mut 输出 = 前缀;
    if 绝对值 {
        输出.push(分隔符);
    }
    输出.push_str(&片段.join(&分隔符.to_string()));
    if 输出.is_empty() {
        输出.push('.');
    }
    Ok(文本值(输出))
}

pub(crate) fn 建路径() -> 值 {
    let mut b = 模块构建器::新建();
    b.值("分隔符", "sep", 文本值(std::path::MAIN_SEPARATOR.to_string()))
        .函数("拼接", "join", 路径_拼接)
        .函数("目录名", "dirname", 路径_目录名)
        .函数("基名", "basename", 路径_基名)
        .函数("主名", "stem", 路径_主名)
        .函数("扩展名", "suffix", 路径_后缀)
        .函数("绝对路径", "abspath", 路径_规范绝对路径)
        .函数("是绝对", "isabs", 路径_是否绝对)
        .函数("绝对路径", "abspath", 路径_绝对路径)
        .函数("规范化", "normpath", 路径_规范化);
    b.完成("路径")
}
