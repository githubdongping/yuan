// ———————————————————————————————————————————————————————————
// 标准库补充：压缩包 / 压缩 / 数据库 / 线程 / 网络套接字 / 子进程
// ———————————————————————————————————————————————————————————
//
// 这些模块在 stdlib.rs 恢复时丢失，这里按测试用例 `75_压缩与数据库.y`
// 与 `76_线程与网络与子进程.y` 的契约重新实现。

use std::process::Command;

// —— 通用小工具 ——

fn 取字节值(v: &值) -> Option<Vec<u8>> {
    match v {
        值::字节串(b) => Some((**b).clone()),
        值::字节数组(b) => Some(b.borrow().clone()),
        值::文本(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    }
}

fn 字节值(v: &值) -> Result<Vec<u8>, 运行时错误> {
    取字节值(v).ok_or_else(|| 运行时错误::新建("TypeError", "需要字节串或文本"))
}

fn 校验和字节(数据: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in 数据 {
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

fn 压缩数据(数据: &[u8]) -> Vec<u8> {
    let mut 输出: Vec<u8> = vec![
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
    ];
    let mut 位置 = 0usize;
    loop {
        let remain = 数据.len() - 位置;
        let take = remain.min(65535);
        let final_block = take == remain;
        输出.push(if final_block { 0x01 } else { 0x00 });
        let len = take as u16;
        输出.extend_from_slice(&len.to_le_bytes());
        输出.extend_from_slice(&(!len).to_le_bytes());
        输出.extend_from_slice(&数据[位置..位置 + take]);
        位置 += take;
        if final_block {
            break;
        }
    }
    输出.extend_from_slice(&校验和字节(数据).to_le_bytes());
    输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
    输出
}

fn 解压数据(数据: &[u8]) -> Result<Vec<u8>, 运行时错误> {
    if 数据.len() < 18 || 数据[0] != 0x1f || 数据[1] != 0x8b || 数据[2] != 0x08 {
        return Err(运行时错误::新建("OSError", "不是有效的 gzip 数据"));
    }
    let flg = 数据[3];
    let mut 位置 = 10usize;
    if flg & 0x04 != 0 {
        if 位置 + 2 > 数据.len() {
            return Err(运行时错误::新建("OSError", "gzip 头部损坏"));
        }
        let xlen = u16::from_le_bytes([数据[位置], 数据[位置 + 1]]) as usize;
        位置 += 2 + xlen;
    }
    if flg & 0x08 != 0 {
        while 位置 < 数据.len() && 数据[位置] != 0 {
            位置 += 1;
        }
        位置 += 1;
    }
    if flg & 0x10 != 0 {
        while 位置 < 数据.len() && 数据[位置] != 0 {
            位置 += 1;
        }
        位置 += 1;
    }
    if flg & 0x02 != 0 {
        位置 += 2;
    }
    let mut 输出: Vec<u8> = Vec::new();
    loop {
        if 位置 >= 数据.len() {
            return Err(运行时错误::新建("OSError", "gzip 数据被截断"));
        }
        let hdr = 数据[位置];
        位置 += 1;
        let final_block = hdr & 1 != 0;
        let btype = (hdr >> 1) & 0x03;
        if btype != 0 {
            return Err(运行时错误::新建("OSError", "暂不支持压缩的 gzip 块"));
        }
        if 位置 + 4 > 数据.len() {
            return Err(运行时错误::新建("OSError", "gzip 数据被截断"));
        }
        let len = u16::from_le_bytes([数据[位置], 数据[位置 + 1]]) as usize;
        位置 += 4;
        if 位置 + len > 数据.len() {
            return Err(运行时错误::新建("OSError", "gzip 数据被截断"));
        }
        输出.extend_from_slice(&数据[位置..位置 + len]);
        位置 += len;
        if final_block {
            break;
        }
    }
    Ok(输出)
}

fn 建压缩() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("压缩", "compress", 压缩函数)
        .函数("解压", "decompress", 解压函数)
        .函数("压缩文件", "compress_file", 压缩文件)
        .函数("解压文件", "decompress_file", 解压文件);
    b.完成("压缩")
}

fn 压缩函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    Ok(值::字节串(Rc::new(压缩数据(&数据))))
}

fn 解压函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    Ok(值::字节串(Rc::new(解压数据(&数据)?)))
}

