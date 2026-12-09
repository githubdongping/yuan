//! `函数工具` 的两件「装饰器工具」：`包裹`（CPython `functools.wraps`）与
//! `缓存属性`（CPython `functools.cached_property`）。
//!
//! 这两件事都在解释器里做：`包裹` 复制元信息、`缓存属性` 是一个数据描述符
//! （有 `__设置描述器__`，所以实例访问会先走描述符，再落到实例字典）。

use super::*;
use crate::类型对象::{新建类型, 类型对象, 类型种类};

thread_local! {
    static 包裹装饰器型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
    static 缓存属性型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
}

fn 方法值(中文: &str, 英文: &str, 函数: crate::值模块::原生函数, 说明: &str) -> 值 {
    值::内建(内建函数对象::新建(中文, 英文, 函数, 说明))
}

fn 取字段(自身: &值, 名: &str) -> Result<值, 运行时错误> {
    if let 值::实例(实) = 自身 {
        if let Some(v) = 实.borrow().字典字段.borrow().get(名).cloned() {
            return Ok(v);
        }
    }
    Err(运行时错误::新建(
        "TypeError",
        format!("这不是函数工具的对象（缺字段 {}）", 名),
    ))
}

fn 是函数值(v: &值) -> bool {
    matches!(v, 值::函数(_))
}

fn 函数名(v: &值) -> String {
    match v {
        值::函数(f) => f.名称.clone(),
        值::内建(b) => b.名称.clone(),
        _ => "<未知>".to_string(),
    }
}

fn 函数文档(v: &值) -> Option<String> {
    match v {
        值::函数(f) => f.文档.clone(),
        _ => None,
    }
}

/// `包裹(原[, 新])`：把原函数的名称/限定名/文档抄到新函数上。
pub(crate) fn 函数工具_包裹(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原 = 取实参(&实参, 0)?;
    if !是函数值(&原) {
        return Err(运行时错误::新建(
            "TypeError",
            format!("包裹 的第一个参数得是函数，却得到 {}", 原.类型名()),
        ));
    }
    if let Some(新) = 实参.get(1) {
        覆盖元信息(&原, 新)
    } else {
        let 类型 = 包裹装饰器类型(虚机)?;
        Ok(值::新建实例带字典(&类型, [("原".to_string(), 原)]))
    }
}

fn 覆盖元信息(原: &值, 新: &值) -> Result<值, 运行时错误> {
    let (原函数, 新函数) = match (原, 新) {
        (值::函数(a), 值::函数(b)) => (a, b),
        (_, 值::函数(_)) => {
            return Err(运行时错误::新建(
                "TypeError",
                "包裹 的第一个参数得是函数",
            ))
        }
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("包裹 的第二个参数得是函数，却得到 {}", 新.类型名()),
            ))
        }
    };
    let mut 属性: HashMap<String, 值> =
        新函数.属性.borrow().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (k, v) in 原函数.属性.borrow().iter() {
        属性.insert(k.clone(), v.clone());
    }
    属性.insert(
        "__名称__".to_string(),
        值::文本(Rc::from(原函数.名称.as_str())),
    );
    属性.insert(
        "__限定名__".to_string(),
        值::文本(Rc::from(原函数.限定名.as_str())),
    );
    if let Some(文档) = &原函数.文档 {
        属性.insert("__文档__".to_string(), 值::文本(Rc::from(文档.as_str())));
    }
    let 结果 = crate::值模块::函数对象 {
        名称: 原函数.名称.clone(),
        限定名: 原函数.限定名.clone(),
        代码: 新函数.代码.clone(),
        全局变量表: 新函数.全局变量表.clone(),
        闭包: 新函数.闭包.clone(),
        默认值: 新函数.默认值.clone(),
        关键字默认值: 新函数.关键字默认值.clone(),
        文档: 原函数.文档.clone().or_else(|| 新函数.文档.clone()),
        属性: RefCell::new(属性),
    };
    Ok(值::函数(Rc::new(结果)))
}

