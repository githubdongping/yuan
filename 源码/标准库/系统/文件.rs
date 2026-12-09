// -- 文件 ---------------------------------------------------------------

/// 读文本文件。UTF-8 BOM 会被自动去掉（Windows 记事本写的文件带 BOM）。
use super::*;
pub fn 读文本文件(path: &str) -> Result<String, 运行时错误> {
    let 数据 = std::fs::read(path).map_err(|e| {
        运行时错误::新建(
            "FileNotFoundError",
            format!("无法打开文件 “{}”：{}", path, e.kind()),
        )
    })?;
    let 文本错误 = String::from_utf8_lossy(&数据).into_owned();
    Ok(文本错误.strip_prefix('\u{feff}').unwrap_or(&文本错误).to_string())
}

pub(crate) fn 文件_读文件(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let path = 字符串(&实参, 0)?;
    let 是真 = |v: &值| match v {
        值::布尔(b) => *b,
        值::整数(i) => *i != 0,
        _ => false,
    };
    let 二进制 = 实参.get(1).map(是真).unwrap_or(false)
        || 虚拟机
            .线程
            .待定关键字
            .iter()
            .any(|(名, 值)| (名 == "二进制" || 名 == "binary") && 是真(值));
    if 二进制 {
        let 数据 = std::fs::read(&path).map_err(|e| {
            运行时错误::新建(
                "OSError",
                format!("无法打开文件 “{}”：{}", path, e.kind()),
            )
        })?;
        Ok(值::字节串(std::rc::Rc::new(数据)))
    } else {
        Ok(文本值(读文本文件(&path)?))
    }
}

pub(crate) fn 文件_写文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let path = 字符串(&实参, 0)?;
    let 数据 = 文件数据(&实参, 1)?;
    std::fs::write(&path, 数据).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件_追加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    use std::io::Write;
    let path = 字符串(&实参, 0)?;
    let 数据 = 文件数据(&实参, 1)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| {
            运行时错误::新建("OSError", format!("无法打开文件 “{}”：{}", path, e.kind()))
        })?;
    f.write_all(&数据).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件数据(实参: &[值], i: usize) -> Result<Vec<u8>, 运行时错误> {
    match 取实参(实参, i)? {
        值::文本(s) => Ok(s.as_bytes().to_vec()),
        值::字节串(b) => Ok(b.as_ref().clone()),
        其他 => Err(文本错误(format!(
            "第 {} 个参数必须是文本或字节串，却得到 {}",
            i + 1,
            其他.类型名()
        ))),
    }
}

pub(crate) fn 文件_存在(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).exists()))
}

pub(crate) fn 文件_复制(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let from = 字符串(&实参, 0)?;
    let 终点 = 字符串(&实参, 1)?;
    std::fs::copy(&from, &终点).map_err(|e| {
        运行时错误::新建("OSError", format!("无法复制文件 “{}”：{}", from, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件_重命名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let from = 字符串(&实参, 0)?;
    let 终点 = 字符串(&实参, 1)?;
    std::fs::rename(&from, &终点).map_err(|e| {
        运行时错误::新建("OSError", format!("无法重命名文件 “{}”：{}", from, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件_是文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).is_file()))
}

pub(crate) fn 文件_是目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).is_dir()))
}

pub(crate) fn 文件_列目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 读取值 = std::fs::read_dir(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法列出目录 “{}”：{}", p, e.kind()))
    })?;
    let mut 项目 = Vec::new();
    for 条目 in 读取值.flatten() {
        项目.push(文本值(条目.file_name().to_string_lossy().into_owned()));
    }
    Ok(列表值(项目))
}

pub(crate) fn 文件_删除(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    std::fs::remove_file(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法删除文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件_建目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    std::fs::create_dir_all(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法创建目录 “{}”：{}", p, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 文件_当前目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    match std::env::current_dir() {
        Ok(p) => Ok(文本值(p.to_string_lossy().into_owned())),
        Err(e) => Err(运行时错误::新建("OSError", format!("无法读取当前目录：{}", e.kind()))),
    }
}

pub(crate) fn 文件_文件大小(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 中间值 = std::fs::metadata(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件信息 “{}”：{}", p, e.kind()))
    })?;
    Ok(值::整数(中间值.len() as i64))
}

pub(crate) fn 文件_按行拆分(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 文本错误 = 读文本文件(&p)?;
    let 项目: Vec<值> = 文本错误
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .filter(|l| !(l.is_empty() && 文本错误.ends_with('\n')))
        .map(文本值)
        .collect();
    Ok(列表值(项目))
}

pub(crate) fn 文件_删目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let path = 字符串(&实参, 0)?;
    match std::fs::remove_dir_all(&path) {
        Ok(()) => Ok(值::空),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(值::空),
        Err(e) => Err(运行时错误::新建(
            "OSError",
            format!("无法删除目录 “{}”：{}", path, e.kind()),
        )),
    }
}

pub(crate) fn 文件_遍历(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 根 = 字符串(&实参, 0)?;
    fn 收集遍历(基准: &std::path::Path, 目录: &std::path::Path, 输出: &mut Vec<String>) {
        let mut entries: Vec<std::path::PathBuf> = match std::fs::read_dir(目录) {
            Ok(读取值) => 读取值.filter_map(|e| e.ok()).map(|e| e.path()).collect(),
            Err(_) => return,
        };
        entries.sort();
        for p in entries {
            if p.is_dir() {
                收集遍历(基准, &p, 输出);
            } else if let Ok(相对值) = p.strip_prefix(基准) {
                输出.push(相对值.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut 输出 = Vec::new();
    收集遍历(
        std::path::Path::new(&根),
        std::path::Path::new(&根),
        &mut 输出,
    );
    Ok(列表值(输出.into_iter().map(文本值).collect()))
}

pub(crate) fn 建文件() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("读文件", "read", 文件_读文件)
        .函数("写文件", "write", 文件_写文件)
        .函数("追加文件", "append", 文件_追加)
        .函数("存在", "exists", 文件_存在)
        .函数("是文件", "isfile", 文件_是文件)
        .函数("是目录", "isdir", 文件_是目录)
        .函数("列表目录", "listdir", 文件_列目录)
        .函数("删除", "remove", 文件_删除)
        .函数("建目录", "mkdir", 文件_建目录)
        .函数("当前目录", "getcwd", 文件_当前目录)
        .函数("文件大小", "size", 文件_文件大小)
        .函数("按行读", "readlines", 文件_按行拆分)
        .函数("复制", "copy", 文件_复制)
        .函数("重命名", "rename", 文件_重命名)
        .函数("删除目录", "rmdir", 文件_删目录)
        .函数("遍历", "遍历", 文件_遍历)
        .函数("读取字节", "read_bytes", 文件_读取字节)
        .函数("打开", "open", crate::标准库::文件句柄::文件_打开)
        .函数("写入字节", "write_bytes", 文件_写入字节);
    b.完成("文件")
}
