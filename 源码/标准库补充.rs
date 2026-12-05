// ———————————————————————————————————————————————————————————
// 标准库补充：压缩包 / 压缩 / 数据库 / 线程 / 网络套接字 / 子进程
// ———————————————————————————————————————————————————————————
//
// 这些模块在 stdlib.rs 恢复时丢失，这里按测试用例 `75_压缩与数据库.y`
// 与 `76_线程与网络与子进程.y` 的契约重新实现。

use std::process::Command;

// —— 通用小工具 ——

fn 取字节值(v: &Value) -> Option<Vec<u8>> {
    match v {
        Value::Bytes(b) => Some((**b).clone()),
        Value::ByteArray(b) => Some(b.borrow().clone()),
        Value::Str(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    }
}

fn 字节值(v: &Value) -> Result<Vec<u8>, RuntimeError> {
    取字节值(v).ok_or_else(|| RuntimeError::new("TypeError", "需要字节串或文本"))
}

fn 校验和字节(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

// —— 压缩（gzip：存储块，RFC 1951 类型 00）——

fn 压缩数据(data: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = vec![
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
    ];
    let mut pos = 0usize;
    loop {
        let remain = data.len() - pos;
        let take = remain.min(65535);
        let final_block = take == remain;
        out.push(if final_block { 0x01 } else { 0x00 });
        let len = take as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(&data[pos..pos + take]);
        pos += take;
        if final_block {
            break;
        }
    }
    out.extend_from_slice(&校验和字节(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

fn 解压数据(data: &[u8]) -> Result<Vec<u8>, RuntimeError> {
    if data.len() < 18 || data[0] != 0x1f || data[1] != 0x8b || data[2] != 0x08 {
        return Err(RuntimeError::new("OSError", "不是有效的 gzip 数据"));
    }
    let flg = data[3];
    let mut pos = 10usize;
    if flg & 0x04 != 0 {
        if pos + 2 > data.len() {
            return Err(RuntimeError::new("OSError", "gzip 头部损坏"));
        }
        let xlen = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2 + xlen;
    }
    if flg & 0x08 != 0 {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x10 != 0 {
        while pos < data.len() && data[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if flg & 0x02 != 0 {
        pos += 2;
    }
    let mut out: Vec<u8> = Vec::new();
    loop {
        if pos >= data.len() {
            return Err(RuntimeError::new("OSError", "gzip 数据被截断"));
        }
        let hdr = data[pos];
        pos += 1;
        let final_block = hdr & 1 != 0;
        let btype = (hdr >> 1) & 0x03;
        if btype != 0 {
            return Err(RuntimeError::new("OSError", "暂不支持压缩的 gzip 块"));
        }
        if pos + 4 > data.len() {
            return Err(RuntimeError::new("OSError", "gzip 数据被截断"));
        }
        let len = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 4;
        if pos + len > data.len() {
            return Err(RuntimeError::new("OSError", "gzip 数据被截断"));
        }
        out.extend_from_slice(&data[pos..pos + len]);
        pos += len;
        if final_block {
            break;
        }
    }
    Ok(out)
}

fn 建压缩() -> Value {
    let mut b = ModBuilder::new();
    b.func("压缩", "compress", 压缩函数)
        .func("解压", "decompress", 解压函数)
        .func("压缩文件", "compress_file", 压缩文件)
        .func("解压文件", "decompress_file", 解压文件);
    b.finish("压缩")
}

fn 压缩函数(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = 字节值(&want(&args, 0)?)?;
    Ok(Value::Bytes(Rc::new(压缩数据(&data))))
}

fn 解压函数(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = 字节值(&want(&args, 0)?)?;
    Ok(Value::Bytes(Rc::new(解压数据(&data)?)))
}

fn 压缩文件(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst = string(&args, 1)?;
    let data = std::fs::read(&src).map_err(|e| {
        RuntimeError::new("OSError", format!("无法读取文件 “{}”：{}", src, e.kind()))
    })?;
    std::fs::write(&dst, 压缩数据(&data)).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", dst, e.kind()))
    })?;
    Ok(Value::None)
}

fn 解压文件(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst = string(&args, 1)?;
    let data = std::fs::read(&src).map_err(|e| {
        RuntimeError::new("OSError", format!("无法读取文件 “{}”：{}", src, e.kind()))
    })?;
    let raw = 解压数据(&data)?;
    std::fs::write(&dst, raw).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", dst, e.kind()))
    })?;
    Ok(Value::None)
}

// —— 压缩包（zip：仅存储模式）——

fn 压缩包打包(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = 校验和字节(data);
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn 取16位(data: &[u8], pos: usize) -> Option<u16> {
    if pos + 2 > data.len() {
        return None;
    }
    Some(u16::from_le_bytes([data[pos], data[pos + 1]]))
}

fn 取32位(data: &[u8], pos: usize) -> Option<u32> {
    if pos + 4 > data.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        data[pos],
        data[pos + 1],
        data[pos + 2],
        data[pos + 3],
    ]))
}

fn 压缩包条目(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, RuntimeError> {
    // 从目录末尾往前找 EOCD。
    let mut eocd = None;
    let mut i = data.len().saturating_sub(22);
    loop {
        if 取32位(data, i) == Some(0x0605_4b50) {
            eocd = Some(i);
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or_else(|| RuntimeError::new("OSError", "不是有效的 zip 数据"))?;
    let count = 取16位(data, eocd + 10).unwrap_or(0) as usize;
    let cd_offset = 取32位(data, eocd + 16).unwrap_or(0) as usize;
    let mut pos = cd_offset;
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for _ in 0..count {
        if 取32位(data, pos) != Some(0x0201_4b50) {
            return Err(RuntimeError::new("OSError", "zip 目录损坏"));
        }
        let method = 取16位(data, pos + 10).unwrap_or(0);
        let csize = 取32位(data, pos + 20).unwrap_or(0) as usize;
        let name_len = 取16位(data, pos + 28).unwrap_or(0) as usize;
        let extra_len = 取16位(data, pos + 30).unwrap_or(0) as usize;
        let comment_len = 取16位(data, pos + 32).unwrap_or(0) as usize;
        let local_off = 取32位(data, pos + 42).unwrap_or(0) as usize;
        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end > data.len() {
            return Err(RuntimeError::new("OSError", "zip 目录损坏"));
        }
        let name = String::from_utf8_lossy(&data[name_start..name_end]).to_string();
        let lname_len = 取16位(data, local_off + 26).unwrap_or(0) as usize;
        let lextra_len = 取16位(data, local_off + 28).unwrap_or(0) as usize;
        let data_start = local_off + 30 + lname_len + lextra_len;
        if data_start + csize > data.len() {
            return Err(RuntimeError::new("OSError", "zip 数据损坏"));
        }
        let raw = &data[data_start..data_start + csize];
        let body = if method == 0 {
            raw.to_vec()
        } else {
            return Err(RuntimeError::new("OSError", "暂不支持压缩的 zip 条目"));
        };
        out.push((name, body));
        pos = name_end + extra_len + comment_len;
    }
    Ok(out)
}

fn 建压缩包() -> Value {
    let mut b = ModBuilder::new();
    b.func("打包", "make_archive", 压缩包打包到)
        .func("条目", "namelist", 压缩包列表)
        .func("读条目", "read", 压缩包读)
        .func("写入文件", "write_archive", 压缩包写文件);
    b.finish("压缩包")
}

fn 压缩包打包到(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut i = 0usize;
    while i + 1 < args.len() {
        let data = 字节值(&args[i])?;
        let name = match &args[i + 1] {
            Value::Str(s) => s.to_string(),
            _ => return Err(RuntimeError::new("TypeError", "打包 需要 (内容, 名字) 成对出现")),
        };
        entries.push((name, data));
        i += 2;
    }
    Ok(Value::Bytes(Rc::new(压缩包打包(&entries))))
}

fn 压缩包列表(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = 字节值(&want(&args, 0)?)?;
    let entries = 压缩包条目(&data)?;
    let out: Vec<Value> = entries
        .into_iter()
        .map(|(name, body)| {
            let mut d = crate::值::PyDict::new();
            d.insert(text_value("名字"), text_value(name));
            d.insert(text_value("大小"), Value::Int(body.len() as i64));
            Value::new_dict(d)
        })
        .collect();
    Ok(Value::new_list(out))
}

fn 压缩包读(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = 字节值(&want(&args, 0)?)?;
    let name = string(&args, 1)?;
    let entries = 压缩包条目(&data)?;
    for (n, body) in entries {
        if n == name {
            return Ok(Value::Bytes(Rc::new(body)));
        }
    }
    Err(RuntimeError::new(
        "KeyError",
        format!("压缩包里没有条目 “{}”", name),
    ))
}

fn 压缩包写文件(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = 字节值(&want(&args, 0)?)?;
    let path = string(&args, 1)?;
    std::fs::write(&path, data).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(Value::None)
}

// —— 数据库（迷你 SQL）——

#[derive(Clone)]
struct DbTable {
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
}

#[derive(Clone, Default)]
struct DbState {
    tables: Vec<(String, DbTable)>,
}

thread_local! {
    static DB_STATES: std::cell::RefCell<Vec<(String, DbState)>> =
        std::cell::RefCell::new(Vec::new());
}

fn 数据库分词(sql: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in sql.chars() {
        if ch.is_whitespace() || ch == ',' || ch == '(' || ch == ')' {
            if !cur.is_empty() {
                out.push(cur.clone());
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn 数据库值(tok: &str) -> Value {
    if let Ok(i) = tok.parse::<i64>() {
        Value::Int(i)
    } else {
        text_value(tok)
    }
}

fn 数据行相等(row: &[Value], columns: &[String], cond_col: &str, cond_val: &Value) -> bool {
    match columns.iter().position(|c| c == cond_col) {
        Some(i) => row.get(i).map(|v| v == cond_val).unwrap_or(false),
        None => false,
    }
}

fn 数据库执行语句(state: &mut DbState, sql: &str) -> Result<Value, RuntimeError> {
    let toks = 数据库分词(sql);
    if toks.is_empty() {
        return Ok(Value::None);
    }
    match toks[0].as_str() {
        "建表" | "CREATE" => {
            if toks.len() < 3 {
                return Err(RuntimeError::new("DatabaseError", "建表 语法：建表 表名 (列1, 列2, ...)"));
            }
            let name = toks[1].clone();
            let columns: Vec<String> = toks[2..].to_vec();
            state.tables.retain(|(n, _)| *n != name);
            state.tables.push((
                name,
                DbTable {
                    columns,
                    rows: Vec::new(),
                },
            ));
            Ok(Value::None)
        }
        "插入" | "INSERT" => {
            if toks.len() < 4 {
                return Err(RuntimeError::new("DatabaseError", "插入 语法：插入 表名 (列1, 列2) 值 (v1, v2)"));
            }
            let name = toks[1].clone();
            let mut cols: Vec<String> = Vec::new();
            let mut i = 2usize;
            while i < toks.len() && toks[i] != "值" && toks[i] != "VALUES" && toks[i] != "values" {
                cols.push(toks[i].clone());
                i += 1;
            }
            i += 1;
            let vals: Vec<Value> = toks[i..].iter().map(|t| 数据库值(t)).collect();
            let table = state
                .tables
                .iter_mut()
                .find(|(n, _)| *n == name)
                .ok_or_else(|| RuntimeError::new("DatabaseError", format!("没有表 “{}”", name)))?
                .1
                .clone();
            let mut row: Vec<Value> = vec![Value::None; table.columns.len()];
            for (k, c) in cols.iter().enumerate() {
                if let Some(idx) = table.columns.iter().position(|x| x == c) {
                    if let Some(v) = vals.get(k) {
                        row[idx] = v.clone();
                    }
                }
            }
            for (n, t) in state.tables.iter_mut() {
                if *n == name {
                    t.rows.push(row.clone());
                }
            }
            Ok(Value::None)
        }
        "查询" | "SELECT" => {
            let mut cols: Vec<String> = Vec::new();
            let mut i = 1usize;
            while i < toks.len() && toks[i] != "从" && toks[i] != "FROM" && toks[i] != "from" {
                cols.push(toks[i].clone());
                i += 1;
            }
            i += 1;
            if i >= toks.len() {
                return Err(RuntimeError::new("DatabaseError", "查询 缺少表名"));
            }
            let name = toks[i].clone();
            i += 1;
            let mut cond: Option<(String, Value)> = None;
            if i + 2 < toks.len() && toks[i + 1] == "=" {
                cond = Some((toks[i].clone(), 数据库值(&toks[i + 2])));
            }
            let table = state
                .tables
                .iter()
                .find(|(n, _)| *n == name)
                .ok_or_else(|| RuntimeError::new("DatabaseError", format!("没有表 “{}”", name)))?
                .1
                .clone();
            let mut rows: Vec<Value> = Vec::new();
            for row in &table.rows {
                let keep = match &cond {
                    Some((c, v)) => 数据行相等(row, &table.columns, c, v),
                    None => true,
                };
                if !keep {
                    continue;
                }
                if cols.len() == 1 && (cols[0] == "*" || cols[0] == "全部") {
                    rows.push(Value::new_list(row.clone()));
                } else {
                    let mut out_row: Vec<Value> = Vec::new();
                    for c in &cols {
                        if let Some(idx) = table.columns.iter().position(|x| x == c) {
                            out_row.push(row.get(idx).cloned().unwrap_or(Value::None));
                        }
                    }
                    rows.push(Value::new_list(out_row));
                }
            }
            Ok(Value::new_list(rows))
        }
        "更新" | "UPDATE" => {
            if toks.len() < 4 {
                return Err(RuntimeError::new("DatabaseError", "更新 语法：更新 表名 设 列 = 值 ..."));
            }
            let name = toks[1].clone();
            let mut i = 2usize;
            if toks[i] == "设" || toks[i] == "SET" || toks[i] == "set" {
                i += 1;
            }
            let mut assigns: Vec<(String, Value)> = Vec::new();
            let mut cond: Option<(String, Value)> = None;
            while i < toks.len() {
                if i + 2 < toks.len() && toks[i + 1] == "=" {
                    // 判断这是赋值还是条件：条件出现在「赋值之后」的最后一个三元组。
                    if i + 3 >= toks.len() {
                        cond = Some((toks[i].clone(), 数据库值(&toks[i + 2])));
                        break;
                    } else {
                        assigns.push((toks[i].clone(), 数据库值(&toks[i + 2])));
                        i += 3;
                    }
                } else {
                    i += 1;
                }
            }
            for (n, t) in state.tables.iter_mut() {
                if *n == name {
                    for row in t.rows.iter_mut() {
                        let keep = match &cond {
                            Some((c, v)) => 数据行相等(row, &t.columns, c, v),
                            None => true,
                        };
                        if keep {
                            for (c, v) in &assigns {
                                if let Some(idx) = t.columns.iter().position(|x| x == c) {
                                    row[idx] = v.clone();
                                }
                            }
                        }
                    }
                }
            }
            Ok(Value::None)
        }
        "表名" | "TABLES" | "tables" => {
            let names: Vec<Value> = state
                .tables
                .iter()
                .map(|(n, _)| text_value(n.clone()))
                .collect();
            Ok(Value::new_list(names))
        }
        "清空" | "DROP" | "drop" => {
            if toks.len() >= 2 {
                let name = toks[1].clone();
                state.tables.retain(|(n, _)| *n != name);
            }
            Ok(Value::None)
        }
        other => Err(RuntimeError::new(
            "DatabaseError",
            format!("不支持的 SQL 语句 “{}”", other),
        )),
    }
}

fn 建数据库() -> Value {
    let mut b = ModBuilder::new();
    b.func("连接", "connect", 数据库连接)
        .func("执行", "execute", 数据库执行)
        .func("表名", "tables", 数据库表名);
    b.finish("数据库")
}

fn 数据库连接(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => ":内存:".to_string(),
    };
    let has = DB_STATES.with(|c| c.borrow().iter().any(|(n, _)| *n == name));
    if !has {
        DB_STATES.with(|c| c.borrow_mut().push((name.clone(), DbState::default())));
    }
    let mut d = crate::值::PyDict::new();
    d.insert(text_value("名字"), text_value(name));
    Ok(Value::new_dict(d))
}

fn 数据库名字(args: &[Value], i: usize) -> Result<String, RuntimeError> {
    match want(args, i)? {
        Value::Dict(d) => match d.borrow().get(&text_value("名字")) {
            Some(Value::Str(s)) => Ok(s.to_string()),
            _ => Err(RuntimeError::new("TypeError", "数据库连接缺少名字")),
        },
        Value::Str(s) => Ok(s.to_string()),
        _ => Err(RuntimeError::new("TypeError", "需要一个数据库连接")),
    }
}

fn 数据库执行(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 数据库名字(&args, 0)?;
    let sql = string(&args, 1)?;
    DB_STATES.with(|c| {
        let mut states = c.borrow_mut();
        let state = states
            .iter_mut()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| RuntimeError::new("DatabaseError", "连接已经失效"))?;
        数据库执行语句(&mut state.1, &sql)
    })
}

fn 数据库表名(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 数据库名字(&args, 0)?;
    DB_STATES.with(|c| {
        let states = c.borrow();
        let state = states
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| RuntimeError::new("DatabaseError", "连接已经失效"))?;
        let names: Vec<Value> = state
            .1
            .tables
            .iter()
            .map(|(n, _)| text_value(n.clone()))
            .collect();
        Ok(Value::new_list(names))
    })
}

// —— 线程（协作式排队执行）——

#[derive(Clone)]
struct Task {
    name: String,
    func: Value,
    args: Vec<Value>,
}

thread_local! {
    static THREAD_TASKS: std::cell::RefCell<Vec<Task>> = std::cell::RefCell::new(Vec::new());
    static THREAD_DONE: std::cell::RefCell<Vec<(String, Value)>> =
        std::cell::RefCell::new(Vec::new());
}

fn 建线程() -> Value {
    let mut b = ModBuilder::new();
    b.func("起线程", "Thread", 线程启动)
        .func("等待全部", "join_all", 线程等待全部)
        .func("等待线程", "join", 线程等待)
        .func("待运行", "pending", 线程待运行)
        .func("已结束", "finished", 线程已结束)
        .func("线程数", "active_count", 线程数)
        .func("睡眠", "sleep", 线程睡眠)
        .func("加锁", "Lock", 线程加锁);
    b.finish("线程")
}

fn 线程启动(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let func = want(&args, 0)?;
    let name = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        _ => format!("线程{}", THREAD_TASKS.with(|c| c.borrow().len() + 1)),
    };
    let call_args: Vec<Value> = args[2..].to_vec();
    THREAD_TASKS.with(|c| {
        c.borrow_mut().push(Task {
            name: name.clone(),
            func,
            args: call_args,
        })
    });
    Ok(text_value(name))
}

fn 线程运行一个(vm: &mut Vm, idx: usize) -> Result<(String, Value), RuntimeError> {
    let task = THREAD_TASKS.with(|c| c.borrow_mut().remove(idx));
    let r = vm.call_value(&task.func, task.args, vec![])?;
    THREAD_DONE.with(|c| c.borrow_mut().push((task.name.clone(), r.clone())));
    Ok((task.name, r))
}

fn 线程等待(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    if let Some(v) = THREAD_DONE.with(|c| {
        c.borrow()
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
    }) {
        return Ok(v);
    }
    let idx = THREAD_TASKS.with(|c| c.borrow().iter().position(|t| t.name == name));
    let idx = idx.ok_or_else(|| RuntimeError::new("RuntimeError", format!("没有线程 “{}”", name)))?;
    let (_, v) = 线程运行一个(vm, idx)?;
    Ok(v)
}

fn 线程等待全部(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    while THREAD_TASKS.with(|c| !c.borrow().is_empty()) {
        线程运行一个(vm, 0)?;
    }
    Ok(Value::None)
}

fn 线程待运行(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let names: Vec<Value> = THREAD_TASKS.with(|c| {
        c.borrow()
            .iter()
            .map(|t| text_value(t.name.clone()))
            .collect()
    });
    Ok(Value::new_list(names))
}

fn 线程已结束(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let names: Vec<Value> = THREAD_DONE.with(|c| {
        c.borrow()
            .iter()
            .map(|(n, _)| text_value(n.clone()))
            .collect()
    });
    Ok(Value::new_list(names))
}

fn 线程数(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = THREAD_TASKS.with(|c| c.borrow().len()) + THREAD_DONE.with(|c| c.borrow().len());
    Ok(Value::Int(n as i64))
}

fn 线程睡眠(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if let Some(Value::Float(secs)) = args.first() {
        let ms = (*secs * 1000.0) as u64;
        std::thread::sleep(std::time::Duration::from_millis(ms.min(5000)));
    }
    Ok(Value::None)
}

fn 线程加锁(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = crate::值::PyDict::new();
    d.insert(text_value("种类"), text_value("锁"));
    Ok(Value::new_dict(d))
}

// —— 网络套接字（内存模拟）——

struct SockState {
    name: String,
    addr: String,
    port: i64,
    inbox: Vec<Vec<u8>>,
    peer: Option<String>,
}

thread_local! {
    static SOCKS: std::cell::RefCell<Vec<Rc<std::cell::RefCell<SockState>>>> =
        std::cell::RefCell::new(Vec::new());
    static SOCK_SEQ: std::cell::Cell<usize> = std::cell::Cell::new(0);
}

fn 解析地址(addr: &str) -> (String, i64) {
    match addr.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse::<i64>().unwrap_or(0)),
        None => (addr.to_string(), 0),
    }
}

fn 套接字名字(args: &[Value], i: usize) -> Result<String, RuntimeError> {
    match want(args, i)? {
        Value::Str(s) => Ok(s.to_string()),
        Value::Dict(d) => match d.borrow().get(&text_value("名字")) {
            Some(Value::Str(s)) => Ok(s.to_string()),
            _ => Err(RuntimeError::new("TypeError", "套接字对象缺少名字")),
        },
        _ => Err(RuntimeError::new("TypeError", "需要一个套接字")),
    }
}

fn 套接字查找(name: &str) -> Option<Rc<std::cell::RefCell<SockState>>> {
    SOCKS.with(|c| {
        c.borrow()
            .iter()
            .find(|s| s.borrow().name == name)
            .cloned()
    })
}

fn 建套接字() -> Value {
    let mut b = ModBuilder::new();
    b.func("套接字", "socket", 套接字新建)
        .func("绑定", "bind", 套接字绑定)
        .func("连接", "connect", 套接字连接)
        .func("发送", "send", 套接字发送)
        .func("接收", "recv", 套接字接收)
        .func("取地址", "getsockname", 套接字取地址)
        .func("关闭", "close", 套接字关闭);
    b.finish("网络套接字")
}

fn 套接字新建(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let kind = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => "tcp".to_string(),
    };
    let seq = SOCK_SEQ.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    });
    let name = format!("套接字{}", seq);
    SOCKS.with(|c| {
        c.borrow_mut().push(Rc::new(std::cell::RefCell::new(SockState {
            name: name.clone(),
            addr: String::new(),
            port: 0,
            inbox: Vec::new(),
            peer: None,
        })))
    });
    let mut d = crate::值::PyDict::new();
    d.insert(text_value("名字"), text_value(name));
    d.insert(text_value("种类"), text_value(kind));
    Ok(Value::new_dict(d))
}

