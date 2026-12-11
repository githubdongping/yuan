//! `回溯` 包：把捕获到的异常对象渲染成「回溯 + 异常信息」文本（对应 CPython `traceback`）。
//!
//! - `格式化(异常)`：返回完整文本（含异常链与回溯帧）；
//! - `打印(异常)`：直接打印到标准输出；
//! - `提取回溯(异常)`：只取回溯帧，每帧一行文本的列表。
//!
//! 与 CPython 的差别：没有 `print_exc`（拿不到「当前正在处理的异常」）、
//! 没有 `format_exc`、没有按 `limit` 截断、没有 `TracebackException` 对象。

use super::*;

fn 渲染(e: &运行时错误, 缩进: usize, 输出: &mut String) {
    let 空 = " ".repeat(缩进);
    if let Some(原因) = &e.原因 {
        渲染(原因, 缩进, 输出);
        输出.push('\n');
        输出.push_str(&空);
        输出.push_str("以上异常是以下异常的直接原因：\n\n");
    } else if let Some(上下文) = &e.上下文 {
        if !e.抑制上下文 {
            渲染(上下文, 缩进, 输出);
            输出.push('\n');
            输出.push_str(&空);
            输出.push_str("以上异常是处理以下异常时发生的：\n\n");
        }
    }
    if !e.回溯.is_empty() {
        输出.push_str(&空);
        输出.push_str("回溯（最近调用在后）：\n");
        for 条目 in e.回溯.iter().rev() {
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

pub(crate) fn 回溯_格式化(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 错误 = 取异常(虚机, &实参)?;
    let mut 文本 = String::new();
    渲染(&错误, 0, &mut 文本);
    Ok(文本值(&文本))
}

pub(crate) fn 回溯_打印(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 错误 = 取异常(虚机, &实参)?;
    let mut 文本 = String::new();
    渲染(&错误, 0, &mut 文本);
    print!("{文本}");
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
        .函数("提取回溯", "extract_tb", 回溯_提取回溯);
    b.完成("回溯")
}
