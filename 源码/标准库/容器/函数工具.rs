// —— 函数工具（functools 的核心部分） ——

use super::*;
pub(crate) fn 函数工具_归约(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0)?;
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 累加器 = match 实参.get(2) {
        Some(init) => init.clone(),
        None => {
            let mut 迭代项 = 项目.iter().cloned();
            match 迭代项.next() {
                Some(v) => {
                    let 其余: Vec<值> = 迭代项.collect();
                    let mut 累加器 = v;
                    for x in 其余 {
                        累加器 = 虚拟机.调用值(&f, vec![累加器, x], vec![])?;
                    }
                    return Ok(累加器);
                }
                None => return Err(文本错误("归约 对空序列且没有初值")),
            }
        }
    };
    for x in 项目 {
        累加器 = 虚拟机.调用值(&f, vec![累加器, x], vec![])?;
    }
    Ok(累加器)
}

pub(crate) fn 函数工具_部分(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0)?;
    let 绑定: Vec<值> = 实参.iter().skip(1).cloned().collect();
    Ok(值::部分(Rc::new(crate::值模块::部分函数对象 {
        函数值: f,
        实参: 绑定,
    })))
}

thread_local! {
    static 缓存函数类型: std::cell::RefCell<Option<Rc<crate::类型对象::类型对象>>> =
        std::cell::RefCell::new(None);
}

pub(crate) fn 函数工具_缓存类型(虚拟机: &mut 虚拟机) -> Result<Rc<crate::类型对象::类型对象>, 运行时错误> {
    if let Some(t) = 缓存函数类型.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    d.insert(
        "__调用__".to_string(),
        值::内建(内建函数对象::新建("__调用__", "__call__", 函数工具_缓存调用, "")),
    );
    let t = crate::类型对象::新建类型(
        "缓存函数",
        &[虚拟机.解释器.内建类型表.对象类型.clone()],
        d,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    缓存函数类型.with(|c| {
        *c.borrow_mut() = Some(t.clone());
    });
    Ok(t)
}

pub(crate) fn 函数工具_缓存(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0)?;
    let (上限, 类型敏感) = 读缓存选项(&实参, 1)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("被包装".to_string(), f);
    字段集.insert("缓存".to_string(), 值::新建字典(crate::值模块::字典::新建()));
    字段集.insert("顺序".to_string(), 值::新建列表(Vec::new()));
    字段集.insert("上限".to_string(), 上限);
    字段集.insert("类型敏感".to_string(), 值::布尔(类型敏感));
    let t = 函数工具_缓存类型(虚拟机)?;
    Ok(值::新建实例带字典(&t, 字段集))
}

/// 读「上限 / 类型敏感」：第二个实参可以是整数（上限）、空值（无上限）或选项字典。
fn 读缓存选项(实参: &[值], 起点: usize) -> Result<(值, bool), 运行时错误> {
    match 实参.get(起点) {
        None | Some(值::空) => Ok((值::空, false)),
        Some(值::整数(n)) => {
            if *n < 0 {
                return Err(运行时错误::新建(
                    "ValueError",
                    "缓存容量不能是负数（要无上限就传 空值）",
                ));
            }
            Ok((值::整数(*n), false))
        }
        Some(值::布尔(_)) => Ok((值::空, false)),
        Some(值::字典(d)) => {
            let 借 = d.borrow();
            let 上限 = match 借.取(&值::文本(Rc::from("最大个数"))) {
                Some(值::整数(n)) => {
                    if *n < 0 {
                        return Err(运行时错误::新建(
                            "ValueError",
                            "缓存容量不能是负数（要无上限就用 空值 或省略）",
                        ));
                    }
                    值::整数(*n)
                }
                Some(值::空) | None => 值::空,
                Some(other) => {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("最大个数 得是整数或空值，却得到 {}", other.类型名()),
                    ))
                }
            };
            let 类型敏感 = matches!(
                借.取(&值::文本(Rc::from("类型敏感"))),
                Some(值::布尔(true))
            );
            Ok((上限, 类型敏感))
        }
        Some(other) => Err(运行时错误::新建(
            "TypeError",
            format!("缓存的参数得是整数、空值或选项字典，却得到 {}", other.类型名()),
        )),
    }
}

