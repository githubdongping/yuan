use super::*;

pub(crate) fn 字节_解码按名(b: &[u8], 编码: &str) -> Result<String, 运行时错误> {
    let 名 = 编码名归一(编码);
    match 名.as_str() {
        "utf8" | "u8" | "utf" => match std::str::from_utf8(b) {
            Ok(s) => Ok(s.to_string()),
            Err(_) => Err(运行时错误::新建(
                "Unicode解码错误",
                "解码：字节序列不是合法的 UTF-8",
            )),
        },
        "ascii" | "usascii" | "646" => {
            if b.is_ascii() {
                Ok(String::from_utf8_lossy(b).to_string())
            } else {
                Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：字节不在 ASCII 范围内",
                ))
            }
        }
        "latin1" | "iso88591" | "8859" => Ok(b.iter().map(|x| *x as char).collect()),
        "utf16le" | "utf16be" => {
            if b.len() % 2 != 0 {
                return Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：UTF-16 字节数必须是偶数",
                ));
            }
            let 单元: Vec<u16> = if 名 == "utf16le" {
                b.chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect()
            } else {
                b.chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect()
            };
            match String::from_utf16(&单元) {
                Ok(s) => Ok(s),
                Err(_) => Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：不是合法的 UTF-16",
                )),
            }
        }
        _ => Err(运行时错误::新建(
            "查找错误",
            &format!("未知编码：{}", 编码),
        )),
    }
}

pub(crate) fn 字节串_解码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "decode")?;
    let 编码 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None | Some(值::空) => "utf-8".to_string(),
        _ => "utf-8".to_string(),
    };
    Ok(文本值(字节_解码按名(&b, &编码)?))
}

pub(crate) fn 字节串_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "hex")?;
    let mut s = String::with_capacity(b.len() * 2);
    for x in b.iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(文本值(s))
}

pub(crate) fn 字节串_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "split")?;
    let 分隔符 = 取可选字节串(&实参, 1, "split")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&b, &分隔符, 最大分割数)?;
    let 列表项: Vec<值> = 片段集.into_iter().map(|p| 值::字节串(Rc::new(p))).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

pub(crate) fn 字节串_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "replace")?;
    let from = 取字节串(&实参, 1, "replace")?;
    let 终点 = 取字节串(&实参, 2, "replace")?;
    let 计数 = 取可选整数(&实参, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(值::字节串(b));
    }
    let mut 输出: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut 完成值 = 0i64;
    while i < b.len() {
        if (计数 < 0 || 完成值 < 计数)
            && i + from.len() <= b.len()
            && &b[i..i + from.len()] == from.as_slice()
        {
            输出.extend_from_slice(&终点);
            完成值 += 1;
            i += from.len();
        } else {
            输出.push(b[i]);
            i += 1;
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 去空白字节(c: u8, 集合值2: &Option<Vec<u8>>) -> bool {
    match 集合值2 {
        Some(s) => s.contains(&c),
        None => c.is_ascii_whitespace(),
    }
}

pub(crate) fn 去空白边界(b: &[u8], 集合值2: &Option<Vec<u8>>, 左侧值: bool, 右侧值: bool) -> (usize, usize) {
    let mut 起点 = 0usize;
    let mut 结束 = b.len();
    if 左侧值 {
        while 起点 < 结束 && 去空白字节(b[起点], 集合值2) {
            起点 += 1;
        }
    }
    if 右侧值 {
        while 结束 > 起点 && 去空白字节(b[结束 - 1], 集合值2) {
            结束 -= 1;
        }
    }
    (起点, 结束)
}

pub(crate) fn 字节串_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "strip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "strip")?;
    let (s, e) = 去空白边界(&b, &集合值2, true, true);
    Ok(值::字节串(Rc::new(b[s..e].to_vec())))
}

pub(crate) fn 字节串_去左空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "lstrip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "lstrip")?;
    let (s, _) = 去空白边界(&b, &集合值2, true, false);
    Ok(值::字节串(Rc::new(b[s..].to_vec())))
}

pub(crate) fn 字节串_去右空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rstrip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "rstrip")?;
    let (_, e) = 去空白边界(&b, &集合值2, false, true);
    Ok(值::字节串(Rc::new(b[..e].to_vec())))
}

