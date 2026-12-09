//! `二分` 包：CPython 的 `bisect`（在有序列表里二分查找 / 插入）。
//!
//! 只用 `<` 比较（与 CPython 一致），所以要求列表**已经升序**；不检查。
//! `左查找`/`右查找` 的区别只在元素相等时停在左边还是右边：
//!
//! - `左查找(列表, 项)`：第一个 `>= 项` 的位置（`bisect_left`）；
//! - `右查找(列表, 项)`：第一个 `> 项` 的位置（`bisect_right`，也就是
//!   CPython 里别名 `bisect` 的那个）。

use super::*;

/// 取第 `下标` 个实参，要求是列表。
fn 取列表(实参: &[值], 下标: usize) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    match 取实参(实参, 下标)? {
        值::列表(l) => Ok(l),
        其他 => Err(文本错误(format!(
            "第 {} 个参数必须是列表，却得到 {}",
            下标 + 1,
            其他.类型名()
        ))),
    }
}

/// `甲 < 乙`。
fn 小于(虚机: &mut 虚拟机, 甲: &值, 乙: &值) -> Result<bool, 运行时错误> {
    Ok(虚机
        .比较(crate::语法树::比较运算::小于, 甲, 乙)?
        .为真())
}

/// 取查找区间 `(lo, hi)`：缺省 `0..长度`，越界按 CPython 的做法夹到边界。
fn 取区间(实参: &[值], 长: usize) -> Result<(usize, usize), 运行时错误> {
    let 甲 = if 实参.len() > 2 {
        整数实参(实参, 2)?
    } else {
        0
    };
    let 乙 = if 实参.len() > 3 {
        整数实参(实参, 3)?
    } else {
        长 as i64
    };
    let lo = 甲.max(0) as usize;
    let hi = 乙.max(0).min(长 as i64) as usize;
    if lo > hi {
        return Err(运行时错误::新建(
            "ValueError",
            format!("查找区间的下界 {} 大于上界 {}", lo, hi),
        ));
    }
    Ok((lo, hi))
}

/// `左查找(列表, 项[, lo[, hi]])` / `bisect_left`。
pub(crate) fn 二分_左查找(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 借用 = 列表.borrow();
    let (mut lo, mut hi) = 取区间(&实参, 借用.len())?;
    while lo < hi {
        let 中 = (lo + hi) / 2;
        if 小于(虚机, &借用[中], &项)? {
            lo = 中 + 1;
        } else {
            hi = 中;
        }
    }
    Ok(值::整数(lo as i64))
}

/// `右查找(列表, 项[, lo[, hi]])` / `bisect_right`（别名 `bisect`）。
pub(crate) fn 二分_右查找(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 借用 = 列表.borrow();
    let (mut lo, mut hi) = 取区间(&实参, 借用.len())?;
    while lo < hi {
        let 中 = (lo + hi) / 2;
        if 小于(虚机, &项, &借用[中])? {
            hi = 中;
        } else {
            lo = 中 + 1;
        }
    }
    Ok(值::整数(lo as i64))
}

/// 插入的公共部分：算出位置并 `insert`。
fn 插入(虚机: &mut 虚拟机, 实参: Vec<值>, 靠右: bool) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 位 = {
        let 借用 = 列表.borrow();
        let (mut lo, mut hi) = 取区间(&实参, 借用.len())?;
        while lo < hi {
            let 中 = (lo + hi) / 2;
            let 往右 = if 靠右 {
                !小于(虚机, &项, &借用[中])?
            } else {
                小于(虚机, &借用[中], &项)?
            };
            if 往右 {
                lo = 中 + 1;
            } else {
                hi = 中;
            }
        }
        lo
    };
    列表.borrow_mut().insert(位, 项);
    Ok(值::空)
}

/// `左插入(列表, 项[, lo[, hi]])` / `insort_left`。
pub(crate) fn 二分_左插入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    插入(虚机, 实参, false)
}

/// `右插入(列表, 项[, lo[, hi]])` / `insort_right`（别名 `insort`）。
pub(crate) fn 二分_右插入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    插入(虚机, 实参, true)
}

/// 建 `二分` 模块。
pub(crate) fn 建二分() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("左查找", "bisect_left", 二分_左查找);
    b.函数("右查找", "bisect_right", 二分_右查找);
    b.函数("左插入", "insort_left", 二分_左插入);
    b.函数("右插入", "insort_right", 二分_右插入);
    // CPython 的 `bisect` 就是 `bisect_right`，`insort` 就是 `insort_right`。
    b.别名("右查找", "bisect");
    b.别名("右插入", "insort");
    b.完成("二分")
}
