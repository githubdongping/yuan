// ———————————————————————————————————————————————————————————
// 枚举 / 数据类（第 87 轮：恢复后的补回实现）
// ———————————————————————————————————————————————————————————

fn 枚举成员字典(v: &值) -> Result<Rc<RefCell<字典>>, 运行时错误> {
    if let 值::Dict(d) = v {
        Ok(d.clone())
    } else {
        Err(文本错误("枚举对象的「成员」必须是字典"))
    }
}

/// `枚举(名字, {"红": 1, …})` → `{"名字": …, "成员": {…}, "红": 1, …}`。
///
/// 把成员平铺到外层字典里，这样 `颜色.红` 这种点号访问能直接命中
/// （字典点号访问是源语言的语言扩展）。
fn 枚举构造(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let name = string(&args, 0)?;
    let src = 取实参(&args, 1)?;
    let items = match &src {
        值::Dict(d) => d.borrow().items(),
        _ => return Err(文本错误("枚举() 的成员必须是字典")),
    };
    let mut d = 字典::new();
    for (k, v) in items {
        d.insert(k, v);
    }
    d.insert(值::Str(Rc::from("名字")), 值::Str(Rc::from(name.as_str())));
    d.insert(值::Str(Rc::from("成员")), src);
    Ok(值::new_dict(d))
}

fn 枚举名字(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let d = 枚举成员字典(&取实参(&args, 0)?)?;
    let inner = d.borrow().get(&值::Str(Rc::from("成员"))).cloned();
    let inner = match inner {
        Some(v) => 枚举成员字典(&v)?,
        None => return Err(文本错误("枚举对象缺少「成员」")),
    };
    let names: Vec<值> = inner.borrow().keys();
    Ok(值::new_list(names))
}

fn 枚举值(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let d = 枚举成员字典(&取实参(&args, 0)?)?;
    let inner = d.borrow().get(&值::Str(Rc::from("成员"))).cloned();
    let inner = match inner {
        Some(v) => 枚举成员字典(&v)?,
        None => return Err(文本错误("枚举对象缺少「成员」")),
    };
    let values: Vec<值> = inner.borrow().values();
    Ok(值::new_list(values))
}

fn 建枚举() -> 值 {
    let mut b = ModBuilder::new();
    b.func("枚举", "Enum", 枚举构造)
        .func("成员", "names", 枚举名字)
        .func("值", "values", 枚举值);
    b.finish("枚举")
}

// —— 数据类 ——

fn 字段名列表(t: &Rc<crate::类型对象::类型对象>) -> Vec<String> {
    let d = t.dict.borrow();
    match d.get("__字段__") {
        Some(值::List(l)) => l
            .borrow()
            .iter()
            .filter_map(|x| if let 值::Str(s) = x { Some(s.to_string()) } else { None })
            .collect(),
        _ => Vec::new(),
    }
}

fn 数据类实例(args: &[值]) -> Result<Rc<RefCell<crate::值模块::实例>>, 运行时错误> {
    match 取实参(args, 0)? {
        值::实例(i) => Ok(i),
        other => Err(文本错误(format!("需要数据类实例，得到「{}」", other.type_name()))),
    }
}

fn 数据类初始化(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let inst = 数据类实例(&args)?;
    let fields = 字段名列表(&inst.borrow().class);
    for (i, f) in fields.iter().enumerate() {
        let v = args.get(i + 1).cloned().unwrap_or(值::None);
        inst.borrow_mut().dict.borrow_mut().insert(f.clone(), v);
    }
    Ok(值::None)
}

fn 数据类表示(vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let inst = 数据类实例(&args)?;
    let name = inst.borrow().class.name.borrow().clone();
    let fields = 字段名列表(&inst.borrow().class);
    let mut parts: Vec<String> = Vec::new();
    for f in &fields {
        let v = inst
            .borrow()
            .dict
            .borrow()
            .get(f)
            .cloned()
            .unwrap_or(值::None);
        parts.push(format!("{}={}", f, vm.repr_of(&v)?));
    }
    Ok(文本值(format!("{}({})", name, parts.join(", "))))
}

fn 数据类字段(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let inst = 数据类实例(&args)?;
    let fields = 字段名列表(&inst.borrow().class);
    let out: Vec<值> = fields
        .iter()
        .map(|f| 值::Str(Rc::from(f.as_str())))
        .collect();
    Ok(值::new_list(out))
}

fn 数据类替换(vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let inst = 数据类实例(&args)?;
    let cls = inst.borrow().class.clone();
    let fields = 字段名列表(&cls);
    let mut values: HashMap<String, 值> = inst.borrow().dict.borrow().clone();
    let kwargs = std::mem::take(&mut vm.pending_kwargs);
    for (k, v) in kwargs {
        if fields.contains(&k) {
            values.insert(k, v);
        } else {
            return Err(文本错误(format!("{} 没有字段 “{}”", cls.name.borrow(), k)));
        }
    }
    Ok(值::new_instance_with(&cls, values))
}

fn 数据类构造(vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let name = string(&args, 0)?;
    let field_list = match 取实参(&args, 1)? {
        值::List(l) => l.borrow().clone(),
        _ => return Err(文本错误("数据类() 的字段必须是列表")),
    };
    let fields: Vec<值> = field_list
        .iter()
        .map(|x| match x {
            值::Str(s) => Ok(值::Str(s.clone())),
            _ => Err(文本错误("数据类() 的字段名必须是文本")),
        })
        .collect::<Result<_, _>>()?;
    let mut d: HashMap<String, 值> = HashMap::new();
    d.insert("__字段__".to_string(), 值::new_list(fields));
    d.insert(
        "__初始化__".to_string(),
        值::Builtin(BuiltinFunc::new("初始化", "init", 数据类初始化, "")),
    );
    d.insert(
        "__表示__".to_string(),
        值::Builtin(BuiltinFunc::new("表示", "repr", 数据类表示, "")),
    );
    d.insert(
        "字段".to_string(),
        值::Builtin(BuiltinFunc::new("字段", "fields", 数据类字段, "")),
    );
    d.insert(
        "替换".to_string(),
        值::Builtin(BuiltinFunc::new("替换", "replace", 数据类替换, "")),
    );
    let t = crate::类型对象::type_new(
        &name,
        &[vm.btypes.object_type.clone()],
        d,
        crate::类型对象::TypeKind::Object,
        false,
    )?;
    Ok(值::Type(t))
}

fn 建数据类() -> 值 {
    let mut b = ModBuilder::new();
    b.func("数据类", "dataclass", 数据类构造)
        .func("字段", "fields", 数据类字段)
        .func("替换", "replace", 数据类替换);
    b.finish("数据类")
}
