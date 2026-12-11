//! `回溯` 包：把捕获到的异常对象渲染成「回溯 + 异常信息」文本（对应 CPython `traceback`）。
//!
//! - `格式化(异常)`：返回完整文本（含异常链与回溯帧）；
//! - `打印(异常)`：直接打印到标准输出；
//! - `提取回溯(异常)`：只取回溯帧，每帧一行文本的列表。
//!
//! - `打印异常()` / `格式化异常()`：取「当前正在被 `捕获` 处理的异常」，没有就输出 `空`；
//! - `格式化`/`打印`/`打印异常`/`格式化异常` 都支持 `限制=`（只显示最近 N 层帧）。
//!
//! 与 CPython 的差别：没有 `TracebackException` 对象、没有 `print_stack`。

use super::*;

fn 渲染(e: &运行时错误, 缩进: usize, 输出: &mut String) {
    渲染_限(e, 缩进, 输出, usize::MAX)
}

/// 渲染一条异常（`限制` 是回溯帧的最大显示层数，取最近的若干层）。
fn 渲染_限(e: &运行时错误, 缩进: usize, 输出: &mut String, 限制: usize) {
    let 空 = " ".repeat(缩进);
    if let Some(原因) = &e.原因 {
        渲染_限(原因, 缩进, 输出, 限制);
        输出.push('\n');
        输出.push_str(&空);
        输出.push_str("以上异常是以下异常的直接原因：\n\n");
    } else if let Some(上下文) = &e.上下文 {
        if !e.抑制上下文 {
            渲染_限(上下文, 缩进, 输出, 限制);
            输出.push('\n');
            输出.push_str(&空);
            输出.push_str("以上异常是处理以下异常时发生的：\n\n");
        }
    }
    if !e.回溯.is_empty() {
        输出.push_str(&空);
        输出.push_str("回溯（最近调用在后）：\n");
        let 保 = if 限制 == usize::MAX { e.回溯.len() } else { 限制.min(e.回溯.len()) };
        for 条目 in e.回溯.iter().rev().take(保) {
            输出.push_str(&空);
            输出.push_str("  ");
            输出.push_str(&条目.to_string());
            输出.push('\n');
        }
    }
    输出.push_str(&空);
    输出.push_str(&e.to_string());
    输出.push('\n');
}

fn 取异常(虚机: &mut 虚拟机, 实参: &[值]) -> Result<运行时错误, 运行时错误> {
    let v = 实参
        .first()
        .ok_or_else(|| 运行时错误::新建("TypeError", "回溯：缺少异常参数"))?;
    let 错误 = 虚机.异常值转错误(v)?;
    Ok(错误)
}

/// 从关键字实参里取 `限制=`/`limit=`（缺省不截断）。
fn 取限制(虚机: &mut 虚拟机) -> usize {
    let 关键字 = crate::内建形参::取走(虚机);
    let 值 = 关键字.get("限制").or_else(|| 关键字.get("limit"));
    match 值 {
        Some(值::整数(n)) if *n >= 0 => *n as usize,
        _ => usize::MAX,
    }
}

pub(crate) fn 回溯_格式化(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 限制 = 取限制(虚机);
    let 错误 = 取异常(虚机, &实参)?;
    let mut 文本 = String::new();
    渲染_限(&错误, 0, &mut 文本, 限制);
    Ok(文本值(&文本))
}

pub(crate) fn 回溯_打印(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 限制 = 取限制(虚机);
    let 错误 = 取异常(虚机, &实参)?;
    let mut 文本 = String::new();
    渲染_限(&错误, 0, &mut 文本, 限制);
    print!("{文本}");
    Ok(值::空)
}

/// 取「当前正在处理的异常」。
fn 当前(虚机: &mut 虚拟机) -> Option<运行时错误> {
    let v = 虚机.线程.当前异常.clone()?;
    match 虚机.异常值转错误(&v) {
        Ok(e) => Some(e),
        Err(_) => None,
    }
}

/// `格式化异常()` —— 返回当前异常的完整文本（没有的话是 `空`）。
pub(crate) fn 回溯_格式化异常(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 限制 = 取限制(虚机);
    // 允许显式传入异常。
    if !实参.is_empty() {
        let 错误 = 取异常(虚机, &实参)?;
        let mut 文本 = String::new();
        渲染_限(&错误, 0, &mut 文本, 限制);
        return Ok(文本值(&文本));
    }
    match 当前(虚机) {
        Some(错误) => {
            let mut 文本 = String::new();
            渲染_限(&错误, 0, &mut 文本, 限制);
            Ok(文本值(&文本))
        }
        None => Ok(文本值("空")),
    }
}

/// `打印异常()` —— 把当前异常打印到标准输出。
pub(crate) fn 回溯_打印异常(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 限制 = 取限制(虚机);
    if !实参.is_empty() {
        let 错误 = 取异常(虚机, &实参)?;
        let mut 文本 = String::new();
        渲染_限(&错误, 0, &mut 文本, 限制);
        print!("{文本}");
        return Ok(值::空);
    }
    match 当前(虚机) {
        Some(错误) => {
            let mut 文本 = String::new();
            渲染_限(&错误, 0, &mut 文本, 限制);
            print!("{文本}");
        }
        None => println!("空"),
    }
    Ok(值::空)
}

pub(crate) fn 回溯_提取回溯(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 错误 = 取异常(虚机, &实参)?;
    let 帧: Vec<值> = 错误
        .回溯
        .iter()
        .rev()
        .map(|条目| 文本值(&条目.to_string()))
        .collect();
    Ok(值::列表(Rc::new(RefCell::new(帧))))
}

pub(crate) fn 建回溯() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("格式化", "format_exception", 回溯_格式化)
        .函数("打印", "print_exception", 回溯_打印)
        .函数("提取回溯", "extract_tb", 回溯_提取回溯)
        .函数("打印异常", "print_exc", 回溯_打印异常)
        .函数("格式化异常", "format_exc", 回溯_格式化异常);
    b.完成("回溯")
}