pub(crate) fn 字节串_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "startswith")?;
    let p = 取字节串(&实参, 1, "startswith")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(
        e - s >= p.len() && &b[s..s + p.len()] == p.as_slice(),
    ))
}

pub(crate) fn 字节串_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "endswith")?;
    let p = 取字节串(&实参, 1, "endswith")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(
        e - s >= p.len() && &b[e - p.len()..e] == p.as_slice(),
    ))
}

pub(crate) fn 查找字节(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

pub(crate) fn 字节串_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "find")?;
    let p = 取字节串(&实参, 1, "find")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(
        在范围内查找(&b, &p, s, e, false).map(|i| i as i64).unwrap_or(-1),
    ))
}

pub(crate) fn 字节串_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rfind")?;
    let p = 取字节串(&实参, 1, "rfind")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(
        在范围内查找(&b, &p, s, e, true).map(|i| i as i64).unwrap_or(-1),
    ))
}

pub(crate) fn 字节串_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "count")?;
    let p = 取字节串(&实参, 1, "count")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    let 窗口值 = &b[s..e];
    if p.is_empty() {
        return Ok(值::整数(窗口值.len() as i64 + 1));
    }
    let mut n = 0i64;
    let mut i = 0usize;
    while i + p.len() <= 窗口值.len() {
        if &窗口值[i..i + p.len()] == p.as_slice() {
            n += 1;
            i += p.len();
        } else {
            i += 1;
        }
    }
    Ok(值::整数(n))
}

pub(crate) fn 字节串_转大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "upper")?;
    Ok(值::字节串(Rc::new(b.iter().map(|x| x.to_ascii_uppercase()).collect())))
}

pub(crate) fn 字节串_转小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "lower")?;
    Ok(值::字节串(Rc::new(b.iter().map(|x| x.to_ascii_lowercase()).collect())))
}

pub(crate) fn 字节串_只含数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isdigit")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_digit())))
}

pub(crate) fn 字节串_只含字母(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isalpha")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_alphabetic())))
}

pub(crate) fn 字节串_只含空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isspace")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_whitespace())))
}

pub(crate) fn 字节串_连接(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取字节串(&实参, 0, "join")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "join")?)?;
    let mut 输出: Vec<u8> = Vec::new();
    for (i, 迭代项) in 项目.iter().enumerate() {
        if i > 0 {
            输出.extend_from_slice(&分隔符);
        }
        match 迭代项 {
            值::字节串(b) => 输出.extend_from_slice(b),
            其他 => {
                return Err(类型错误(
                    "join",
                    format!("序列元素应当是字节串，而得到「{}」", 其他.类型名()),
                ))
            }
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节串_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rsplit")?;
    let 分隔符选项值 = 取可选字节串(&实参, 1, "rsplit")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = match &分隔符选项值 {
        None => 按空白分割(&b, -1),
        Some(分隔符) => {
            if 分隔符.is_empty() {
                return Err(运行时错误::新建("ValueError", "右分割：分隔符不能为空"));
            }
            let mut 输出: Vec<Vec<u8>> = Vec::new();
            let mut 当前: Vec<u8> = Vec::new();
            let mut i = 0usize;
            while i < b.len() {
                if i + 分隔符.len() <= b.len() && &b[i..i + 分隔符.len()] == 分隔符.as_slice() {
                    输出.push(std::mem::take(&mut 当前));
                    i += 分隔符.len();
                } else {
                    当前.push(b[i]);
                    i += 1;
                }
            }
            输出.push(当前);
            输出
        }
    };
    let 合并值 = if 最大分割数 < 0 {
        片段集
    } else {
        let 分隔符: &[u8] = 分隔符选项值.as_deref().unwrap_or(b" ");
        合并前段(片段集, (最大分割数 + 1) as usize, 分隔符)
    };
    let 列表项: Vec<值> = 合并值.into_iter().map(|p| 值::字节串(Rc::new(p))).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

pub(crate) fn 字节串_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "partition")?;
    let 分隔符 = 取字节串(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&b, &分隔符, false);
    Ok(值::元组(Rc::new(vec![
        值::字节串(Rc::new(x)),
        值::字节串(Rc::new(y)),
        值::字节串(Rc::new(z)),
    ])))
}

