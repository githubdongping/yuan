// ———————————————————————————————————————————————————————————
// uuid（通用唯一标识）
// ———————————————————————————————————————————————————————————

use super::*;
use crate::标准库::哈希::哈希摘要_sha1;

fn 十六进制(字节: &[u8]) -> String {
    let mut 输出 = String::new();
    for b in 字节 {
        输出.push_str(&format!("{:02x}", b));
    }
    输出
}

fn 格式化(字节: &[u8; 16]) -> String {
    let 全 = 十六进制(字节);
    format!(
        "{}-{}-{}-{}-{}",
        &全[0..8],
        &全[8..12],
        &全[12..16],
        &全[16..20],
        &全[20..32]
    )
}

thread_local! {
    static 随机状态: std::cell::Cell<u64> = std::cell::Cell::new(0);
}

fn 下一个随机数() -> u64 {
    let 种子 = 随机状态.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9e37_79b9_7f4a_7c15)
                | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        c.set(x);
        x
    });
    种子
}

pub(crate) fn 标识_版本四(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 字节 = [0u8; 16];
    for 段 in 字节.chunks_mut(8) {
        let n = 下一个随机数().to_le_bytes();
        let 长 = 段.len();
        段.copy_from_slice(&n[..长]);
    }
    字节[6] = (字节[6] & 0x0f) | 0x40;
    字节[8] = (字节[8] & 0x3f) | 0x80;
    Ok(文本值(格式化(&字节)))
}

fn 命名空间字节(v: &值) -> Result<[u8; 16], 运行时错误> {
    const DNS: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x10, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    const URL: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    const OID: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x12, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    const X500: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x14, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    let 文本 = match v {
        值::文本(s) => s.to_string(),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "标识：命名空间得是文本（dns/url/oid/x500 或 36 位的 UUID）",
            ))
        }
    };
    match 文本.to_ascii_lowercase().as_str() {
        "dns" => return Ok(DNS),
        "url" => return Ok(URL),
        "oid" => return Ok(OID),
        "x500" => return Ok(X500),
        _ => {}
    }
    let 净化: String = 文本.chars().filter(|c| *c != '-').collect();
    if 净化.len() != 32 || !净化.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(运行时错误::新建(
            "ValueError",
            format!("标识：命名空间 “{}” 不是 dns/url/oid/x500，也不是 36 位的 UUID", 文本),
        ));
    }
    let mut 字节 = [0u8; 16];
    for i in 0..16 {
        let 段 = &净化[i * 2..i * 2 + 2];
        字节[i] = u8::from_str_radix(段, 16).unwrap_or(0);
    }
    Ok(字节)
}

pub(crate) fn 标识_版本五(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 空间 = 命名空间字节(&取实参(&实参, 0)?)?;
    let 名 = 字符串(&实参, 1)?;
    let mut 输入: Vec<u8> = Vec::with_capacity(16 + 名.len());
    输入.extend_from_slice(&空间);
    输入.extend_from_slice(名.as_bytes());
    let 摘要 = 哈希摘要_sha1(&输入);
    let mut 字节 = [0u8; 16];
    字节.copy_from_slice(&摘要[..16]);
    字节[6] = (字节[6] & 0x0f) | 0x50;
    字节[8] = (字节[8] & 0x3f) | 0x80;
    Ok(文本值(格式化(&字节)))
}

pub(crate) fn 标识_版本三(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 空间 = 命名空间字节(&取实参(&实参, 0)?)?;
    let 名 = 字符串(&实参, 1)?;
    let mut 输入: Vec<u8> = Vec::with_capacity(16 + 名.len());
    输入.extend_from_slice(&空间);
    输入.extend_from_slice(名.as_bytes());
    let 摘要 = crate::标准库::哈希::哈希摘要_md5(&输入);
    let mut 字节 = [0u8; 16];
    字节.copy_from_slice(&摘要[..16]);
    字节[6] = (字节[6] & 0x0f) | 0x30;
    字节[8] = (字节[8] & 0x3f) | 0x80;
    Ok(文本值(格式化(&字节)))
}

pub(crate) fn 建标识() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("版本四", "uuid4", 标识_版本四);
    b.函数("版本三", "uuid3", 标识_版本三);
    b.函数("版本五", "uuid5", 标识_版本五);
    b.完成("标识")
}
