// -- 路径库（pathlib 轻量） ----------------------------------------------

/// `路径库` 的文本参数。
use super::*;
use crate::内建类型::内建类型_字节::字节_解码按名;
use crate::内建类型::内建类型_文本::文本_编码按名;
use std::path::{Component, Path, PathBuf};

pub(crate) fn 路径库_转文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        _ => Err(文本错误("路径库的参数必须是文本")),
    }
}

fn 路径(v: 值) -> Result<PathBuf, 运行时错误> {
    Ok(PathBuf::from(路径库_转文本(&v)?))
}

fn 可选文本(实参: &[值], 位置: usize) -> Result<Option<String>, 运行时错误> {
    match 实参.get(位置) {
        Some(值::文本(s)) => Ok(Some(s.to_string())),
        Some(值::空) | None => Ok(None),
        Some(其它) => Err(文本错误(format!(
            "第 {} 个参数必须是文本，却得到 {}",
            位置 + 1,
            其它.类型名()
        ))),
    }
}

fn 真假(实参: &[值], 位置: usize) -> bool {
    match 实参.get(位置) {
        Some(值::布尔(b)) => *b,
        Some(值::整数(n)) => *n != 0,
        _ => false,
    }
}

fn 系统错误(动作: &str, 路径: &Path, e: std::io::Error) -> 运行时错误 {
    运行时错误::新建(
        "OSError",
        format!("无法{} “{}”：{}", 动作, 路径.display(), e),
    )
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
    let mut 缓冲 = PathBuf::new();
    for a in &实参 {
        缓冲.push(路径库_转文本(a)?);
    }
    Ok(文本值(缓冲.to_string_lossy().to_string()))
}

pub(crate) fn 路径库_名字(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 名称 = Path::new(&s)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| s.clone());
    Ok(文本值(名称))
}

pub(crate) fn 路径库_父目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 父 = Path::new(&s)
        .parent()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(文本值(父))
}

pub(crate) fn 路径库_后缀(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    let 扩展值 = Path::new(&s)
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    Ok(文本值(扩展值))
}

pub(crate) fn 路径库_存在(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(Path::new(&s).exists()))
}

pub(crate) fn 路径库_是文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(Path::new(&s).is_file()))
}

pub(crate) fn 路径库_是目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(值::布尔(Path::new(&s).is_dir()))
}

// —— 词法归一：处理 `.` 与 `..`（不碰磁盘）——

fn 归一(路径: PathBuf) -> PathBuf {
    let mut 出: Vec<Component> = Vec::new();
    for 段 in 路径.components() {
        match 段 {
            Component::CurDir => {}
            Component::ParentDir => match 出.last() {
                Some(Component::Normal(_)) => {
                    出.pop();
                }
                Some(Component::RootDir) | Some(Component::Prefix(_)) => {}
                _ => 出.push(段),
            },
            _ => 出.push(段),
        }
    }
    let mut 结果 = PathBuf::new();
    for 段 in 出 {
        结果.push(段.as_os_str());
    }
    结果
}

pub(crate) fn 路径库_绝对(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    if let Ok(真) = std::fs::canonicalize(&原) {
        return Ok(文本值(真.to_string_lossy().to_string()));
    }
    let 基准 = if 原.is_absolute() {
        原
    } else {
        match std::env::current_dir() {
            Ok(d) => d.join(原),
            Err(e) => {
                return Err(运行时错误::新建(
                    "OSError",
                    format!("取当前目录失败：{}", e),
                ))
            }
        }
    };
    Ok(文本值(归一(基准).to_string_lossy().to_string()))
}

pub(crate) fn 路径库_相对(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 归一(路径(取实参(&实参, 0)?)?);
    let 起点 = match 可选文本(&实参, 1)? {
        Some(s) => 归一(PathBuf::from(s)),
        None => match std::env::current_dir() {
            Ok(d) => 归一(d),
            Err(e) => {
                return Err(运行时错误::新建(
                    "OSError",
                    format!("取当前目录失败：{}", e),
                ))
            }
        },
    };
    match 原.strip_prefix(&起点) {
        Ok(相对) => {
            let 文本 = 相对.to_string_lossy().to_string();
            Ok(文本值(if 文本.is_empty() {
                ".".to_string()
            } else {
                文本
            }))
        }
        Err(_) => Err(运行时错误::新建(
            "ValueError",
            format!(
                "{} 不在 {} 下面",
                原.display(),
                起点.display()
            ),
        )),
    }
}

pub(crate) fn 路径库_换名字(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let 新 = 字符串(&实参, 1)?;
    if 新.is_empty() || 新.contains('/') || 新.contains('\\') {
        return Err(运行时错误::新建(
            "ValueError",
            format!("新名字不能是空的，也不能带路径分隔符：{}", 新),
        ));
    }
    let 原文 = 原.to_string_lossy().to_string();
    match 原文.rfind(['/', '\\']) {
        Some(位) => Ok(文本值(format!("{}{}", &原文[..=位], 新))),
        None => Ok(文本值(新)),
    }
}

