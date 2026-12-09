use super::*;

pub(crate) fn 集合_包含(列表项: &[值], v: &值) -> bool {
    列表项.iter().any(|x| x == v)
}

pub(crate) fn 集合_添加(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "add")?;
    let v = 取实参(&实参, 1, "add")?.clone();
    虚机.检查可哈希(&v)?;
    s.borrow_mut().插入(v);
    Ok(值::空)
}

pub(crate) fn 集合_移除(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "remove")?;
    let v = 取实参(&实参, 1, "remove")?;
    虚机.检查可哈希(v)?;
    let r = s.borrow_mut().移除(v);
    match r {
        Some(_) => Ok(值::空),
        None => Err(运行时错误::新建("KeyError", "移除：元素不在集合中")),
    }
}

pub(crate) fn 集合_丢弃(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "discard")?;
    let v = 取实参(&实参, 1, "discard")?;
    虚机.检查可哈希(v)?;
    s.borrow_mut().丢弃(v);
    Ok(值::空)
}

pub(crate) fn 集合_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "pop")?;
    let first = s.borrow().条目.first().cloned();
    match first {
        Some(v) => {
            s.borrow_mut().移除(&v);
            Ok(v)
        }
        None => Err(运行时错误::新建("KeyError", "从空集合弹出")),
    }
}

pub(crate) fn 集合_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "clear")?;
    s.borrow_mut().清空();
    Ok(值::空)
}

pub(crate) fn 集合_更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "update")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "update")?)?;
    let mut b = s.borrow_mut();
    for v in 项目 {
        虚机.检查可哈希(&v)?;
        b.插入(v);
    }
    Ok(值::空)
}

pub(crate) fn 集合_交集更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "intersection_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection_update")?)?;
    s.borrow_mut().保留(|x| 集合_包含(&其他, x));
    Ok(值::空)
}

pub(crate) fn 集合_差集更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "difference_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference_update")?)?;
    s.borrow_mut().保留(|x| !集合_包含(&其他, x));
    Ok(值::空)
}

pub(crate) fn 集合_对称差集更新(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "symmetric_difference_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference_update")?)?;
    for v in &其他 {
        // 要进集合的元素必须可哈希（CPython 语义）。
        虚机.检查可哈希(v)?;
    }
    let 输出 = 对称差集(&s.borrow().转向量(), &其他);
    s.borrow_mut().替换(输出);
    Ok(值::空)
}

pub(crate) fn 对称差集(a: &[值], b: &[值]) -> Vec<值> {
    let mut 输出: Vec<值> = Vec::new();
    for x in a {
        if !集合_包含(b, x) {
            输出.push(x.clone());
        }
    }
    for y in b {
        if !集合_包含(a, y) {
            输出.push(y.clone());
        }
    }
    输出
}

pub(crate) fn 集合_是子集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "issubset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issubset")?)?;
    let b = s.borrow();
    Ok(值::布尔(b.迭代().all(|x| 集合_包含(&其他, x))))
}

pub(crate) fn 集合_是超集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "issuperset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issuperset")?)?;
    let b = s.borrow();
    Ok(值::布尔(其他.iter().all(|x| b.包含(x))))
}

pub(crate) fn 集合_无交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "isdisjoint")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "isdisjoint")?)?;
    let b = s.borrow();
    Ok(值::布尔(其他.iter().all(|x| !b.包含(x))))
}

pub(crate) fn 集合_并集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "union")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "union")?)?;
    let mut 输出 = s.borrow().转向量();
    for v in 其他 {
        // 并集的元素要进新集合，必须可哈希（CPython 语义）。
        虚机.检查可哈希(&v)?;
        if !集合_包含(&输出, &v) {
            输出.push(v);
        }
    }
    Ok(值::新建集合(输出))
}

pub(crate) fn 集合_交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "intersection")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection")?)?;
    let b = s.borrow();
    let 输出: Vec<值> = b.迭代().filter(|x| 集合_包含(&其他, x)).cloned().collect();
    Ok(值::新建集合(输出))
}

pub(crate) fn 集合_差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference")?)?;
    let b = s.borrow();
    let 输出: Vec<值> = b.迭代().filter(|x| !集合_包含(&其他, x)).cloned().collect();
    Ok(值::新建集合(输出))
}

