// -- 临时文件（tempfile 轻量） --------------------------------------------
//
// 基准目录走 `crate::临时区::根()` 而不是 `std::env::temp_dir()`：系统 Temp
// 在某些环境（受限终端、CI 沙箱）里能建目录却不能写文件，直接用它会让
// 「建临时目录」这种与权限无关的事失败。临时区会先探测可写性再给出路径。

use super::*;
thread_local! {
    /// 记着本进程建过的临时目录，退出时清理。
    static 临时目录: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

/// 建一个临时目录，返回它的路径。
pub(crate) fn 临时文件_建临时目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 基准 = crate::临时区::根();
    let 时间戳 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let 进程号 = std::process::id();
    let 目录 = 基准.join(format!("源语言_{}_{}", 进程号, 时间戳));
    std::fs::create_dir_all(&目录).map_err(|e| {
        运行时错误::新建("OSError", format!("创建临时目录失败：{}", e.kind()))
    })?;
    let path = 目录.to_string_lossy().into_owned();
    临时目录.with(|t| t.borrow_mut().push(path.clone()));
    Ok(文本值(path))
}

/// 建一个临时文件，返回它的路径（内容为空）。
pub(crate) fn 临时文件_命名临时文件(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 基准 = crate::临时区::根();
    let 时间戳 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let 进程号 = std::process::id();
    let 文件 = 基准.join(format!("源语言_tmp_{}_{}.tmp", 进程号, 时间戳));
    std::fs::write(&文件, b"").map_err(|e| {
        运行时错误::新建("OSError", format!("创建临时文件失败：{}", e.kind()))
    })?;
    Ok(文本值(文件.to_string_lossy().into_owned()))
}

/// 临时目录的名字（不真的建目录）。
pub(crate) fn 临时文件_临时目录(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(
        crate::临时区::根().to_string_lossy().into_owned(),
    ))
}

pub(crate) fn 建临时文件() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("建临时目录", "mkdtemp", 临时文件_建临时目录)
        .函数("建临时文件", "NamedTemporaryFile", 临时文件_命名临时文件)
        .函数("临时目录", "gettempdir", 临时文件_临时目录);
    b.完成("临时文件")
}