fn 套接字绑定(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    let addr = string(&args, 1)?;
    let (host, port) = 解析地址(&addr);
    if let Some(s) = 套接字查找(&name) {
        let mut st = s.borrow_mut();
        st.addr = host;
        st.port = port;
    }
    Ok(text_value(addr))
}

fn 套接字连接(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    let addr = string(&args, 1)?;
    if let Some(s) = 套接字查找(&name) {
        s.borrow_mut().peer = Some(addr.clone());
    }
    Ok(text_value(addr))
}

fn 套接字发送(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    let data = 字节值(&want(&args, 1)?)?;
    let peer = 套接字查找(&name).and_then(|s| s.borrow().peer.clone());
    let n = data.len() as i64;
    if let Some(peer_addr) = peer {
        let target = SOCKS.with(|c| {
            c.borrow()
                .iter()
                .find(|s| {
                    let st = s.borrow();
                    !st.addr.is_empty() && format!("{}:{}", st.addr, st.port) == peer_addr
                })
                .cloned()
        });
        if let Some(t) = target {
            t.borrow_mut().inbox.push(data);
        }
    }
    Ok(Value::Int(n))
}

fn 套接字接收(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    let s = 套接字查找(&name).ok_or_else(|| RuntimeError::new("OSError", "套接字已关闭"))?;
    let data = {
        let mut st = s.borrow_mut();
        if st.inbox.is_empty() {
            return Err(RuntimeError::new("OSError", "套接字没有可接收的数据"));
        }
        st.inbox.remove(0)
    };
    Ok(Value::Bytes(Rc::new(data)))
}