pub(crate) fn 字节串_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rpartition")?;
    let 分隔符 = 取字节串(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&b, &分隔符, true);
    Ok(值::元组(Rc::new(vec![
        值::字节串(Rc::new(x)),
        值::字节串(Rc::new(y)),
        值::字节串(Rc::new(z)),
    ])))
}

pub(crate) fn 字节串_分割行(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "splitlines")?;
    let 保留结尾 = matches!(实参.get(1), Some(值::布尔(true)));
    let mut 输出: Vec<值> = Vec::new();
    let mut 当前: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' || c == b'\r' {
            if 保留结尾 {
                当前.push(c);
            }
            if c == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                if 保留结尾 {
                    当前.push(b'\n');
                }
                i += 1;
            }
            输出.push(值::字节串(Rc::new(std::mem::take(&mut 当前))));
            i += 1;
        } else {
            当前.push(c);
            i += 1;
        }
    }
    if !当前.is_empty() {
        输出.push(值::字节串(Rc::new(当前)));
    }
    Ok(值::列表(Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 字节串_移除前缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "removeprefix")?;
    let p = 取字节串(&实参, 1, "removeprefix")?;
    let 其余 = if !p.is_empty() && b.starts_with(&p) { b[p.len()..].to_vec() } else { b.as_ref().clone() };
    Ok(值::字节串(Rc::new(其余)))
}

pub(crate) fn 字节串_移除后缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "removesuffix")?;
    let p = 取字节串(&实参, 1, "removesuffix")?;
    let 其余 = if !p.is_empty() && b.ends_with(&p) { b[..b.len() - p.len()].to_vec() } else { b.as_ref().clone() };
    Ok(值::字节串(Rc::new(其余)))
}

pub(crate) fn 字节串_居中(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "center")?;
    let (w, 填充字符) = 填充(&实参, "center")?;
    let n = b.len();
    if w <= n {
        return Ok(值::字节串(b));
    }
    let 左侧值 = (w - n) / 2;
    let 右侧值 = w - n - 左侧值;
    let mut 输出 = vec![填充字符; 左侧值];
    输出.extend_from_slice(&b);
    输出.extend(std::iter::repeat(填充字符).take(右侧值));
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节串_左对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "ljust")?;
    let (w, 填充字符) = 填充(&实参, "ljust")?;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let mut 输出 = b.as_ref().clone();
    输出.extend(std::iter::repeat(填充字符).take(w - b.len()));
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节串_右对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rjust")?;
    let (w, 填充字符) = 填充(&实参, "rjust")?;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let mut 输出 = vec![填充字符; w - b.len()];
    输出.extend_from_slice(&b);
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节串_补零(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "zfill")?;
    let w = 取整数(&实参, 1, "zfill")?.max(0) as usize;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let 填充值 = w - b.len();
    let (符号值, 主体) = match b.first() {
        Some(&c) if c == b'+' || c == b'-' => (vec![c], b[1..].to_vec()),
        _ => (Vec::new(), b.as_ref().clone()),
    };
    let mut 输出 = 符号值;
    输出.extend(std::iter::repeat(b'0').take(填充值));
    输出.extend_from_slice(&主体);
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节串_展开制表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "expandtabs")?;
    let 制表符 = 取可选整数(&实参, 1).unwrap_or(8).max(1) as usize;
    let mut 输出: Vec<u8> = Vec::new();
    let mut 列 = 0usize;
    for &c in b.iter() {
        match c {
            b'\n' | b'\r' => {
                输出.push(c);
                列 = 0;
            }
            b'\t' => {
                let n = 制表符 - (列 % 制表符);
                输出.extend(std::iter::repeat(b' ').take(n));
                列 += n;
            }
            _ => {
                输出.push(c);
                列 += 1;
            }
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 字节数组_添加(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "append")?;
    let x = 取字节数组字节(&实参, 1, "append")?;
    b.borrow_mut().push(x);
    Ok(值::空)
}

pub(crate) fn 字节数组_扩展(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "extend")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "extend")?)?;
    let mut 输出: Vec<u8> = Vec::with_capacity(项目.len());
    for 迭代项 in 项目 {
        输出.push(虚机.取字节(&迭代项)?);
    }
    b.borrow_mut().extend_from_slice(&输出);
    Ok(值::空)
}

