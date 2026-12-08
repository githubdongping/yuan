use super::*;

pub(crate) fn 列表_添加(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "append")?;
    l.borrow_mut().push(取实参(&实参, 1, "append")?.clone());
    Ok(值::空)
}

pub(crate) fn 列表_扩展(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "extend")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "extend")?)?;
    l.borrow_mut().extend(项目);
    Ok(值::空)
}

pub(crate) fn 列表_插入(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "insert")?;
    let mut i = 取整数(&实参, 1, "insert")?;
    let n = l.borrow().len() as i64;
    if i < 0 {
        i += n;
    }
    let i = i.clamp(0, n) as usize;
    l.borrow_mut().insert(i, 取实参(&实参, 2, "insert")?.clone());
    Ok(值::空)
}

pub(crate) fn 列表_移除(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "remove")?;
    let 目标 = 取实参(&实参, 1, "remove")?;
    let 项目 = l.borrow().clone();
    for (i, 迭代项) in 项目.iter().enumerate() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            l.borrow_mut().remove(i);
            return Ok(值::空);
        }
    }
    Err(运行时错误::新建("ValueError", "移除：元素不在列表中"))
}

pub(crate) fn 列表_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "pop")?;
    let n = l.borrow().len() as i64;
    if n == 0 {
        return Err(运行时错误::新建("IndexError", "从空列表弹出"));
    }
    let mut i = if 实参.len() > 1 {
        取整数(&实参, 1, "pop")?
    } else {
        -1
    };
    if i < 0 {
        i += n;
    }
    if i < 0 || i >= n {
        return Err(运行时错误::新建("IndexError", "弹出：索引超出范围"));
    }
    let v = l.borrow_mut().remove(i as usize);
    Ok(v)
}

pub(crate) fn 列表_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "clear")?;
    l.borrow_mut().clear();
    Ok(值::空)
}

pub(crate) fn 列表_索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "index")?;
    let 目标 = 取实参(&实参, 1, "index")?;
    let 项目 = l.borrow().clone();
    let 总 = 项目.len() as i64;
    let mut 起 = 0i64;
    let mut 止 = 总;
    if let Some(值) = 实参.get(2) {
        match 值 {
            值::整数(n) => 起 = *n,
            值::布尔(b) => 起 = if *b { 1 } else { 0 },
            _ => return Err(运行时错误::新建("TypeError", "索引：起始位置应当是整数")),
        }
    }
    if let Some(值) = 实参.get(3) {
        match 值 {
            值::整数(n) => 止 = *n,
            值::布尔(b) => 止 = if *b { 1 } else { 0 },
            _ => return Err(运行时错误::新建("TypeError", "索引：结束位置应当是整数")),
        }
    }
    if 起 < 0 {
        起 += 总;
        if 起 < 0 {
            起 = 0;
        }
    }
    if 止 < 0 {
        止 += 总;
    }
    if 起 > 总 {
        起 = 总;
    }
    if 止 > 总 {
        止 = 总;
    }
    if 止 < 起 {
        止 = 起;
    }
    for i in 起 as usize..止 as usize {
        if 虚机.比较(crate::语法树::比较运算::相等, &项目[i], 目标)?.为真() {
            return Ok(值::整数(i as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "索引：元素不在列表中"))
}

pub(crate) fn 列表_计数(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "count")?;
    let 目标 = 取实参(&实参, 1, "count")?;
    let 项目 = l.borrow().clone();
    let mut n = 0i64;
    for 迭代项 in &项目 {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            n += 1;
        }
    }
    Ok(值::整数(n))
}

pub(crate) fn 列表_排序(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "sort")?;
    let mut 反转值 = if 实参.len() > 1 {
        虚机.为真(取实参(&实参, 1, "sort")?)?
    } else {
        false
    };
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    let mut 键值函数: Option<值> = None;
    for (k, v) in 关键字 {
        match k.as_str() {
            "逆序" | "reverse" => 反转值 = 虚机.为真(&v)?,
            "键" | "key" => 键值函数 = Some(v),
            _ => {}
        }
    }
    let 项目 = l.borrow().clone();
    let n = 项目.len();
    // 待排序的 (键值, 原值) 对；键函数只调用一次，与 CPython 一致。
    let mut 对组: Vec<(值, 值)> = Vec::with_capacity(n);
    for 迭代项 in 项目.iter() {
        let 键值 = match &键值函数 {
            Some(f) => 虚机.调用值(f, vec![迭代项.clone()], vec![])?,
            None => 迭代项.clone(),
        };
        对组.push((键值, 迭代项.clone()));
    }
    // 插入排序（错误无法从闭包里传播，所以手写）。
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            // 逆序时比较方向反过来，但相等键不交换——保持稳定。
            let 交换值 = if 反转值 {
                虚机
                    .比较(crate::语法树::比较运算::小于, &对组[j - 1].0, &对组[j].0)?
                    .为真()
            } else {
                虚机
                    .比较(crate::语法树::比较运算::小于, &对组[j].0, &对组[j - 1].0)?
                    .为真()
            };
            if !交换值 {
                break;
            }
            对组.swap(j, j - 1);
            j -= 1;
        }
    }
    let 已排序: Vec<值> = 对组.into_iter().map(|(_, v)| v).collect();
    *l.borrow_mut() = 已排序;
    Ok(值::空)
}

pub(crate) fn 列表_反转(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "reverse")?;
    l.borrow_mut().reverse();
    Ok(值::空)
}

pub(crate) fn 列表_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "copy")?;
    let 项目 = l.borrow().clone();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(项目))))
}
