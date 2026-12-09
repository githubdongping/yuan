// -- 系统 ---------------------------------------------------------------

use super::*;
pub(crate) fn 系统_退出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 代码值 = if 实参.is_empty() { 0 } else { 整数实参(&实参, 0)? };
    Err(运行时错误::新建("SystemExit", 代码值.to_string()))
}

pub(crate) fn 系统_环境变量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let k = 字符串(&实参, 0)?;
    match std::env::var(&k) {
        Ok(v) => Ok(文本值(v)),
        Err(_) => {
            if 实参.len() > 1 {
                Ok(实参[1].clone())
            } else {
                Ok(值::空)
            }
        }
    }
}

/// 当前导入查找器链（对应 CPython 的 `sys.meta_path`），返回查找器名字列表。
///
/// 顺序就是询问顺序：排在前面先被问到「这个模块从哪儿来」。
pub(crate) fn 系统_导入查找器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if !实参.is_empty() {
        return Err(运行时错误::新建(
            "TypeError",
            format!("导入查找器() 不接受参数（给了 {} 个）", 实参.len()),
        ));
    }
    let 名字集: Vec<值> = 虚拟机
        .解释器
        .查找器链
        .iter()
        .map(|找| 文本值(找.名字().to_string()))
        .collect();
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(名字集))))
}

pub(crate) fn 系统_路径列表(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let path = std::env::var("PATH").unwrap_or_default();
    let 分隔符 = if cfg!(windows) { ';' } else { ':' };
    let 项目 = path
        .split(分隔符)
        .filter(|s| !s.is_empty())
        .map(|s| 文本值(s.to_string()))
        .collect();
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(项目))))
}

pub(crate) fn 系统_列目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    let 读取值 = std::fs::read_dir(&p).map_err(|e| {
        运行时错误::新建("OSError", format!("无法列出目录 “{}”：{}", p, e.kind()))
    })?;
    let mut 项目 = Vec::new();
    for 条目 in 读取值.flatten() {
        项目.push(文本值(条目.file_name().to_string_lossy().into_owned()));
    }
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(项目))))
}

pub(crate) fn 系统_进程号(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(std::process::id() as i64))
}

pub(crate) fn 系统_命令行参数(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut 项目 = Vec::new();
    for a in std::env::args().skip(1) {
        项目.push(文本值(a));
    }
    Ok(列表值(项目))
}

pub(crate) fn 系统_当前目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    match std::env::current_dir() {
        Ok(p) => Ok(文本值(p.to_string_lossy().to_string())),
        Err(e) => Err(运行时错误::新建("OSError", format!("无法获取当前目录：{e}"))),
    }
}

pub(crate) fn 系统_切换目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    match std::env::set_current_dir(&p) {
        Ok(()) => Ok(值::空),
        Err(e) => Err(运行时错误::新建("OSError", format!("无法切换目录 '{p}'：{e}"))),
    }
}

pub(crate) fn 系统_设置环境变量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let k = 字符串(&实参, 0)?;
    let v = 字符串(&实参, 1)?;
    std::env::set_var(&k, &v);
    Ok(值::空)
}

pub(crate) fn 系统_递归限制(虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(虚拟机.解释器.最大深度 as i64))
}

pub(crate) fn 系统_设置递归限制(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    if n < 10 {
        return Err(运行时错误::新建("ValueError", "递归限制不能小于 10"));
    }
    虚拟机.解释器.最大深度 = n as usize;
    Ok(值::空)
}

pub(crate) fn 系统_删除环境变量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let k = 字符串(&实参, 0)?;
    std::env::remove_var(&k);
    Ok(值::空)
}

pub(crate) fn 建系统() -> 值 {
    let mut b = 模块构建器::新建();
    // 这三个是常量而不是函数（与 CPython 的 `sys.platform` 一致）。
    b.值("平台", "platform", 文本值(std::env::consts::OS))
        .值("架构", "machine", 文本值(std::env::consts::ARCH))
        .值(
            "版本",
            "version",
            文本值(format!("源语言 {}", env!("CARGO_PKG_VERSION"))),
        )
        .函数("退出", "exit", 系统_退出)
        .函数("环境变量", "getenv", 系统_环境变量)
        .函数("设置环境变量", "setenv", 系统_设置环境变量)
        .函数("删除环境变量", "unsetenv", 系统_删除环境变量)
        .函数("递归限制", "getrecursionlimit", 系统_递归限制)
        .函数("设置递归限制", "setrecursionlimit", 系统_设置递归限制)
        .值(
            "字节序",
            "byteorder",
            文本值(if cfg!(target_endian = "little") { "小端" } else { "大端" }),
        )
        .值("最大整数", "maxsize", 值::整数(i64::MAX))
        .函数("命令行参数", "argv", 系统_命令行参数)
        .函数("当前进程号", "getpid", 系统_进程号)
        .函数("当前目录", "getcwd", 系统_当前目录)
        .函数("设置当前目录", "chdir", 系统_切换目录)
        .值(
            "路径分隔符",
            "sep",
            文本值(std::path::MAIN_SEPARATOR.to_string()),
        )
        .值(
            "行分隔符",
            "linesep",
            文本值(if cfg!(windows) { "\r\n" } else { "\n" }),
        )
        .值(
            "名称",
            "名称",
            文本值(if cfg!(windows) { "nt" } else { "posix" }),
        )
        .函数("路径列表", "path", 系统_路径列表)
        .函数("列表目录", "listdir", 系统_列目录)
        .函数("导入查找器", "meta_path", 系统_导入查找器)
        .函数("统计文件", "stat", crate::标准库::系统_扩展::系统_统计文件)
        .函数("处理器数", "cpu_count", crate::标准库::系统_扩展::系统_处理器数)
        .函数("系统名", "uname", crate::标准库::系统_扩展::系统_系统名);
    b.完成("系统")
}
