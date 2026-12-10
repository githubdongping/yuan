// —— SHA-512（哈希.摘要 的 "sha512" 算法） ——
//
// 结构与 SHA-256 一样，只是字宽 64 位、轮数 80、常量表更长。
// 与 CPython 的 hashlib.sha512 逐位一致。

pub(crate) const 五一二常量表: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

pub(crate) const 五一二初值: [u64; 8] = [
    0x6a09e667f3bcc908,
    0xbb67ae8584caa73b,
    0x3c6ef372fe94f82b,
    0xa54ff53a5f1d36f1,
    0x510e527fade682d1,
    0x9b05688c2b3e6c1f,
    0x1f83d9abfb41bd6b,
    0x5be0cd19137e2179,
];

/// SHA-384 的初值。
pub(crate) const 三八四初值: [u64; 8] = [
    0xcbbb9d5dc1059ed8,
    0x629a292a367cd507,
    0x9159015a3070dd17,
    0x152fecd8f70e5939,
    0x67332667ffc00b31,
    0x8eb44a8768581511,
    0xdb0c2e0d64f98fa7,
    0x47b5481dbefa4fa4,
];

pub(crate) fn 哈希摘要_sha512(数据: &[u8]) -> [u8; 64] {
    哈希摘要_sha512_带初值(数据, 五一二初值)
}

pub(crate) fn 哈希摘要_sha512_带初值(数据: &[u8], 初值: [u64; 8]) -> [u8; 64] {
    let mut 消息 = 数据.to_vec();
    let 位值长度 = (数据.len() as u128).wrapping_mul(8);
    // SHA-512 的块是 128 字节，长度字段占 16 字节
    消息.push(0x80);
    while 消息.len() % 128 != 112 {
        消息.push(0);
    }
    消息.extend_from_slice(&位值长度.to_be_bytes());

    let mut h: [u64; 8] = 初值;

    for 块 in 消息.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut 八字节 = [0u8; 8];
            八字节.copy_from_slice(&块[8 * i..8 * i + 8]);
            w[i] = u64::from_be_bytes(八字节);
        }
        for i in 16..80 {
            let 序列零 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let 序列一 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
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
        for i in 0..80 {
            let 序列一 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let 字符值 = (e & f) ^ ((!e) & g);
            let 临时一 = 头二
                .wrapping_add(序列一)
                .wrapping_add(字符值)
                .wrapping_add(五一二常量表[i])
                .wrapping_add(w[i]);
            let 序列零 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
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
    let mut 输出 = [0u8; 64];
    for i in 0..8 {
        输出[8 * i..8 * i + 8].copy_from_slice(&h[i].to_be_bytes());
    }
    输出
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 十六进制(数据: &[u8]) -> String {
        哈希摘要_sha512(数据).iter().map(|b| format!("{:02x}", b)).collect()
    }

    #[test]
    fn 空串的口令() {
        assert_eq!(
            十六进制(b""),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
             47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
    }

    #[test]
    fn abc的口令() {
        assert_eq!(
            十六进制(b"abc"),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
    }

    #[test]
    fn 两行口令() {
        assert_eq!(
            十六进制(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn\
                        hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
            "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018\
             501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
        );
    }
}
