// 唯一标识（uuid）与密钥（secrets）模块。

fn 随机字节(n: usize) -> Vec<u8> {
    use std::hash::{BuildHasher, Hasher};
    let mut out: Vec<u8> = Vec::with_capacity(n + 8);
    let mut counter: u64 = 0;
    while out.len() < n {
        let st = std::collections::hash_map::RandomState::new();
        let mut h = st.build_hasher();
        h.write_u64(counter);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        h.write_u128(nanos);
        out.extend_from_slice(&h.finish().to_le_bytes());
        counter = counter.wrapping_add(1);
    }
    out.truncate(n);
    out
}

fn uuid_四(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut b = 随机字节(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{:02x}", x)).collect();
    Ok(text_value(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )))
}

fn sec_token_hex(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let n = match args.first() {
        Some(Value::Int(n)) => (*n).max(0) as usize,
        _ => 32,
    };
    let bytes = 随机字节(n);
    let hex: String = bytes.iter().map(|x| format!("{:02x}", x)).collect();
    Ok(text_value(&hex))
}

fn sec_token_bytes(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let n = match args.first() {
        Some(Value::Int(n)) => (*n).max(0) as usize,
        _ => 32,
    };
    Ok(Value::Bytes(std::rc::Rc::new(随机字节(n))))
}

fn sec_choice(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = match args.first() {
        Some(v) => vm.iterate_to_vec(v)?,
        None => return Err(RuntimeError::new("TypeError", "选择元素() 需要序列")),
    };
    if items.is_empty() {
        return Err(RuntimeError::new("IndexError", "从空序列里选择元素"));
    }
    let r = 随机字节(8);
    let mut v: u64 = 0;
    for x in r {
        v = (v << 8) | x as u64;
    }
    Ok(items[(v % items.len() as u64) as usize].clone())
}

fn build_uuid() -> Value {
    let mut b = ModBuilder::new();
    b.func("四", "uuid4", uuid_四);
    b.finish("唯一标识")
}

fn build_secrets() -> Value {
    let mut b = ModBuilder::new();
    b.func("令牌十六进制", "token_hex", sec_token_hex);
    b.func("令牌字节", "token_bytes", sec_token_bytes);
    b.func("选择元素", "choice", sec_choice);
    b.finish("密钥")
}
