// —— 哈希（hashlib 的 SHA-256 部分） ——

use super::*;
pub(crate) const 哈希常量表: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub(crate) const SHA256初值: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

/// SHA-224 的初值。
pub(crate) const SHA224初值: [u32; 8] = [
    0xc1059ed8, 0x367cd507, 0x3070dd17, 0xf70e5939, 0xffc00b31, 0x68581511, 0x64f98fa7, 0xbefa4fa4,
];

pub(crate) fn 哈希摘要(数据: &[u8]) -> [u8; 32] {
    哈希摘要_带初值(数据, SHA256初值)
}

pub(crate) fn 哈希摘要_带初值(数据: &[u8], 初值: [u32; 8]) -> [u8; 32] {
    let mut h: [u32; 8] = 初值;
    let mut 消息 = 数据.to_vec();
    let 位值长度 = (数据.len() as u64).wrapping_mul(8);
    消息.push(0x80);
    while 消息.len() % 64 != 56 {
        消息.push(0);
    }
    消息.extend_from_slice(&位值长度.to_be_bytes());
    for 块值 in 消息.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([块值[4 * i], 块值[4 * i + 1], 块值[4 * i + 2], 块值[4 * i + 3]]);
        }
        for i in 16..64 {
            let 序列零 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let 序列一 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(序列零)
                .wrapping_add(w[i - 7])
                .wrapping_add(序列一);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut 头二 = h[7];
        for i in 0..64 {
            let 序列一 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let 字符值 = (e & f) ^ ((!e) & g);
            let 临时一 = 头二
                .wrapping_add(序列一)
                .wrapping_add(字符值)
                .wrapping_add(哈希常量表[i])
                .wrapping_add(w[i]);
            let 序列零 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let 主值 = (a & b) ^ (a & c) ^ (b & c);
            let 临时二 = 序列零.wrapping_add(主值);
            头二 = g;
            g = f;
            f = e;
            e = d.wrapping_add(临时一);
            d = c;
            c = b;
            b = a;
            a = 临时一.wrapping_add(临时二);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(头二);
    }
    let mut 输出 = [0u8; 32];
    for i in 0..8 {
        输出[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    输出
}

pub(crate) fn 哈希_输入字节(实参: &[值]) -> Result<Vec<u8>, 运行时错误> {
    let v = 取实参(实参, 0)?;
    match &v {
        值::文本(s) => Ok(s.as_bytes().to_vec()),
        值::字节串(b) => Ok((**b).clone()),
        值::字节数组(b) => Ok(b.borrow().clone()),
        _ => Err(运行时错误::新建(
            "TypeError",
            "哈希函数只接受文本或字节数据",
        )),
    }
}

#[path = "哈希_扩展.rs"]
pub(crate) mod 哈希_扩展;

#[path = "哈希_blake2b.rs"]
pub(crate) mod 哈希_blake2b;

pub(crate) fn 哈希_文件摘要(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 字符串(&实参, 0)?;
    let 数据 = match std::fs::read(&路径) {
        Ok(d) => d,
        Err(e) => {
            return Err(运行时错误::新建(
                "OSError",
                format!("文件摘要：读不了 {}：{}", 路径, e),
            ))
        }
    };
    let 算法 = 选算法(&实参)?;
    let 十六进制值: String = match 算法.as_str() {
        "sha256" => 哈希摘要(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "sha224" => 哈希摘要_带初值(&数据, SHA224初值)[..28].iter().map(|b| format!("{:02x}", b)).collect(),
        "sha1" => 哈希摘要_sha1(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "md5" => 哈希摘要_md5(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "sha384" => 哈希_扩展::哈希摘要_sha512_带初值(&数据, 哈希_扩展::三八四初值)[..48]
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        "sha512" => 哈希_扩展::哈希摘要_sha512(&数据)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        "blake2b" => 哈希_blake2b::哈希摘要_blake2b(&数据)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        _ => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("不支持的哈希算法：{}", 算法),
            ))
        }
    };
    Ok(文本值(十六进制值))
}

/// 常数时间比较两个摘要（文本或字节串）。
pub(crate) fn 哈希_比较摘要(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 取实参(&实参, 0)?;
    let 乙 = 取实参(&实参, 1)?;
    let 取 = |v: &值| -> Result<Vec<u8>, 运行时错误> {
        match v {
            值::文本(t) => Ok(t.as_bytes().to_vec()),
            值::字节串(b) => Ok(b.as_ref().clone()),
            值::字节数组(b) => Ok(b.borrow().clone()),
            其他 => Err(运行时错误::新建(
                "TypeError",
                format!("比较摘要：参数得是文本或字节串，却得到 {}", 其他.类型名()),
            )),
        }
    };
    let 甲字节 = 取(&甲)?;
    let 乙字节 = 取(&乙)?;
    if 甲字节.len() != 乙字节.len() {
        return Ok(值::布尔(false));
    }
    let mut 差 = 0u8;
    for i in 0..甲字节.len() {
        差 |= 甲字节[i] ^ 乙字节[i];
    }
    Ok(值::布尔(差 == 0))
}

/// 支持的算法名（与 `哈希.摘要` 接受的字符串一致）。
pub(crate) fn 哈希_可用算法(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = ["md5", "sha1", "sha224", "sha256", "sha384", "sha512", "blake2b"];
    Ok(值::列表(std::rc::Rc::new(
        std::cell::RefCell::new(名.iter().map(|n| 文本值((*n).to_string())).collect()),
    )))
}

pub(crate) fn 建哈希() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("摘要", "sha256", 哈希_摘要);
    b.函数("摘要字节", "digest", 哈希_摘要字节);
    b.函数("文件摘要", "file_digest", 哈希_文件摘要);
    b.函数("比较摘要", "compare_digest", 哈希_比较摘要);
    b.函数("可用算法", "algorithms_available", 哈希_可用算法);
    b.完成("哈希")
}

// —— MD5 / SHA-1（哈希.摘要 的算法参数） ——

pub(crate) const MD5位移: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

pub(crate) fn MD5常量() -> [u32; 64] {
    let mut 表 = [0u32; 64];
    for (i, 项) in 表.iter_mut().enumerate() {
        *项 = ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32;
    }
    表
}

pub(crate) fn 哈希摘要_md5(数据: &[u8]) -> [u8; 16] {
    let mut 消息 = 数据.to_vec();
    let 位值长度 = 数据.len() as u64 * 8;
    消息.push(0x80);
    while 消息.len() % 64 != 56 {
        消息.push(0);
    }
    消息.extend_from_slice(&位值长度.to_le_bytes());
    let 常量 = MD5常量();
    let mut 状态: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    for 块 in 消息.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([块[4 * i], 块[4 * i + 1], 块[4 * i + 2], 块[4 * i + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (状态[0], 状态[1], 状态[2], 状态[3]);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let 临时 = d;
            d = c;
            c = b;
            let 和 = a
                .wrapping_add(f)
                .wrapping_add(常量[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(和.rotate_left(MD5位移[i]));
            a = 临时;
        }
        状态[0] = 状态[0].wrapping_add(a);
        状态[1] = 状态[1].wrapping_add(b);
        状态[2] = 状态[2].wrapping_add(c);
        状态[3] = 状态[3].wrapping_add(d);
    }
    let mut 出 = [0u8; 16];
    for i in 0..4 {
        出[4 * i..4 * i + 4].copy_from_slice(&状态[i].to_le_bytes());
    }
    出
}

pub(crate) fn 哈希摘要_sha1(数据: &[u8]) -> [u8; 20] {
    let mut 消息 = 数据.to_vec();
    let 位值长度 = 数据.len() as u64 * 8;
    消息.push(0x80);
    while 消息.len() % 64 != 56 {
        消息.push(0);
    }
    消息.extend_from_slice(&位值长度.to_be_bytes());
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for 块 in 消息.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([块[4 * i], 块[4 * i + 1], 块[4 * i + 2], 块[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5A827999u32),
                1 => (b ^ c ^ d, 0x6ED9EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let 临时 = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = 临时;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut 出 = [0u8; 20];
    for i in 0..5 {
        出[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    出
}

pub(crate) fn 选算法(实参: &[值]) -> Result<String, 运行时错误> {
    let 算法 = if 实参.len() > 1 && !matches!(实参[1], 值::空) {
        match &实参[1] {
            值::文本(s) => s.trim().to_ascii_lowercase(),
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    "哈希算法名必须是文本",
                ))
            }
        }
    } else {
        "sha256".to_string()
    };
    Ok(算法)
}

pub(crate) fn 哈希_摘要(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 哈希_输入字节(&实参)?;
    let 算法 = 选算法(&实参)?;
    let 十六进制值: String = match 算法.as_str() {
        "sha256" => 哈希摘要(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "sha224" => 哈希摘要_带初值(&数据, SHA224初值)[..28].iter().map(|b| format!("{:02x}", b)).collect(),
        "sha1" => 哈希摘要_sha1(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "md5" => 哈希摘要_md5(&数据).iter().map(|b| format!("{:02x}", b)).collect(),
        "sha384" => 哈希_扩展::哈希摘要_sha512_带初值(&数据, 哈希_扩展::三八四初值)[..48]
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        "sha512" => 哈希_扩展::哈希摘要_sha512(&数据)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        "blake2b" => 哈希_blake2b::哈希摘要_blake2b(&数据)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect(),
        _ => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("不支持的哈希算法：{}", 算法),
            ))
        }
    };
    Ok(文本值(十六进制值))
}

pub(crate) fn 哈希_摘要字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 哈希_输入字节(&实参)?;
    let 算法 = 选算法(&实参)?;
    match 算法.as_str() {
        "sha256" => Ok(值::字节串(std::rc::Rc::new(哈希摘要(&数据).to_vec()))),
        "sha224" => Ok(值::字节串(std::rc::Rc::new(哈希摘要_带初值(&数据, SHA224初值)[..28].to_vec()))),
        "sha1" => Ok(值::字节串(std::rc::Rc::new(哈希摘要_sha1(&数据).to_vec()))),
        "md5" => Ok(值::字节串(std::rc::Rc::new(哈希摘要_md5(&数据).to_vec()))),
        "sha384" => Ok(值::字节串(std::rc::Rc::new(
            哈希_扩展::哈希摘要_sha512_带初值(&数据, 哈希_扩展::三八四初值)[..48].to_vec(),
        ))),
        "sha512" => Ok(值::字节串(std::rc::Rc::new(
            哈希_扩展::哈希摘要_sha512(&数据).to_vec(),
        ))),
        "blake2b" => Ok(值::字节串(std::rc::Rc::new(
            哈希_blake2b::哈希摘要_blake2b(&数据).to_vec(),
        ))),
        _ => Err(运行时错误::新建(
            "ValueError",
            format!("不支持的哈希算法：{}", 算法),
        )),
    }
}

