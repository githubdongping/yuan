//! `平台` 包：CPython `platform` 的常用子集。
//!
//! 数据来源是编译期常量（`std::env::consts`）与少量环境变量，
//! 因此**不需要**任何平台 API 调用，嵌入式上也能编。

use super::*;

fn 环境或(名: &str, 缺省: &str) -> String {
    std::env::var(名).unwrap_or_else(|_| 缺省.to_string())
}

pub(crate) fn 平台_系统名(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(std::env::consts::OS))
}

pub(crate) fn 平台_机器(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(std::env::consts::ARCH))
}

pub(crate) fn 平台_平台(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(format!(
        "{}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )))
}

pub(crate) fn 平台_节点(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(环境或("COMPUTERNAME", "未知")))
}

pub(crate) fn 平台_处理器(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(环境或(
        "PROCESSOR_IDENTIFIER",
        std::env::consts::ARCH,
    )))
}

pub(crate) fn 平台_版本(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(环境或("OS", "未知")))
}

pub(crate) fn 平台_系统版本(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(format!(
        "{} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )))
}

pub(crate) fn 平台_解释器版本(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(env!("CARGO_PKG_VERSION")))
}

pub(crate) fn 平台_解释器版本元组(
    _虚拟机: &mut 虚拟机,
    _实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 版本 = env!("CARGO_PKG_VERSION");
    let mut 项: Vec<值> = Vec::new();
    for 段 in 版本.split('.') {
        项.push(文本值(段.to_string()));
    }
    Ok(值::元组(std::rc::Rc::new(项)))
}

pub(crate) fn 平台_编译器(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值("rustc"))
}

pub(crate) fn 平台_是否Windows(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(cfg!(windows)))
}

pub(crate) fn 平台_位数(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(if cfg!(target_pointer_width = "64") {
        64
    } else {
        32
    }))
}

pub(crate) fn 平台_环境变量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = 字符串(&实参, 0)?;
    match std::env::var(&名) {
        Ok(v) => Ok(文本值(v)),
        Err(_) => Err(运行时错误::新建(
            "KeyError",
            format!("环境变量里没有 “{名}”"),
        )),
    }
}

pub(crate) fn 建平台() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("系统名", "system", 平台_系统名)
        .函数("机器", "machine", 平台_机器)
        .函数("平台", "platform", 平台_平台)
        .函数("节点", "node", 平台_节点)
        .函数("处理器", "processor", 平台_处理器)
        .函数("版本", "release", 平台_版本)
        .函数("系统版本", "version", 平台_系统版本)
        .函数("解释器版本", "python_version", 平台_解释器版本)
        .函数("解释器版本元组", "python_version_tuple", 平台_解释器版本元组)
        .函数("编译器", "python_compiler", 平台_编译器)
        .函数("是否Windows", "iswindows", 平台_是否Windows)
        .函数("位数", "bits", 平台_位数)
        .函数("环境变量", "getenv", 平台_环境变量);
    b.完成("平台")
}
