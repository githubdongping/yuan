//! `垃圾回收` 包：CPython `gc` 的最小可用子集。
//!
//! 源语言的回收是**标记-清除**：`Rc` 计数管不了环，环上的容器登记在表里，
//! 到安全点时从根出发做一次可达性分析。这里把内部的回收器参数暴露给源语言，
//! 方便观察与调参。

use super::*;

pub(crate) fn 回收器_收集(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 虚机.回收垃圾();
    Ok(值::整数(n as i64))
}

pub(crate) fn 回收器_启用(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    crate::回收器::配置(true, crate::回收器::当前阈值());
    Ok(值::空)
}

pub(crate) fn 回收器_禁用(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    crate::回收器::配置(false, crate::回收器::当前阈值());
    Ok(值::空)
}

pub(crate) fn 回收器_是否启用(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(crate::回收器::已启用()))
}

pub(crate) fn 回收器_阈值(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(crate::回收器::当前阈值() as i64))
}

pub(crate) fn 回收器_设置阈值(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    if n < 0 {
        return Err(运行时错误::新建("ValueError", "阈值不能是负数"));
    }
    crate::回收器::配置(crate::回收器::已启用(), n as usize);
    Ok(值::空)
}

pub(crate) fn 回收器_计数(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 元组 = vec![
        值::整数(crate::回收器::已跟踪() as i64),
        值::整数(crate::回收器::已回收总数() as i64),
        值::整数(crate::回收器::轮数() as i64),
    ];
    Ok(值::元组(std::rc::Rc::new(元组)))
}

pub(crate) fn 回收器_垃圾(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(
        Vec::new(),
    ))))
}

pub(crate) fn 建垃圾回收() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("收集", "collect", 回收器_收集)
        .函数("启用", "enable", 回收器_启用)
        .函数("禁用", "disable", 回收器_禁用)
        .函数("是否启用", "isenabled", 回收器_是否启用)
        .函数("阈值", "get_threshold", 回收器_阈值)
        .函数("设置阈值", "set_threshold", 回收器_设置阈值)
        .函数("计数", "get_count", 回收器_计数)
        .函数("垃圾", "garbage", 回收器_垃圾)
        .值("默认阈值", "DEFAULT_THRESHOLD", 值::整数(crate::回收器::默认阈值 as i64));
    b.完成("垃圾回收")
}