fn 压缩文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = 字符串(&实参, 0)?;
    let dst = 字符串(&实参, 1)?;
    let 数据 = std::fs::read(&来源).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件 “{}”：{}", 来源, e.kind()))
    })?;
    std::fs::write(&dst, 压缩数据(&数据)).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", dst, e.kind()))
    })?;
    Ok(值::空)
}

fn 解压文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = 字符串(&实参, 0)?;
    let dst = 字符串(&实参, 1)?;
    let 数据 = std::fs::read(&来源).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件 “{}”：{}", 来源, e.kind()))
    })?;
    let 原文 = 解压数据(&数据)?;
    std::fs::write(&dst, 原文).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", dst, e.kind()))
    })?;
    Ok(值::空)
}

// —— 压缩包（zip：仅存储模式）——

fn 压缩包打包(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut 输出: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (名称, 数据) in entries {
        let offset = 输出.len() as u32;
        let crc = 校验和字节(数据);
        输出.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        输出.extend_from_slice(&20u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&crc.to_le_bytes());
        输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        输出.extend_from_slice(&(名称.len() as u16).to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(名称.as_bytes());
        输出.extend_from_slice(数据);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        central.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        central.extend_from_slice(&(名称.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(名称.as_bytes());
    }
    let cd_offset = 输出.len() as u32;
    let cd_size = central.len() as u32;
    输出.extend_from_slice(&central);
    输出.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    输出.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    输出.extend_from_slice(&cd_size.to_le_bytes());
    输出.extend_from_slice(&cd_offset.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出
}

fn 取16位(数据: &[u8], 位置: usize) -> Option<u16> {
    if 位置 + 2 > 数据.len() {
        return None;
    }
    Some(u16::from_le_bytes([数据[位置], 数据[位置 + 1]]))
}

fn 取32位(数据: &[u8], 位置: usize) -> Option<u32> {
    if 位置 + 4 > 数据.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        数据[位置],
        数据[位置 + 1],
        数据[位置 + 2],
        数据[位置 + 3],
    ]))
}

fn 压缩包条目(数据: &[u8]) -> Result<Vec<(String, Vec<u8>)>, 运行时错误> {
    // 从目录末尾往前找 EOCD。
    let mut eocd = None;
    let mut i = 数据.len().saturating_sub(22);
    loop {
        if 取32位(数据, i) == Some(0x0605_4b50) {
            eocd = Some(i);
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or_else(|| 运行时错误::新建("OSError", "不是有效的 zip 数据"))?;
    let 计数 = 取16位(数据, eocd + 10).unwrap_or(0) as usize;
    let cd_offset = 取32位(数据, eocd + 16).unwrap_or(0) as usize;
    let mut 位置 = cd_offset;
    let mut 输出: Vec<(String, Vec<u8>)> = Vec::new();
    for _ in 0..计数 {
        if 取32位(数据, 位置) != Some(0x0201_4b50) {
            return Err(运行时错误::新建("OSError", "zip 目录损坏"));
        }
        let method = 取16位(数据, 位置 + 10).unwrap_or(0);
        let csize = 取32位(数据, 位置 + 20).unwrap_or(0) as usize;
        let name_len = 取16位(数据, 位置 + 28).unwrap_or(0) as usize;
        let extra_len = 取16位(数据, 位置 + 30).unwrap_or(0) as usize;
        let comment_len = 取16位(数据, 位置 + 32).unwrap_or(0) as usize;
        let local_off = 取32位(数据, 位置 + 42).unwrap_or(0) as usize;
        let name_start = 位置 + 46;
        let name_end = name_start + name_len;
        if name_end > 数据.len() {
            return Err(运行时错误::新建("OSError", "zip 目录损坏"));
        }
        let 名称 = String::from_utf8_lossy(&数据[name_start..name_end]).to_string();
        let lname_len = 取16位(数据, local_off + 26).unwrap_or(0) as usize;
        let lextra_len = 取16位(数据, local_off + 28).unwrap_or(0) as usize;
        let data_start = local_off + 30 + lname_len + lextra_len;
        if data_start + csize > 数据.len() {
            return Err(运行时错误::新建("OSError", "zip 数据损坏"));
        }
        let 原文 = &数据[data_start..data_start + csize];
        let body = if method == 0 {
            原文.to_vec()
        } else {
            return Err(运行时错误::新建("OSError", "暂不支持压缩的 zip 条目"));
        };
        输出.push((名称, body));
        位置 = name_end + extra_len + comment_len;
    }
    Ok(输出)
}

fn 建压缩包() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "make_archive", 压缩包打包到)
        .函数("条目", "namelist", 压缩包列表)
        .函数("读条目", "read", 压缩包读)
        .函数("写入文件", "write_archive", 压缩包写文件);
    b.完成("压缩包")
}

fn 压缩包打包到(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut i = 0usize;
    while i + 1 < 实参.len() {
        let 数据 = 字节值(&实参[i])?;
        let 名称 = match &实参[i + 1] {
            值::文本(s) => s.to_string(),
            _ => return Err(运行时错误::新建("TypeError", "打包 需要 (内容, 名字) 成对出现")),
        };
        entries.push((名称, 数据));
        i += 2;
    }
    Ok(值::字节串(Rc::new(压缩包打包(&entries))))
}

fn 压缩包列表(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let entries = 压缩包条目(&数据)?;
    let 输出: Vec<值> = entries
        .into_iter()
        .map(|(名称, body)| {
            let mut d = crate::值模块::字典::新建();
            d.插入(文本值("名字"), 文本值(名称));
            d.插入(文本值("大小"), 值::整数(body.len() as i64));
            值::新建字典(d)
        })
        .collect();
    Ok(值::新建列表(输出))
}

fn 压缩包读(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let 名称 = 字符串(&实参, 1)?;
    let entries = 压缩包条目(&数据)?;
    for (n, body) in entries {
        if n == 名称 {
            return Ok(值::字节串(Rc::new(body)));
        }
    }
    Err(运行时错误::新建(
        "KeyError",
        format!("压缩包里没有条目 “{}”", 名称),
    ))
}

fn 压缩包写文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let path = 字符串(&实参, 1)?;
    std::fs::write(&path, 数据).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(值::空)
}

