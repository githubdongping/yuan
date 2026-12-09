//! 值的哈希 —— 对应 CPython 的 `Objects/object.c` 里的 `tp_hash`（甲③）。
//!
//! 独立成文件有两个目的：
//! 1. `值.rs` 逼近门禁的 1500 行上限，哈希表是独立关注点，适合独立；
//! 2. 「相等即同哈希」的纪律集中在这里维护：数值塔统一、复数虚部为 0 与
//!    实数同哈希、分数分母为 1 与整数同哈希。

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::值;
use super::十进制去尾零;

impl Hash for 值 {
    fn hash<H: Hasher>(&self, 状态值: &mut H) {
        // 数值统一：整数 1、浮点 1.0、布尔 真 必须得到相同的哈希。
        match self {
            值::未绑定 => {
                状态值.write_u8(255);
            }
            值::布尔(b) => {
                状态值.write_u8(0);
                状态值.write_i64(*b as i64);
            }
            值::整数(i) => {
                状态值.write_u8(0);
                状态值.write_i64(*i);
            }
            值::大整数(b) => {
                // 标记 2 与整数的 0 区分开；因为超出 `i64` 的数永远不以 `Int` 存在，
                // 两者不可能代表同一个值，也就不需要哈希一致。
                状态值.write_u8(2);
                状态值.write_u8(b.负 as u8);
                for d in &b.位 {
                    状态值.write_u32(*d);
                }
            }
            值::浮点(f) => {
                状态值.write_u8(0);
                if f.fract() == 0.0 && f.is_finite() && *f >= i64::MIN as f64 && *f <= i64::MAX as f64
                {
                    状态值.write_i64(*f as i64);
                } else {
                    状态值.write_u64(f.to_bits());
                }
            }
            值::空 => {
                状态值.write_u8(1);
            }
            值::未实现 => {
                状态值.write_u8(2);
            }
            值::文本(s) => {
                状态值.write_u8(3);
                状态值.write(s.as_bytes());
            }
            值::字节串(b) => {
                状态值.write_u8(4);
                状态值.write(b);
            }
            值::字节数组(b) => {
                状态值.write_u8(17);
                状态值.write_usize(Rc::as_ptr(b) as usize);
            }
            值::复数(re, im) => {
                // 虚部为 0 的复数与实数相等（`相等` 分支按 `im == 0.0` 判定），
                // 哈希必须与整数/浮点一致，否则破坏「相等即同哈希」。
                if *im == 0.0 {
                    状态值.write_u8(0);
                    if re.fract() == 0.0
                        && re.is_finite()
                        && *re >= i64::MIN as f64
                        && *re <= i64::MAX as f64
                    {
                        状态值.write_i64(*re as i64);
                    } else {
                        状态值.write_u64(re.to_bits());
                    }
                } else {
                    状态值.write_u8(19);
                    状态值.write_u64(re.to_bits());
                    状态值.write_u64(im.to_bits());
                }
            }
            值::分数(数值实参, den) => {
                // 分母为 1 的分数与整数相等（`相等` 分支按 `den == 1` 判定），哈希须一致。
                if *den == 1 {
                    状态值.write_u8(0);
                    状态值.write_i64(*数值实参);
                } else {
                    状态值.write_u8(20);
                    状态值.write_i64(*数值实参);
                    状态值.write_i64(*den);
                }
            }
            值::十进制(d) => {
                状态值.write_u8(21);
                let (v, s) = 十进制去尾零(d.系数, d.小数位);
                状态值.write_i128(v);
                状态值.write_u32(s);
            }
            值::内存视图(m) => {
                状态值.write_u8(22);
                状态值.write_usize(Rc::as_ptr(&m.缓冲) as usize);
                状态值.write_usize(m.偏移);
                状态值.write_usize(m.字节数);
            }
            值::部分(p) => {
                状态值.write_u8(23);
                状态值.write_usize(Rc::as_ptr(p) as usize);
            }
            值::元组(t) => {
                状态值.write_u8(5);
                状态值.write_usize(t.len());
                for v in t.iter() {
                    v.hash(状态值);
                }
            }
            值::列表(l) => {
                状态值.write_u8(6);
                状态值.write_usize(l.borrow().len());
            }
            值::字典(d) => {
                状态值.write_u8(7);
                状态值.write_usize(d.borrow().长度());
            }
            值::字典视图(d, k) => {
                状态值.write_u8(24);
                状态值.write_u8(*k);
                状态值.write_usize(d.borrow().长度());
            }
            值::集合(s) => {
                状态值.write_u8(8);
                状态值.write_usize(s.borrow().长度());
            }
            值::冻结集合(s) => {
                状态值.write_u8(18);
                状态值.write_usize(s.len());
                for v in s.iter() {
                    v.hash(状态值);
                }
            }
            值::实例(i) => {
                状态值.write_u8(9);
                状态值.write_usize(Rc::as_ptr(i) as usize);
            }
            值::类型(t) => {
                状态值.write_u8(10);
                状态值.write_usize(Rc::as_ptr(t) as usize);
            }
            值::函数(f) => {
                状态值.write_u8(11);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::扩展函数(f) => {
                状态值.write_u8(28);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::内建(f) => {
                状态值.write_u8(12);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::绑定方法(m) => {
                状态值.write_u8(13);
                状态值.write_usize(Rc::as_ptr(m) as usize);
            }
            值::模块(m) => {
                状态值.write_u8(14);
                状态值.write_usize(Rc::as_ptr(m) as usize);
            }
            值::生成器(g) => {
                std::ptr::hash(Rc::as_ptr(g), 状态值);
            }
            值::未来(f) => {
                状态值.write_u8(16);
                std::ptr::hash(Rc::as_ptr(f), 状态值);
            }
            值::迭代器(i) => {
                状态值.write_u8(15);
                状态值.write_usize(Rc::as_ptr(i) as usize);
            }
            值::切片(d) => {
                状态值.write_u8(16);
                状态值.write_u8(0);
                // 按三段边界哈希，分布比常量好；相等性仍由 `相等` 分支判定。
                for 段 in [&d.下界, &d.上界, &d.步长] {
                    match 段 {
                        Some(v) => {
                            状态值.write_u8(1);
                            v.hash(状态值);
                        }
                        None => {
                            状态值.write_u8(0);
                        }
                    }
                }
            }
        }
    }
}
