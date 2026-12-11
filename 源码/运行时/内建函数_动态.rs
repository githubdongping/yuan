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

/// 与 CPython 的 `compile` 对齐：把源码编译成可执行对象。
///
/// 这里把编译产物包成一个**没有参数的函数**：调用它就跑一遍模块体，
/// 于是 `执行(编译("甲 = 1"))` 与 CPython 的 `exec(compile(...))` 等价，
/// `求值(编译("1 + 2"))` 则等价于 `eval(compile(...))`。
pub(crate) fn 编译(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "compile")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("编译() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 文件名 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None => "<编译>".to_string(),
        Some(其他) => {
            return Err(类型错误(format!(
                "编译() 的文件名要是文本，不是「{}」",
                其他.类型名()
            )))
        }
    };
    let 模式 = match 实参.get(2) {
        Some(值::文本(t)) => t.to_string(),
        None => "执行".to_string(),
        Some(其他) => {
            return Err(类型错误(format!(
                "编译() 的模式要是文本，不是「{}」",
                其他.类型名()
            )))
        }
    };
    if 模式 != "执行" && 模式 != "求值" {
        return Err(类型错误(format!(
            "编译() 的模式只能是「执行」或「求值」，得到「{}」",
            模式
        )));
    }
    let 代码值 = 编译动态源码(&来源, &文件名)?;
    Ok(值::函数(Rc::new(crate::值模块::函数对象 {
        名称: "<编译>".to_string(),
        限定名: "<编译>".to_string(),
        代码: 代码值,
        全局变量表: 虚机.解释器.全局变量表.clone(),
        闭包: Vec::new(),
        默认值: Vec::new(),
        关键字默认值: Vec::new(),
        文档: None,
        属性: RefCell::new(HashMap::new()),
    })))
}

/// 取「要执行的代码」：文本就现编译，编译产物直接用。
fn 取待执行代码(实参: &[值], 英文值: &str) -> Result<Rc<crate::字节码::代码对象>, 运行时错误> {
    match 实参.first() {
        Some(值::文本(t)) => 编译动态源码(t, &format!("<{}>", 英文值)),
        Some(值::函数(f)) => Ok(f.代码.clone()),
        Some(其他) => Err(类型错误(format!(
            "{}() 需要文本或编译产物，不是「{}」",
            英文值,
            其他.类型名()
        ))),
        None => Err(类型错误(format!("{}() 缺少第 1 个参数", 英文值))),
    }
}

pub(crate) fn 执行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 代码值 = 取待执行代码(&实参, "exec")?;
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
    let 代码值 = 取待执行代码(&实参, "eval")?;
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
