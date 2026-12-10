/// 队列右端追加（`deque.append`）。
use super::*;
pub(crate) fn 双端队列右添加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列追加")?;
    let v = 取实参(&实参, 1)?;
    列表值2.borrow_mut().push(v);
    Ok(值::空)
}

/// 队列左端弹出（`deque.popleft`）。
pub(crate) fn 双端队列左弹出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列左弹出")?;
    let mut b = 列表值2.borrow_mut();
    if b.is_empty() {
        return Err(文本错误("从空双端队列弹出"));
    }
    Ok(b.remove(0))
}

/// 队列右端弹出（`deque.pop`）。
pub(crate) fn 双端队列右弹出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列右弹出")?;
    let mut b = 列表值2.borrow_mut();
    if b.is_empty() {
        return Err(文本错误("从空双端队列弹出"));
    }
    Ok(b.pop().unwrap())
}

/// 队列左端追加（`deque.appendleft`）。
pub(crate) fn 双端队列左添加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列左追加")?;
    let v = 取实参(&实参, 1)?;
    列表值2.borrow_mut().insert(0, v);
    Ok(值::空)
}

/// 队列右端查看（`deque[-1]` 的函数形式）。
pub(crate) fn 双端队列右端(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列右端")?;
    let b = 列表值2.borrow();
    match b.last() {
        Some(v) => Ok(v.clone()),
        None => Err(文本错误("从空双端队列取值")),
    }
}

/// 队列左端查看。
pub(crate) fn 双端队列左端(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列左端")?;
    let b = 列表值2.borrow();
    match b.first() {
        Some(v) => Ok(v.clone()),
        None => Err(文本错误("从空双端队列取值")),
    }
}

/// 队列清空。
pub(crate) fn 双端队列清空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列清空")?;
    列表值2.borrow_mut().clear();
    Ok(值::空)
}

/// 队列反转（返回新列表）。
pub(crate) fn 双端队列反转(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列反转")?;
    let 输出: Vec<值> = 列表值2.borrow().iter().rev().cloned().collect();
    // 原地替换内容（CPython 的 `deque.reverse()` 返回 None）。
    *列表值2.borrow_mut() = 输出;
    Ok(值::空)
}

/// 队列计数（数某个值出现几次）。
pub(crate) fn 双端队列计数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列计数")?;
    let 目标 = 取实参(&实参, 1)?;
    let n = 列表值2.borrow().iter().filter(|v| **v == 目标).count();
    Ok(值::整数(n as i64))
}

/// 队列移除（删掉第一个等于给定值的元素）。
pub(crate) fn 双端队列移除(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列移除")?;
    let 目标 = 取实参(&实参, 1)?;
    let mut b = 列表值2.borrow_mut();
    match b.iter().position(|v| *v == 目标) {
        Some(i) => {
            b.remove(i);
            Ok(值::空)
        }
        None => Err(文本错误("双端队列 里没有这个元素")),
    }
}

/// 队列扩展（左扩展按 CPython 语义：越靠前的元素越靠左）。
pub(crate) fn 双端队列左扩展(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列左扩展")?;
    let 项目 = 取迭代项(虚拟机, &取实参(&实参, 1)?)?;
    // CPython 的 `extendleft` 是「越靠前的元素越靠左」：
    // 传 [10, 20] 得到 [20, 10, ...]。
    // 逐个插到最左端：第一个元素最后插，所以顺序会反过来。
    for v in 项目.into_iter() {
        列表值2.borrow_mut().insert(0, v);
    }
    Ok(值::空)
}

/// 队列右扩展。
pub(crate) fn 双端队列扩展(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "队列右扩展")?;
    let 项目 = 取迭代项(虚拟机, &取实参(&实参, 1)?)?;
    列表值2.borrow_mut().extend(项目);
    Ok(值::空)
}

/// 把任意可迭代对象变成值列表。
pub(crate) fn 取迭代项(虚拟机: &mut 虚拟机, v: &值) -> Result<Vec<值>, 运行时错误> {
    虚拟机.迭代为列表(v)
}

pub(crate) fn 建集合工具() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("计数器", "counter", 建计数器);
    b.函数("最常见", "most_common", 计数器最常见);
    b.函数("双端队列", "deque", 双端队列构造);
    b.函数("左添加", "appendleft", 队列左添加);
    b.函数("左弹出", "popleft", 队列左弹出);
    b.函数("左扩展", "extendleft", 队列左扩展);
    b.函数("轮转", "rotate", 队列轮转);
    // —— 第二批 ——
    b.函数("默认字典", "defaultdict", 建默认字典);
    // 「默认字典类型」是类型本身，方便比较 `类型(d) == 默认字典类型`。
    b.函数("默认字典类型", "defaultdict_type", 默认字典类型值);
    b.函数("有序字典", "ordereddict", 建有序字典);
    b.函数("命名元组", "namedtuple", 建命名元组);
    b.函数("队列", "deque_from", 建双端队列);
    b.函数("队列追加", "deque_append", 双端队列右添加);
    b.函数("队列左追加", "deque_appendleft", 双端队列左添加);
    b.函数("队列弹出", "deque_pop", 双端队列右弹出);
    b.函数("队列左弹出", "deque_popleft", 双端队列左弹出);
    b.函数("队列右端", "deque_right", 双端队列右端);
    b.函数("队列左端", "deque_left", 双端队列左端);
    b.函数("队列清空", "deque_clear", 双端队列清空);
    b.函数("队列反转", "deque_reverse", 双端队列反转);
    b.函数("队列计数", "deque_count", 双端队列计数);
    b.函数("队列移除", "deque_remove", 双端队列移除);
    b.函数("队列左扩展", "deque_extendleft", 双端队列左扩展);
    b.函数("队列右扩展", "deque_extend", 双端队列扩展);
    b.函数("链式映射", "ChainMap", 集合工具_链式映射);
    b.完成("集合工具")
}
