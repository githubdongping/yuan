//! 内建函数：序列与容器构造。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 长度(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "len")?;
    let r = match v {
        // 惰性范围的长度用算术算出来，不materialize。
        值::迭代器(迭代项) => {
            let 借用值 = 迭代项.borrow();
            match 借用值.来源 {
                crate::值模块::迭代来源::范围 { 当前值, 结束, step } => {
                    范围长度(当前值, 结束, step)
                }
                _ => return Err(类型错误("长度()：迭代器没有长度")),
            }
        }
        值::文本(s) => s.chars().count() as i64,
        值::字节串(b) => b.len() as i64,
        值::字节数组(b) => b.borrow().len() as i64,
        值::内存视图(m) => m.长度() as i64,
        值::列表(l) => l.borrow().len() as i64,
        值::元组(t) => t.len() as i64,
        值::字典(d) => d.borrow().长度() as i64,
        值::字典视图(d, _) => d.borrow().长度() as i64,
        值::集合(s) => s.borrow().长度() as i64,
        值::冻结集合(s) => s.len() as i64,
        值::实例(i) => {
            let t = i.borrow().所属类.clone();
            match t.查特殊方法("__长度__", "__len__") {
                Some(f) => {
                    let r = 虚机.调用值(&f, vec![v.clone()], vec![])?;
                    match r {
                        值::整数(n) => n,
                        _ => return Err(类型错误("长度：__长度__ 应当返回整数")),
                    }
                }
                None => return Err(类型错误("长度：对象不支持长度")),
            }
        }
        值::类型(_) => {
            // 类对象的长度看**元类**的 `__长度__`（CPython 的 `len(Color)` 走
            // `type(Color).__len__`，枚举类就是这么给成员数的）。
            let 元 = 虚机.类型(v);
            match 元.查特殊方法("__长度__", "__len__") {
                Some(f) => {
                    let r = 虚机.调用值(&f, vec![v.clone()], vec![])?;
                    match r {
                        值::整数(n) => n,
                        _ => return Err(类型错误("长度：__长度__ 应当返回整数")),
                    }
                }
                None => return Err(类型错误("长度：不支持「类型」")),
            }
        }
        其他 => return Err(类型错误(format!("长度：不支持「{}」", 其他.类型名()))),
    };
    Ok(值::整数(r))
}

/// 惰性范围的元素个数（不materialize）。
pub(crate) fn 范围长度(起点: i64, 停止值: i64, step: i64) -> i64 {
    if step > 0 {
        if 停止值 <= 起点 { 0 } else { (停止值 - 起点 + step - 1) / step }
    } else {
        if 停止值 >= 起点 { 0 } else { (起点 - 停止值 + (-step) - 1) / (-step) }
    }
}

