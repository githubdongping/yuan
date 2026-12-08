use super::*;
pub(crate) fn 计数器最常见(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    let d = match &v {
        值::字典(d) => d.clone(),
        其他 => {
            return Err(文本错误(format!(
                "最常见 需要字典（计数器），得到「{}」",
                其他.类型名()
            )))
        }
    };
    let 限制 = 实参.get(1).and_then(|v| v.取整数());
    let 对组: Vec<(值, i64)> = {
        let b = d.borrow();
        b.键()
            .into_iter()
            .map(|k| {
                let n = b.取(&k).and_then(|v| v.取整数()).unwrap_or(0);
                (k, n)
            })
            .collect()
    };
    let mut 对组 = 对组;
    对组.sort_by(|a, b| b.1.cmp(&a.1));
    if let Some(n) = 限制 {
        对组.truncate(n.max(0) as usize);
    }
    Ok(值::列表(Rc::new(RefCell::new(
        对组
            .into_iter()
            .map(|(k, n)| 值::元组(Rc::new(vec![k, 值::整数(n)])))
            .collect(),
    ))))
}

pub(crate) fn 双端队列构造(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.first() {
        Some(v) if !matches!(v, 值::空) => {
            let 项目 = 虚拟机.迭代为列表(v)?;
            Ok(值::列表(Rc::new(RefCell::new(项目))))
        }
        _ => Ok(值::列表(Rc::new(RefCell::new(Vec::new())))),
    }
}

pub(crate) fn 队列左添加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "左添加")?;
    let v = 取实参(&实参, 1)?;
    列表值2.borrow_mut().insert(0, v);
    Ok(值::空)
}

pub(crate) fn 队列左弹出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "左弹出")?;
    let mut b = 列表值2.borrow_mut();
    if b.is_empty() {
        return Err(文本错误("从空双端队列弹出"));
    }
    Ok(b.remove(0))
}

pub(crate) fn 队列左扩展(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "左扩展")?;
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    for 迭代项 in 项目 {
        列表值2.borrow_mut().insert(0, 迭代项);
    }
    Ok(值::空)
}

pub(crate) fn 队列轮转(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表值2 = 取列表(&取实参(&实参, 0)?, "轮转")?;
    let n = match 实参.get(1) {
        Some(v) => v.取整数().unwrap_or(0),
        None => 1,
    };
    let mut b = 列表值2.borrow_mut();
    if b.is_empty() {
        return Ok(值::空);
    }
    let len = b.len() as i64;
    let mut k = n % len;
    if k < 0 {
        k += len;
    }
    for _ in 0..k {
        let last = b.pop().unwrap();
        b.insert(0, last);
    }
    Ok(值::空)
}


// —— 集合工具第二批：默认字典 / 有序字典 / 命名元组 / 真正的双端队列 ——

// 「默认字典」类型的缓存（造一次就复用）。
thread_local! {
    static 默认字典类型缓存: RefCell<Option<Rc<crate::类型对象::类型对象>>> =
        RefCell::new(None);
}

/// 默认字典类型：字典的子类，缺键时用工厂造一个新值存进去。
///
/// 与 CPython 一致：`默认字典(列表)` 缺键时得到一个空列表并存回字典。
/// 实现方式是给这个类型挂 `__缺失__` 槽（CPython 的 `__missing__`），
/// 工厂本身存进类字典的 `工厂` 名字里。/// `__缺失__` 的实现：用类字典里的「工厂」造一个值，存进字典并返回。
pub(crate) fn 默认字典缺失(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字典值2 = 取实参(&实参, 0)?;
    let 键值 = 取实参(&实参, 1)?;
    let 工厂值 = match &字典值2 {
        值::字典(d) => {
            let t = 虚拟机.解释器.内建类型表.字典类型.clone();
            let _ = t;
            d.borrow().取(&文本值("工厂")).cloned()
        }
        值::实例(实例) => 实例.borrow().字典字段.borrow().get("工厂").cloned(),
        _ => None,
    };
    let 工厂值 = match 工厂值 {
        Some(f) => f,
        None => {
            return Err(文本错误("默认字典 缺少「工厂」"));
        }
    };
    let 已构造 = 虚拟机.调用值(&工厂值, vec![], vec![])?;
    match &字典值2 {
        值::字典(d) => {
            d.borrow_mut().插入(键值, 已构造.clone());
        }
        值::实例(实例) => {
            实例.borrow_mut().字典字段.borrow_mut().insert("工厂".to_string(), 工厂值);
        }
        _ => {}
    }
    Ok(已构造)
}

/// 有序字典：保留插入顺序（底层 `字典` 已经是顺序表，这里是同义别名，
/// 额外提供 `移动到末尾`/`移动到开头`）。
pub(crate) fn 建有序字典(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    if let Some(init) = 实参.first() {
        if !matches!(init, 值::空) {
            match init {
                值::字典(来源值) => {
                    for (k, v) in 来源值.borrow().项() {
                        d.插入(k, v);
                    }
                }
                其他 => {
                    return Err(文本错误(format!(
                        "有序字典 的参数必须是字典，得到「{}」",
                        其他.类型名()
                    )))
                }
            }
        }
    }
    Ok(值::新建字典(d))
}
