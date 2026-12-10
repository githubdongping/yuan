// —— 签名（CPython 的 hmac）：HMAC-SHA256 ——
//
// 结构：K 先补/截到 64 字节，inner = H(K^ipad ‖ 数据)，outer = H(K^opad ‖ inner)。
// 与 CPython 的 hmac.new(密钥, 数据, hashlib.sha256) 逐字节一致。

use super::*;
use super::哈希::{哈希摘要, 哈希摘要_带初值, SHA256初值};

const 块长: usize = 64;

fn 密钥块(密钥: &[u8]) -> Vec<u8> {
    let mut 块 = if 密钥.len() > 块长 {
        哈希摘要(密钥).to_vec()
    } else {
        密钥.to_vec()
    };
    块.resize(块长, 0);
    块
}

fn 取字节(实参: &[值], 下标: usize, 名: &str) -> Result<Vec<u8>, 运行时错误> {
    if 实参.len() <= 下标 {
        return Err(运行时错误::新建(
            "TypeError",
            format!("{} 缺少第 {} 个参数", 名, 下标 + 1),
        ));
    }
    match &实参[下标] {
        值::字节串(b) => Ok(b.as_ref().clone()),
        值::文本(t) => Ok(t.as_bytes().to_vec()),
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("{} 的参数必须是字节串或文本", 名),
        )),
    }
}

pub(crate) fn 签名字节(密钥: &[u8], 数据: &[u8]) -> [u8; 32] {
    let 块 = 密钥块(密钥);
    let mut 内 = Vec::with_capacity(块长 + 数据.len());
    内.extend(块.iter().map(|b| b ^ 0x36));
    内.extend_from_slice(数据);
    let 内密 = 哈希摘要_带初值(&内, SHA256初值);
    let mut 外 = Vec::with_capacity(块长 + 32);
    外.extend(块.iter().map(|b| b ^ 0x5c));
    外.extend_from_slice(&内密);
    哈希摘要_带初值(&外, SHA256初值)
}

pub(crate) fn 签名_摘要(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 取字节(&实参, 0, "摘要")?;
    let 密钥 = 取字节(&实参, 1, "摘要")?;
    let 值 = 签名字节(&密钥, &数据);
    let 十六进制: String = 值.iter().map(|b| format!("{:02x}", b)).collect();
    Ok(文本值(十六进制))
}

pub(crate) fn 签名_摘要字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 取字节(&实参, 0, "摘要字节")?;
    let 密钥 = 取字节(&实参, 1, "摘要字节")?;
    Ok(值::字节串(std::rc::Rc::new(签名字节(&密钥, &数据).to_vec())))
}

pub(crate) fn 签名_比较(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 取字节(&实参, 0, "比较")?;
    let 乙 = 取字节(&实参, 1, "比较")?;
    if 甲.len() != 乙.len() {
        return Ok(值::布尔(false));
    }
    let mut 差 = 0u8;
    for (a, b) in 甲.iter().zip(乙.iter()) {
        差 |= a ^ b;
    }
    Ok(值::布尔(差 == 0))
}

pub(crate) fn 建设置签名() -> 值 {
    let mut b = super::模块构建器::新建();
    b.函数("摘要", "digest", 签名_摘要);
    b.函数("摘要字节", "digest_bytes", 签名_摘要字节);
    b.函数("比较", "compare_digest", 签名_比较);
    b.完成("签名")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 与RFC4231一致() {
        let 密钥 = vec![0x0bu8; 20];
        let 数据 = b"Hi There";
        let 值 = 签名字节(&密钥, 数据);
        let 十六进制: String = 值.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(
            十六进制,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn 长密钥先摘要() {
        let 密钥 = vec![0xaau8; 80];
        let 值 = 签名字节(&密钥, b"test");
        assert_eq!(值.len(), 32);
    }
}
