//! `异步工具` 包：CPython `asyncio` 的最小入口。
//!
//! 源语言有 `异步`/`等待` 语法和协程对象，但协程必须有人**驱动**才会跑完；
//! 这里给出最常用的三个入口：`运行`、`收集`、`睡眠`。
//!
//! 与 CPython 的差别：本实现没有真正的调度器，`等待` 会把子协程一路推到结束
//! （所以 `收集` 是**顺序**等待，不是并发等待）；`睡眠` 会真的睡，期间什么都做不了。

use super::*;

pub(crate) fn 异步_运行(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目标 = 取实参(&实参, 0)?;
    虚拟机.等待值(目标)
}

pub(crate) fn 异步_收集(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 结果: Vec<值> = Vec::with_capacity(实参.len());
    for v in 实参 {
        结果.push(虚拟机.等待值(v)?);
    }
    Ok(值::新建列表(结果))
}

pub(crate) fn 异步_睡眠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒 = 数值实参(&实参, 0).unwrap_or(0.0);
    if 秒 > 0.0 && 秒 < 3600.0 {
        std::thread::sleep(std::time::Duration::from_secs_f64(秒));
    }
    Ok(值::空)
}

pub(crate) fn 异步_是否协程(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目标 = 取实参(&实参, 0)?;
    let 是 = matches!(&目标, 值::生成器(g) if g.borrow().是协程);
    Ok(值::布尔(是))
}

pub(crate) fn 建异步工具() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("运行", "run", 异步_运行)
        .函数("收集", "gather", 异步_收集)
        .函数("睡眠", "sleep", 异步_睡眠)
        .函数("是否协程", "iscoroutine", 异步_是否协程);
    b.完成("异步工具")
}
