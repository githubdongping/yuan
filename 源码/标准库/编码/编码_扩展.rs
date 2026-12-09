// —— 编码的扩展部分（Base32 / Base85 / URL 安全 Base64 / ROT13 / CRC32） ——
//
// 全部零依赖手写，对应 CPython 的 base64.b32encode/b85encode/urlsafe_b64encode、
// codecs.encode(…, "rot13") 与 zlib.crc32。

use super::super::*;
use super::编码_输入字节;

pub(crate) const 三十二字符表: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// RFC 1924 的 Base85 字符表，与 CPython 的 base64.b85encode 一致。
pub(crate) const 八十五字符表: &[u8] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~";

// —— Base32 ——

pub(crate) fn 编码_Base32编码字节(数据: &[u8]) -> String {
    let mut 输出 = String::new();
    for 块 in 数据.chunks(5) {
        // 5 字节 = 40 位 = 8 个 Base32 字符
        let mut n: u64 = 0;
        for (i, b) in 块.iter().enumerate() {
            n |= (*b as u64) << (32 - 8 * i);
        }
        let 有效 = match 块.len() {
            5 => 8,
            4 => 7,
            3 => 5,
            2 => 4,
            _ => 2,
        };
        for i in 0..8 {
            if i < 有效 {
                输出.push(三十二字符表[((n >> (35 - 5 * i)) & 31) as usize] as char);
            } else {
                输出.push('=');
            }
        }
    }
    输出
}

pub(crate) fn 编码_Base32解码字节(文本值: &str) -> Result<Vec<u8>, 运行时错误> {
    let mut 位流: u64 = 0;
    let mut 位数 = 0u32;
    let mut 输出 = Vec::new();
    for c in 文本值.chars() {
        if c.is_whitespace() || c == '=' {
            continue;
        }
        let 大写 = c.to_ascii_uppercase();
        let 值号 = match 三十二字符表.iter().position(|&b| b as char == 大写) {
            Some(v) => v as u64,
            None => {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("不是合法的 Base32 字符：{}", c),
                ))
            }
        };
        位流 = (位流 << 5) | 值号;
        位数 += 5;
        if 位数 >= 8 {
            位数 -= 8;
            输出.push((位流 >> 位数) as u8);
        }
    }
    // 剩下的高位补零，属于填充位，丢掉即可。
    Ok(输出)
}

// —— Base85（RFC 1924） ——

pub(crate) fn 编码_Base85编码字节(数据: &[u8]) -> String {
    let mut 输出 = String::new();
    for 块 in 数据.chunks(4) {
        let mut n: u32 = 0;
        for (i, b) in 块.iter().enumerate() {
            n |= (*b as u32) << (24 - 8 * i);
        }
        // 不足 4 字节时按 CPython 的规则补零，输出 5 个字符后再把多余的砍掉
        let 完整 = 块.len() == 4;
        let mut 数字 = [0u8; 5];
        let mut 余 = n;
        for i in (0..5).rev() {
            数字[i] = 八十五字符表[(余 % 85) as usize];
            余 /= 85;
        }
        if 完整 {
            for 字符 in 数字.iter() {
                输出.push(*字符 as char);
            }
        } else {
            for 字符 in 数字.iter().take(块.len() + 1) {
                输出.push(*字符 as char);
            }
        }
    }
    输出
}

pub(crate) fn 编码_Base85解码字节(文本值: &str) -> Result<Vec<u8>, 运行时错误> {
    let 字符集: Vec<char> = 文本值.chars().filter(|c| !c.is_whitespace()).collect();
    let mut 输出 = Vec::new();
    for 块 in 字符集.chunks(5) {
        // 编码时不足 4 字节的组是先补零再截断高位字符的，
        // 所以解码时把缺的位当 0，取回来的高 k-1 个字节就是准确的。
        let mut n: u64 = 0;
        for 字符 in 块.iter() {
            let 值号 = match 八十五字符表.iter().position(|&b| b as char == *字符) {
                Some(v) => v as u64,
                None => {
                    return Err(运行时错误::新建(
                        "ValueError",
                        format!("不是合法的 Base85 字符：{}", 字符),
                    ))
                }
            };
            n = n * 85 + 值号;
        }
        // 编码时不足 4 字节的组是先补零再截断高位字符的：被砍掉的低位数字
        // 编码的正是「补出来的零字节」，所以补上最大值（84，即字符 'u'）
        // 不会让保留下来的高 k-1 个字节变样。
        for _ in 块.len()..5 {
            n = n * 85 + 84;
        }
        let 字节组 = [(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8];
        let 取数 = if 块.len() == 5 { 4 } else { 块.len() - 1 };
        for b in 字节组.iter().take(取数) {
            输出.push(*b);
        }
    }
    Ok(输出)
}

// —— URL 安全的 Base64 ——

pub(crate) fn 编码_URL安全Base64编码字节(数据: &[u8]) -> String {
    let 标准 = super::编码_Base64编码字节(数据);
    标准.replace('+', "-").replace('/', "_")
}

pub(crate) fn 编码_URL安全Base64解码字节(文本值: &str) -> Result<Vec<u8>, 运行时错误> {
    let 标准 = 文本值.replace('-', "+").replace('_', "/");
    super::编码_Base64解码字节(&标准)
}

// —— ROT13 ——

pub(crate) fn 编码_ROT13字节(文本值: &str) -> String {
    let mut 输出 = String::with_capacity(文本值.len());
    for c in 文本值.chars() {
        let 换过 = match c {
            'a'..='z' => {
                let 偏移 = (c as u8 - b'a' + 13) % 26;
                (b'a' + 偏移) as char
            }
            'A'..='Z' => {
                let 偏移 = (c as u8 - b'A' + 13) % 26;
                (b'A' + 偏移) as char
            }
            _ => c,
        };
        输出.push(换过);
    }
    输出
}

// —— CRC32（与 zlib.crc32 一致） ——

pub(crate) fn 编码_CRC32字节(数据: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for b in 数据 {
        crc ^= *b as u32;
        for _ in 0..8 {
            if crc & 1 == 1 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc ^ 0xFFFF_FFFF
}

// —— 注册用的四个入口 ——

pub(crate) fn 编码_Base32编码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    Ok(文本值(编码_Base32编码字节(&数据)))
}

pub(crate) fn 编码_Base32解码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(值::字节串(std::rc::Rc::new(编码_Base32解码字节(&文本)?)))
}

pub(crate) fn 编码_Base85编码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    Ok(文本值(编码_Base85编码字节(&数据)))
}