// —— 数据库（迷你 SQL）——

#[derive(Clone)]
struct 数据库表 {
    列数: Vec<String>,
    行数: Vec<Vec<值>>,
}

#[derive(Clone, Default)]
struct 数据库状态 {
    表集: Vec<(String, 数据库表)>,
}

thread_local! {
    static 数据库状态: std::cell::RefCell<Vec<(String, 数据库状态)>> =
        std::cell::RefCell::new(Vec::new());
}

fn 数据库分词(sql: &str) -> Vec<String> {
    let mut 输出: Vec<String> = Vec::new();
    let mut 当前 = String::new();
    for 字符 in sql.chars() {
        if 字符.is_whitespace() || 字符 == ',' || 字符 == '(' || 字符 == ')' {
            if !当前.is_empty() {
                输出.push(当前.clone());
                当前.clear();
            }
        } else {
            当前.push(字符);
        }
    }
    if !当前.is_empty() {
        输出.push(当前);
    }
    输出
}

fn 数据库值(tok: &str) -> 值 {
    if let Ok(i) = tok.parse::<i64>() {
        值::整数(i)
    } else {
        文本值(tok)
    }
}

fn 数据行相等(行项: &[值], 列数: &[String], cond_col: &str, cond_val: &值) -> bool {
    match 列数.iter().position(|c| c == cond_col) {
        Some(i) => 行项.get(i).map(|v| v == cond_val).unwrap_or(false),
        None => false,
    }
}

