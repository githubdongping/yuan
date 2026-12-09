// —— 结构化（struct 子集：打包 / 解包） ——

use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum 结构化字节序 {
    小端,
    大端,
}

#[derive(Clone)]
pub(crate) enum 结构化项 {
    数值(char, usize),
    文本(usize),
    填充(usize),
    布尔(usize),
}

pub(crate) fn 结构化格式(fmt: &str) -> Result<(结构化字节序, Vec<结构化项>), 运行时错误> {
    let chars: Vec<char> = fmt.chars().filter(|c| !c.is_whitespace()).collect();
    let mut i = 0;
    let mut 顺序值 = 结构化字节序::小端;
    if let Some(&c) = chars.first() {
        match c {
            '<' => {
                顺序值 = 结构化字节序::小端;
                i = 1;
            }
            '>' | '!' => {
                顺序值 = 结构化字节序::大端;
                i = 1;
            }
            '=' => i = 1,
            _ => {}
        }
    }
    let mut 项目 = Vec::new();
    while i < chars.len() {
        let mut 计数 = String::new();
        while i < chars.len() && chars[i].is_ascii_digit() {
            计数.push(chars[i]);
            i += 1;
        }
        let n: usize = if 计数.is_empty() { 1 } else { 计数.parse().unwrap_or(1) };
        if i >= chars.len() {
            break;
        }
        let c = chars[i];
        i += 1;
        match c {
            'b' | 'B' | 'h' | 'H' | 'i' | 'I' | 'q' | 'Q' | 'f' | 'd' => 项目.push(结构化项::数值(c, n)),
            's' => 项目.push(结构化项::文本(n)),
            'x' => 项目.push(结构化项::填充(n)),
            '?' => 项目.push(结构化项::布尔(n)),
            其他 => return Err(运行时错误::新建("ValueError", format!("结构化 不支持的格式字符：{}", 其他))),
        }
    }
    Ok((顺序值, 项目))
}

