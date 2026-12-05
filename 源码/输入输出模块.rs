// 输入输出（io）模块：内存里的文本/字节缓冲（StringIO / BytesIO 子集）。

fn 输入输出新建(kind: &str) -> Value {
    let mut d = PyDict::new();
    d.insert(text_value(kind), Value::Bool(true));
    d.insert(text_value("数据"), text_value(""));
    d.insert(text_value("字节数据"), Value::Bytes(std::rc::Rc::new(Vec::new())));
    d.insert(text_value("位置"), Value::Int(0));
    d.insert(text_value("关闭"), Value::Bool(false));
    Value::new_dict(d)
}

/// 取出字典字段。
fn 输入输出取(d: &std::rc::Rc<std::cell::RefCell<PyDict>>, key: &str) -> Option<Value> {
    d.borrow().get(&text_value(key)).cloned()
}

/// 写入字典字段。
fn 输入输出写入(d: &std::rc::Rc<std::cell::RefCell<PyDict>>, key: &str, v: Value) {
    d.borrow_mut().insert(text_value(key), v);
}

fn 输入输出缓冲(args: &[Value], en: &str) -> Result<std::rc::Rc<std::cell::RefCell<PyDict>>, RuntimeError> {
    match args.first() {
        Some(Value::Dict(d)) => Ok(d.clone()),
        None => Err(RuntimeError::new("TypeError", format!("{}() 缺少缓冲对象", en))),
        Some(other) => Err(RuntimeError::new(
            "TypeError",
            format!("{}() 的第一个参数必须是缓冲对象，收到「{}」", en, other.type_name()),
        )),
    }
}

fn 输入输出取文本(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> String {
    match 输入输出取(d, "数据") {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn 输入输出取字节(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> Vec<u8> {
    match 输入输出取(d, "字节数据") {
        Some(Value::Bytes(b)) => b.as_ref().clone(),
        _ => Vec::new(),
    }
}

fn 输入输出是否关闭(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> bool {
    matches!(输入输出取(d, "关闭"), Some(Value::Bool(true)))
}

fn 输入输出检查(d: &std::rc::Rc<std::cell::RefCell<PyDict>>) -> Result<(), RuntimeError> {
    if 输入输出是否关闭(d) {
        return Err(RuntimeError::new("ValueError", "对已关闭的缓冲进行读写"));
    }
    Ok(())
}

fn 字符串缓冲构造(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(输入输出新建("文本"))
}

fn 字节缓冲构造(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(输入输出新建("字节"))
}

fn 输入输出写(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "write")?;
    输入输出检查(&d)?;
    let v = args
        .get(1)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", "write() 缺少内容"))?;
    let n: i64 = if matches!(输入输出取(&d, "文本"), Some(Value::Bool(true))) {
        let s = match &v {
            Value::Str(s) => s.to_string(),
            other => vm.to_str(other)?,
        };
        let cnt = s.chars().count() as i64;
        let mut buf = 输入输出取文本(&d);
        buf.push_str(&s);
        输入输出写入(&d, "数据", text_value(&buf));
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
        let mut buf = 输入输出取字节(&d);
        buf.extend_from_slice(&b);
        输入输出写入(&d, "字节数据", Value::Bytes(std::rc::Rc::new(buf)));
        b.len() as i64
    };
    let cur = match 输入输出取(&d, "位置") {
        Some(Value::Int(x)) => x,
        _ => 0,
    };
    输入输出写入(&d, "位置", Value::Int(cur + n));
    Ok(Value::Int(n))
}

fn 输入输出取值(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "getvalue")?;
    let _ = vm;
    if matches!(输入输出取(&d, "文本"), Some(Value::Bool(true))) {
        Ok(text_value(&输入输出取文本(&d)))
    } else {
        Ok(Value::Bytes(std::rc::Rc::new(输入输出取字节(&d))))
    }
}

fn 输入输出位置(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "tell")?;
    match 输入输出取(&d, "位置") {
        Some(Value::Int(n)) => Ok(Value::Int(n)),
        _ => Ok(Value::Int(0)),
    }
}

fn 输入输出查找(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "seek")?;
    输入输出检查(&d)?;
    let pos = match args.get(1) {
        Some(Value::Int(n)) => *n,
        _ => return Err(RuntimeError::new("TypeError", "seek() 需要整数位置")),
    };
    输入输出写入(&d, "位置", Value::Int(pos));
    Ok(Value::Int(pos))
}

fn 输入输出读(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "read")?;
    输入输出检查(&d)?;
    let _ = vm;
    let start = match 输入输出取(&d, "位置") {
        Some(Value::Int(n)) => n.max(0) as usize,
        _ => 0,
    };
    let limit = match args.get(1) {
        Some(Value::Int(n)) => Some((*n).max(0) as usize),
        _ => None,
    };
    if matches!(输入输出取(&d, "文本"), Some(Value::Bool(true))) {
        let buf: Vec<char> = 输入输出取文本(&d).chars().collect();
        let end = match limit {
            Some(n) => (start + n).min(buf.len()),
            None => buf.len(),
        };
        let out: String = buf[start.min(buf.len())..end].iter().collect();
        输入输出写入(&d, "位置", Value::Int(end as i64));
        Ok(text_value(&out))
    } else {
        let buf = 输入输出取字节(&d);
        let end = match limit {
            Some(n) => (start + n).min(buf.len()),
            None => buf.len(),
        };
        let out = buf[start.min(buf.len())..end].to_vec();
        输入输出写入(&d, "位置", Value::Int(end as i64));
        Ok(Value::Bytes(std::rc::Rc::new(out)))
    }
}

