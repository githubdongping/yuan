// —— ASCII85（base64.a85encode / a85decode） ——

use super::*;

pub(crate) fn 编码_ASCII85编码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let mut 输出 = String::new();
    for 块 in 数据.chunks(4) {
        if 块.len() == 4 {
            let 值四 = u32::from_be_bytes([块[0], 块[1], 块[2], 块[3]]);
            if 值四 == 0 {
                输出.push('z');
                continue;
            }
            输出.push_str(&五字符(值四));
        } else {
            let mut 四 = [0u8; 4];
            四[..块.len()].copy_from_slice(块);
            let 串 = 五字符(u32::from_be_bytes(四));
            输出.push_str(&串[..块.len() + 1]);
        }
    }
    Ok(文本值(输出))
}

fn 五字符(mut 值: u32) -> String {
    let mut 位 = [0u8; 5];
    for i in (0..5).rev() {
        位[i] = (值 % 85) as u8 + b'!';
        值 /= 85;
    }
    String::from_utf8_lossy(&位).to_string()
}

pub(crate) fn 编码_ASCII85解码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    let 字符: Vec<u8> = 文本.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut 输出 = Vec::new();
    let mut 组: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < 字符.len() {
        let c = 字符[i];
        i += 1;
        if c == b'z' {
            if !组.is_empty() {
                return Err(运行时错误::新建(
                    "ValueError",
                    "ASCII85 解码：字符 z 只能出现在组边界",
                ));
            }
            输出.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        if !(b'!'..=b'u').contains(&c) {
            return Err(运行时错误::新建(
                "ValueError",
                format!("ASCII85 解码：字符 {} 不在范围 ! 到 u", c as char),
            ));
        }
        组.push((c - b'!') as u32);
        if 组.len() == 5 {
            let mut 值 = 0u32;
            for d in &组 {
                值 = 值.wrapping_mul(85).wrapping_add(*d);
            }
            输出.extend_from_slice(&值.to_be_bytes());
            组.clear();
        }
    }
    if !组.is_empty() {
        if 组.len() == 1 {
            return Err(运行时错误::新建(
                "ValueError",
                "ASCII85 解码：结尾只剩一个字符，不完整",
            ));
        }
        let 原长 = 组.len();
        while 组.len() < 5 {
            组.push(84);
        }
        let mut 值 = 0u32;
        for d in &组 {
            值 = 值.wrapping_mul(85).wrapping_add(*d);
        }
        输出.extend_from_slice(&值.to_be_bytes()[..原长 - 1]);
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}
