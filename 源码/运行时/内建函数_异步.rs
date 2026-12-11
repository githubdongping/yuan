//! 内建函数：异步迭代。
//!
//! 本文件是「内建函数」按职责拆出的一部分。
//!
//! 对应 CPython 的 `aiter` / `anext`：前者取异步迭代器，后者取它的下一项。
//! 本语言没有真正的并发等待（`等待` 是把协程一路推到结束），
//! 所以这里的「异步」协议只到「取到值」这一层。

use super::*;

/// 与 CPython 的 `aiter` 对齐：取异步迭代器。
pub(crate) fn 异步迭代(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "aiter")?.clone();
    let t = 虚机.类型(&对象);
    if let Some(f) = t.查特殊方法("__异步迭代__", "__aiter__") {
        return 虚机.调用值(&f, vec![对象], vec![]);
    }
    // 只有 `__anext__` 的对象本身就是异步迭代器。
    if t.查特殊方法("__异步下一个__", "__anext__").is_some() {
        return Ok(对象);
    }
    Err(虚机.构造运行时错误(
        "TypeError",
        format!("{} 不是异步迭代器", 对象.类型名()),
    ))
}

/// 与 CPython 的 `anext` 对齐：取异步迭代器的下一项。
pub(crate) fn 异步下一个(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "anext")?.clone();
    let t = 虚机.类型(&对象);
    if let Some(f) = t.查特殊方法("__异步下一个__", "__anext__") {
        let r = 虚机.调用值(&f, vec![对象], vec![])?;
        // `__anext__` 返回协程/未来时，等它跑完再取结果。
        return 虚机.等待值(r);
    }
    Err(虚机.构造运行时错误(
        "TypeError",
        format!("{} 不是异步迭代器", 对象.类型名()),
    ))
}