fn 输入输出读行(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "readline")?;
    输入输出检查(&d)?;
    let _ = vm;
    let start = match 输入输出取(&d, "位置") {
        Some(Value::Int(n)) => n.max(0) as usize,
        _ => 0,
    };
    if matches!(输入输出取(&d, "文本"), Some(Value::Bool(true))) {
        let buf: Vec<char> = 输入输出取文本(&d).chars().collect();
        let s = start.min(buf.len());
        let mut i = s;
        while i < buf.len() && buf[i] != '\n' {
            i += 1;
        }
        if i < buf.len() {
            i += 1;
        }
        let out: String = buf[s..i].iter().collect();
        输入输出写入(&d, "位置", Value::Int(i as i64));
        Ok(text_value(&out))
    } else {
        let buf = 输入输出取字节(&d);
        let s = start.min(buf.len());
        let mut i = s;
        while i < buf.len() && buf[i] != b'\n' {
            i += 1;
        }
        if i < buf.len() {
            i += 1;
        }
        let out = buf[s..i].to_vec();
        输入输出写入(&d, "位置", Value::Int(i as i64));
        Ok(Value::Bytes(std::rc::Rc::new(out)))
    }
}

fn 输入输出关闭(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "close")?;
    let _ = vm;
    输入输出写入(&d, "关闭", Value::Bool(true));
    Ok(Value::None)
}

fn 输入输出已关闭(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = 输入输出缓冲(&args, "closed")?;
    Ok(Value::Bool(输入输出是否关闭(&d)))
}

fn 建输入输出() -> Value {
    let mut b = ModBuilder::new();
    b.func("字符串缓冲", "StringIO", 字符串缓冲构造);
    b.func("字节缓冲", "BytesIO", 字节缓冲构造);
    b.func("写", "write", 输入输出写);
    b.func("取", "read", 输入输出读);
    b.func("取行", "readline", 输入输出读行);
    b.func("取全部", "getvalue", 输入输出取值);
    b.func("查找", "seek", 输入输出查找);
    b.func("位置", "tell", 输入输出位置);
    b.func("关闭", "close", 输入输出关闭);
    b.func("是否关闭", "closed", 输入输出已关闭);
    b.finish("输入输出")
}