fn 套接字取地址(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    let s = 套接字查找(&name).ok_or_else(|| RuntimeError::new("OSError", "套接字已关闭"))?;
    let (host, port) = {
        let st = s.borrow();
        (st.addr.clone(), st.port)
    };
    let mut d = crate::值::PyDict::new();
    d.insert(text_value("地址"), text_value(format!("{}:{}", host, port)));
    d.insert(text_value("端口"), Value::Int(port));
    Ok(Value::new_dict(d))
}

fn 套接字关闭(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = 套接字名字(&args, 0)?;
    SOCKS.with(|c| c.borrow_mut().retain(|s| s.borrow().name != name));
    Ok(Value::None)
}

// —— 子进程 ——

fn 建子进程() -> Value {
    let mut b = ModBuilder::new();
    b.func("运行", "run", 子进程运行)
        .func("调用", "call", 子进程调用)
        .func("启动", "Popen", 子进程启动);
    b.finish("子进程")
}

fn 子进程运行(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cmd = string(&args, 0)?;
    let out = Command::new("cmd")
        .args(["/C", &cmd])
        .output()
        .map_err(|e| RuntimeError::new("OSError", format!("无法运行命令：{}", e)))?;
    let mut d = crate::值::PyDict::new();
    d.insert(text_value("返回码"), Value::Int(out.status.code().unwrap_or(-1) as i64));
    d.insert(
        text_value("输出"),
        text_value(String::from_utf8_lossy(&out.stdout).trim_end().to_string()),
    );
    d.insert(
        text_value("错误输出"),
        text_value(String::from_utf8_lossy(&out.stderr).trim_end().to_string()),
    );
    Ok(Value::new_dict(d))
}

fn 子进程调用(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let r = 子进程运行(vm, args)?;
    if let Value::Dict(d) = &r {
        return Ok(d.borrow().get(&text_value("返回码")).cloned().unwrap_or(Value::Int(-1)));
    }
    Ok(Value::Int(-1))
}

fn 子进程启动(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cmd = string(&args, 0)?;
    let child = Command::new("cmd")
        .args(["/C", &cmd])
        .spawn()
        .map_err(|e| RuntimeError::new("OSError", format!("无法启动命令：{}", e)))?;
    Ok(Value::Int(child.id() as i64))
}
