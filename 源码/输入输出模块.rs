// 输入输出（io）模块：内存里的文本/字节缓冲（StringIO / BytesIO 子集）。

fn io_new(kind: &str) -> Value {
    let mut d = PyDict::new();
    d.insert(text_value(kind), Value::Bool(true));
    d.insert(text_value("数据"), text_value(""));
    d.insert(text_value("字节数据"), Value::Bytes(std::rc::Rc::new(Vec::new())));
    d.insert(text_value("位置"), Value::Int(0));
    d.insert(text_value("关闭"), Value::Bool(false));
    Value::new_dict(d)
}

/// 取出字典字段。
fn io_get(d: &std::rc::Rc<std::cell::RefCell<PyDict>>, key: &str) -> Option<Value> {
    d.borrow().get(&text_value(key)).cloned()
}

/// 写入字典字段。
fn io_put(d: &std::rc::Rc<std::cell::RefCell<PyDict>>, key: &str, v: Value) {
    d.borrow_mut().insert(text_value(key), v);
}

fn io_buf(args: &[Value], en: &str) -> Result<std::rc::Rc<std::cell::RefCell<PyDict>>, RuntimeError> {
    match args.first() {
        Some(Value::Dict(d)) => Ok(d.clone()),
        None => Err(RuntimeError::new("TypeError", format!("{}() 缺少缓冲对象", en))),
        Some(other) => Err(RuntimeError::new(
            "TypeError",
            format!("{}() 的第一个参数必须是缓冲对象，收到「{}」", en, other.type_name()),
        )),
    }
}

fn io_text_of(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> String {
    match io_get(d, "数据") {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn io_bytes_of(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> Vec<u8> {
    match io_get(d, "字节数据") {
        Some(Value::Bytes(b)) => b.as_ref().clone(),
        _ => Vec::new(),
    }
}

fn io_is_closed(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> bool {
    matches!(io_get(d, "关闭"), Some(Value::Bool(true)))
}

fn io_check(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> Result<(), RuntimeError> {
    if io_is_closed(d) {
        return Err(RuntimeError::new("ValueError", "对已关闭的缓冲进行读写"));
    }
    Ok(())
}

fn io_string_io(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(io_new("文本"))
}

fn io_bytes_io(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(io_new("字节"))
}

fn io_write(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "write")?;
    io_check(&d)?;
    let v = args
        .get(1)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "write() 缺少内容"))?;
    let n: i64 = if matches!(io_get(&d, "文本"), Some(Value::Bool(true))) {
        let s = match &v {
            Value::Str(s) => s.to_string(),
            other => vm.to_str(other)?,
        };
        let cnt = s.chars().count() as i64;
        let mut buf = io_text_of(&d);
        buf.push_str(&s);
        io_put(&d, "数据", text_value(&buf));
        cnt
    } else {
        let b = match &v {
            Value::Bytes(b) => b.as_ref().clone(),
            Value::ByteArray(b) => b.borrow().clone(),
            other => {
                return Err(RuntimeError::new(
                    "TypeError",
                    format!("字节缓冲只能写字节，收到「{}」", other.type_name()),
                ))
            }
        };
        let mut buf = io_bytes_of(&d);
        buf.extend_from_slice(&b);
        io_put(&d, "字节数据", Value::Bytes(std::rc::Rc::new(buf)));
        b.len() as i64
    };
    let cur = match io_get(&d, "位置") {
        Some(Value::Int(x)) => x,
        _ => 0,
    };
    io_put(&d, "位置", Value::Int(cur + n));
    Ok(Value::Int(n))
}

fn io_getvalue(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "getvalue")?;
    let _ = vm;
    if matches!(io_get(&d, "文本"), Some(Value::Bool(true))) {
        Ok(text_value(&io_text_of(&d)))
    } else {
        Ok(Value::Bytes(std::rc::Rc::new(io_bytes_of(&d))))
    }
}

fn io_tell(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "tell")?;
    match io_get(&d, "位置") {
        Some(Value::Int(n)) => Ok(Value::Int(n)),
        _ => Ok(Value::Int(0)),
    }
}

fn io_seek(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "seek")?;
    io_check(&d)?;
    let pos = match args.get(1) {
        Some(Value::Int(n)) => *n,
        _ => return Err(RuntimeError::new("TypeError", "seek() 需要整数位置")),
    };
    io_put(&d, "位置", Value::Int(pos));
    Ok(Value::Int(pos))
}

fn io_read(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "read")?;
    io_check(&d)?;
    let _ = vm;
    let start = match io_get(&d, "位置") {
        Some(Value::Int(n)) => n.max(0) as usize,
        _ => 0,
    };
    let limit = match args.get(1) {
        Some(Value::Int(n)) => Some((*n).max(0) as usize),
        _ => None,
    };
    if matches!(io_get(&d, "文本"), Some(Value::Bool(true))) {
        let buf: Vec<char> = io_text_of(&d).chars().collect();
        let end = match limit {
            Some(n) => (start + n).min(buf.len()),
            None => buf.len(),
        };
        let out: String = buf[start.min(buf.len())..end].iter().collect();
        io_put(&d, "位置", Value::Int(end as i64));
        Ok(text_value(&out))
    } else {
        let buf = io_bytes_of(&d);
        let end = match limit {
            Some(n) => (start + n).min(buf.len()),
            None => buf.len(),
        };
        let out = buf[start.min(buf.len())..end].to_vec();
        io_put(&d, "位置", Value::Int(end as i64));
        Ok(Value::Bytes(std::rc::Rc::new(out)))
    }
}

fn io_readline(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "readline")?;
    io_check(&d)?;
    let _ = vm;
    let start = match io_get(&d, "位置") {
        Some(Value::Int(n)) => n.max(0) as usize,
        _ => 0,
    };
    if matches!(io_get(&d, "文本"), Some(Value::Bool(true))) {
        let buf: Vec<char> = io_text_of(&d).chars().collect();
        let s = start.min(buf.len());
        let mut i = s;
        while i < buf.len() && buf[i] != '\n' {
            i += 1;
        }
        if i < buf.len() {
            i += 1;
        }
        let out: String = buf[s..i].iter().collect();
        io_put(&d, "位置", Value::Int(i as i64));
        Ok(text_value(&out))
    } else {
        let buf = io_bytes_of(&d);
        let s = start.min(buf.len());
        let mut i = s;
        while i < buf.len() && buf[i] != b'\n' {
            i += 1;
        }
        if i < buf.len() {
            i += 1;
        }
        let out = buf[s..i].to_vec();
        io_put(&d, "位置", Value::Int(i as i64));
        Ok(Value::Bytes(std::rc::Rc::new(out)))
    }
}

fn io_close(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "close")?;
    let _ = vm;
    io_put(&d, "关闭", Value::Bool(true));
    Ok(Value::None)
}

fn io_closed(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = io_buf(&args, "closed")?;
    Ok(Value::Bool(io_is_closed(&d)))
}

fn build_io() -> Value {
    let mut b = ModBuilder::new();
    b.func("字符串缓冲", "StringIO", io_string_io);
    b.func("字节缓冲", "BytesIO", io_bytes_io);
    b.func("写", "write", io_write);
    b.func("取", "read", io_read);
    b.func("取行", "readline", io_readline);
    b.func("取全部", "getvalue", io_getvalue);
    b.func("查找", "seek", io_seek);
    b.func("位置", "tell", io_tell);
    b.func("关闭", "close", io_close);
    b.func("是否关闭", "closed", io_closed);
    b.finish("输入输出")
}
