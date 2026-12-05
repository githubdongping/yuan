// ———————————————————————————————————————————————————————————
// 枚举 / 数据类（第 87 轮：恢复后的补回实现）
// ———————————————————————————————————————————————————————————

fn en_members_dict(v: &Value) -> Result<Rc<RefCell<PyDict>>, RuntimeError> {
    if let Value::Dict(d) = v {
        Ok(d.clone())
    } else {
        Err(text("枚举对象的「成员」必须是字典"))
    }
}

/// `枚举(名字, {"红": 1, …})` → `{"名字": …, "成员": {…}, "红": 1, …}`。
///
/// 把成员平铺到外层字典里，这样 `颜色.红` 这种点号访问能直接命中
/// （字典点号访问是源语言的语言扩展）。
fn en_enum(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    let src = want(&args, 1)?;
    let items = match &src {
        Value::Dict(d) => d.borrow().items(),
        _ => return Err(text("枚举() 的成员必须是字典")),
    };
    let mut d = PyDict::new();
    for (k, v) in items {
        d.insert(k, v);
    }
    d.insert(Value::Str(Rc::from("名字")), Value::Str(Rc::from(name.as_str())));
    d.insert(Value::Str(Rc::from("成员")), src);
    Ok(Value::new_dict(d))
}

fn en_names(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = en_members_dict(&want(&args, 0)?)?;
    let inner = d.borrow().get(&Value::Str(Rc::from("成员"))).cloned();
    let inner = match inner {
        Some(v) => en_members_dict(&v)?,
        None => return Err(text("枚举对象缺少「成员」")),
    };
    let names: Vec<Value> = inner.borrow().keys();
    Ok(Value::new_list(names))
}

fn en_values(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = en_members_dict(&want(&args, 0)?)?;
    let inner = d.borrow().get(&Value::Str(Rc::from("成员"))).cloned();
    let inner = match inner {
        Some(v) => en_members_dict(&v)?,
        None => return Err(text("枚举对象缺少「成员」")),
    };
    let values: Vec<Value> = inner.borrow().values();
    Ok(Value::new_list(values))
}

fn build_enum() -> Value {
    let mut b = ModBuilder::new();
    b.func("枚举", "Enum", en_enum)
        .func("成员", "names", en_names)
        .func("值", "values", en_values);
    b.finish("枚举")
}

// —— 数据类 ——

fn dc_field_names_of(t: &Rc<crate::types::TypeObject>) -> Vec<String> {
    let d = t.dict.borrow();
    match d.get("__字段__") {
        Some(Value::List(l)) => l
            .borrow()
            .iter()
            .filter_map(|x| if let Value::Str(s) = x { Some(s.to_string()) } else { None })
            .collect(),
        _ => Vec::new(),
    }
}

fn dc_inst(args: &[Value]) -> Result<Rc<RefCell<crate::value::Instance>>, RuntimeError> {
    match want(args, 0)? {
        Value::Instance(i) => Ok(i),
        other => Err(text(format!("需要数据类实例，得到「{}」", other.type_name()))),
    }
}

fn dc_init(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = dc_inst(&args)?;
    let fields = dc_field_names_of(&inst.borrow().class);
    for (i, f) in fields.iter().enumerate() {
        let v = args.get(i + 1).cloned().unwrap_or(Value::None);
        inst.borrow_mut().dict.borrow_mut().insert(f.clone(), v);
    }
    Ok(Value::None)
}

fn dc_repr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = dc_inst(&args)?;
    let name = inst.borrow().class.name.borrow().clone();
    let fields = dc_field_names_of(&inst.borrow().class);
    let mut parts: Vec<String> = Vec::new();
    for f in &fields {
        let v = inst
            .borrow()
            .dict
            .borrow()
            .get(f)
            .cloned()
            .unwrap_or(Value::None);
        parts.push(format!("{}={}", f, vm.repr_of(&v)?));
    }
    Ok(text_value(format!("{}({})", name, parts.join(", "))))
}

fn dc_fields(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = dc_inst(&args)?;
    let fields = dc_field_names_of(&inst.borrow().class);
    let out: Vec<Value> = fields
        .iter()
        .map(|f| Value::Str(Rc::from(f.as_str())))
        .collect();
    Ok(Value::new_list(out))
}

fn dc_replace(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = dc_inst(&args)?;
    let cls = inst.borrow().class.clone();
    let fields = dc_field_names_of(&cls);
    let mut values: HashMap<String, Value> = inst.borrow().dict.borrow().clone();
    let kwargs = std::mem::take(&mut vm.pending_kwargs);
    for (k, v) in kwargs {
        if fields.contains(&k) {
            values.insert(k, v);
        } else {
            return Err(text(format!("{} 没有字段 “{}”", cls.name.borrow(), k)));
        }
    }
    Ok(Value::new_instance_with(&cls, values))
}

fn dc_dataclass(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    let field_list = match want(&args, 1)? {
        Value::List(l) => l.borrow().clone(),
        _ => return Err(text("数据类() 的字段必须是列表")),
    };
    let fields: Vec<Value> = field_list
        .iter()
        .map(|x| match x {
            Value::Str(s) => Ok(Value::Str(s.clone())),
            _ => Err(text("数据类() 的字段名必须是文本")),
        })
        .collect::<Result<_, _>>()?;
    let mut d: HashMap<String, Value> = HashMap::new();
    d.insert("__字段__".to_string(), Value::new_list(fields));
    d.insert(
        "__初始化__".to_string(),
        Value::Builtin(BuiltinFunc::new("初始化", "init", dc_init, "")),
    );
    d.insert(
        "__表示__".to_string(),
        Value::Builtin(BuiltinFunc::new("表示", "repr", dc_repr, "")),
    );
    d.insert(
        "字段".to_string(),
        Value::Builtin(BuiltinFunc::new("字段", "fields", dc_fields, "")),
    );
    d.insert(
        "替换".to_string(),
        Value::Builtin(BuiltinFunc::new("替换", "replace", dc_replace, "")),
    );
    let t = crate::types::type_new(
        &name,
        &[vm.btypes.object_type.clone()],
        d,
        crate::types::TypeKind::Object,
        false,
    )?;
    Ok(Value::Type(t))
}

fn build_dataclasses() -> Value {
    let mut b = ModBuilder::new();
    b.func("数据类", "dataclass", dc_dataclass)
        .func("字段", "fields", dc_fields)
        .func("替换", "replace", dc_replace);
    b.finish("数据类")
}