pub(crate) fn 函数工具_最近最少使用(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() < 2 {
        return Err(运行时错误::新建(
            "TypeError",
            "最近最少使用(函数, 容量) 需要两个参数（容量不写就等于 空值，表示无上限）",
        ));
    }
    函数工具_缓存(虚拟机, 实参)
}


/// 缓存键：类型敏感时把类型名也拼进去；不敏感时按 CPython 的相等语义，
/// 让 `1`、`1.0`、`真` 落到同一个键上。
fn 缓存键(实参集: &[值], 类型敏感: bool) -> String {
    let 段: Vec<String> = 实参集
        .iter()
        .map(|v| 缓存键段(v, 类型敏感))
        .collect();
    段.join("|")
}

fn 缓存键段(v: &值, 类型敏感: bool) -> String {
    if 类型敏感 {
        return format!("{:?}#{}", v, v.类型名());
    }
    if let Some(数) = v.取数值() {
        let f = 数.取浮点();
        if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e18 {
            return format!("数:{}", f as i64);
        }
        return format!("数:{}", f);
    }
    format!("{:?}", v)
}

pub(crate) fn 函数工具_缓存调用(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = match 取实参(&实参, 0)? {
        值::实例(i) => i,
        _ => return Err(文本错误("缓存函数调用需要实例")),
    };
    let 调用实参集 = 实参[1..].to_vec();
    let 类型敏感 = {
        let i = 实例.borrow();
        let d = i.字典字段.borrow();
        matches!(d.get("类型敏感"), Some(值::布尔(true)))
    };
    let 键值 = 缓存键(&调用实参集, 类型敏感);
    let (缓存, 顺序值, 限制, 已包裹) = {
        let i = 实例.borrow();
        let d = i.字典字段.borrow();
        let 缓存 = match d.get("缓存") {
            Some(值::字典(v)) => Some(v.clone()),
            _ => None,
        };
        let 顺序值 = match d.get("顺序") {
            Some(值::列表(v)) => Some(v.clone()),
            _ => None,
        };
        let 限制 = d.get("上限").cloned().unwrap_or(值::空);
        let 已包裹 = d.get("被包装").cloned();
        (缓存, 顺序值, 限制, 已包裹)
    };
    let 缓存 = 缓存.ok_or_else(|| 文本错误("缓存函数缺少缓存"))?;
    let 顺序值 = 顺序值.ok_or_else(|| 文本错误("缓存函数缺少顺序"))?;
    let 已包裹 = 已包裹.ok_or_else(|| 文本错误("缓存函数缺少被包装函数"))?;
    let 键值2 = 值::文本(Rc::from(键值.as_str()));
    let 已缓存 = 缓存.borrow().取(&键值2).cloned();
    if let Some(v) = 已缓存 {
        let mut o = 顺序值.borrow_mut();
        o.retain(|x| *x != 键值2);
        o.push(键值2);
        return Ok(v);
    }
    let 结果 = 虚拟机.调用值(&已包裹, 调用实参集, vec![])?;
    缓存.borrow_mut().插入(键值2.clone(), 结果.clone());
    {
        let mut o = 顺序值.borrow_mut();
        o.retain(|x| *x != 键值2);
        o.push(键值2);
        if let 值::整数(n) = 限制 {
            if n >= 0 {
                while o.len() > n as usize {
                    let 旧值 = o.remove(0);
                    缓存.borrow_mut().移除(&旧值);
                }
            }
        }
    }
    Ok(结果)
}

pub(crate) fn 建函数工具() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("归约", "reduce", 函数工具_归约);
    b.函数("部分", "partial", 函数工具_部分);
    b.函数("缓存", "cache", 函数工具_缓存);
    b.函数("最近最少使用", "lru_cache", 函数工具_最近最少使用);
    b.函数("排序键", "cmp_to_key", 函数工具_排序键);
    b.函数("包裹", "wraps", crate::标准库::函数工具_扩展::函数工具_包裹);
    b.函数("缓存属性", "cached_property", crate::标准库::函数工具_扩展::函数工具_缓存属性);
    b.函数("单分派", "singledispatch", crate::标准库::函数工具_单分派::函数工具_单分派);
    b.函数("注册分派", "register", crate::标准库::函数工具_单分派::函数工具_注册分派);
b.函数("大小比较", "total_ordering", crate::标准库::函数工具_排序::函数工具_大小比较);
    b.完成("函数工具")
}
