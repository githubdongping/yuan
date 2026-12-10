//! gzip / DEFLATE（RFC 1951/1952）。
//!
//! 只用标准库，无外部依赖：解压支持「存储块 / 固定 Huffman / 动态 Huffman」，
//! 压缩用固定 Huffman + 贪心 LZ77（哈希表找 3 字节窗口），输出标准 gzip 容器，
//! 可与 CPython 的 `gzip` 互操作。

pub struct 位读<'a> {
    数据: &'a [u8],
    位: usize,
}

impl<'a> 位读<'a> {
    pub fn 新建(数据: &'a [u8], 起始字节: usize) -> Self {
        位读 { 数据, 位: 起始字节 * 8 }
    }

    fn 读位(&mut self, 个数: u32) -> Option<u32> {
        let mut 值 = 0u32;
        for i in 0..个数 {
            let 字节 = self.位 / 8;
            if 字节 >= self.数据.len() {
                return None;
            }
            let 位值 = (self.数据[字节] >> (self.位 % 8)) & 1;
            值 |= (位值 as u32) << i;
            self.位 += 1;
        }
        Some(值)
    }

    fn 对齐(&mut self) {
        self.位 = (self.位 + 7) / 8 * 8;
    }

    fn 当前位置(&self) -> usize {
        self.位 / 8
    }
}

/// 固定 Huffman 的字面量/长度码长度。
const 固定字面长度: [u8; 288] = {
    let mut 表 = [8u8; 288];
    let mut i = 0;
    while i < 144 {
        表[i] = 8;
        i += 1;
    }
    while i < 256 {
        表[i] = 9;
        i += 1;
    }
    while i < 280 {
        表[i] = 7;
        i += 1;
    }
    while i < 288 {
        表[i] = 8;
        i += 1;
    }
    表
};

const 长度基: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const 长度额外: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const 距离基: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const 距离额外: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

struct 哈夫曼 {
    计数: [u16; 16],
    符号: Vec<u16>,
}

impl 哈夫曼 {
    fn 从长度(长度: &[u8]) -> Result<Self, String> {
        let mut 计数 = [0u16; 16];
        for &l in 长度 {
            计数[l as usize] += 1;
        }
        计数[0] = 0;
        let mut 偏移 = [0u16; 16];
        for i in 1..16 {
            偏移[i] = 偏移[i - 1] + 计数[i - 1];
        }
        let 总: usize = 长度.iter().filter(|&&l| l > 0).count();
        let mut 符号 = vec![0u16; 总];
        for (码, &l) in 长度.iter().enumerate() {
            if l != 0 {
                let 位 = l as usize;
                if 偏移[位] as usize >= 符号.len() + 1 {
                    return Err("Huffman 码表损坏".to_string());
                }
                符号[偏移[位] as usize] = 码 as u16;
                偏移[位] += 1;
            }
        }
        Ok(哈夫曼 { 计数, 符号 })
    }

    fn 解码(&self, r: &mut 位读) -> Option<u32> {
        let mut 码 = 0i32;
        let mut 首 = 0i32;
        let mut 下标 = 0i32;
        for 位 in 1..16 {
            let b = r.读位(1)? as i32;
            码 |= b;
            let 数量 = self.计数[位] as i32;
            if 码 - 首 < 数量 {
                return Some(self.符号[(下标 + (码 - 首)) as usize] as u32);
            }
            下标 += 数量;
            首 = (首 + 数量) << 1;
            码 <<= 1;
        }
        None
    }
}

fn 固定表() -> (哈夫曼, 哈夫曼) {
    let 距离长度 = [5u8; 30];
    (
        哈夫曼::从长度(&固定字面长度).expect("固定字面量码表"),
        哈夫曼::从长度(&距离长度).expect("固定距离码表"),
    )
}

fn 解块(
    r: &mut 位读,
    字面: &哈夫曼,
    距离: &哈夫曼,
    输出: &mut Vec<u8>,
) -> Result<(), String> {
    loop {
        let 符号 = 字面.解码(r).ok_or("deflate 数据损坏")?;
        if 符号 < 256 {
            输出.push(符号 as u8);
        } else if 符号 == 256 {
            return Ok(());
        } else {
            let 长度号 = (符号 - 257) as usize;
            if 长度号 >= 29 {
                return Err("deflate 长度码越界".to_string());
            }
            let 长度 = 长度基[长度号] as usize + r.读位(长度额外[长度号] as u32).ok_or("deflate 数据损坏")? as usize;
            let 距离码 = 距离.解码(r).ok_or("deflate 数据损坏")? as usize;
            if 距离码 >= 30 {
                return Err("deflate 距离码越界".to_string());
            }
            let 距 = 距离基[距离码] as usize + r.读位(距离额外[距离码] as u32).ok_or("deflate 数据损坏")? as usize;
            if 距 > 输出.len() {
                return Err("deflate 距离超出已解压数据".to_string());
            }
            let 起 = 输出.len() - 距;
            for i in 0..长度 {
                输出.push(输出[起 + i]);
            }
        }
    }
}