pub(crate) fn 字节数组_插入(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "insert")?;
    let 下标 = 取整数(&实参, 1, "insert")?;
    let x = 取字节数组字节(&实参, 2, "insert")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    let 位置值 = if 下标 < 0 { (下标 + n).max(0) } else { 下标.min(n) };
    v.insert(位置值 as usize, x);
    Ok(值::空)
}

pub(crate) fn 字节数组_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "pop")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    if n == 0 {
        return Err(运行时错误::新建("IndexError", "pop 从空字节数组弹出"));
    }
    let 下标 = match 实参.get(1) {
        Some(值::整数(i)) => *i,
        Some(其他) => {
            return Err(类型错误(
                "pop",
                format!("索引应当是整数，而得到「{}」", 其他.类型名()),
            ))
        }
        None => -1,
    };
    let 位置值 = if 下标 < 0 { 下标 + n } else { 下标 };
    if 位置值 < 0 || 位置值 >= n {
        return Err(运行时错误::新建("IndexError", format!("pop 索引越界：{}", 下标)));
    }
    let x = v.remove(位置值 as usize);
    Ok(值::整数(x as i64))
}

pub(crate) fn 字节数组_移除(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "remove")?;
    let x = 取字节数组字节(&实参, 1, "remove")?;
    let mut v = b.borrow_mut();
    match v.iter().position(|&c| c == x) {
        Some(i) => {
            v.remove(i);
            Ok(值::空)
        }
        None => Err(运行时错误::新建("ValueError", "remove：字节数组里没有这个值")),
    }
}

pub(crate) fn 字节数组_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取字节数组(&实参, "clear")?.borrow_mut().clear();
    Ok(值::空)
}

pub(crate) fn 字节数组_反转(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取字节数组(&实参, "reverse")?.borrow_mut().reverse();
    Ok(值::空)
}

pub(crate) fn 字节数组_排序(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "sort")?;
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    let mut 反转值 = false;
    for (k, v) in 关键字 {
        if k == "负序" {
            反转值 = matches!(v, 值::布尔(true));
        } else if k == "键" || k == "逆" {
            return Err(类型错误("sort", format!("尚不支持关键字参数 “{}”", k)));
        }
    }
    b.borrow_mut().sort();
    if 反转值 {
        b.borrow_mut().reverse();
    }
    Ok(值::空)
}

pub(crate) fn 字节数组_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "copy")?;
    let 输出 = b.borrow().clone();
    Ok(值::字节数组(Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 字节数组_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "count")?;
    let x = 取字节数组字节(&实参, 1, "count")?;
    let n = b.borrow().iter().filter(|&&c| c == x).count() as i64;
    Ok(值::整数(n))
}

pub(crate) fn 字节数组_索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "index")?;
    let x = 取字节数组字节(&实参, 1, "index")?;
    let v = b.borrow();
    let n = v.len() as i64;
    let mut 起点 = 实参.get(2).map(|_| 取整数(&实参, 2, "index")).transpose()?.unwrap_or(0);
    let mut 结束 = 实参.get(3).map(|_| 取整数(&实参, 3, "index")).transpose()?.unwrap_or(n);
    if 起点 < 0 {
        起点 += n;
    }
    if 结束 < 0 {
        结束 += n;
    }
    let 起点 = 起点.max(0) as usize;
    let 结束 = (结束.max(0) as usize).min(v.len());
    if 起点 < 结束 {
        if let Some(i) = v[起点..结束].iter().position(|&c| c == x) {
            return Ok(值::整数((起点 + i) as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "index：字节数组里没有这个值"))
}

pub(crate) fn 字节数组_解码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "decode")?;
    let r = match std::str::from_utf8(&b.borrow()) {
        Ok(s) => Ok(文本值(s.to_string())),
        Err(_) => Err(运行时错误::新建(
            "UnicodeDecodeError",
            "解码：字节序列不是合法的 UTF-8",
        )),
    };
    r
}

