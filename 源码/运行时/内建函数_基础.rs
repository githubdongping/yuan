//! 内建函数：小工具与注册辅助。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 类型错误(消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", 消息.into())
}

pub(crate) fn 取实参<'a>(实参: &'a [值], i: usize, 英文值: &str) -> Result<&'a 值, 运行时错误> {
    实参.get(i)
        .ok_or_else(|| 类型错误(format!("{}() 缺少第 {} 个参数", 英文值, i + 1)))
}

pub(crate) fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

/// 遍历一个值（供内建函数使用）。
pub(crate) fn 逐项(虚机: &mut 虚拟机, v: &值) -> Result<Vec<值>, 运行时错误> {
    虚机.迭代为列表(v)
}

/// 注册一个内建函数（中文名 + 英文名）。
pub(crate) fn 注册函数(
    map: &mut HashMap<String, 值>,
    中文值2: &str,
    英文值: &str,
    函数体: 原生函数,
) {
    crate::语法规范::登记中文别名(英文值, 中文值2);
    let v = 值::内建(内建函数对象::新建(中文值2, 英文值, 函数体, ""));
    map.entry(中文值2.to_string()).or_insert(v);
}

/// 注册一个类型对象（中文名 + 英文名）。
pub(crate) fn 注册类型(map: &mut HashMap<String, 值>, 中文值2: &str, 英文值: &str, t: &Rc<crate::类型对象::类型对象>) {
    crate::语法规范::登记中文别名(英文值, 中文值2);
    let v = 值::类型(t.clone());
    map.entry(中文值2.to_string()).or_insert(v);
}