pub(crate) fn 路径库_换后缀(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let 新 = 字符串(&实参, 1)?;
    if !新.is_empty() && !新.starts_with('.') {
        return Err(运行时错误::新建(
            "ValueError",
            format!("后缀要么是空文本，要么以点开头：{}", 新),
        ));
    }
    let 名 = match 原.file_name() {
        Some(n) => n.to_string_lossy().to_string(),
        None => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("这个路径没有文件名，换不了后缀：{}", 原.display()),
            ))
        }
    };
    let 主干 = match 名.rfind('.') {
        Some(位) if 位 > 0 => &名[..位],
        _ => 名.as_str(),
    };
    let 原文 = 原.to_string_lossy().to_string();
    match 原文.rfind(['/', '\\']) {
        Some(位) => Ok(文本值(format!(
            "{}{}{}",
            &原文[..=位],
            主干,
            新
        ))),
        None => Ok(文本值(format!("{}{}", 主干, 新))),
    }
}

pub(crate) fn 路径库_主干(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let 名 = match 原.file_stem() {
        Some(n) => n.to_string_lossy().to_string(),
        None => String::new(),
    };
    Ok(文本值(名))
}

pub(crate) fn 路径库_后缀们(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let 名 = match 原.file_name() {
        Some(n) => n.to_string_lossy().to_string(),
        None => return Ok(列表值(Vec::new())),
    };
    let mut 结果 = Vec::new();
    // 跳过点开头的隐藏文件名（`.gitignore` 没有后缀）。
    if let Some(位) = 名.find('.') {
        if 位 > 0 {
            for 段 in 名[位 + 1..].split('.') {
                if !段.is_empty() {
                    结果.push(文本值(format!(".{}", 段)));
                }
            }
        }
    }
    Ok(列表值(结果))
}

pub(crate) fn 路径库_各段(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let mut 结果 = Vec::new();
    for 段 in 原.components() {
        let 文本 = match 段 {
            Component::Prefix(p) => p.as_os_str().to_string_lossy().to_string(),
            Component::RootDir => std::path::MAIN_SEPARATOR.to_string(),
            Component::CurDir => ".".to_string(),
            Component::ParentDir => "..".to_string(),
            Component::Normal(n) => n.to_string_lossy().to_string(),
        };
        结果.push(文本值(文本));
    }
    Ok(列表值(结果))
}

fn 按名字列(目录: &Path) -> Result<Vec<(String, PathBuf)>, 运行时错误> {
    let 读 = std::fs::read_dir(目录).map_err(|e| 系统错误("列出目录", 目录, e))?;
    let mut 结果 = Vec::new();
    for 项 in 读 {
        let 项 = 项.map_err(|e| 系统错误("列出目录", 目录, e))?;
        结果.push((项.file_name().to_string_lossy().to_string(), 项.path()));
    }
    结果.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(结果)
}

pub(crate) fn 路径库_列举(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 路径(取实参(&实参, 0)?)?;
    let 项 = 按名字列(&目录)?;
    Ok(列表值(
        项.into_iter()
            .map(|(_, 路)| 文本值(路.to_string_lossy().to_string()))
            .collect(),
    ))
}

pub(crate) fn 路径库_通配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 路径(取实参(&实参, 0)?)?;
    let 模式 = 字符串(&实参, 1)?;
    let 项 = 按名字列(&目录)?;
    Ok(列表值(
        项.into_iter()
            .filter(|(名, _)| super::通配符::通配符_是否匹配(&模式, 名))
            .map(|(_, 路)| 文本值(路.to_string_lossy().to_string()))
            .collect(),
    ))
}

pub(crate) fn 路径库_递归通配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 路径(取实参(&实参, 0)?)?;
    let 模式 = 字符串(&实参, 1)?;
    let mut 结果 = Vec::new();
    let mut 待看 = vec![目录];
    while let Some(当前) = 待看.pop() {
        let 项 = match 按名字列(&当前) {
            Ok(t) => t,
            Err(_) => continue,
        };
        for (名, 路) in 项 {
            if 路.is_dir() {
                待看.push(路.clone());
            }
            if super::通配符::通配符_是否匹配(&模式, &名) {
                结果.push(文本值(路.to_string_lossy().to_string()));
            }
        }
    }
    结果.sort_by(|a, b| 文本序(a).cmp(&文本序(b)));
    Ok(列表值(结果))
}

fn 文本序(v: &值) -> String {
    match v {
        值::文本(s) => s.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn 路径库_读文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 编码 = 可选文本(&实参, 1)?.unwrap_or_else(|| "utf-8".to_string());
    let 数据 = std::fs::read(&路).map_err(|e| 系统错误("读取", &路, e))?;
    Ok(文本值(字节_解码按名(&数据, &编码)?))
}

pub(crate) fn 路径库_写文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 内容 = 字符串(&实参, 1)?;
    let 编码 = 可选文本(&实参, 2)?.unwrap_or_else(|| "utf-8".to_string());
    let 数据 = 文本_编码按名(&内容, &编码)?;
    std::fs::write(&路, 数据).map_err(|e| 系统错误("写入", &路, e))?;
    Ok(值::整数(内容.chars().count() as i64))
}

