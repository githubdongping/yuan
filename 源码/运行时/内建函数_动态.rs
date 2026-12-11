//! 内建函数：动态求值与执行。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 编译动态源码(来源: &str, 文件名: &str) -> Result<Rc<crate::字节码::代码对象>, 运行时错误> {
    let 语法树2 = crate::解析器::解析_源码(来源, 文件名)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))?;
    let 表 = crate::符号表::构建(&语法树2);
    crate::编译器::编译器对象::新建(表, 文件名)
        .编译源码(&语法树2)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))
}

/// 与 CPython 的 `exec`/`eval` 对齐：把当前帧的局部变量叠进一份临时全局表，
/// 让动态编译的代码能看到调用者的局部名字（赋值不回写）。
fn 合并调用者命名空间(虚机: &虚拟机) -> std::collections::HashMap<String, 值> {
    let mut 表 = 虚机.解释器.全局变量表.borrow().clone();
    if let Some(帧) = 虚机.线程.帧列表.last() {
        for (i, 名) in 帧.代码.变量名表.iter().enumerate() {
            if let Some(v) = 帧.局部.get(i) {
                if !matches!(v, 值::未绑定) {
                    表.insert(名.clone(), v.clone());
                }
            }
        }
    }
    表
}

pub(crate) fn 执行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "exec")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("执行() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<执行>")?;
    if 虚机.线程.帧列表.len() <= 1 {
        // 模块级：等价于在当前全局命名空间里执行，赋值写回。
        虚机.运行代码(代码值)?;
    } else {
        let 临时表 = std::rc::Rc::new(std::cell::RefCell::new(合并调用者命名空间(虚机)));
        let 原表 = std::mem::replace(&mut 虚机.解释器.全局变量表, 临时表);
        let 结果 = 虚机.运行代码(代码值);
        虚机.解释器.全局变量表 = 原表;
        结果?;
    }
    Ok(值::空)
}

pub(crate) fn 求值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "eval")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("求值() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<求值>")?;
    if 虚机.线程.帧列表.len() <= 1 {
        虚机.运行交互代码(代码值)
    } else {
        let 临时表 = std::rc::Rc::new(std::cell::RefCell::new(合并调用者命名空间(虚机)));
        let 原表 = std::mem::replace(&mut 虚机.解释器.全局变量表, 临时表);
        let 结果 = 虚机.运行交互代码(代码值);
        虚机.解释器.全局变量表 = 原表;
        结果
    }
}