fn 数据库执行语句(state: &mut 数据库状态, sql: &str) -> Result<值, 运行时错误> {
    let toks = 数据库分词(sql);
    if toks.is_empty() {
        return Ok(值::空);
    }
    match toks[0].as_str() {
        "建表" | "CREATE" => {
            if toks.len() < 3 {
                return Err(运行时错误::新建("DatabaseError", "建表 语法：建表 表名 (列1, 列2, ...)"));
            }
            let 名称 = toks[1].clone();
            let 列数: Vec<String> = toks[2..].to_vec();
            state.表集.retain(|(n, _)| *n != 名称);
            state.表集.push((
                名称,
                数据库表 {
                    列数,
                    行数: Vec::new(),
                },
            ));
            Ok(值::空)
        }
        "插入" | "INSERT" => {
            if toks.len() < 4 {
                return Err(运行时错误::新建("DatabaseError", "插入 语法：插入 表名 (列1, 列2) 值 (v1, v2)"));
            }
            let 名称 = toks[1].clone();
            let mut cols: Vec<String> = Vec::new();
            let mut i = 2usize;
            while i < toks.len() && toks[i] != "值" && toks[i] != "VALUES" && toks[i] != "values" {
                cols.push(toks[i].clone());
                i += 1;
            }
            i += 1;
            let 值集: Vec<值> = toks[i..].iter().map(|t| 数据库值(t)).collect();
            let 表 = state
                .表集
                .iter_mut()
                .find(|(n, _)| *n == 名称)
                .ok_or_else(|| 运行时错误::新建("DatabaseError", format!("没有表 “{}”", 名称)))?
                .1
                .clone();
            let mut 行项: Vec<值> = vec![值::空; 表.列数.len()];
            for (k, c) in cols.iter().enumerate() {
                if let Some(下标) = 表.列数.iter().position(|x| x == c) {
                    if let Some(v) = 值集.get(k) {
                        行项[下标] = v.clone();
                    }
                }
            }
            for (n, t) in state.表集.iter_mut() {
                if *n == 名称 {
                    t.行数.push(行项.clone());
                }
            }
            Ok(值::空)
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
                return Err(运行时错误::新建("DatabaseError", "查询 缺少表名"));
            }
            let 名称 = toks[i].clone();
            i += 1;
            let mut 条件: Option<(String, 值)> = None;
            if i + 2 < toks.len() && toks[i + 1] == "=" {
                条件 = Some((toks[i].clone(), 数据库值(&toks[i + 2])));
            }
            let 表 = state
                .表集
                .iter()
                .find(|(n, _)| *n == 名称)
                .ok_or_else(|| 运行时错误::新建("DatabaseError", format!("没有表 “{}”", 名称)))?
                .1
                .clone();
            let mut 行数: Vec<值> = Vec::new();
            for 行项 in &表.行数 {
                let keep = match &条件 {
                    Some((c, v)) => 数据行相等(行项, &表.列数, c, v),
                    None => true,
                };
                if !keep {
                    continue;
                }
                if cols.len() == 1 && (cols[0] == "*" || cols[0] == "全部") {
                    行数.push(值::新建列表(行项.clone()));
                } else {
                    let mut out_row: Vec<值> = Vec::new();
                    for c in &cols {
                        if let Some(下标) = 表.列数.iter().position(|x| x == c) {
                            out_row.push(行项.get(下标).cloned().unwrap_or(值::空));
                        }
                    }
                    行数.push(值::新建列表(out_row));
                }
            }
            Ok(值::新建列表(行数))
        }
        "更新" | "UPDATE" => {
            if toks.len() < 4 {
                return Err(运行时错误::新建("DatabaseError", "更新 语法：更新 表名 设 列 = 值 ..."));
            }
            let 名称 = toks[1].clone();
            let mut i = 2usize;
            if toks[i] == "设" || toks[i] == "SET" || toks[i] == "set" {
                i += 1;
            }
            let mut assigns: Vec<(String, 值)> = Vec::new();
            let mut 条件: Option<(String, 值)> = None;
            while i < toks.len() {
                if i + 2 < toks.len() && toks[i + 1] == "=" {
                    // 判断这是赋值还是条件：条件出现在「赋值之后」的最后一个三元组。
                    if i + 3 >= toks.len() {
                        条件 = Some((toks[i].clone(), 数据库值(&toks[i + 2])));
                        break;
                    } else {
                        assigns.push((toks[i].clone(), 数据库值(&toks[i + 2])));
                        i += 3;
                    }
                } else {
                    i += 1;
                }
            }
            for (n, t) in state.表集.iter_mut() {
                if *n == 名称 {
                    for 行项 in t.行数.iter_mut() {
                        let keep = match &条件 {
                            Some((c, v)) => 数据行相等(行项, &t.列数, c, v),
                            None => true,
                        };
                        if keep {
                            for (c, v) in &assigns {
                                if let Some(下标) = t.列数.iter().position(|x| x == c) {
                                    行项[下标] = v.clone();
                                }
                            }
                        }
                    }
                }
            }
            Ok(值::空)
        }
        "表名" | "TABLES" | "tables" => {
            let names: Vec<值> = state
                .表集
                .iter()
                .map(|(n, _)| 文本值(n.clone()))
                .collect();
            Ok(值::新建列表(names))
        }
        "清空" | "DROP" | "drop" => {
            if toks.len() >= 2 {
                let 名称 = toks[1].clone();
                state.表集.retain(|(n, _)| *n != 名称);
            }
            Ok(值::空)
        }
        其他 => Err(运行时错误::新建(
            "DatabaseError",
            format!("不支持的 SQL 语句 “{}”", 其他),
        )),
    }
}