pub(crate) fn 字节数组_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "hex")?;
    let mut s = String::with_capacity(b.borrow().len() * 2);
    for x in b.borrow().iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(文本值(s))
}

pub(crate) fn 字节数组_包装(v: Vec<u8>) -> 值 {
    值::字节数组(Rc::new(std::cell::RefCell::new(v)))
}

pub(crate) fn 字节数组_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "split")?.borrow().clone();
    let 分隔符 = 取可选字节串(&实参, 1, "split")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&字节值, &分隔符, 最大分割数)?;
    let 列表项: Vec<值> = 片段集.into_iter().map(字节数组_包装).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

pub(crate) fn 字节数组_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rsplit")?.borrow().clone();
    let 分隔符选项值 = 取可选字节串(&实参, 1, "rsplit")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&字节值, &分隔符选项值, -1)?;
    let 合并值 = if 最大分割数 < 0 {
        片段集
    } else {
        合并前段(片段集, (最大分割数 + 1) as usize, 分隔符选项值.as_deref().unwrap_or(b" "))
    };
    let 列表项: Vec<值> = 合并值.into_iter().map(字节数组_包装).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

pub(crate) fn 字节数组_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "partition")?.borrow().clone();
    let 分隔符 = 取字节串(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&字节值, &分隔符, false);
    Ok(值::元组(Rc::new(vec![字节数组_包装(x), 字节数组_包装(y), 字节数组_包装(z)])))
}

pub(crate) fn 字节数组_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rpartition")?.borrow().clone();
    let 分隔符 = 取字节串(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&字节值, &分隔符, true);
    Ok(值::元组(Rc::new(vec![字节数组_包装(x), 字节数组_包装(y), 字节数组_包装(z)])))
}

pub(crate) fn 字节数组_分割行(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "splitlines")?.borrow().clone();
    let 保留结尾 = matches!(实参.get(1), Some(值::布尔(true)));
    let mut 输出: Vec<值> = Vec::new();
    let mut 当前: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < 字节值.len() {
        let c = 字节值[i];
        if c == b'\n' || c == b'\r' {
            if 保留结尾 {
                当前.push(c);
            }
            if c == b'\r' && i + 1 < 字节值.len() && 字节值[i + 1] == b'\n' {
                if 保留结尾 {
                    当前.push(b'\n');
                }
                i += 1;
            }
            输出.push(字节数组_包装(std::mem::take(&mut 当前)));
            i += 1;
        } else {
            当前.push(c);
            i += 1;
        }
    }
    if !当前.is_empty() {
        输出.push(字节数组_包装(当前));
    }
    Ok(值::列表(Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 字节数组_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "strip")?.borrow().clone();
    let 集合值2 = 取可选字节串(&实参, 1, "strip")?;
    let (s, e) = 去空白边界(&字节值, &集合值2, true, true);
    Ok(字节数组_包装(字节值[s..e].to_vec()))
}

pub(crate) fn 字节数组_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "replace")?.borrow().clone();
    let from = 取字节串(&实参, 1, "replace")?;
    let 终点 = 取字节串(&实参, 2, "replace")?;
    let 计数 = 取可选整数(&实参, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(字节数组_包装(字节值));
    }
    let mut 输出: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut 完成值 = 0i64;
    while i < 字节值.len() {
        if (计数 < 0 || 完成值 < 计数) && i + from.len() <= 字节值.len() && &字节值[i..i + from.len()] == from.as_slice() {
            输出.extend_from_slice(&终点);
            i += from.len();
            完成值 += 1;
        } else {
            输出.push(字节值[i]);
            i += 1;
        }
    }
    Ok(字节数组_包装(输出))
}

pub(crate) fn 字节数组_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "find")?.borrow().clone();
    let p = 取字节串(&实参, 1, "find")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(在范围内查找(&字节值, &p, s, e, false).map(|i| i as i64).unwrap_or(-1)))
}

pub(crate) fn 字节数组_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rfind")?.borrow().clone();
    let p = 取字节串(&实参, 1, "rfind")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(在范围内查找(&字节值, &p, s, e, true).map(|i| i as i64).unwrap_or(-1)))
}

