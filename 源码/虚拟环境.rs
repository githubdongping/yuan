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
    let mut d = PyDict::new();
    d.insert(
        Value::Str(Rc::from("目录")),
        text_value(root.display().to_string()),
    );
    d.insert(
        Value::Str(Rc::from("解释器")),
        text_value(target.display().to_string()),
    );
    Ok(Value::new_dict(d))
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
    b.finish("虚拟环境")
}