fn 动态表(r: &mut 位读) -> Result<(哈夫曼, 哈夫曼), String> {
    let 字面数 = r.读位(5).ok_or("deflate 头部损坏")? as usize + 257;
    let 距离数 = r.读位(5).ok_or("deflate 头部损坏")? as usize + 1;
    let 码长数 = r.读位(4).ok_or("deflate 头部损坏")? as usize + 4;
    const 顺序: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut 码长长度 = [0u8; 19];
    for i in 0..码长数 {
        码长长度[顺序[i]] = r.读位(3).ok_or("deflate 头部损坏")? as u8;
    }
    let 码长表 = 哈夫曼::从长度(&码长长度)?;
    let 总 = 字面数 + 距离数;
    let mut 长度集: Vec<u8> = Vec::with_capacity(总);
    while 长度集.len() < 总 {
        let 符号 = 码长表.解码(r).ok_or("deflate 码长表损坏")?;
        match 符号 {
            0..=15 => 长度集.push(符号 as u8),
            16 => {
                let 上 = *长度集.last().ok_or("deflate 码长重复无前值")?;
                let 次 = 3 + r.读位(2).ok_or("deflate 数据损坏")?;
                for _ in 0..次 {
                    长度集.push(上);
                }
            }
            17 => {
                let 次 = 3 + r.读位(3).ok_or("deflate 数据损坏")?;
                for _ in 0..次 {
                    长度集.push(0);
                }
            }
            18 => {
                let 次 = 11 + r.读位(7).ok_or("deflate 数据损坏")?;
                for _ in 0..次 {
                    长度集.push(0);
                }
            }
            _ => return Err("deflate 码长符号越界".to_string()),
        }
    }
    if 长度集.len() > 总 {
        长度集.truncate(总);
    }
    let 字面表 = 哈夫曼::从长度(&长度集[..字面数])?;
    let 距离表 = 哈夫曼::从长度(&长度集[字面数..])?;
    Ok((字面表, 距离表))
}

/// gzip 解压：返回原始字节。
pub fn gzip解压(数据: &[u8]) -> Result<Vec<u8>, String> {
    if 数据.len() < 18 || 数据[0] != 0x1f || 数据[1] != 0x8b || 数据[2] != 0x08 {
        return Err("不是有效的 gzip 数据".to_string());
    }
    let 标志 = 数据[3];
    let mut 位置 = 10usize;
    if 标志 & 0x04 != 0 {
        if 位置 + 2 > 数据.len() {
            return Err("gzip 头部损坏".to_string());
        }
        let 长 = u16::from_le_bytes([数据[位置], 数据[位置 + 1]]) as usize;
        位置 += 2 + 长;
    }
    if 标志 & 0x08 != 0 {
        while 位置 < 数据.len() && 数据[位置] != 0 {
            位置 += 1;
        }
        位置 += 1;
    }
    if 标志 & 0x10 != 0 {
        while 位置 < 数据.len() && 数据[位置] != 0 {
            位置 += 1;
        }
        位置 += 1;
    }
    if 标志 & 0x02 != 0 {
        位置 += 2;
    }
    if 位置 >= 数据.len() {
        return Err("gzip 数据被截断".to_string());
    }
    解体(数据, 位置)
}

/// 解一段纯 deflate 数据（从 起点 开始）。
pub fn 解体(数据: &[u8], 位置: usize) -> Result<Vec<u8>, String> {
    let mut r = 位读::新建(数据, 位置);
    let mut 输出: Vec<u8> = Vec::new();
    loop {
        let 终块 = r.读位(1).ok_or("deflate 数据被截断")?;
        let 类型 = r.读位(2).ok_or("deflate 数据被截断")?;
        match 类型 {
            0 => {
                r.对齐();
                let 起 = r.当前位置();
                if 起 + 4 > 数据.len() {
                    return Err("deflate 数据被截断".to_string());
                }
                let 长 = u16::from_le_bytes([数据[起], 数据[起 + 1]]) as usize;
                if 起 + 4 + 长 > 数据.len() {
                    return Err("deflate 数据被截断".to_string());
                }
                输出.extend_from_slice(&数据[起 + 4..起 + 4 + 长]);
                r.位 = (起 + 4 + 长) * 8;
            }
            1 => {
                let (字面, 距离) = 固定表();
                解块(&mut r, &字面, &距离, &mut 输出)?;
            }
            2 => {
                let (字面, 距离) = 动态表(&mut r)?;
                解块(&mut r, &字面, &距离, &mut 输出)?;
            }
            _ => return Err("deflate 块类型无效".to_string()),
        }
        if 终块 == 1 {
            break;
        }
    }
    Ok(输出)
}