pub(crate) fn 路径库_读字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 数据 = std::fs::read(&路).map_err(|e| 系统错误("读取", &路, e))?;
    Ok(值::字节串(Rc::new(数据)))
}

pub(crate) fn 路径库_写字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 数据 = 字节值(&取实参(&实参, 1)?)?;
    std::fs::write(&路, 数据).map_err(|e| 系统错误("写入", &路, e))?;
    Ok(值::空)
}

pub(crate) fn 路径库_建目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 递归 = 真假(&实参, 1);
    let 已存在不算错 = 真假(&实参, 2);
    if 已存在不算错 && 路.exists() {
        return Ok(值::空);
    }
    let 结果 = if 递归 {
        std::fs::create_dir_all(&路)
    } else {
        std::fs::create_dir(&路)
    };
    结果.map_err(|e| 系统错误("建目录", &路, e))?;
    Ok(值::空)
}

pub(crate) fn 路径库_建文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&路)
        .map_err(|e| 系统错误("建文件", &路, e))?;
    Ok(值::空)
}

pub(crate) fn 路径库_删除(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    std::fs::remove_file(&路).map_err(|e| 系统错误("删除", &路, e))?;
    Ok(值::空)
}

pub(crate) fn 路径库_删目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    std::fs::remove_dir(&路).map_err(|e| 系统错误("删除目录", &路, e))?;
    Ok(值::空)
}

pub(crate) fn 路径库_改名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 路径(取实参(&实参, 0)?)?;
    let 新 = 路径(取实参(&实参, 1)?)?;
    std::fs::rename(&原, &新).map_err(|e| {
        运行时错误::新建(
            "OSError",
            format!(
                "无法把 “{}” 改名为 “{}”：{}",
                原.display(),
                新.display(),
                e
            ),
        )
    })?;
    Ok(值::空)
}

pub(crate) fn 路径库_大小(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路 = 路径(取实参(&实参, 0)?)?;
    let 元 = std::fs::metadata(&路).map_err(|e| 系统错误("读取", &路, e))?;
    if 元.is_dir() {
        return Err(运行时错误::新建(
            "IsADirectoryError",
            format!("“{}” 是目录，没有大小", 路.display()),
        ));
    }
    Ok(值::整数(元.len() as i64))
}

pub(crate) fn 路径库_展开用户(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    if s != "~" && !s.starts_with("~/") && !s.starts_with("~\\") {
        return Ok(文本值(s));
    }
    let 家 = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| 运行时错误::新建("OSError", "找不到家目录".to_string()))?;
    let 余 = if s.len() > 1 { &s[1..] } else { "" };
    Ok(文本值(format!("{}{}", 家.trim_end_matches(['/', '\\']), 余)))
}

pub(crate) fn 路径库_正斜杠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 字符串(&实参, 0)?;
    Ok(文本值(s.replace('\\', "/")))
}

pub(crate) fn 建路径库() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("当前目录", "cwd", 路径库_当前目录)
        .函数("家目录", "home", 路径库_主目录)
        .函数("连接", "join", 路径库_拼接)
        .函数("名字", "名称", 路径库_名字)
        .函数("父目录", "父", 路径库_父目录)
        .函数("后缀", "suffix", 路径库_后缀)
        .函数("后缀们", "suffixes", 路径库_后缀们)
        .函数("主干", "stem", 路径库_主干)
        .函数("各段", "parts", 路径库_各段)
        .函数("是否存在", "exists", 路径库_存在)
        .函数("是文件", "is_file", 路径库_是文件)
        .函数("是目录", "is_dir", 路径库_是目录)
        .函数("绝对", "resolve", 路径库_绝对)
        .函数("相对", "relative_to", 路径库_相对)
        .函数("换名字", "with_name", 路径库_换名字)
        .函数("换后缀", "with_suffix", 路径库_换后缀)
        .函数("列举", "iterdir", 路径库_列举)
        .函数("通配", "glob", 路径库_通配)
        .函数("递归通配", "rglob", 路径库_递归通配)
        .函数("读文本", "read_text", 路径库_读文本)
        .函数("写文本", "write_text", 路径库_写文本)
        .函数("读字节", "read_bytes", 路径库_读字节)
        .函数("写字节", "write_bytes", 路径库_写字节)
        .函数("建目录", "mkdir", 路径库_建目录)
        .函数("建文件", "touch", 路径库_建文件)
        .函数("删除", "unlink", 路径库_删除)
        .函数("删目录", "rmdir", 路径库_删目录)
        .函数("改名", "rename", 路径库_改名)
        .函数("大小", "size", 路径库_大小)
        .函数("展开用户", "expanduser", 路径库_展开用户)
        .函数("正斜杠", "as_posix", 路径库_正斜杠);
    b.完成("路径库")
}