fn 建数据库() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("连接", "connect", 数据库连接)
        .函数("执行", "execute", 数据库执行)
        .函数("表名", "tables", 数据库表名);
    b.完成("数据库")
}

fn 数据库连接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => ":内存:".to_string(),
    };
    let has = 数据库状态.with(|c| c.borrow().iter().any(|(n, _)| *n == 名称));
    if !has {
        数据库状态.with(|c| c.borrow_mut().push((名称.clone(), 数据库状态::default())));
    }
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("名字"), 文本值(名称));
    Ok(值::新建字典(d))
}

fn 数据库名字(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    match 取实参(实参, i)? {
        值::字典(d) => match d.borrow().取(&文本值("名字")) {
            Some(值::文本(s)) => Ok(s.to_string()),
            _ => Err(运行时错误::新建("TypeError", "数据库连接缺少名字")),
        },
        值::文本(s) => Ok(s.to_string()),
        _ => Err(运行时错误::新建("TypeError", "需要一个数据库连接")),
    }
}

fn 数据库执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 数据库名字(&实参, 0)?;
    let sql = 字符串(&实参, 1)?;
    数据库状态.with(|c| {
        let mut states = c.borrow_mut();
        let state = states
            .iter_mut()
            .find(|(n, _)| *n == 名称)
            .ok_or_else(|| 运行时错误::新建("DatabaseError", "连接已经失效"))?;
        数据库执行语句(&mut state.1, &sql)
    })
}

fn 数据库表名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 数据库名字(&实参, 0)?;
    数据库状态.with(|c| {
        let states = c.borrow();
        let state = states
            .iter()
            .find(|(n, _)| *n == 名称)
            .ok_or_else(|| 运行时错误::新建("DatabaseError", "连接已经失效"))?;
        let names: Vec<值> = state
            .1
            .表集
            .iter()
            .map(|(n, _)| 文本值(n.clone()))
            .collect();
        Ok(值::新建列表(names))
    })
}

// —— 线程（协作式排队执行）——

#[derive(Clone)]
struct 任务 {
    名称: String,
    函数值: 值,
    实参: Vec<值>,
}

thread_local! {
    static 线程任务: std::cell::RefCell<Vec<任务>> = std::cell::RefCell::new(Vec::new());
    static 线程已完成: std::cell::RefCell<Vec<(String, 值)>> =
        std::cell::RefCell::new(Vec::new());
}

fn 建线程() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("起线程", "Thread", 线程启动)
        .函数("等待全部", "join_all", 线程等待全部)
        .函数("等待线程", "join", 线程等待)
        .函数("待运行", "pending", 线程待运行)
        .函数("已结束", "已完成", 线程已结束)
        .函数("线程数", "active_count", 线程数)
        .函数("睡眠", "sleep", 线程睡眠)
        .函数("加锁", "Lock", 线程加锁);
    b.完成("线程")
}

fn 线程启动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数 = 取实参(&实参, 0)?;
    let 名称 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => format!("线程{}", 线程任务.with(|c| c.borrow().len() + 1)),
    };
    let call_args: Vec<值> = 实参[2..].to_vec();
    线程任务.with(|c| {
        c.borrow_mut().push(任务 {
            名称: 名称.clone(),
            函数值: 函数,
            实参: call_args,
        })
    });
    Ok(文本值(名称))
}