pub(crate) fn crc32(数据: &[u8]) -> u32 {
    let mut 表 = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        表[i as usize] = c;
    }
    let mut 值 = 0xFFFF_FFFFu32;
    for &b in 数据 {
        值 = 表[((值 ^ b as u32) & 0xFF) as usize] ^ (值 >> 8);
    }
    值 ^ 0xFFFF_FFFF
}

struct 位写 {
    输出: Vec<u8>,
    位: u8,
    缓冲: u8,
}

impl 位写 {
    fn 新建() -> Self {
        位写 { 输出: Vec::new(), 位: 0, 缓冲: 0 }
    }

    fn 写位(&mut self, 值: u32, 个数: u32) {
        for i in 0..个数 {
            if 值 & (1 << i) != 0 {
                self.缓冲 |= 1 << self.位;
            }
            self.位 += 1;
            if self.位 == 8 {
                self.输出.push(self.缓冲);
                self.缓冲 = 0;
                self.位 = 0;
            }
        }
    }

    /// Huffman 码按「高位在前」写入。
    fn 写码(&mut self, 码: u32, 长度: u32) {
        for i in (0..长度).rev() {
            if 码 & (1 << i) != 0 {
                self.缓冲 |= 1 << self.位;
            }
            self.位 += 1;
            if self.位 == 8 {
                self.输出.push(self.缓冲);
                self.缓冲 = 0;
                self.位 = 0;
            }
        }
    }

    fn 收尾(mut self) -> Vec<u8> {
        if self.位 > 0 {
            self.输出.push(self.缓冲);
        }
        self.输出
    }
}

/// 固定 Huffman 的字面量表：返回 (码, 位长)，按 RFC 1951 §3.2.6。
fn 固定字面码(符号: u32) -> (u32, u32) {
    if 符号 < 144 {
        (0x30 + 符号, 8)
    } else if 符号 < 256 {
        (0x190 + (符号 - 144), 9)
    } else if 符号 < 280 {
        (符号 - 256, 7)
    } else {
        (0xC0 + (符号 - 280), 8)
    }
}

fn 长度码(长度: usize) -> (u32, u32, u32) {
    let mut 号 = 28usize;
    while 号 > 0 && 长度基[号] as usize > 长度 {
        号 -= 1;
    }
    let 额外值 = (长度 - 长度基[号] as usize) as u32;
    (257 + 号 as u32, 长度额外[号] as u32, 额外值)
}

fn 距离编码(距: usize) -> (u32, u32, u32) {
    let mut 号 = 29usize;
    while 号 > 0 && 距离基[号] as usize > 距 {
        号 -= 1;
    }
    let 额外值 = (距 - 距离基[号] as usize) as u32;
    (号 as u32, 距离额外[号] as u32, 额外值)
}

/// gzip 压缩：固定 Huffman + 贪心 LZ77（窗口 32KB，最小匹配 3，最大 258）。
/// 把数据压成一段纯 deflate（固定 Huffman + 简单 LZ77）。
fn 压体(数据: &[u8]) -> Vec<u8> {
    let mut 写 = 位写::新建();
    写.写位(1, 1); // BFINAL
    写.写位(1, 2); // BTYPE = 01（固定 Huffman）
    let mut 表: std::collections::HashMap<u32, Vec<usize>> = std::collections::HashMap::new();
    let mut i = 0usize;
    while i < 数据.len() {
        let 余 = 数据.len() - i;
        let mut 最佳长 = 0usize;
        let mut 最佳距 = 0usize;
        if 余 >= 3 {
            let 键 = ((数据[i] as u32) << 16) | ((数据[i + 1] as u32) << 8) | 数据[i + 2] as u32;
            if let Some(位置集) = 表.get(&键) {
                for &p in 位置集.iter().rev().take(32) {
                    let 距 = i - p;
                    if 距 > 32768 {
                        break;
                    }
                    let mut l = 0usize;
                    while l < 余 && l < 258 && 数据[p + l] == 数据[i + l] {
                        l += 1;
                    }
                    if l > 最佳长 {
                        最佳长 = l;
                        最佳距 = 距;
                        if l == 258 || l == 余 {
                            break;
                        }
                    }
                }
            }
        }
        if 最佳长 >= 3 {
            let (长码, 长额, 长值) = 长度码(最佳长);
            let (码, 位) = 固定字面码(长码);
            写.写码(码, 位);
            if 长额 > 0 {
                写.写位(长值, 长额);
            }
            let (距码, 距额, 距值) = 距离编码(最佳距);
            写.写码(距码, 5);
            if 距额 > 0 {
                写.写位(距值, 距额);
            }
            for k in 0..最佳长 {
                if i + k + 2 < 数据.len() {
                    let 键 = ((数据[i + k] as u32) << 16)
                        | ((数据[i + k + 1] as u32) << 8)
                        | 数据[i + k + 2] as u32;
                    表.entry(键).or_default().push(i + k);
                }
            }
            i += 最佳长;
        } else {
            let (码, 位) = 固定字面码(数据[i] as u32);
            写.写码(码, 位);
            if i + 2 < 数据.len() {
                let 键 = ((数据[i] as u32) << 16) | ((数据[i + 1] as u32) << 8) | 数据[i + 2] as u32;
                表.entry(键).or_default().push(i);
            }
            i += 1;
        }
    }
    let (码, 位) = 固定字面码(256);
    写.写码(码, 位);
    写.收尾()
}