pub(crate) fn 字节数组_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "startswith")?.borrow().clone();
    let p = 取字节串(&实参, 1, "startswith")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(e - s >= p.len() && &字节值[s..s + p.len()] == p.as_slice()))
}

pub(crate) fn 字节数组_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "endswith")?.borrow().clone();
    let p = 取字节串(&实参, 1, "endswith")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(e - s >= p.len() && &字节值[e - p.len()..e] == p.as_slice()))
}

pub(crate) fn 字节数组_连接(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取字节数组(&实参, "join")?.borrow().clone();
    let 项目 = match 取实参(&实参, 1, "join")? {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(类型错误(
                "join",
                format!("连接的第二参数应当是列表或元组，而得到「{}」", 其他.类型名()),
            ))
        }
    };
    let mut 输出: Vec<u8> = Vec::new();
    for (i, item) in 项目.iter().enumerate() {
        if i > 0 {
            输出.extend_from_slice(&分隔符);
        }
        输出.extend_from_slice(&取字节串(std::slice::from_ref(item), 0, "join")?);
    }
    Ok(字节数组_包装(输出))
}

pub(crate) fn 内存视图_对象(v: &值) -> Result<Rc<crate::值模块::内存视图对象>, 运行时错误> {
    match v {
        值::内存视图(m) => Ok(m.clone()),
        _ => Err(运行时错误::新建("TypeError", "需要内存视图实参")),
    }
}

pub(crate) fn 内存视图_转字节串(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let bytes = m.转字节串();
    Ok(值::字节串(Rc::new(bytes)))
}

pub(crate) fn 内存视图_嵌套(项目: &[值], 维度集: &[usize], 位置: &mut usize) -> 值 {
    if 维度集.is_empty() {
        let v = 项目.get(*位置).cloned().unwrap_or(值::空);
        *位置 += 1;
        return v;
    }
    let mut 输出 = Vec::with_capacity(维度集[0]);
    for _ in 0..维度集[0] {
        输出.push(内存视图_嵌套(项目, &维度集[1..], 位置));
    }
    值::列表(Rc::new(std::cell::RefCell::new(输出)))
}

pub(crate) fn 内存视图_转列表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(m.转列表())
}

/// `内存视图.转换(格式, 形状?)`：返回**新的内存视图**（带 format/itemsize/shape）。
pub(crate) fn 内存视图_转换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "“转换”需要格式字符串")),
    };
    let (format, itemsize) = 解析_内存视图格式(&fmt)?;
    let 元素数 = m.字节数 / itemsize;
    if 元素数 * itemsize != m.字节数 {
        return Err(运行时错误::新建(
            "ValueError",
            "“转换”的字节长度不是元素大小的整数倍",
        ));
    }
    let 形状2: Vec<usize> = match 实参.get(2) {
        Some(值::列表(l)) => {
            let l = l.borrow();
            let mut 维度集 = Vec::with_capacity(l.len());
            for d in l.iter() {
                match d.取整数() {
                    Some(n) if n >= 0 => 维度集.push(n as usize),
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            维度集
        }
        Some(值::元组(tup)) => {
            let mut 维度集 = Vec::with_capacity(tup.len());
            for d in tup.iter() {
                match d.取整数() {
                    Some(n) if n >= 0 => 维度集.push(n as usize),
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            维度集
        }
        Some(值::空) | None => vec![元素数],
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“转换”的形状必须是正整数列表",
            ))
        }
    };
    let 合计: usize = 形状2.iter().product();
    if 合计 * itemsize != m.字节数 {
        return Err(运行时错误::新建(
            "ValueError",
            "“转换”的形状与字节长度不匹配",
        ));
    }
    Ok(值::内存视图(Rc::new(crate::值模块::内存视图对象::连续(
        m.缓冲.clone(),
        m.偏移,
        format,
        itemsize,
        形状2,
    ))))
}

pub(crate) fn 内存视图_格式化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::文本(m.格式.clone()))
}

pub(crate) fn 内存视图_项目大小(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::整数(m.项大小 as i64))
}

pub(crate) fn 内存视图_形状(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let 形状2: Vec<值> = if m.形状.is_empty() {
        vec![值::整数(m.长度() as i64)]
    } else {
        m.形状.iter().map(|d| 值::整数(*d as i64)).collect()
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(形状2))))
}

