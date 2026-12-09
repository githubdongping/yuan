//! `函数工具.单分派`（CPython `functools.singledispatch`）：按第一个实参的类型选实现，
//! 找不到就按方法解析顺序往基类找，最后退回默认实现。

use super::*;
use crate::类型对象::{新建类型, 类型对象, 类型种类};
use std::rc::Rc;

thread_local! {
    static 单分派型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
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
        format!("这不是单分派对象（缺字段 {}）", 名),
    ))
}

fn 单分派类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 单分派型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 表: HashMap<String, 值> = HashMap::new();
    表.insert(
        "__调用__".to_string(),
        方法值("__调用__", "__call__", 分派_调用, "按第一个实参的类型选实现"),
    );
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("单分派", &[基准], 表, 类型种类::对象, false)?;
    单分派型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// `单分派(默认函数)`：返回可调用的分派对象，用 `注册分派` 陆续加实现。
pub(crate) fn 函数工具_单分派(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 默认 = 取实参(&实参, 0)?;
    if !matches!(
        默认,
        值::内建(_) | 值::函数(_) | 值::绑定方法(_) | 值::实例(_)
    ) {
        return Err(运行时错误::新建(
            "TypeError",
            format!("单分派 需要一个默认实现（可调用对象），却得到 {}", 默认.类型名()),
        ));
    }
    let 类型 = 单分派类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [
            ("默认".to_string(), 默认),
            ("分支".to_string(), 值::新建列表(Vec::new())),
        ],
    ))
}

/// `注册分派(分派对象, 类型, 函数)`：给某个类型加一个实现，返回该函数（可当装饰器用）。
pub(crate) fn 函数工具_注册分派(
    _虚机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 分派 = 取实参(&实参, 0)?;
    let 分支类型 = 取实参(&实参, 1)?;
    let 函数 = 取实参(&实参, 2)?;
    if !matches!(&分支类型, 值::类型(_)) {
        return Err(运行时错误::新建(
            "TypeError",
            format!("注册分派 的第二个参数得是类型，却得到 {}", 分支类型.类型名()),
        ));
    }
    let 新类 = match &分支类型 {
        值::类型(t) => t.clone(),
        _ => return Err(运行时错误::新建("TypeError", "注册分派 的第二个参数得是类型")),
    };
    let 分支 = 取字段(&分派, "分支")?;
    if let 值::列表(表) = &分支 {
        // 同类型重复注册：覆盖旧的。
        let mut 写过 = false;
        {
            let mut 借 = 表.borrow_mut();
            for 项 in 借.iter_mut() {
                if let 值::元组(t) = 项 {
                    if let (Some(值::类型(旧)), Some(_)) = (t.first(), t.get(1)) {
                        if Rc::ptr_eq(旧, &新类) {
                            *项 = 值::元组(Rc::new(vec![分支类型.clone(), 函数.clone()]));
                            写过 = true;
                            break;
                        }
                    }
                }
            }
            if !写过 {
                借.push(值::元组(Rc::new(vec![分支类型.clone(), 函数.clone()])));
            }
        }
    } else {
        return Err(运行时错误::新建("TypeError", "单分派对象的分支表坏了"));
    }
    Ok(函数)
}

fn 分派_调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 首个 = 取实参(&实参, 1)?;
    let 其余: Vec<值> = 实参.iter().skip(2).cloned().collect();
    let 目标 = 选实现(虚机, &自身, &首个)?;
    虚机.调用值(&目标, {
        let mut 全 = vec![首个.clone()];
        全.extend(其余);
        全
    }, vec![])
}

/// 按 MRO 找第一个注册过的类型；都没有就用默认实现。
fn 选实现(虚机: &mut 虚拟机, 自身: &值, 首个: &值) -> Result<值, 运行时错误> {
    let 类型 = 虚机.类型(首个);
    let 链: Vec<Rc<类型对象>> = 类型.方法解析顺序.borrow().clone();
    let 分支 = 取字段(自身, "分支")?;
    if let 值::列表(表) = &分支 {
        let 快照: Vec<值> = 表.borrow().clone();
        for 类 in &链 {
            for 项 in &快照 {
                if let 值::元组(t) = 项 {
                    if let (Some(注册类型), Some(函数)) = (t.first(), t.get(1)) {
                        if let 值::类型(rt) = 注册类型 {
                            if Rc::ptr_eq(rt, 类) {
                                return Ok(函数.clone());
                            }
                        }
                    }
                }
            }
        }
        // MRO 里没命中：看是不是注册类型本身的子类没走 MRO（一般不会发生），退默认。
        for 项 in &快照 {
            if let 值::元组(t) = 项 {
                if let Some(值::类型(rt)) = t.first() {
                    if Rc::ptr_eq(rt, &类型) {
                        if let Some(f) = t.get(1) {
                            return Ok(f.clone());
                        }
                    }
                }
            }
        }
    }
    取字段(自身, "默认")
}