pub(crate) fn 集合_对称差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "symmetric_difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference")?)?;
    for v in &其他 {
        // 要进新集合的元素必须可哈希（CPython 语义）。
        虚机.检查可哈希(v)?;
    }
    let 输出 = 对称差集(&s.borrow().转向量(), &其他);
    Ok(值::新建集合(输出))
}

pub(crate) fn 集合_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "copy")?;
    let b = s.borrow().转向量();
    Ok(值::新建集合(b))
}

pub(crate) fn 元组_计数(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 取元组(&实参, 0, "count")?;
    let 目标 = 取实参(&实参, 1, "count")?;
    let mut n = 0i64;
    for 迭代项 in t.iter() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            n += 1;
        }
    }
    Ok(值::整数(n))
}

pub(crate) fn 元组_索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 取元组(&实参, 0, "index")?;
    let 目标 = 取实参(&实参, 1, "index")?;
    for (i, 迭代项) in t.iter().enumerate() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            return Ok(值::整数(i as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "索引：元素不在元组中"))
}

/// 把可能为负的起止下标规整到 `[0, len]` 区间。
pub(crate) fn 限制范围(len: usize, 起点: Option<i64>, 结束: Option<i64>) -> (usize, usize) {
    let n = len as i64;
    let mut s = 起点.unwrap_or(0);
    let mut e = 结束.unwrap_or(n);
    if s < 0 {
        s += n;
    }
    if e < 0 {
        e += n;
    }
    let s = s.clamp(0, n) as usize;
    let e = e.clamp(0, n) as usize;
    (s, e.max(s))
}

/// 在 `hay[start..end]` 里找 `needle`，返回相对 `hay` 的绝对下标。
pub(crate) fn 在范围内查找(hay: &[u8], needle: &[u8], 起点: usize, 结束: usize, rev: bool) -> Option<usize> {
    if 起点 > 结束 || 结束 > hay.len() {
        return None;
    }
    let 窗口值 = &hay[起点..结束];
    let 位置 = if rev {
        if needle.is_empty() {
            Some(窗口值.len())
        } else if 窗口值.len() >= needle.len() {
            (0..=窗口值.len() - needle.len())
                .rev()
                .find(|&i| &窗口值[i..i + needle.len()] == needle)
        } else {
            None
        }
    } else {
        查找字节(窗口值, needle)
    };
    位置.map(|p| 起点 + p)
}

pub(crate) fn 冻结集合_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "copy")?;
    Ok(值::冻结集合(Rc::new(s.as_ref().clone())))
}

pub(crate) fn 冻结集合_并集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "union")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "union")?)?;
    let mut 输出: Vec<值> = s.as_ref().clone();
    for 迭代项 in 其他 {
        if !输出.contains(&迭代项) {
            输出.push(迭代项);
        }
    }
    Ok(值::冻结集合(Rc::new(输出)))
}

pub(crate) fn 冻结集合_交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "intersection")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection")?)?;
    let 输出: Vec<值> = s.iter().filter(|x| 其他.contains(x)).cloned().collect();
    Ok(值::冻结集合(Rc::new(输出)))
}

pub(crate) fn 冻结集合_差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference")?)?;
    let 输出: Vec<值> = s.iter().filter(|x| !其他.contains(x)).cloned().collect();
    Ok(值::冻结集合(Rc::new(输出)))
}

pub(crate) fn 冻结集合_对称差集(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "symmetric_difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference")?)?;
    let mut 输出: Vec<值> = s.iter().filter(|x| !其他.contains(x)).cloned().collect();
    for 迭代项 in 其他 {
        if !s.contains(&迭代项) && !输出.contains(&迭代项) {
            输出.push(迭代项);
        }
    }
    Ok(值::冻结集合(Rc::new(输出)))
}

pub(crate) fn 冻结集合_是子集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "issubset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issubset")?)?;
    Ok(值::布尔(s.iter().all(|x| 其他.contains(x))))
}

pub(crate) fn 冻结集合_是超集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "issuperset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issuperset")?)?;
    Ok(值::布尔(其他.iter().all(|x| s.contains(x))))
}

pub(crate) fn 冻结集合_无交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "isdisjoint")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "isdisjoint")?)?;
    Ok(值::布尔(!其他.iter().any(|x| s.contains(x))))
}
