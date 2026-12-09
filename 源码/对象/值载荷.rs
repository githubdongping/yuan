//! 值的大载荷结构（阶段 B2 甲②：把 `值` 从 32B 压到 24B）。
//!
//! 盘点结论（第 361 轮）：`十进制(i128, u32)` 与
//! `切片 { 下界, 上界, step }` 的载荷都是 24B，其中 `i128` 还把
//! `值` 的对齐顶到 16B，于是 `size_of::<值>() == 32`。
//!
//! 这里把两个大载荷各自装箱成 `Rc<…>`：`值` 的最大内联载荷降回 16B
//! （`复数(f64,f64)` / `分数(i64,i64)`），于是 `值` 变成 **24B / 8B 对齐**，
//! 栈帧与 `Vec<值>` 的内存随之少四分之一。
//!
//! 代价：新建十进制 / 切片时多一次 `Rc` 分配。二者都不是热路径
//! （十进制只在显式构造时产生；切片只在 `a[1:2]` 这类下标运算里产生），
//! 基准测试（启动 / 循环 / 倍率）不劣化。

use std::rc::Rc;

use super::值;

/// 十进制的载荷：系数 + 小数位数。
#[derive(Clone, Debug)]
pub struct 十进制数据 {
    /// 系数（不含小数点）。
    pub 系数: i128,
    /// 小数位数。
    pub 小数位: u32,
}

/// 切片的载荷：下界 / 上界 / 步长。
#[derive(Clone, Debug)]
pub struct 切片数据 {
    /// 下界。
    pub 下界: Option<Box<值>>,
    /// 上界。
    pub 上界: Option<Box<值>>,
    /// 步长。
    pub 步长: Option<Box<值>>,
}

impl 值 {
    /// 新建十进制值（系数 + 小数位数）。
    pub fn 新建十进制(系数: i128, 小数位: u32) -> 值 {
        值::十进制(Rc::new(十进制数据 { 系数, 小数位 }))
    }

    /// 新建切片值（下界 / 上界 / 步长，三者皆可为 `None`）。
    pub fn 新建切片(
        下界: Option<Box<值>>,
        上界: Option<Box<值>>,
        步长: Option<Box<值>>,
    ) -> 值 {
        值::切片(Rc::new(切片数据 { 下界, 上界, 步长 }))
    }

    /// 取十进制的 `(系数, 小数位数)`；不是十进制时返回 `None`。
    pub fn 十进制部分(&self) -> Option<(i128, u32)> {
        match self {
            值::十进制(d) => Some((d.系数, d.小数位)),
            _ => None,
        }
    }

    /// 取切片载荷；不是切片时返回 `None`。
    pub fn 切片载荷(&self) -> Option<&切片数据> {
        match self {
            值::切片(d) => Some(d),
            _ => None,
        }
    }
}

#[cfg(test)]
mod 载荷测试 {
    use super::*;
    use std::mem::{align_of, size_of};

    /// 甲② 的硬指标：`值` 必须是 24B / 8B 对齐。
    ///
    /// 装箱前是 32B / 16B 对齐（`十进制(i128,u32)` 顶高对齐，
    /// `切片 { 下界, 上界, step }` 载荷 24B），栈帧与 `Vec<值>` 都要多背四分之一。
    #[test]
    fn 值的体积是二十四字节() {
        assert_eq!(size_of::<值>(), 24, "值的大小应回到 24B");
        assert_eq!(align_of::<值>(), 8, "值的对齐应回到 8B");
        assert!(
            size_of::<Option<值>>() <= 32,
            "Option<值> 不应膨胀到 32B 以上"
        );
    }

    #[test]
    fn 十进制载荷往返() {
        let v = 值::新建十进制(12345, 2);
        assert_eq!(v.十进制部分(), Some((12345, 2)));
        assert_eq!(值::整数(7).十进制部分(), None);
    }

    #[test]
    fn 切片载荷往返() {
        let v = 值::新建切片(
            Some(Box::new(值::整数(1))),
            Some(Box::new(值::整数(9))),
            None,
        );
        let d = v.切片载荷().expect("应是切片");
        assert_eq!(d.下界.as_deref(), Some(&值::整数(1)));
        assert_eq!(d.上界.as_deref(), Some(&值::整数(9)));
        assert!(d.步长.is_none());
        assert!(值::整数(1).切片载荷().is_none());
    }
}