pub(crate) fn 编码_Base85解码(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(值::字节串(std::rc::Rc::new(编码_Base85解码字节(&文本)?)))
}

pub(crate) fn 编码_URL安全Base64编码(
    _虚拟机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    Ok(文本值(编码_URL安全Base64编码字节(&数据)))
}

pub(crate) fn 编码_URL安全Base64解码(
    _虚拟机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(值::字节串(std::rc::Rc::new(
        编码_URL安全Base64解码字节(&文本)?,
    )))
}

pub(crate) fn 编码_ROT13(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(文本值(编码_ROT13字节(&文本)))
}

pub(crate) fn 编码_校验和(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 编码_输入字节(&实参)?;
    Ok(值::整数(编码_CRC32字节(&数据) as i64))
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn base32标准用例() {
        assert_eq!(编码_Base32编码字节(b"hello"), "NBSWY3DP");
        assert_eq!(编码_Base32编码字节(b"f"), "MY======");
        assert_eq!(编码_Base32编码字节(b"fo"), "MZXQ====");
        assert_eq!(编码_Base32编码字节(b"foo"), "MZXW6===");
        assert_eq!(编码_Base32编码字节(b"foob"), "MZXW6YQ=");
        assert_eq!(编码_Base32编码字节(b"fooba"), "MZXW6YTB");
        assert_eq!(编码_Base32编码字节(b"foobar"), "MZXW6YTBOI======");
    }

    #[test]
    fn base32解回来() {
        for 原文 in [&b"hello"[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
             let 编 = 编码_Base32编码字节(原文);
            let 解 = 编码_Base32解码字节(&编).unwrap();
            assert_eq!(解, 原文.to_vec(), "Base32 往返失败：{}", 编);
        }
        // 小写也认
        assert_eq!(编码_Base32解码字节("nbswy3dp").unwrap(), b"hello".to_vec());
        assert!(编码_Base32解码字节("1234").is_err());
    }

    #[test]
    fn base85标准用例() {
        // 期望值都是用 CPython 的 base64.b85encode 算出来的
        assert_eq!(编码_Base85编码字节(b"hello world"), "Xk~0{Zy<MXa%^M");
        assert_eq!(编码_Base85编码字节(b"hello"), "Xk~0{Zv");
        assert_eq!(编码_Base85编码字节(b"a"), "VE");
        assert_eq!(编码_Base85编码字节(b"ab"), "VPX");
        assert_eq!(编码_Base85编码字节(b"abc"), "VPaz");
        assert_eq!(编码_Base85编码字节(b"abcd"), "VPa!s");
    }

    #[test]
    fn base85解回来() {
        for 原文 in [&b"hello world"[..], b"hello", b"a", b"ab", b"abc", b"abcd"] {
            let 编 = 编码_Base85编码字节(原文);
            let 解 = 编码_Base85解码字节(&编).unwrap();
            assert_eq!(解, 原文.to_vec(), "Base85 往返失败：{}", 编);
        }
        assert!(编码_Base85解码字节("\u{1}").is_err());
    }

    #[test]
    fn url安全base64不出现加号斜杠() {
        let 数据 = [0xFbu8, 0xEF, 0xBE, 0xFF];
        let 编 = 编码_URL安全Base64编码字节(&数据);
        assert!(!编.contains('+') && !编.contains('/'), "编出了 {}", 编);
        assert_eq!(编码_URL安全Base64解码字节(&编).unwrap(), 数据.to_vec());
        // 标准 Base64 的这些字符也要能被 URL 安全版解回来
        assert_eq!(编码_URL安全Base64解码字节("+/8=").unwrap(), super::编码_Base64解码字节("+/8=").unwrap());
    }

    #[test]
    fn rot13来回一轮() {
        assert_eq!(编码_ROT13字节("Hello, World!"), "Uryyb, Jbeyq!");
        assert_eq!(编码_ROT13字节(&编码_ROT13字节("源语言 abc XYZ")), "源语言 abc XYZ");
    }

    #[test]
    fn crc32标准值() {
        assert_eq!(编码_CRC32字节(b"123456789"), 0xCBF4_3926);
        assert_eq!(编码_CRC32字节(b""), 0);
        assert_eq!(编码_CRC32字节(b"hello world"), 0x0D4A_1185);
    }
}
