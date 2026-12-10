// —— 编码（十六进制 / Base64，binascii 与 base64 的核心部分） ——

use super::*;
pub(crate) fn 编码_输入字节(实参: &[值]) -> Result<Vec<u8>, 运行时错误> {
    let v = 取实参(实参, 0)?;
    match &v {
        值::文本(s) => Ok(s.as_bytes().to_vec()),
        值::字节串(b) => Ok((**b).clone()),
        值::字节数组(b) => Ok(b.borrow().clone()),
        _ => Err(运行时错误::新建(
            "TypeError",
            "编码函数只接受文本或字节数据",
        )),
    }
}

pub(crate) const 六十四字符表: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn 编码_Base64编码字节(数据: &[u8]) -> String {
    let mut 输出 = String::new();
    for 块值 in 数据.chunks(3) {
        let 块零 = 块值[0] as u32;
        let 块一 = *块值.get(1).unwrap_or(&0) as u32;
        let 块二 = *块值.get(2).unwrap_or(&0) as u32;
        let n = (块零 << 16) | (块一 << 8) | 块二;
        输出.push(六十四字符表[(n >> 18) as usize & 63] as char);
        输出.push(六十四字符表[(n >> 12) as usize & 63] as char);
        if 块值.len() > 1 {
            输出.push(六十四字符表[(n >> 6) as usize & 63] as char);
        } else {
            输出.push('=');
        }
        if 块值.len() > 2 {
            输出.push(六十四字符表[n as usize & 63] as char);
        } else {
            输出.push('=');
        }
    }
    输出
}

pub(crate) fn 编码_Base64解码字节(文本错误: &str) -> Result<Vec<u8>, 运行时错误> {
    let mut 值集: Vec<u8> = Vec::new();
    let mut 填充值 = 0usize;
    for c in 文本错误.chars() {
        if c.is_whitespace() {
            continue;
        }
        if c == '=' {
            填充值 += 1;
            continue;
        }
        let v = match 六十四字符表.iter().position(|&b| b as char == c) {
            Some(v) => v as u8,
            None => {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("不是合法的 Base64 字符：{}", c),
                ))
            }
        };
        值集.push(v);
    }
    if 值集.len() % 4 == 1 {
        return Err(运行时错误::新建("ValueError", "Base64 数据长度非法"));
    }
    let mut 输出 = Vec::new();
    for 分组值 in 值集.chunks(4) {
        let mut n: u32 = 0;
        for (i, v) in 分组值.iter().enumerate() {
            n |= (*v as u32) << (18 - 6 * i);
        }
        输出.push((n >> 16) as u8);
        if 分组值.len() > 2 {
            输出.push((n >> 8) as u8);
        }
        if 分组值.len() > 3 {
            输出.push(n as u8);
        }
    }
    let _ = 填充值;
    Ok(输出)
}

pub(crate) fn 编码_十六进制化(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    let 十六进制值: String = 数据.iter().map(|b| format!("{:02x}", b)).collect();
    Ok(文本值(十六进制值))
}

pub(crate) fn 编码_从十六进制(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let chars: Vec<char> = 文本错误.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.len() % 2 != 0 {
        return Err(运行时错误::新建("ValueError", "十六进制文本长度必须是偶数"));
    }
    let mut 输出 = Vec::new();
    for 对 in chars.chunks(2) {
        let 高位值 = 对[0].to_digit(16).ok_or_else(|| 运行时错误::新建("ValueError", "不是合法的十六进制字符"))?;
        let 低值 = 对[1].to_digit(16).ok_or_else(|| 运行时错误::新建("ValueError", "不是合法的十六进制字符"))?;
        输出.push((高位值 * 16 + 低值) as u8);
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}

pub(crate) fn 编码_Base64编码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    Ok(文本值(编码_Base64编码字节(&数据)))
}

pub(crate) fn 编码_Base64解码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    Ok(值::字节串(std::rc::Rc::new(编码_Base64解码字节(&文本错误)?)))
}

// Base32 / Base85 / URL 安全 Base64 / ROT13 / CRC32 放在旁边一个文件里，
// 免得这个文件越长越大。
#[path = "编码_扩展.rs"]
mod 编码_扩展;

pub(crate) use 编码_扩展::{
    编码_Base32编码, 编码_Base32解码, 编码_Base85编码, 编码_Base85解码, 编码_ROT13,
    编码_URL安全Base64编码, 编码_URL安全Base64解码, 编码_校验和,
};

pub(crate) fn 建编码() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("十六进制化", "hexlify", 编码_十六进制化);
    b.函数("从十六进制", "unhexlify", 编码_从十六进制);
    b.函数("Base64编码", "b64encode", 编码_Base64编码);
    b.函数("Base64解码", "b64decode", 编码_Base64解码);
    b.函数("Base32编码", "b32encode", 编码_Base32编码);
    b.函数("Base32解码", "b32decode", 编码_Base32解码);
    b.函数("Base85编码", "b85encode", 编码_Base85编码);
    b.函数("Base85解码", "b85decode", 编码_Base85解码);
    b.函数("ASCII85编码", "a85encode", crate::标准库::编码_ascii85::编码_ASCII85编码);
    b.函数("ASCII85解码", "a85decode", crate::标准库::编码_ascii85::编码_ASCII85解码);
    b.函数("URL安全Base64编码", "urlsafe_b64encode", 编码_URL安全Base64编码);
    b.函数("URL安全Base64解码", "urlsafe_b64decode", 编码_URL安全Base64解码);
    b.函数("ROT13", "rot13", 编码_ROT13);
    b.函数("校验和", "crc32", 编码_校验和);
    b.完成("编码")
}
