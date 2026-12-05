// ———————————————————————————————————————————————————————————
// `虚拟环境`（venv）模块：极简版——建目录、复制解释器、写配置文件。
// 由 `源码/stdlib.rs` 末尾 include! 进来，直接用那里的辅助函数。
// ———————————————————————————————————————————————————————————

/// `创建(目录)` → `{目录, 解释器}`；已存在则直接复用（存在 `Scripts\源语言.exe` 时）。
fn venv_create(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = string(&args, 0)?;
    let root = std::path::PathBuf::from(&dir);
    let scripts = root.join("Scripts");
    std::fs::create_dir_all(&scripts)
        .map_err(|e| text(format!("创建虚拟环境目录失败：{}", e)))?;
    let exe = std::env::current_exe()
        .map_err(|e| text(format!("取不到解释器路径：{}", e)))?;
    let target = scripts.join("源语言.exe");
    let copied = if target.exists() {
        true
    } else {
        std::fs::copy(&exe, &target).is_ok()
    };
    if !copied {
        return Err(text(format!(
            "复制解释器失败：{} → {}",
            exe.display(),
            target.display()
        )));
    }
    let cfg = root.join("源语言虚拟环境.cfg");
    let body = format!(
        "home = {}\ninclude-system-site-packages = false\nversion = {}\n",
        exe.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        env!("CARGO_PKG_VERSION")
    );
    std::fs::write(&cfg, body).map_err(|e| text(format!("写配置文件失败：{}", e)))?;
    let scripts_written = write_activation_scripts(&root, &scripts)?;
    let mut d = PyDict::new();
    d.insert(
        Value::Str(Rc::from("目录")),
        text_value(root.display().to_string()),
    );
    d.insert(
        Value::Str(Rc::from("解释器")),
        text_value(target.display().to_string()),
    );
    d.insert(
        Value::Str(Rc::from("激活脚本")),
        Value::new_list(
            scripts_written
                .iter()
                .map(|p| text_value(p.display().to_string()))
                .collect(),
        ),
    );
    Ok(Value::new_dict(d))
}

/// 写 `Scripts\激活.bat` 与 `Scripts\Activate.ps1`，返回两个路径。
fn write_activation_scripts(
    root: &std::path::Path,
    scripts: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, RuntimeError> {
    let root_s = root.display().to_string();
    let bat = scripts.join("激活.bat");
    let bat_body = format!(
        "@echo off\r\nrem 源语言虚拟环境激活脚本\r\nset \"VIRTUAL_ENV={}\"\r\nset \"PATH=%VIRTUAL_ENV%\\Scripts;%PATH%\"\r\nset \"PROMPT=(源语言) %PROMPT%\"\r\n",
        root_s
    );
    std::fs::write(&bat, bat_body).map_err(|e| text(format!("写激活脚本失败：{}", e)))?;
    let ps1 = scripts.join("Activate.ps1");
    let ps1_body = format!(
        "# 源语言虚拟环境激活脚本\n$env:VIRTUAL_ENV = \"{}\"\n$env:PATH = \"$env:VIRTUAL_ENV\\Scripts;$env:PATH\"\n",
        root_s
    );
    std::fs::write(&ps1, ps1_body).map_err(|e| text(format!("写激活脚本失败：{}", e)))?;
    Ok(vec![bat, ps1])
}

/// `激活脚本(目录)` → `[.bat, .ps1]` 路径列表；缺失则 `值错误`。
fn venv_scripts(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = string(&args, 0)?;
    let scripts = std::path::PathBuf::from(&dir).join("Scripts");
    let bat = scripts.join("激活.bat");
    let ps1 = scripts.join("Activate.ps1");
    if !bat.is_file() || !ps1.is_file() {
        return Err(text(format!("虚拟环境里没有激活脚本：{}", scripts.display())));
    }
    Ok(Value::new_list(vec![
        text_value(bat.display().to_string()),
        text_value(ps1.display().to_string()),
    ]))
}

/// `是虚拟环境(目录?)`：目录里有 `Scripts\源语言.exe` 就算。
fn venv_is(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    };
    let ok = std::path::Path::new(&dir)
        .join("Scripts")
        .join("源语言.exe")
        .is_file();
    Ok(Value::Bool(ok))
}

fn build_venv() -> Value {
    let mut b = ModBuilder::new();
    b.func("创建", "create", venv_create);
    b.func("是虚拟环境", "is_venv", venv_is);
    b.func("激活脚本", "activation_scripts", venv_scripts);
    b.finish("虚拟环境")
}