fn 线程运行一个(虚机: &mut 虚拟机, 下标: usize) -> Result<(String, 值), 运行时错误> {
    let task = 线程任务.with(|c| c.borrow_mut().remove(下标));
    let r = 虚机.调用值(&task.函数值, task.实参, vec![])?;
    线程已完成.with(|c| c.borrow_mut().push((task.名称.clone(), r.clone())));
    Ok((task.名称, r))
}

fn 线程等待(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    if let Some(v) = 线程已完成.with(|c| {
        c.borrow()
            .iter()
            .find(|(n, _)| *n == 名称)
            .map(|(_, v)| v.clone())
    }) {
        return Ok(v);
    }
    let 下标 = 线程任务.with(|c| c.borrow().iter().position(|t| t.名称 == 名称));
    let 下标 = 下标.ok_or_else(|| 运行时错误::新建("RuntimeError", format!("没有线程 “{}”", 名称)))?;
    let (_, v) = 线程运行一个(虚机, 下标)?;
    Ok(v)
}

fn 线程等待全部(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    while 线程任务.with(|c| !c.borrow().is_empty()) {
        线程运行一个(虚机, 0)?;
    }
    Ok(值::空)
}

fn 线程待运行(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let names: Vec<值> = 线程任务.with(|c| {
        c.borrow()
            .iter()
            .map(|t| 文本值(t.名称.clone()))
            .collect()
    });
    Ok(值::新建列表(names))
}

fn 线程已结束(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let names: Vec<值> = 线程已完成.with(|c| {
        c.borrow()
            .iter()
            .map(|(n, _)| 文本值(n.clone()))
            .collect()
    });
    Ok(值::新建列表(names))
}

fn 线程数(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let n = 线程任务.with(|c| c.borrow().len()) + 线程已完成.with(|c| c.borrow().len());
    Ok(值::整数(n as i64))
}

fn 线程睡眠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(值::浮点(secs)) = 实参.first() {
        let ms = (*secs * 1000.0) as u64;
        std::thread::sleep(std::time::Duration::from_millis(ms.min(5000)));
    }
    Ok(值::空)
}

fn 线程加锁(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("种类"), 文本值("锁"));
    Ok(值::新建字典(d))
}

// —— 网络套接字（内存模拟）——

struct 套接字状态 {
    名称: String,
    地址: String,
    端口: i64,
    收件箱: Vec<Vec<u8>>,
    对端: Option<String>,
}

thread_local! {
    static 套接字表: std::cell::RefCell<Vec<Rc<std::cell::RefCell<套接字状态>>>> =
        std::cell::RefCell::new(Vec::new());
    static 套接字号: std::cell::Cell<usize> = std::cell::Cell::new(0);
}

fn 解析地址(addr: &str) -> (String, i64) {
    match addr.rsplit_once(':') {
        Some((host, 端口)) => (host.to_string(), 端口.parse::<i64>().unwrap_or(0)),
        None => (addr.to_string(), 0),
    }
}

fn 套接字名字(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    match 取实参(实参, i)? {
        值::文本(s) => Ok(s.to_string()),
        值::字典(d) => match d.borrow().取(&文本值("名字")) {
            Some(值::文本(s)) => Ok(s.to_string()),
            _ => Err(运行时错误::新建("TypeError", "套接字对象缺少名字")),
        },
        _ => Err(运行时错误::新建("TypeError", "需要一个套接字")),
    }
}

fn 套接字查找(名称: &str) -> Option<Rc<std::cell::RefCell<套接字状态>>> {
    套接字表.with(|c| {
        c.borrow()
            .iter()
            .find(|s| s.borrow().名称 == 名称)
            .cloned()
    })
}

fn 建套接字() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("套接字", "socket", 套接字新建)
        .函数("绑定", "bind", 套接字绑定)
        .函数("连接", "connect", 套接字连接)
        .函数("发送", "send", 套接字发送)
        .函数("接收", "recv", 套接字接收)
        .函数("取地址", "getsockname", 套接字取地址)
        .函数("关闭", "close", 套接字关闭);
    b.完成("网络套接字")
}