pub fn gzip压缩(数据: &[u8]) -> Vec<u8> {
    let 体 = 压体(数据);

    let mut 输出 = vec![0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03];
    输出.extend_from_slice(&体);
    输出.extend_from_slice(&crc32(数据).to_le_bytes());
    输出.extend_from_slice(&(数据.len() as u32).to_le_bytes());
    输出
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 往返(s: &str) {
        let 原 = s.as_bytes();
        let 压 = gzip压缩(原);
        let 解 = gzip解压(&压).expect("解压应成功");
        assert_eq!(解, 原, "往返不一致：{:?}", s);
    }

    fn 解base64(文本: &str) -> Vec<u8> {
        let 表: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut 出 = Vec::new();
        let mut 缓 = 0u32;
        let mut 位 = 0u32;
        for &c in 文本.as_bytes() {
            if c == b'=' {
                break;
            }
            let 值 = match 表.iter().position(|&x| x == c) {
                Some(v) => v as u32,
                None => continue,
            };
            缓 = (缓 << 6) | 值;
            位 += 6;
            if 位 >= 8 {
                位 -= 8;
                出.push((缓 >> 位) as u8);
            }
        }
        出
    }

    #[test]
    fn 短文本往返() {
        往返("");
        往返("a");
        往返("你好，源语言！");
        往返("abcabcabcabcabcabcabcabcabcabcabc");
    }

    #[test]
    fn 长文本往返() {
        let 原: String = "源语言 gzip 压缩解压往返测试。".repeat(200);
        往返(&原);
    }

    #[test]
    fn 解压Python生成的gzip() {
        // 固定 Huffman（"abc"）与动态 Huffman（重复文本），均由 CPython
        // `gzip.compress(data, mtime=0)` 生成。
        let 固定 = 解base64("H4sIAAAAAAAC/0tMSgYAwkEkNQMAAAA=");
        assert_eq!(gzip解压(&固定).unwrap(), b"abc");
        let 动态 = 解base64(
            "H4sIAAAAAAAC/3u2a8KL9WtfrGhQSK/KLFB42tf9fM/KF8sXAxlP9zW82D/l2dbuF+unPm5oejaqclTlqMpRlaMqR1XSTCUA7mI/4pAGAAA=",
        );
        let 期望: String = "源语言 gzip 压缩解压往返测试。".repeat(40);
        assert_eq!(gzip解压(&动态).unwrap(), 期望.as_bytes());
    }
}

/// RFC 1950 zlib 头 + deflate + Adler-32。
pub fn zlib压缩(数据: &[u8]) -> Vec<u8> {
    let mut 输出 = vec![0x78u8, 0x9c];
    输出.extend_from_slice(&压体(数据));
    输出.extend_from_slice(&adler32(数据).to_be_bytes());
    输出
}

pub fn zlib解压(数据: &[u8]) -> Result<Vec<u8>, String> {
    if 数据.len() < 6 {
        return Err("不是有效的 zlib 数据".to_string());
    }
    let 头一 = 数据[0] as u16;
    let 头二 = 数据[1] as u16;
    if 头一 & 0x0f != 8 || (头一 * 256 + 头二) % 31 != 0 {
        return Err("zlib 头部校验失败（不是 zlib 数据）".to_string());
    }
    if 数据[1] & 0x20 != 0 {
        return Err("带字典的 zlib 数据不支持".to_string());
    }
    解体(数据, 2)
}

/// Adler-32 校验和。
pub fn adler32(数据: &[u8]) -> u32 {
    let mut 甲 = 1u32;
    let mut 乙 = 0u32;
    for &b in 数据 {
        甲 = (甲 + b as u32) % 65521;
        乙 = (乙 + 甲) % 65521;
    }
    (乙 << 16) | 甲
}
