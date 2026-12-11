//! 内建函数：类型判定与对象构造。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

/// `类型.__新建__`：单参数时返回类型；三个参数时创建类。
///
/// 兼容两种写法：`超级().__新建__(名, 基, 命名空间)`（方法式，3 个实参），
/// 以及 CPython 惯例 `超级().__新建__(本元类, 名, 基, 命名空间)`（4 个实参）。
pub(crate) fn 类型新建(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() == 2 {
        return Ok(值::类型(虚机.类型(&实参[1])));
    }
    let (类, rest) = match 实参.len() {
        4 => (实参[0].clone(), &实参[1..]),
        5 => (实参[1].clone(), &实参[2..]),
        _ => {
            return Err(类型错误(
                "类型.__新建__() 需要 3 个参数：名字、基类元组、命名空间",
            ))
        }
    };
    let 类 = match 类 {
        值::类型(t) => t,
        _ => return Err(类型错误("类型.__新建__() 的第一个参数必须是类型")),
    };
    let 关键字实参 = std::mem::take(&mut 虚机.线程.待定关键字);
    虚机.创建类值(&类, rest, &关键字实参)
}

/// `类型.__初始化__`：类创建完成后什么也不做（占位，供元类 `超级()` 链使用）。
pub(crate) fn 类型初始化(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

/// `对象.__初始化子类__`：默认实现不接受任何类关键字，与 CPython 一致。
pub(crate) fn 对象初始化子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    if !关键字.is_empty() {
        return Err(类型错误("对象.__初始化子类__() 不接受关键字参数"));
    }
    let _ = 实参;
    Ok(值::空)
}

/// `对象.__新建__`：造一个空实例。
pub(crate) fn 对象新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 类 = match 实参.first() {
        Some(值::类型(t)) => t.clone(),
        _ => return Err(类型错误("对象.__新建__() 的第一个参数必须是类型")),
    };
    Ok(值::新建实例(crate::值模块::实例 {
        所属类: 类,
        字典字段: RefCell::new(crate::快速表::转换(HashMap::new())),
        载荷: RefCell::new(None),
    }))
}

pub(crate) fn 取类型(v: &值) -> Option<Rc<crate::类型对象::类型对象>> {
    match v {
        值::类型(t) => Some(t.clone()),
        _ => None,
    }
}

pub(crate) fn 是否实例(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "isinstance")?;
    let 类 = 取实参(&实参, 1, "isinstance")?;
    let 目标集: Vec<Rc<crate::类型对象::类型对象>> = match 类 {
        值::元组(t) => t.iter().filter_map(取类型).collect(),
        其他 => match 取类型(其他) {
            Some(t) => vec![t],
            None => return Err(类型错误("isinstance()：第二个参数必须是类型或类型元组")),
        },
    };
    // CPython 里 `bool` 是 `int` 的子类：`isinstance(True, int)` 为真。
    if matches!(对象, 值::布尔(_)) {
        let 整数类型 = 虚机.类型(&值::整数(0));
        if 目标集.iter().any(|t| Rc::ptr_eq(t, &整数类型)) {
            return Ok(值::布尔(true));
        }
    }
    let 实际值 = 虚机.类型(对象);
    for t in &目标集 {
        if Rc::ptr_eq(&实际值, t)
            || 实际值
                .方法解析顺序
                .borrow()
                .iter()
                .any(|x| Rc::ptr_eq(x, t))
            || 虚拟子类命中(t, &实际值)
        {
            return Ok(值::布尔(true));
        }
    }
    Ok(值::布尔(false))
}

/// `t` 的 `__虚拟子类表__` 里有没有 `候选`（或其基类）。
///
/// `抽象基类.注册(类)` 就是往这张表里加一条，对应 CPython 的
/// `ABC.register`：被登记的类之后 `是否实例` / `是否子类` 都算命中。
fn 虚拟子类命中(t: &Rc<crate::类型对象::类型对象>, 候选: &Rc<crate::类型对象::类型对象>) -> bool {
    let 项目: Vec<值> = match t.取成员("__虚拟子类表__") {
        Some(值::列表(项)) => 项.borrow().clone(),
        Some(值::元组(项)) => 项.as_ref().clone(),
        _ => return false,
    };
    项目.iter().any(|v| match v {
        值::类型(x) => {
            Rc::ptr_eq(x, 候选)
                || x
                    .方法解析顺序
                    .borrow()
                    .iter()
                    .any(|b| Rc::ptr_eq(b, 候选))
        }
        _ => false,
    })
}

pub(crate) fn 是否子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0, "issubclass")?;
    let b = 取实参(&实参, 1, "issubclass")?;
    let ta = match 取类型(a) {
        Some(x) => x,
        None => return Err(类型错误("issubclass()：第一个参数必须是类型")),
    };
    let 目标集: Vec<Rc<crate::类型对象::类型对象>> = match b {
        值::元组(t) => {
            let mut 集 = Vec::new();
            for 项 in t.iter() {
                match 取类型(项) {
                    Some(x) => 集.push(x),
                    None => return Err(类型错误("issubclass()：第二个参数必须是类型或类型元组")),
                }
            }
            集
        }
        其他 => match 取类型(其他) {
            Some(x) => vec![x],
            None => return Err(类型错误("issubclass()：第二个参数必须是类型或类型元组")),
        },
    };
    // CPython 里 `bool` 是 `int` 的子类：`issubclass(bool, int)` 为真。
    let 布尔类型 = 虚机.类型(&值::布尔(false));
    let 整数类型 = 虚机.类型(&值::整数(0));
    if Rc::ptr_eq(&ta, &布尔类型) && 目标集.iter().any(|t| Rc::ptr_eq(t, &整数类型)) {
        return Ok(值::布尔(true));
    }
    Ok(值::布尔(目标集.iter().any(|tb| {
        Rc::ptr_eq(&ta, tb)
            || ta.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, tb))
            || 虚拟子类命中(tb, &ta)
    })))
}

pub(crate) fn 是否可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let v = 取实参(&实参, 0, "callable")?;
    let 成功值 = matches!(
        v,
        值::函数(_) | 值::内建(_) | 值::绑定方法(_) | 值::类型(_)
    ) || matches!(v, 值::实例(i) if i.borrow().所属类.查特殊方法("__调用__", "__call__").is_some());
    Ok(值::布尔(成功值))
}