pub(crate) fn 内存视图_字节数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::整数(m.字节数 as i64))
}

/// 内存视图是否按 C 顺序连续（最后一维步长 = 项大小，逐维乘积递增）。
pub(crate) fn 内存视图_是否C连续(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::布尔(c连续(&m)))
}

/// 内存视图是否按 Fortran 顺序连续（第一维步长 = 项大小）。
pub(crate) fn 内存视图_是否F连续(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::布尔(f连续(&m)))
}

fn 形状2(m: &crate::值模块::内存视图对象) -> Vec<usize> {
    if m.形状.is_empty() {
        vec![m.长度()]
    } else {
        m.形状.clone()
    }
}

pub(crate) fn c连续(m: &crate::值模块::内存视图对象) -> bool {
    let 形 = 形状2(m);
    if 形.len() <= 1 {
        return true;
    }
    let mut 期望 = m.项大小 as isize;
    for i in (0..形.len()).rev() {
        if m.步长.get(i).copied().unwrap_or(0) != 期望 {
            return false;
        }
        期望 *= 形[i] as isize;
    }
    true
}

pub(crate) fn f连续(m: &crate::值模块::内存视图对象) -> bool {
    let 形 = 形状2(m);
    if 形.len() <= 1 {
        return true;
    }
    let mut 期望 = m.项大小 as isize;
    for i in 0..形.len() {
        if m.步长.get(i).copied().unwrap_or(0) != 期望 {
            return false;
        }
        期望 *= 形[i] as isize;
    }
    true
}

/// `内存视图.转只读()`：返回一个不可写的新视图（共享同一块缓冲）。
pub(crate) fn 内存视图_转只读(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let mut 新 = (*m).clone();
    新.可写 = false;
    Ok(值::内存视图(Rc::new(新)))
}

/// `内存视图.释放()`：CPython 3.13 之后视图不可再用；这里把长度清零以表达「已释放」。
pub(crate) fn 内存视图_释放(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // CPython 3.13 之后释放过的视图再访问会报错；这里只做「标记」不做，
    // 保持与旧版本一致：释放是空操作（视图仍可读）。
    let _ = 内存视图_对象(&实参[0])?;
    Ok(值::空)
}

pub(crate) fn 内存视图_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let mut 输出 = String::with_capacity(m.字节数 * 2);
    for x in m.缓冲.borrow()[m.偏移..m.偏移 + m.字节数].iter() {
        输出.push_str(&format!("{:02x}", x));
    }
    Ok(值::文本(Rc::from(输出.as_str())))
}


/// 只含 ASCII 可见/控制字符（0..=127）。
pub(crate) fn 字节串_是否ASCII(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isascii")?;
    Ok(值::布尔(b.iter().all(|x| *x < 0x80)))
}

pub(crate) fn 字节串_小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "islower")?;
    let 有小写 = b.iter().any(|x| x.is_ascii_lowercase());
    let 无大写 = b.iter().all(|x| !x.is_ascii_uppercase());
    Ok(值::布尔(有小写 && 无大写))
}

pub(crate) fn 字节串_大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isupper")?;
    let 有大写 = b.iter().any(|x| x.is_ascii_uppercase());
    let 无小写 = b.iter().all(|x| !x.is_ascii_lowercase());
    Ok(值::布尔(有大写 && 无小写))
}

pub(crate) fn 字节串_只含字母数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isalnum")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_alphanumeric())))
}

pub(crate) fn 字节串_词首大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "istitle")?;
    let mut 上一个是字母 = false;
    let mut 有小写 = false;
    let mut 有大写 = false;
    for x in b.iter() {
        if x.is_ascii_alphabetic() {
            if 上一个是字母 {
                if x.is_ascii_uppercase() {
                    return Ok(值::布尔(false));
                }
                有小写 = true;
            } else {
                if x.is_ascii_lowercase() {
                    return Ok(值::布尔(false));
                }
                有大写 = true;
            }
            上一个是字母 = true;
        } else {
            上一个是字母 = false;
        }
    }
    Ok(值::布尔(有大写 && 有小写))
}

