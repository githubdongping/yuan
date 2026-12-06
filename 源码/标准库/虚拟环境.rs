// ———————————————————————————————————————————————————————————
// `虚拟环境`（venv）模块：极简版——建目录、复制解释器、写配置文件。
// 由 `源码/stdlib.rs` 末尾 include! 进来，直接用那里的辅助函数。
// ———————————————————————————————————————————————————————————

/// `创建(目录)` → `{目录, 解释器}`；已存在则直接复用（存在 `Scripts\源语言.exe` 时）。
use super::*;
pub(crate) fn 虚拟环境创建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 字符串(&实参, 0)?;
    let 根 = std::path::PathBuf::from(&目录);
    let 脚本目录 = 根.join("Scripts");
    std::fs::create_dir_all(&脚本目录)
        .map_err(|e| 文本错误(format!("创建虚拟环境目录失败：{}", e)))?;
    let 可执行文件 = std::env::current_exe()
        .map_err(|e| 文本错误(format!("取不到解释器路径：{}", e)))?;
    let 目标 = 脚本目录.join("源语言.exe");
    let 已复制 = if 目标.exists() {
        true
    } else {
        std::fs::copy(&可执行文件, &目标).is_ok()
    };
    if !已复制 {
        return Err(文本错误(format!(
            "复制解释器失败：{} → {}",
            可执行文件.display(),
            目标.display()
        )));
    }
    let cfg = 根.join("源语言虚拟环境.cfg");
    let 主体 = format!(
        "home = {}\ninclude-system-site-packages = false\nversion = {}\n",
        可执行文件.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        env!("CARGO_PKG_VERSION")
    );
    std::fs::write(&cfg, 主体).map_err(|e| 文本错误(format!("写配置文件失败：{}", e)))?;
    let 脚本集已写入 = 写激活脚本(&根, &脚本目录)?;
    let mut d = 字典::新建();
    d.插入(
        值::文本(Rc::from("目录")),
        文本值(根.display().to_string()),
    );
    d.插入(
        值::文本(Rc::from("解释器")),
        文本值(目标.display().to_string()),
    );
    d.插入(
        值::文本(Rc::from("激活脚本")),
        值::新建列表(
            脚本集已写入
                .iter()
                .map(|p| 文本值(p.display().to_string()))
                .collect(),
        ),
    );
    Ok(值::新建字典(d))
}

/// 写 `Scripts\激活.bat` 与 `Scripts\Activate.ps1`，返回两个路径。
pub(crate) fn 写激活脚本(
    根: &std::path::Path,
    脚本目录: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, 运行时错误> {
    let 根值集合值 = 根.display().to_string();
    let 批值 = 脚本目录.join("激活.bat");
    let 批值主体 = format!(
        "@echo off\r\nrem 源语言虚拟环境激活脚本\r\nset \"VIRTUAL_ENV={}\"\r\nset \"PATH=%VIRTUAL_ENV%\\Scripts;%PATH%\"\r\nset \"PROMPT=(源语言) %PROMPT%\"\r\n",
        根值集合值
    );
    std::fs::write(&批值, 批值主体).map_err(|e| 文本错误(format!("写激活脚本失败：{}", e)))?;
    let 位置一 = 脚本目录.join("Activate.ps1");
    let 位置一主体 = format!(
        "# 源语言虚拟环境激活脚本\n$env:VIRTUAL_ENV = \"{}\"\n$env:PATH = \"$env:VIRTUAL_ENV\\Scripts;$env:PATH\"\n",
        根值集合值
    );
    std::fs::write(&位置一, 位置一主体).map_err(|e| 文本错误(format!("写激活脚本失败：{}", e)))?;
    Ok(vec![批值, 位置一])
}

/// `激活脚本(目录)` → `[.bat, .ps1]` 路径列表；缺失则 `值错误`。
pub(crate) fn 虚拟环境脚本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 字符串(&实参, 0)?;
    let 脚本目录 = std::path::PathBuf::from(&目录).join("Scripts");
    let 批值 = 脚本目录.join("激活.bat");
    let 位置一 = 脚本目录.join("Activate.ps1");
    if !批值.is_file() || !位置一.is_file() {
        return Err(文本错误(format!("虚拟环境里没有激活脚本：{}", 脚本目录.display())));
    }
    Ok(值::新建列表(vec![
        文本值(批值.display().to_string()),
        文本值(位置一.display().to_string()),
    ]))
}

/// `是虚拟环境(目录?)`：目录里有 `Scripts\源语言.exe` 就算。
pub(crate) fn 虚拟环境是否(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    };
    let 成功值 = std::path::Path::new(&目录)
        .join("Scripts")
        .join("源语言.exe")
        .is_file();
    Ok(值::布尔(成功值))
}

pub(crate) fn 建虚拟环境() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("创建", "create", 虚拟环境创建);
    b.函数("是虚拟环境", "is_venv", 虚拟环境是否);
    b.函数("激活脚本", "activation_scripts", 虚拟环境脚本);
    b.完成("虚拟环境")
}
