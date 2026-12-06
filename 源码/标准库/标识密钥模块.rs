// 唯一标识（uuid）与密钥（secrets）模块。

use super::*;
pub(crate) fn 随机字节(n: usize) -> Vec<u8> {
    use std::hash::{BuildHasher, Hasher};
    let mut 输出: Vec<u8> = Vec::with_capacity(n + 8);
    let mut 计数器: u64 = 0;
    while 输出.len() < n {
        let 状态 = std::collections::hash_map::RandomState::new();
        let mut h = 状态.build_hasher();
        h.write_u64(计数器);
        let 纳秒值 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        h.write_u128(纳秒值);
        输出.extend_from_slice(&h.finish().to_le_bytes());
        计数器 = 计数器.wrapping_add(1);
    }
    输出.truncate(n);
    输出
}

pub(crate) fn 生成唯一标识四(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut b = 随机字节(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let 十六进制值: String = b.iter().map(|x| format!("{:02x}", x)).collect();
    Ok(文本值(format!(
        "{}-{}-{}-{}-{}",
        &十六进制值[0..8],
        &十六进制值[8..12],
        &十六进制值[12..16],
        &十六进制值[16..20],
        &十六进制值[20..32]
    )))
}

pub(crate) fn 密钥令牌十六进制(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 实参.first() {
        Some(值::整数(n)) => (*n).max(0) as usize,
        _ => 32,
    };
    let bytes = 随机字节(n);
    let 十六进制值: String = bytes.iter().map(|x| format!("{:02x}", x)).collect();
    Ok(文本值(&十六进制值))
}

pub(crate) fn 密钥令牌字节(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 实参.first() {
        Some(值::整数(n)) => (*n).max(0) as usize,
        _ => 32,
    };
    Ok(值::字节串(std::rc::Rc::new(随机字节(n))))
}

pub(crate) fn 密钥选择(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        Some(v) => 虚机.迭代为列表(v)?,
        None => return Err(运行时错误::新建("TypeError", "选择元素() 需要序列")),
    };
    if 项目.is_empty() {
        return Err(运行时错误::新建("IndexError", "从空序列里选择元素"));
    }
    let r = 随机字节(8);
    let mut v: u64 = 0;
    for x in r {
        v = (v << 8) | x as u64;
    }
    Ok(项目[(v % 项目.len() as u64) as usize].clone())
}

pub(crate) fn 建唯一标识() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("四", "uuid4", 生成唯一标识四);
    b.完成("唯一标识")
}

pub(crate) fn 建密钥() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("令牌十六进制", "token_hex", 密钥令牌十六进制);
    b.函数("令牌字节", "token_bytes", 密钥令牌字节);
    b.函数("选择元素", "choice", 密钥选择);
    b.完成("密钥")
}
