//! `退出处理` 包：CPython `atexit` 的最小实现。
//!
//! 注册的函数在解释器退出时按「后进先出」顺序执行一次（CPython 也是这样）。
//! 某个函数抛异常时打印出来，**不影响**其它函数继续执行，也不改变退出码。

use super::*;

thread_local! {
    static 注册表: RefCell<Vec<值>> = const { RefCell::new(Vec::new()) };
}

fn 同对象(甲: &值, 乙: &值) -> bool {
    match (甲, 乙) {
        (值::函数(a), 值::函数(b)) => std::rc::Rc::ptr_eq(a, b),
        (值::内建(a), 值::内建(b)) => std::rc::Rc::ptr_eq(a, b),
        (值::实例(a), 值::实例(b)) => std::rc::Rc::ptr_eq(a, b),
        _ => false,
    }
}

pub(crate) fn 退出处理_注册(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = match 实参.first() {
        Some(值::函数(_)) | Some(值::内建(_)) | Some(值::实例(_)) => 实参[0].clone(),
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("注册() 需要一个可调用对象，而得到「{}」", 其他.类型名()),
            ))
        }
        None => return Err(运行时错误::新建("TypeError", "注册() 至少要给一个函数")),
    };
    注册表.with(|t| t.borrow_mut().push(f));
    Ok(值::空)
}

pub(crate) fn 退出处理_取消注册(
    _虚拟机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 目标 = 实参.first().cloned().unwrap_or(值::空);
    注册表.with(|t| {
        let mut 表 = t.borrow_mut();
        表.retain(|项| !同对象(项, &目标));
        表.len()
    });
    Ok(值::空)
}

pub(crate) fn 退出处理_数量(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 注册表.with(|t| t.borrow().len());
    Ok(值::整数(n as i64))
}

/// 依次执行注册表里的函数（后进先出）。解释器退出时调用。
pub fn 运行全部(虚机: &mut 虚拟机) {
    let 列表 = 注册表.with(|t| {
        let mut 表 = t.borrow_mut();
        std::mem::take(&mut *表)
    });
    for f in 列表.into_iter().rev() {
        if let Err(e) = 虚机.调用值(&f, vec![], vec![]) {
            eprintln!("退出处理：执行注册函数时出错：{}", e);
        }
    }
}

pub(crate) fn 建退出处理() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("注册", "register", 退出处理_注册)
        .函数("取消注册", "unregister", 退出处理_取消注册)
        .函数("数量", "count", 退出处理_数量);
    b.完成("退出处理")
}
