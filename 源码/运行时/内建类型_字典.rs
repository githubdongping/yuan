use super::*;

pub(crate) fn 字典_获取(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "get")?;
    let k = 取实参(&实参, 1, "get")?;
    虚机.检查可哈希(&k)?;
    let 已找到 = d.borrow().取(k).cloned();
    Ok(已找到.unwrap_or_else(|| 实参.get(2).cloned().unwrap_or(值::空)))
}

pub(crate) fn 字典_更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "update")?;
    // `d.update()` 允许零个参数（空操作）；`d.update(x)` 与 `d.update(**k)` 都走这里。
    let Some(源) = 实参.get(1) else {
        for (k, v) in std::mem::take(&mut 虚机.线程.待定关键字) {
            d.borrow_mut().插入(值::文本(k.into()), v);
        }
        return Ok(值::空);
    };
    match 源 {
        值::字典(其他) => {
            let 项目 = 其他.borrow().项();
            for (k, v) in 项目 {
                d.borrow_mut().插入(k, v);
            }
        }
        值::列表(_) | 值::元组(_) | 值::集合(_) => {
            let 项目 = 虚机.迭代为列表(源)?;
            for 迭代项 in 项目 {
                let 对 = 虚机.迭代为列表(&迭代项)?;
                if 对.len() != 2 {
                    return Err(运行时错误::新建("ValueError", "更新：元素不是键值对"));
                }
                虚机.检查可哈希(&对[0])?;
                d.borrow_mut().插入(对[0].clone(), 对[1].clone());
            }
        }
        其他 => {
            return Err(类型错误(
                "update",
                format!("参数应当是字典或键值对序列，而得到「{}」", 其他.类型名()),
            ))
        }
    }
    for (k, v) in std::mem::take(&mut 虚机.线程.待定关键字) {
        d.borrow_mut().插入(值::文本(k.into()), v);
    }
    Ok(值::空)
}

pub(crate) fn 字典_弹出(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "pop")?;
    let k = 取实参(&实参, 1, "pop")?;
    虚机.检查可哈希(&k)?;
    let r = d.borrow_mut().移除(k);
    match r {
        Some(v) => Ok(v),
        None => match 实参.get(2) {
            Some(默认值) => Ok(默认值.clone()),
            None => Err(运行时错误::新建("KeyError", "弹出：键不存在")),
        },
    }
}

pub(crate) fn 字典_弹出项(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "popitem")?;
    let first = d.borrow().键().last().cloned();
    match first {
        Some(k) => {
            let v = d.borrow_mut().移除(&k).unwrap_or(值::空);
            Ok(值::元组(Rc::new(vec![k, v])))
        }
        None => Err(运行时错误::新建("KeyError", "弹出项：字典是空的")),
    }
}

pub(crate) fn 字典_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "clear")?;
    d.borrow_mut().清空();
    Ok(值::空)
}

pub(crate) fn 字典_设置默认(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "setdefault")?;
    let k = 取实参(&实参, 1, "setdefault")?.clone();
    虚机.检查可哈希(&k)?;
    if let Some(v) = d.borrow().取(&k).cloned() {
        return Ok(v);
    }
    let 默认值 = 实参.get(2).cloned().unwrap_or(值::空);
    d.borrow_mut().插入(k, 默认值.clone());
    Ok(默认值)
}

pub(crate) fn 字典_键(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "keys")?;
    Ok(值::字典视图(Rc::clone(&d), 0))
}

pub(crate) fn 字典_值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "values")?;
    Ok(值::字典视图(Rc::clone(&d), 1))
}

pub(crate) fn 字典_项目(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "项目")?;
    Ok(值::字典视图(Rc::clone(&d), 2))
}

pub(crate) fn 字典_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "copy")?;
    let mut 输出 = 字典::新建();
    for (k, v) in d.borrow().项() {
        输出.插入(k, v);
    }
    Ok(值::字典(Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 字典_从键(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 实例调用 `d.从键创建(可迭代[, 值])` 时第一参是 self；
    // 类型调用 `字典.从键创建(可迭代[, 值])` 时 self 是类型对象。
    // CPython 里 `dict.fromkeys` 是类方法，两种写法都应可用。
    let 起点 = if matches!(实参.first(), Some(值::字典(_))) {
        1
    } else {
        0
    };
    let keys = 虚机.迭代为列表(取实参(&实参, 起点, "fromkeys")?)?;
    let 默认值 = 实参.get(起点 + 1).cloned().unwrap_or(值::空);
    let mut 输出 = 字典::新建();
    for k in keys {
        虚机.检查可哈希(&k)?;
        输出.插入(k, 默认值.clone());
    }
    Ok(值::字典(Rc::new(std::cell::RefCell::new(输出))))
}