pub(crate) fn 字节串_首字母大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "capitalize")?;
    let mut 结果 = b.as_ref().clone();
    for (i, x) in 结果.iter_mut().enumerate() {
        *x = if i == 0 { x.to_ascii_uppercase() } else { x.to_ascii_lowercase() };
    }
    Ok(值::字节串(std::rc::Rc::new(结果)))
}

pub(crate) fn 字节串_大小写互换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "swapcase")?;
    let 结果: Vec<u8> = b
        .iter()
        .map(|x| {
            if x.is_ascii_lowercase() {
                x.to_ascii_uppercase()
            } else if x.is_ascii_uppercase() {
                x.to_ascii_lowercase()
            } else {
                *x
            }
        })
        .collect();
    Ok(值::字节串(std::rc::Rc::new(结果)))
}

pub(crate) fn 字节串_每词首字母大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "title")?;
    let mut 结果 = b.as_ref().clone();
    let mut 上一个是字母 = false;
    for x in 结果.iter_mut() {
        if x.is_ascii_alphabetic() {
            *x = if 上一个是字母 {
                x.to_ascii_lowercase()
            } else {
                x.to_ascii_uppercase()
            };
            上一个是字母 = true;
        } else {
            上一个是字母 = false;
        }
    }
    Ok(值::字节串(std::rc::Rc::new(结果)))
}

pub(crate) fn 字节串_索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "index")?;
    let 子 = 取字节串(&实参, 1, "index")?;
    if 子.is_empty() {
        return Ok(值::整数(0));
    }
    match b.windows(子.len()).position(|w| w == 子.as_slice()) {
        Some(p) => Ok(值::整数(p as i64)),
        None => Err(运行时错误::新建("ValueError", "子串不存在")),
    }
}

pub(crate) fn 字节串_右索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rindex")?;
    let 子 = 取字节串(&实参, 1, "rindex")?;
    if 子.is_empty() {
        return Ok(值::整数(b.len() as i64));
    }
    match b.windows(子.len()).rposition(|w| w == 子.as_slice()) {
        Some(p) => Ok(值::整数(p as i64)),
        None => Err(运行时错误::新建("ValueError", "子串不存在")),
    }
}

pub(crate) fn 字节串_从十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = crate::标准库::字符串(&实参, 0)?;
    let 清理: String = 文本.chars().filter(|c| !c.is_whitespace()).collect();
    if 清理.len() % 2 != 0 {
        return Err(运行时错误::新建("ValueError", "从十六进制：十六进制字符串长度必须是偶数"));
    }
    let mut 输出 = Vec::with_capacity(清理.len() / 2);
    let 字节 = 清理.as_bytes();
    for i in (0..字节.len()).step_by(2) {
        let 片段 = std::str::from_utf8(&字节[i..i + 2]).unwrap_or("");
        match u8::from_str_radix(片段, 16) {
            Ok(v) => 输出.push(v),
            Err(_) => {
                return Err(运行时错误::新建(
                    "ValueError",
                    "从十六进制：含非十六进制字符",
                ))
            }
        }
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}

pub(crate) fn 字节串_转换表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 源 = 取字节串(&实参, 1, "maketrans")?;
    let 目标 = 取字节串(&实参, 2, "maketrans")?;
    if 源.len() != 目标.len() {
        return Err(运行时错误::新建(
            "ValueError",
            "maketrans：两个参数的长度必须一样",
        ));
    }
    let mut 表: Vec<u8> = (0..=255u8).collect();
    for (i, 原) in 源.iter().enumerate() {
        表[*原 as usize] = 目标[i];
    }
    Ok(值::字节串(std::rc::Rc::new(表)))
}

pub(crate) fn 字节串_翻译(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 取字节串(&实参, 0, "translate")?;
    let 表 = 取字节串(&实参, 1, "translate")?;
    if 表.len() != 256 {
        return Err(运行时错误::新建(
            "ValueError",
            "translate：转换表必须是 256 字节",
        ));
    }
    let 结果: Vec<u8> = 数据.iter().map(|b| 表[*b as usize]).collect();
    Ok(值::字节串(std::rc::Rc::new(结果)))
}
