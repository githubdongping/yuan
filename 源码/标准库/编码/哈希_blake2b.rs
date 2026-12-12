// —— BLAKE2b（哈希.摘要 的 "blake2b" 算法） ——
//
// 与 CPython 的 hashlib.blake2b 逐位一致（默认 64 字节摘要）。
// 结构：128 字节一块、12 轮、64 位字宽；末尾一块要置「末块」标志。

pub(crate) const BLAKE2B初值: [u64; 8] = [
    0x6a09e667f3bcc908,
    0xbb67ae8584caa73b,
    0x3c6ef372fe94f82b,
    0xa54ff53a5f1d36f1,
    0x510e527fade682d1,
    0x9b05688c2b3e6c1f,
    0x1f83d9abfb41bd6b,
    0x5be0cd19137e2179,
];

/// 12 轮的 σ 置换表（每轮换消息字的取法）。
const 置换表: [[usize; 16]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
];

/// BLAKE2b 的 G 混合函数（4 个状态字 + 2 个消息字）。
fn 混合(状态: &mut [u64; 16], 甲: usize, 乙: usize, 丙: usize, 丁: usize, x: u64, y: u64) {
    状态[甲] = 状态[甲].wrapping_add(状态[乙]).wrapping_add(x);
    状态[丁] = (状态[丁] ^ 状态[甲]).rotate_right(32);
    状态[丙] = 状态[丙].wrapping_add(状态[丁]);
    状态[乙] = (状态[乙] ^ 状态[丙]).rotate_right(24);
    状态[甲] = 状态[甲].wrapping_add(状态[乙]).wrapping_add(y);
    状态[丁] = (状态[丁] ^ 状态[甲]).rotate_right(16);
    状态[丙] = 状态[丙].wrapping_add(状态[丁]);
    状态[乙] = (状态[乙] ^ 状态[丙]).rotate_right(63);
}

/// 压一块 128 字节。
fn 压缩(状态: &mut [u64; 8], 块: &[u8; 128], 计数器: u128, 末块: bool) {
    let mut 消息字 = [0u64; 16];
    for i in 0..16 {
        let mut 八字节 = [0u8; 8];
        八字节.copy_from_slice(&块[8 * i..8 * i + 8]);
        消息字[i] = u64::from_le_bytes(八字节);
    }
    let mut v = [0u64; 16];
    v[..8].copy_from_slice(状态);
    v[8..].copy_from_slice(&BLAKE2B初值);
    // 低 64 位、高 64 位计数器。
    v[12] ^= 计数器 as u64;
    v[13] ^= (计数器 >> 64) as u64;
    // 末块标志。
    if 末块 {
        v[14] = !v[14];
    }
    for 轮 in 0..12 {
        let s = &置换表[轮];
        混合(&mut v, 0, 4, 8, 12, 消息字[s[0]], 消息字[s[1]]);
        混合(&mut v, 1, 5, 9, 13, 消息字[s[2]], 消息字[s[3]]);
        混合(&mut v, 2, 6, 10, 14, 消息字[s[4]], 消息字[s[5]]);
        混合(&mut v, 3, 7, 11, 15, 消息字[s[6]], 消息字[s[7]]);
        混合(&mut v, 0, 5, 10, 15, 消息字[s[8]], 消息字[s[9]]);
        混合(&mut v, 1, 6, 11, 12, 消息字[s[10]], 消息字[s[11]]);
        混合(&mut v, 2, 7, 8, 13, 消息字[s[12]], 消息字[s[13]]);
        混合(&mut v, 3, 4, 9, 14, 消息字[s[14]], 消息字[s[15]]);
    }
    for i in 0..8 {
        状态[i] ^= v[i] ^ v[i + 8];
    }
}

/// BLAKE2b 摘要（默认 64 字节）。
pub(crate) fn 哈希摘要_blake2b(数据: &[u8]) -> [u8; 64] {
    let 出 = 哈希摘要_blake2b_定长(数据, 64);
    let mut 定长 = [0u8; 64];
    定长.copy_from_slice(&出);
    定长
}

/// BLAKE2b 摘要，可指定摘要字节数（1..=64）。
pub(crate) fn 哈希摘要_blake2b_定长(数据: &[u8], 长度: usize) -> Vec<u8> {
    let 长度 = 长度.clamp(1, 64);
    let mut 状态 = BLAKE2B初值;
    // 参数块：摘要长度、密钥长度（这里是 0）、扇区号（0）。
    状态[0] ^= 0x0101_0000 ^ (长度 as u64);
    let 整块数 = 数据.len() / 128;
    let 尾部 = 数据.len() % 128;
    let mut 计数器: u128 = 0;
    for i in 0..整块数 {
        计数器 += 128;
        let 末块 = 尾部 == 0 && i + 1 == 整块数;
        let mut 块 = [0u8; 128];
        块.copy_from_slice(&数据[i * 128..(i + 1) * 128]);
        压缩(&mut 状态, &块, 计数器, 末块);
    }
    if 尾部 > 0 {
        let mut 块 = [0u8; 128];
        块[..尾部].copy_from_slice(&数据[整块数 * 128..]);
        计数器 += 尾部 as u128;
        压缩(&mut 状态, &块, 计数器, true);
    }
    if 数据.is_empty() {
        // 空消息也要压一块（末块标志在这里给）。
        压缩(&mut 状态, &[0u8; 128], 0, true);
    }
    let mut 出 = Vec::with_capacity(长度);
    for i in 0..长度 {
        出.push((状态[i / 8] >> (8 * (i % 8))) as u8);
    }
    出
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 十六进制(数据: &[u8]) -> String {
        哈希摘要_blake2b(数据).iter().map(|b| format!("{:02x}", b)).collect()
    }

    #[test]
    fn 空串的口令() {
        assert_eq!(
            十六进制(b""),
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419\
             d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        );
    }

    #[test]
    fn abc的口令() {
        assert_eq!(
            十六进制(b"abc"),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1\
             7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
    }

    #[test]
    fn 超过一块的口令() {
        assert_eq!(
            十六进制(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnopqrstuvwxyz"),
            "91a68685861a6a1de42b4d0ecf1f878376f92e4ed3094eba83be7ef9e4fc185e\
             7173c72fac59e0d9bed3a846bf672e45643ccfbde68e2b22f3e485d87860a71f"
        );
    }

    #[test]
    fn 正好一块的口令() {
        assert_eq!(
            十六进制(&[b'a'; 128]),
            "fc6c71f688f43ea7d60817478808f3cac753e61571865c95adbc2d9122c943a7\
             6b92c2cb1047ef3fe7bf6e436ec1d0a99a9e5b216780bf7fed9d7ca91d3a8f3b"
        );
    }

    #[test]
    fn 一块多的口令() {
        assert_eq!(
            十六进制(&[b'a'; 200]),
            "932355851d75f09c18646a9da87c25e055bc57f113121ad1ec63d45e7a1d62ab9\
             133f8b7d1d7de9e0afa784eb6a8a11d78683013d0a672611f17668d9577d209"
        );
    }
}