fn 套接字新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 种类2 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => "tcp".to_string(),
    };
    let 序列值 = 套接字号.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    });
    let 名称 = format!("套接字{}", 序列值);
    套接字表.with(|c| {
        c.borrow_mut().push(Rc::new(std::cell::RefCell::new(套接字状态 {
            名称: 名称.clone(),
            地址: String::new(),
            端口: 0,
            收件箱: Vec::new(),
            对端: None,
        })))
    });
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("名字"), 文本值(名称));
    d.插入(文本值("种类"), 文本值(种类2));
    Ok(值::新建字典(d))
}

fn 套接字绑定(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let addr = 字符串(&实参, 1)?;
    let (host, 端口) = 解析地址(&addr);
    if let Some(s) = 套接字查找(&名称) {
        let mut 状态 = s.borrow_mut();
        状态.地址 = host;
        状态.端口 = 端口;
    }
    Ok(文本值(addr))
}

fn 套接字连接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let addr = 字符串(&实参, 1)?;
    if let Some(s) = 套接字查找(&名称) {
        s.borrow_mut().对端 = Some(addr.clone());
    }
    Ok(文本值(addr))
}

fn 套接字发送(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let 数据 = 字节值(&取实参(&实参, 1)?)?;
    let 对端 = 套接字查找(&名称).and_then(|s| s.borrow().对端.clone());
    let n = 数据.len() as i64;
    if let Some(peer_addr) = 对端 {
        let 目标 = 套接字表.with(|c| {
            c.borrow()
                .iter()
                .find(|s| {
                    let 状态 = s.borrow();
                    !状态.地址.is_empty() && format!("{}:{}", 状态.地址, 状态.端口) == peer_addr
                })
                .cloned()
        });
        if let Some(t) = 目标 {
            t.borrow_mut().收件箱.push(数据);
        }
    }
    Ok(值::整数(n))
}

fn 套接字接收(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let s = 套接字查找(&名称).ok_or_else(|| 运行时错误::新建("OSError", "套接字已关闭"))?;
    let 数据 = {
        let mut 状态 = s.borrow_mut();
        if 状态.收件箱.is_empty() {
            return Err(运行时错误::新建("OSError", "套接字没有可接收的数据"));
        }
        状态.收件箱.remove(0)
    };
    Ok(值::字节串(Rc::new(数据)))
}

fn 套接字取地址(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let s = 套接字查找(&名称).ok_or_else(|| 运行时错误::新建("OSError", "套接字已关闭"))?;
    let (host, 端口) = {
        let 状态 = s.borrow();
        (状态.地址.clone(), 状态.端口)
    };
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("地址"), 文本值(format!("{}:{}", host, 端口)));
    d.插入(文本值("端口"), 值::整数(端口));
    Ok(值::新建字典(d))
}

fn 套接字关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    套接字表.with(|c| c.borrow_mut().retain(|s| s.borrow().名称 != 名称));
    Ok(值::空)
}

// —— 子进程 ——

fn 建子进程() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("运行", "run", 子进程运行)
        .函数("调用", "call", 子进程调用)
        .函数("启动", "Popen", 子进程启动);
    b.完成("子进程")
}

fn 子进程运行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cmd = 字符串(&实参, 0)?;
    let 输出 = Command::new("cmd")
        .args(["/C", &cmd])
        .output()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法运行命令：{}", e)))?;
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("返回码"), 值::整数(输出.status.code().unwrap_or(-1) as i64));
    d.插入(
        文本值("输出"),
        文本值(String::from_utf8_lossy(&输出.stdout).trim_end().to_string()),
    );
    d.插入(
        文本值("错误输出"),
        文本值(String::from_utf8_lossy(&输出.stderr).trim_end().to_string()),
    );
    Ok(值::新建字典(d))
}

fn 子进程调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let r = 子进程运行(虚机, 实参)?;
    if let 值::字典(d) = &r {
        return Ok(d.borrow().取(&文本值("返回码")).cloned().unwrap_or(值::整数(-1)));
    }
    Ok(值::整数(-1))
}

fn 子进程启动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cmd = 字符串(&实参, 0)?;
    let 子项 = Command::new("cmd")
        .args(["/C", &cmd])
        .spawn()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法启动命令：{}", e)))?;
    Ok(值::整数(子项.id() as i64))
}
