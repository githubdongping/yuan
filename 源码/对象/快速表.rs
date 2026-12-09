//! 内部哈希表用的快速哈希器。
//!
//! 对应 CPython 的 `Include/pyhash.h`：CPython 给字典键用的是自己的
//! SipHash-1-3（`_Py_HashSecret` 加盐），既快又防碰撞攻击。这里的表都
//! 只在解释器内部使用、键来自被执行的源码，不需要抗哈希洪水，所以用
//! 更便宜的乘法哈希（FxHash 一类的取法）：一轮 `rotate + xor + mul`
//! 就够，短字符串键上比标准库默认的 SipHash-1-3 快数倍。
//!
//! 与标准库 `HashMap` 的接口保持一致：`快速表<K, V>` 就是换了
//! `BuildHasher` 的 `HashMap`，`default()` 可直接构造。

/// FxHash 的 64 位乘子（2^64 / φ 的奇数近似）。
const 乘子: u64 = 0x517c_c1b7_2722_0a95;

/// 一次性、无密钥的 64 位乘法哈希器。
#[derive(Default, Clone, Copy)]
pub struct 快速哈希器 {
    状态: u64,
}

impl 快速哈希器 {
    /// 新建一个空状态。
    #[inline]
    pub fn 新建() -> Self {
        快速哈希器 { 状态: 0 }
    }

    /// 混入一个字（`rotate_left(5) ^ 字` 再乘，与 FxHash 同构）。
    #[inline]
    fn 混入(&mut self, 字: u64) {
        self.状态 = (self.状态.rotate_left(5) ^ 字).wrapping_mul(乘子);
    }
}

impl std::hash::Hasher for 快速哈希器 {
    #[inline]
    fn finish(&self) -> u64 {
        self.状态
    }

    /// 按 8 字节一组混入，尾部不足 8 字节的补零后混一次。
    ///
    /// 文本键（中文 UTF-8 通常 3 字节/字）走的就是这条路径；
    /// 只做一次除法取块，不逐字节处理。
    #[inline]
    fn write(&mut self, 字节: &[u8]) {
        let mut 块 = 字节.chunks_exact(8);
        for 一  in &mut 块 {
            let mut 数 = [0u8; 8];
            数.copy_from_slice(一);
            self.混入(u64::from_le_bytes(数));
        }
        let 余 = 块.remainder();
        if !余.is_empty() {
            let mut 数 = [0u8; 8];
            数[..余.len()].copy_from_slice(余);
            self.混入(u64::from_le_bytes(数));
        }
    }

    #[inline]
    fn write_u8(&mut self, v: u8) {
        self.混入(v as u64);
    }

    #[inline]
    fn write_u32(&mut self, v: u32) {
        self.混入(v as u64);
    }

    #[inline]
    fn write_u64(&mut self, v: u64) {
        self.混入(v);
    }

    #[inline]
    fn write_usize(&mut self, v: usize) {
        self.混入(v as u64);
    }

    #[inline]
    fn write_i64(&mut self, v: i64) {
        self.混入(v as u64);
    }
}

/// 换了快速哈希器的哈希表。
pub type 快速表<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<快速哈希器>>;

/// 新建一张快速表（等价于 `快速表::default()`，只是省掉类型推断噪音）。
#[inline]
pub fn 新建快速表<K, V>() -> 快速表<K, V> {
    快速表::default()
}

/// 把标准哈希表转成快速表（构造点用：类体字典、模块字典都是先建成标准表）。
#[inline]
pub fn 转换<K: std::hash::Hash + Eq, V>(表: std::collections::HashMap<K, V>) -> 快速表<K, V> {
    表.into_iter().collect()
}

/// 把快速表还原成标准哈希表（对外交出快照时用）。
#[inline]
pub fn 还原<K: std::hash::Hash + Eq, V>(表: 快速表<K, V>) -> std::collections::HashMap<K, V> {
    表.into_iter().collect()
}

#[cfg(test)]
mod 快速表测试 {
    use super::*;
    use std::hash::Hasher;

    #[test]
    fn 同内容同哈希() {
        let mut a = 快速哈希器::新建();
        let mut b = 快速哈希器::新建();
        std::hash::Hash::hash("计数器的加", &mut a);
        std::hash::Hash::hash("计数器的加", &mut b);
        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn 不同内容不同哈希() {
        let mut a = 快速哈希器::新建();
        let mut b = 快速哈希器::新建();
        std::hash::Hash::hash("计数器", &mut a);
        std::hash::Hash::hash("计数器2", &mut b);
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn 快速表基本增删改查() {
        let mut 表: 快速表<String, i32> = 新建快速表();
        表.insert("甲".to_string(), 1);
        表.insert("乙".to_string(), 2);
        assert_eq!(表.get("甲"), Some(&1));
        *表.get_mut("乙").unwrap() = 20;
        assert_eq!(表.get("乙"), Some(&20));
        assert_eq!(表.remove("甲"), Some(1));
        assert_eq!(表.len(), 1);
    }
}