pub(crate) fn 范围(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 关键字：`起始=`（start）、`停止=`（stop）、`步长=`（step），与 CPython 一致。
    let 关键字 = crate::内建形参::取走(虚机);
    let n = 实参.len();
    if n == 0 && 关键字.is_empty() {
        return Err(类型错误("范围() 至少需要一个参数"));
    }
    let get = |i: usize| -> Option<i64> {
        match &实参[i] {
            值::整数(x) => Some(*x),
            值::布尔(x) => Some(*x as i64),
            值::浮点(f) => Some(*f as i64),
            _ => None,
        }
    };
    // 位置槽位随实参个数变：一个实参是「停止」，两个是「起始/停止」，三个才是「起始/停止/步长」。
    // 关键字只在对应槽没有位置值时生效；两边都给就是「给多了值」（跟 CPython 一样报错）。
    let 关键字取 = |名: &str, 槽: Option<usize>, 缺省: i64| -> Result<i64, 运行时错误> {
        let 位置值 = match 槽 {
            Some(i) if i < n => get(i),
            _ => None,
        };
        let 关键字值 = 关键字.get(名).and_then(|v| match v {
            值::整数(x) => Some(*x),
            值::布尔(x) => Some(*x as i64),
            值::浮点(f) => Some(*f as i64),
            _ => None,
        });
        match (位置值, 关键字值) {
            (Some(_), Some(_)) => Err(类型错误(format!("范围() 参数 “{}” 给多了值", 名))),
            (Some(v), None) => Ok(v),
            (None, Some(v)) => Ok(v),
            (None, None) => Ok(缺省),
        }
    };
    let (起点, 停止值, step) = match n {
        0 => (
            关键字取("起始", None, 0)?,
            关键字取("停止", None, 0)?,
            关键字取("步长", None, 1)?,
        ),
        1 => (
            关键字取("起始", None, 0)?,
            关键字取("停止", Some(0), 0)?,
            关键字取("步长", None, 1)?,
        ),
        2 => (
            关键字取("起始", Some(0), 0)?,
            关键字取("停止", Some(1), 0)?,
            关键字取("步长", None, 1)?,
        ),
        _ => (
            关键字取("起始", Some(0), 0)?,
            关键字取("停止", Some(1), 0)?,
            关键字取("步长", Some(2), 1)?,
        ),
    };
    if step == 0 {
        return Err(运行时错误::新建("ValueError", "范围：步长不能为零"));
    }
    // 惰性：只记下边界，不预先造出元素。
    // `范围(10 ** 9)` 因此是常数级内存，和 CPython 的 `range` 一致。
    Ok(值::迭代器(Rc::new(RefCell::new(crate::值模块::迭代器对象 {
        来源: crate::值模块::迭代来源::范围 {
            当前值: 起点,
            结束: 停止值,
            step,
        },
    }))))
}

pub(crate) fn 列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::新建列表(项目))
}

pub(crate) fn 元组(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::元组(Rc::new(项目)))
}

pub(crate) fn 字典(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    if let Some(v) = 实参.first() {
        match v {
            值::字典(其他) => {
                for (k, v) in 其他.borrow().项() {
                    d.插入(k, v);
                }
            }
            _ => {
                let 项目 = 逐项(虚机, v)?;
                for 迭代项 in 项目 {
                    let 对 = 逐项(虚机, &迭代项)?;
                    if 对.len() != 2 {
                        return Err(运行时错误::新建("ValueError", "字典()：元素不是键值对"));
                    }
                    d.插入(对[0].clone(), 对[1].clone());
                }
            }
        }
    }
    Ok(值::新建字典(d))
}

pub(crate) fn 集合(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 输出: Vec<值> = Vec::new();
    if let Some(v) = 实参.first() {
        for 迭代项 in 逐项(虚机, v)? {
            if !输出.contains(&迭代项) {
                输出.push(迭代项);
            }
        }
    }
    Ok(值::新建集合(输出))
}

pub(crate) fn 迭代器(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    虚机.取迭代器(取实参(&实参, 0, "迭代器")?)
}

pub(crate) fn 下一项(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 迭代项 = 取实参(&实参, 0, "next")?;
    let step = match 迭代项 {
        值::生成器(g) => 虚机.恢复生成器(&g.clone())?,
        值::迭代器(_) => 虚机.迭代下一项(迭代项)?,
        _ => {
            // 像文件对象这样「自己实现 __下一个__」的实例，先包一层迭代器再用。
            let t = 虚机.类型(&迭代项);
            if t.查特殊方法("__下一个__", "__next__").is_some() {
                let 包装 = 虚机.取迭代器(&迭代项)?;
                虚机.迭代下一项(&包装)?
            } else {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("{} 不是迭代器", 迭代项.类型名()),
                ));
            }
        }
    };
    match step {
        Some(v) => Ok(v),
        None => match 实参.get(1) {
            Some(d) => Ok(d.clone()),
            None => Err(运行时错误::新建("StopIteration", "迭代结束")),
        },
    }
}

pub(crate) fn 反转(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 项目 = 逐项(虚机, 取实参(&实参, 0, "reversed")?)?;
    项目.reverse();
    Ok(值::新建列表(项目))
}
