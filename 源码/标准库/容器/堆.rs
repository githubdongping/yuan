//! `堆` 包：CPython 的 `heapq`（最小堆算法）。
//!
//! 与 CPython 一样，堆就是普通列表：`堆[0]` 永远是最小项，其余元素只保证
//! 「父项不大于子项」。这样 `压入`/`弹出` 都是 O(log n)，而且列表本身能用
//! `len`、`for` 直接遍历。
//!
//! 比较一律走 [`虚拟机::比较`]（`<`），所以整数、浮点、文本、元组都能进堆，
//! 与 Python 的排序规则一致。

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

/// 从 `位` 往上调整到合适位置。
fn 上浮(虚机: &mut 虚拟机, 项: &mut [值], 起点: usize) -> Result<(), 运行时错误> {
    let mut 位 = 起点;
    while 位 > 0 {
        let 父 = (位 - 1) / 2;
        if 小于(虚机, &项[位], &项[父])? {
            项.swap(位, 父);
            位 = 父;
        } else {
            break;
        }
    }
    Ok(())
}

/// 从 `位` 往下调整到合适位置。
fn 下沉(虚机: &mut 虚拟机, 项: &mut [值], 起点: usize) -> Result<(), 运行时错误> {
    let 长 = 项.len();
    let mut 位 = 起点;
    loop {
        let 左 = 位 * 2 + 1;
        if 左 >= 长 {
            break;
        }
        let mut 小 = 左;
        if 左 + 1 < 长 && 小于(虚机, &项[左 + 1], &项[左])? {
            小 = 左 + 1;
        }
        if 小于(虚机, &项[小], &项[位])? {
            项.swap(位, 小);
            位 = 小;
        } else {
            break;
        }
    }
    Ok(())
}

/// 原地建堆：`堆化(列表)` / `heapify`。
pub(crate) fn 堆_堆化(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 长 = 列表.borrow().len();
    if 长 > 1 {
        let mut 借用 = 列表.borrow_mut();
        for 位 in (0..长 / 2).rev() {
            下沉(虚机, &mut 借用, 位)?;
        }
    }
    Ok(值::空)
}

/// `压入(列表, 项)` / `heappush`。
pub(crate) fn 堆_压入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let mut 借用 = 列表.borrow_mut();
    借用.push(项);
    let 位 = 借用.len() - 1;
    上浮(虚机, &mut 借用, 位)?;
    Ok(值::空)
}

/// `弹出(列表)` / `heappop`：取出并返回最小项。
pub(crate) fn 堆_弹出(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let mut 借用 = 列表.borrow_mut();
    if 借用.is_empty() {
        return Err(运行时错误::新建("IndexError", "从空堆里弹出"));
    }
    let 最后 = 借用.pop().unwrap();
    if 借用.is_empty() {
        return Ok(最后);
    }
    let 旧 = std::mem::replace(&mut 借用[0], 最后);
    下沉(虚机, &mut 借用, 0)?;
    Ok(旧)
}

/// `替换(列表, 项)` / `heapreplace`：弹出最小项、压入新项（比「先弹后压」快）。
pub(crate) fn 堆_替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let mut 借用 = 列表.borrow_mut();
    if 借用.is_empty() {
        借用.push(项.clone());
        return Ok(项);
    }
    let 旧 = std::mem::replace(&mut 借用[0], 项);
    下沉(虚机, &mut 借用, 0)?;
    Ok(旧)
}

/// `压入弹出(列表, 项)` / `heappushpop`：项比堆顶小时直接返回项，不碰堆。
pub(crate) fn 堆_压入弹出(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 取列表(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let mut 借用 = 列表.borrow_mut();
    if 借用.is_empty() || 小于(虚机, &项, &借用[0])? {
        return Ok(项);
    }
    let 旧 = std::mem::replace(&mut 借用[0], 项);
    下沉(虚机, &mut 借用, 0)?;
    Ok(旧)
}

/// 稳定插入排序：按 `(键值, 原值)` 的对组排序，返回排好序的 `原值`。
///
/// 错误没法从闭包里传出，所以手写；`升序为假` 时给 `甲 > 乙` 的判据。
fn 排序对组(
    虚机: &mut 虚拟机,
    对组: &mut Vec<(值, 值)>,
    升序: bool,
) -> Result<(), 运行时错误> {
    let 长 = 对组.len();
    for i in 1..长 {
        let mut j = i;
        while j > 0 {
            let 要换 = if 升序 {
                小于(虚机, &对组[j].0, &对组[j - 1].0)?
            } else {
                小于(虚机, &对组[j - 1].0, &对组[j].0)?
            };
            if !要换 {
                break;
            }
            对组.swap(j, j - 1);
            j -= 1;
        }
    }
    Ok(())
}

/// 取 `最大几项` / `最小几项` 的公共部分：`(n, 可迭代, 键)`。
fn 取几项参数(
    虚机: &mut 虚拟机,
    实参: &[值],
) -> Result<(usize, Vec<值>, Option<值>), 运行时错误> {
    let n = 整数实参(实参, 0)?;
    let 数量 = if n <= 0 { 0 } else { n as usize };
    let 全部 = super::集合工具::取迭代项(虚机, &取实参(实参, 1)?)?;
    let 键 = 实参.get(2).cloned();
    Ok((数量, 全部, 键))
}

/// `最小几项(n, 可迭代[, 键])` / `nsmallest`：升序取前 n 项。
pub(crate) fn 堆_最小几项(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (数量, 全部, 键函数) = 取几项参数(虚机, &实参)?;
    let mut 对组: Vec<(值, 值)> = Vec::with_capacity(全部.len());
    for 项 in 全部 {
        let 键值 = match &键函数 {
            Some(f) => 虚机.调用值(f, vec![项.clone()], vec![])?,
            None => 项.clone(),
        };
        对组.push((键值, 项));
    }
    排序对组(虚机, &mut 对组, true)?;
    Ok(列表值(
        对组.into_iter().take(数量).map(|(_, v)| v).collect(),
    ))
}

/// `最大几项(n, 可迭代[, 键])` / `nlargest`：降序取前 n 项。
pub(crate) fn 堆_最大几项(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (数量, 全部, 键函数) = 取几项参数(虚机, &实参)?;
    let mut 对组: Vec<(值, 值)> = Vec::with_capacity(全部.len());
    for 项 in 全部 {
        let 键值 = match &键函数 {
            Some(f) => 虚机.调用值(f, vec![项.clone()], vec![])?,
            None => 项.clone(),
        };
        对组.push((键值, 项));
    }
    排序对组(虚机, &mut 对组, false)?;
    Ok(列表值(
        对组.into_iter().take(数量).map(|(_, v)| v).collect(),
    ))
}

/// 建 `堆` 模块。
pub(crate) fn 建堆() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("堆化", "heapify", 堆_堆化);
    b.函数("压入", "heappush", 堆_压入);
    b.函数("弹出", "heappop", 堆_弹出);
    b.函数("替换", "heapreplace", 堆_替换);
    b.函数("压入弹出", "heappushpop", 堆_压入弹出);
    b.函数("最小几项", "nsmallest", 堆_最小几项);
    b.函数("最大几项", "nlargest", 堆_最大几项);
    b.完成("堆")
}