pub(crate) fn 结构化写数字(输出: &mut Vec<u8>, 顺序值: 结构化字节序, 代码值: char, v: &值) -> Result<(), 运行时错误> {
    let 取整数 = |v: &值| -> Result<i64, 运行时错误> {
        match v {
            值::整数(i) => Ok(*i),
            值::布尔(b) => Ok(if *b { 1 } else { 0 }),
            _ => Err(运行时错误::新建("TypeError", "打包 需要整数")),
        }
    };
    let 转为函数值 = |v: &值| -> Result<f64, 运行时错误> {
        match v {
            值::整数(i) => Ok(*i as f64),
            值::浮点(f) => Ok(*f),
            值::布尔(b) => Ok(if *b { 1.0 } else { 0.0 }),
            _ => Err(运行时错误::新建("TypeError", "打包 需要数值")),
        }
    };
    match 代码值 {
        'b' => 输出.push(取整数(v)? as i8 as u8),
        'B' => 输出.push(取整数(v)? as u8),
        'h' | 'H' => {
            let n = 取整数(v)? as i16 as u16;
            let bytes = if 顺序值 == 结构化字节序::小端 { n.to_le_bytes() } else { n.to_be_bytes() };
            输出.extend_from_slice(&bytes);
        }
        'i' | 'I' => {
            let n = 取整数(v)? as i32 as u32;
            let bytes = if 顺序值 == 结构化字节序::小端 { n.to_le_bytes() } else { n.to_be_bytes() };
            输出.extend_from_slice(&bytes);
        }
        'q' | 'Q' => {
            let n = 取整数(v)? as u64;
            let bytes = if 顺序值 == 结构化字节序::小端 { n.to_le_bytes() } else { n.to_be_bytes() };
            输出.extend_from_slice(&bytes);
        }
        'f' => {
            let x = 转为函数值(v)? as f32;
            let bytes = if 顺序值 == 结构化字节序::小端 { x.to_le_bytes() } else { x.to_be_bytes() };
            输出.extend_from_slice(&bytes);
        }
        'd' => {
            let x = 转为函数值(v)?;
            let bytes = if 顺序值 == 结构化字节序::小端 { x.to_le_bytes() } else { x.to_be_bytes() };
            输出.extend_from_slice(&bytes);
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(crate) fn 结构化字节(v: &值) -> Option<Vec<u8>> {
    match v {
        值::文本(s) => Some(s.as_bytes().to_vec()),
        值::字节串(b) => Some((**b).clone()),
        值::字节数组(b) => Some(b.borrow().clone()),
        _ => None,
    }
}

pub(crate) fn 结构化_打包(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let fmt = 字符串(&实参, 0)?;
    let (顺序值, 项目) = 结构化格式(&fmt)?;
    let mut 输出 = Vec::new();
    let mut 别值 = 1usize;
    for 条目值 in 项目 {
        match 条目值 {
            结构化项::数值(代码值, n) => {
                for _ in 0..n {
                    let v = 取实参(&实参, 别值)?;
                    别值 += 1;
                    结构化写数字(&mut 输出, 顺序值, 代码值, &v)?;
                }
            }
            结构化项::文本(n) => {
                let v = 取实参(&实参, 别值)?;
                别值 += 1;
                let mut b = 结构化字节(&v).ok_or_else(|| 运行时错误::新建("TypeError", "打包 的 s 需要字节数据"))?;
                b.resize(n, 0);
                b.truncate(n);
                输出.extend_from_slice(&b);
            }
            结构化项::填充(n) => {
                for _ in 0..n { 输出.push(0); }
            }
            结构化项::布尔(n) => {
                for _ in 0..n {
                    let v = 取实参(&实参, 别值)?;
                    别值 += 1;
                    输出.push(match v { 值::布尔(b) => b as u8, 值::整数(i) => (i != 0) as u8, _ => 1 });
                }
            }
        }
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}

pub(crate) fn 结构化_解包(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let fmt = 字符串(&实参, 0)?;
    let (顺序值, 项目) = 结构化格式(&fmt)?;
    let 数据 = match 取实参(&实参, 1)? {
        值::字节串(b) => (*b).clone(),
        值::字节数组(b) => b.borrow().clone(),
        值::文本(s) => s.as_bytes().to_vec(),
        _ => return Err(运行时错误::新建("TypeError", "解包 需要字节数据")),
    };
    let mut 输出 = Vec::new();
    let mut 位置 = 0usize;
    for 条目值 in 项目 {
        match 条目值 {
            结构化项::填充(n) => 位置 += n,
            结构化项::文本(n) => {
                if 位置 + n > 数据.len() {
                    return Err(运行时错误::新建("ValueError", "解包 的数据长度不足"));
                }
                输出.push(值::字节串(std::rc::Rc::new(数据[位置..位置 + n].to_vec())));
                位置 += n;
            }
            结构化项::布尔(n) => {
                for _ in 0..n {
                    if 位置 >= 数据.len() {
                        return Err(运行时错误::新建("ValueError", "解包 的数据长度不足"));
                    }
                    输出.push(值::布尔(数据[位置] != 0));
                    位置 += 1;
                }
            }
            结构化项::数值(代码值, n) => {
                for _ in 0..n {
                    let v = match 代码值 {
                        'b' => {
                            if 位置 + 1 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            值::整数(数据[位置] as i8 as i64)
                        }
                        'B' => {
                            if 位置 + 1 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            值::整数(数据[位置] as i64)
                        }
                        'h' | 'H' => {
                            if 位置 + 2 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            let a = [数据[位置], 数据[位置 + 1]];
                            let x = if 顺序值 == 结构化字节序::小端 { i16::from_le_bytes(a) } else { i16::from_be_bytes(a) };
                            位置 += 1;
                            值::整数(x as i64)
                        }
                        'i' | 'I' => {
                            if 位置 + 4 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            let a = [数据[位置], 数据[位置 + 1], 数据[位置 + 2], 数据[位置 + 3]];
                            let x = if 顺序值 == 结构化字节序::小端 { i32::from_le_bytes(a) } else { i32::from_be_bytes(a) };
                            位置 += 3;
                            值::整数(x as i64)
                        }
                        'q' | 'Q' => {
                            if 位置 + 8 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            let mut a = [0u8; 8];
                            a.copy_from_slice(&数据[位置..位置 + 8]);
                            let x = if 顺序值 == 结构化字节序::小端 { i64::from_le_bytes(a) } else { i64::from_be_bytes(a) };
                            位置 += 7;
                            值::整数(x)
                        }
                        'f' => {
                            if 位置 + 4 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            let a = [数据[位置], 数据[位置 + 1], 数据[位置 + 2], 数据[位置 + 3]];
                            let x = if 顺序值 == 结构化字节序::小端 { f32::from_le_bytes(a) } else { f32::from_be_bytes(a) };
                            位置 += 3;
                            值::浮点(x as f64)
                        }
                        'd' => {
                            if 位置 + 8 > 数据.len() { return Err(运行时错误::新建("ValueError", "解包 的数据长度不足")); }
                            let mut a = [0u8; 8];
                            a.copy_from_slice(&数据[位置..位置 + 8]);
                            let x = if 顺序值 == 结构化字节序::小端 { f64::from_le_bytes(a) } else { f64::from_be_bytes(a) };
                            位置 += 7;
                            值::浮点(x)
                        }
                        _ => unreachable!(),
                    };
                    位置 += 1;
                    输出.push(v);
                }
            }
        }
    }
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 建结构化() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "打包可执行", 结构化_打包);
    b.函数("解包", "unpack", 结构化_解包);
    b.完成("结构化")
}
