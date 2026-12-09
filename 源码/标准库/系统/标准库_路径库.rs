// -- 路径库（pathlib 轻量） ----------------------------------------------

/// `路径库` 的文本参数。
use super::*;
pub(crate) fn 路径库_转文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        _ => Err(文本错误("路径库的参数必须是文本")),
    }
}

pub(crate) fn 路径库_当前目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    match std::env::current_dir() {
        Ok(d) => Ok(文本值(d.to_string_lossy().to_string())),
        Err(e) => Err(运行时错误::新建("OSError", format!("取当前目录失败：{}", e))),
    }
}

pub(crate) fn 路径库_主目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    match std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        Ok(h) => Ok(文本值(h)),
        Err(_) => Err(运行时错误::新建("OSError", "找不到家目录".to_string())),
    }
}

pub(crate) fn 路径库_拼接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 缓冲 = std::path::PathBuf::new();
    for a in &实参 {
        缓冲.push(路径库_转文本(a)?);
    }
    Ok(文本值(缓冲.to_string_lossy().to_string()))
}

pub(crate) fn 路径库_名字(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 名称 = std::path::Path::new(&s)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| s.clone());
    Ok(文本值(名称))
}

pub(crate) fn 路径库_父目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 父 = std::path::Path::new(&s)
        .parent()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(文本值(父))
}

pub(crate) fn 路径库_后缀(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 扩展值 = std::path::Path::new(&s)
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    Ok(文本值(扩展值))
}

pub(crate) fn 路径库_存在(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&s).exists()))
}

pub(crate) fn 路径库_是文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&s).is_file()))
}

pub(crate) fn 路径库_是目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&s).is_dir()))
}

pub(crate) fn 建路径库() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("当前目录", "cwd", 路径库_当前目录)
        .函数("家目录", "home", 路径库_主目录)
        .函数("连接", "join", 路径库_拼接)
        .函数("名字", "名称", 路径库_名字)
        .函数("父目录", "父", 路径库_父目录)
        .函数("后缀", "suffix", 路径库_后缀)
        .函数("是否存在", "exists", 路径库_存在)
        .函数("是文件", "is_file", 路径库_是文件)
        .函数("是目录", "is_dir", 路径库_是目录);
    b.完成("路径库")
}
