//! 内建函数：文件与目录。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

/// `打开(路径, 模式, 编码)` —— 和 CPython 一样返回**文件对象**（可配合 `使用` 语句）。
/// 真正的实现在 `标准库/系统/文件句柄.rs`，这里只做转交，保证内建 `打开` 与 `文件.打开` 是同一个东西。
pub(crate) fn 打开(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    crate::标准库::文件句柄::文件_打开(虚机, 实参)
}

pub(crate) fn 目录项(对象: &值) -> Vec<String> {
    match 对象 {
        值::实例(实例) => {
            let (类, keys) = {
                let i = 实例.borrow();
                let keys: Vec<String> = i.字典字段.borrow().keys().cloned().collect();
                (i.所属类.clone(), keys)
            };
            let mut 输出 = keys;
            收集类名(&类, &mut 输出);
            输出
        }
        值::类型(t) => {
            let mut 输出 = Vec::new();
            收集类名(t, &mut 输出);
            输出
        }
        值::模块(m) => m.borrow().字典字段.borrow().keys().cloned().collect(),
        值::字典(d) => d
            .borrow()
            .键()
            .into_iter()
            .map(|k| match k {
                值::文本(s) => s.to_string(),
                其他 => format!("{:?}", 其他),
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn 目录(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 名称集: Vec<String> = match 实参.first() {
        None => {
            let mut 输出: Vec<String> = Vec::new();
            if let Some(f) = 虚机.线程.帧列表.last() {
                输出.extend(f.代码.变量名表.iter().cloned());
            }
            输出.extend(虚机.解释器.全局变量表.borrow().keys().cloned());
            输出
        }
        Some(v) => {
            let mut 输出 = 目录项(v);
            let t = 虚机.类型(v);
            收集类名(&t, &mut 输出);
            输出
        }
    };
    名称集.sort();
    名称集.dedup();
    let 项目: Vec<值> = 名称集.into_iter().map(|n| 值::文本(Rc::from(n))).collect();
    Ok(值::新建列表(项目))
}