fn 包裹装饰器类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 包裹装饰器型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 表: HashMap<String, 值> = HashMap::new();
    表.insert(
        "__调用__".to_string(),
        方法值("__调用__", "__call__", 装饰器_调用, "把要装饰的函数交进来"),
    );
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("包裹装饰器", &[基准], 表, 类型种类::对象, false)?;
    包裹装饰器型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

fn 装饰器_调用(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 新 = 取实参(&实参, 1)?;
    let 原 = 取字段(&自身, "原")?;
    覆盖元信息(&原, &新)
}

// —— 缓存属性 ——

fn 缓存属性类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 缓存属性型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 表: HashMap<String, 值> = HashMap::new();
    表.insert(
        "__获取描述器__".to_string(),
        方法值("__获取描述器__", "__get__", 缓存属性_获取, "第一次访问时算，以后用缓存"),
    );
    表.insert(
        "__设置描述器__".to_string(),
        方法值("__设置描述器__", "__set__", 缓存属性_设置, "手动赋值时写进实例"),
    );
    表.insert(
        "__删除描述器__".to_string(),
        方法值("__删除描述器__", "__delete__", 缓存属性_删除, "删掉缓存值"),
    );
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("缓存属性", &[基准], 表, 类型种类::对象, false)?;
    缓存属性型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// `缓存属性(函数[, 名字])`：返回一个描述符，放进类里用。
pub(crate) fn 函数工具_缓存属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数 = 取实参(&实参, 0)?;
    if !matches!(函数, 值::内建(_) | 值::函数(_) | 值::绑定方法(_)) {
        return Err(运行时错误::新建(
            "TypeError",
            format!("缓存属性 需要一个函数，却得到 {}", 函数.类型名()),
        ));
    }
    let 名字 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None => 函数名(&函数),
        Some(其它) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("缓存属性 的名字得是文本，却得到 {}", 其它.类型名()),
            ))
        }
    };
    let 类型 = 缓存属性类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [
            ("函数".to_string(), 函数),
            ("名字".to_string(), 值::文本(Rc::from(名字.as_str()))),
        ],
    ))
}

fn 缓存属性_获取(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 对象 = 取实参(&实参, 1)?;
    let 函数 = 取字段(&自身, "函数")?;
    let 名字 = match 取字段(&自身, "名字")? {
        值::文本(t) => t.to_string(),
        _ => "<未知>".to_string(),
    };
    // 类访问（对象是类型）时返回描述符自己，和 CPython 一致。
    let 实例 = match &对象 {
        值::实例(i) => i.clone(),
        _ => return Ok(自身),
    };
    if let Some(v) = 实例.borrow().字典字段.borrow().get(&名字).cloned() {
        return Ok(v);
    }
    let 结果 = 虚机.调用值(&函数, vec![对象.clone()], vec![])?;
    实例
        .borrow()
        .字典字段
        .borrow_mut()
        .insert(名字, 结果.clone());
    Ok(结果)
}

fn 缓存属性_设置(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 对象 = 取实参(&实参, 1)?;
    let 新值 = 取实参(&实参, 2)?;
    let 名字 = match 取字段(&自身, "名字")? {
        值::文本(t) => t.to_string(),
        _ => "<未知>".to_string(),
    };
    if let 值::实例(i) = &对象 {
        i.borrow().字典字段.borrow_mut().insert(名字, 新值);
        return Ok(值::空);
    }
    Err(运行时错误::新建("AttributeError", "缓存属性 只能设到实例上"))
}

fn 缓存属性_删除(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 对象 = 取实参(&实参, 1)?;
    let 名字 = match 取字段(&自身, "名字")? {
        值::文本(t) => t.to_string(),
        _ => "<未知>".to_string(),
    };
    if let 值::实例(i) = &对象 {
        let 旧 = i.borrow().字典字段.borrow_mut().remove(&名字);
        if 旧.is_none() {
            return Err(运行时错误::新建(
                "AttributeError",
                format!("实例上没有缓存值 “{}”", 名字),
            ));
        }
        return Ok(值::空);
    }
    Err(运行时错误::新建("AttributeError", "缓存属性 只能删实例上的值"))
}
