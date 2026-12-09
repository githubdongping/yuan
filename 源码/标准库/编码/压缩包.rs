use super::*;

pub(crate) fn 校验和字节(数据: &[u8]) -> u32 {
    let mut 校验值 = 0xFFFF_FFFFu32;
    for &b in 数据 {
        校验值 ^= b as u32;
        for _ in 0..8 {
            if 校验值 & 1 != 0 {
                校验值 = (校验值 >> 1) ^ 0xEDB8_8320;
            } else {
                校验值 >>= 1;
            }
        }
    }
    !校验值
}

// —— 压缩包（zip：仅存储模式）——

pub(crate) fn 压缩包打包(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut 输出: Vec<u8> = Vec::new();
    let mut 中央值: Vec<u8> = Vec::new();
    for (名称, 数据) in entries {
        let 偏移 = 输出.len() as u32;
        let 校验值 = 校验和字节(数据);
        输出.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        输出.extend_from_slice(&20u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(&校验值.to_le_bytes());
        输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        输出.extend_from_slice(&(名称.len() as u16).to_le_bytes());
        输出.extend_from_slice(&0u16.to_le_bytes());
        输出.extend_from_slice(名称.as_bytes());
        输出.extend_from_slice(数据);

        中央值.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        中央值.extend_from_slice(&20u16.to_le_bytes());
        中央值.extend_from_slice(&20u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&校验值.to_le_bytes());
        中央值.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        中央值.extend_from_slice(&(数据.len() as u32).to_le_bytes());
        中央值.extend_from_slice(&(名称.len() as u16).to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u16.to_le_bytes());
        中央值.extend_from_slice(&0u32.to_le_bytes());
        中央值.extend_from_slice(&偏移.to_le_bytes());
        中央值.extend_from_slice(名称.as_bytes());
    }
    let 代码段偏移 = 输出.len() as u32;
    let 代码段大小 = 中央值.len() as u32;
    输出.extend_from_slice(&中央值);
    输出.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    输出.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    输出.extend_from_slice(&代码段大小.to_le_bytes());
    输出.extend_from_slice(&代码段偏移.to_le_bytes());
    输出.extend_from_slice(&0u16.to_le_bytes());
    输出
}

pub(crate) fn 取16位(数据: &[u8], 位置: usize) -> Option<u16> {
    if 位置 + 2 > 数据.len() {
        return None;
    }
    Some(u16::from_le_bytes([数据[位置], 数据[位置 + 1]]))
}

pub(crate) fn 取32位(数据: &[u8], 位置: usize) -> Option<u32> {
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

pub(crate) fn 压缩包条目(数据: &[u8]) -> Result<Vec<(String, Vec<u8>)>, 运行时错误> {
    // 从目录末尾往前找 EOCD。
    let mut 中央目录 = None;
    let mut i = 数据.len().saturating_sub(22);
    loop {
        if 取32位(数据, i) == Some(0x0605_4b50) {
            中央目录 = Some(i);
            break;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    let 中央目录 = 中央目录.ok_or_else(|| 运行时错误::新建("OSError", "不是有效的 zip 数据"))?;
    let 计数 = 取16位(数据, 中央目录 + 10).unwrap_or(0) as usize;
    let 代码段偏移 = 取32位(数据, 中央目录 + 16).unwrap_or(0) as usize;
    let mut 位置 = 代码段偏移;
    let mut 输出: Vec<(String, Vec<u8>)> = Vec::new();
    for _ in 0..计数 {
        if 取32位(数据, 位置) != Some(0x0201_4b50) {
            return Err(运行时错误::新建("OSError", "zip 目录损坏"));
        }
        let 方法 = 取16位(数据, 位置 + 10).unwrap_or(0);
        let 常量大小 = 取32位(数据, 位置 + 20).unwrap_or(0) as usize;
        let 名称长度 = 取16位(数据, 位置 + 28).unwrap_or(0) as usize;
        let 额外值长度 = 取16位(数据, 位置 + 30).unwrap_or(0) as usize;
        let 注释长度 = 取16位(数据, 位置 + 32).unwrap_or(0) as usize;
        let 局部表偏移 = 取32位(数据, 位置 + 42).unwrap_or(0) as usize;
        let 名称起点 = 位置 + 46;
        let 名称结束 = 名称起点 + 名称长度;
        if 名称结束 > 数据.len() {
            return Err(运行时错误::新建("OSError", "zip 目录损坏"));
        }
        let 名称 = String::from_utf8_lossy(&数据[名称起点..名称结束]).to_string();
        let 逻辑名长度 = 取16位(数据, 局部表偏移 + 26).unwrap_or(0) as usize;
        let 剩余长度长度 = 取16位(数据, 局部表偏移 + 28).unwrap_or(0) as usize;
        let 数据起点 = 局部表偏移 + 30 + 逻辑名长度 + 剩余长度长度;
        if 数据起点 + 常量大小 > 数据.len() {
            return Err(运行时错误::新建("OSError", "zip 数据损坏"));
        }
        let 原文 = &数据[数据起点..数据起点 + 常量大小];
        let 主体 = if 方法 == 0 {
            原文.to_vec()
        } else {
            return Err(运行时错误::新建("OSError", "暂不支持压缩的 zip 条目"));
        };
        输出.push((名称, 主体));
        位置 = 名称结束 + 额外值长度 + 注释长度;
    }
    Ok(输出)
}

pub(crate) fn 建压缩包() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "make_archive", 压缩包打包到)
        .函数("条目", "namelist", 压缩包列表)
        .函数("读条目", "read", 压缩包读)
        .函数("写入文件", "write_archive", 压缩包写文件);
    b.完成("压缩包")
}

pub(crate) fn 压缩包打包到(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

pub(crate) fn 压缩包列表(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let entries = 压缩包条目(&数据)?;
    let 输出: Vec<值> = entries
        .into_iter()
        .map(|(名称, 主体)| {
            let mut d = crate::值模块::字典::新建();
            d.插入(文本值("名字"), 文本值(名称));
            d.插入(文本值("大小"), 值::整数(主体.len() as i64));
            值::新建字典(d)
        })
        .collect();
    Ok(值::新建列表(输出))
}

pub(crate) fn 压缩包读(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let 名称 = 字符串(&实参, 1)?;
    let entries = 压缩包条目(&数据)?;
    for (n, 主体) in entries {
        if n == 名称 {
            return Ok(值::字节串(Rc::new(主体)));
        }
    }
    Err(运行时错误::新建(
        "KeyError",
        format!("压缩包里没有条目 “{}”", 名称),
    ))
}

pub(crate) fn 压缩包写文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let path = 字符串(&实参, 1)?;
    std::fs::write(&path, 数据).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(值::空)
}
