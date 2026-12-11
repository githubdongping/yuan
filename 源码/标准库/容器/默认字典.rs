
/// 取出「默认字典」这个类型本身。
use super::*;
pub(crate) fn 默认字典类型值(虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 默认字典类型(虚拟机)?;
    Ok(值::类型(t))
}

/// 造（并缓存）「默认字典」这个类型。
///
/// 类型造一次就复用，这样 `类型(d) == 默认字典` 才为真；
/// 不同工厂靠实例里的「工厂」字段区分。
pub(crate) fn 默认字典类型(虚拟机: &mut 虚拟机) -> Result<Rc<crate::类型对象::类型对象>, 运行时错误> {
    let 已缓存 = 默认字典类型缓存.with(|c| c.borrow().clone());
    if let Some(t) = 已缓存 {
        return Ok(t);
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    d.insert(
        "__缺失__".to_string(),
        值::内建(内建函数对象::新建("缺失", "missing", 默认字典缺失, "")),
    );
    d.insert(
        "__获取项__".to_string(),
        值::内建(内建函数对象::新建("获取项", "getitem", 默认字典取项, "")),
    );
    d.insert(
        "__设置项__".to_string(),
        值::内建(内建函数对象::新建("设置项", "setitem", 默认字典设项, "")),
    );
    d.insert(
        "__删除项__".to_string(),
        值::内建(内建函数对象::新建("删除项", "delitem", 默认字典删项, "")),
    );
    d.insert(
        "__包含__".to_string(),
        值::内建(内建函数对象::新建("包含", "contains", 默认字典包含, "")),
    );
    d.insert(
        "__长度__".to_string(),
        值::内建(内建函数对象::新建("长度", "len", 默认字典长度, "")),
    );
    d.insert(
        "__迭代器__".to_string(),
        值::内建(内建函数对象::新建("迭代器", "迭代器", 默认字典迭代, "")),
    );
    d.insert(
        "__表示__".to_string(),
        值::内建(内建函数对象::新建("表示", "repr", 默认字典表示, "")),
    );
    let t = crate::类型对象::新建类型(
        "默认字典",
        &[虚拟机.解释器.内建类型表.对象类型.clone()],
        d,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    默认字典类型缓存.with(|c| {
        *c.borrow_mut() = Some(t.clone());
    });
    Ok(t)
}

pub(crate) fn 默认字典_实例(实参: &[值]) -> Result<Rc<RefCell<crate::值模块::实例>>, 运行时错误> {
    match 取实参(实参, 0)? {
        值::实例(i) => Ok(i),
        其他 => Err(文本错误(format!("需要默认字典实例，得到「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 默认字典_键(实参: &[值]) -> Result<String, 运行时错误> {
    match 取实参(实参, 1)? {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(文本错误(format!("默认字典的键必须是文本，得到「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 默认字典_工厂(虚拟机: &mut 虚拟机, 实例: &Rc<RefCell<crate::值模块::实例>>, 键值: &str) -> Result<值, 运行时错误> {
    let 工厂值 = 实例.borrow().字典字段.borrow().get("工厂").cloned();
    let 工厂值 = match 工厂值 {
        Some(f) => f,
        None => return Err(文本错误("默认字典 缺少「工厂」")),
    };
    let 已构造 = 虚拟机.调用值(&工厂值, vec![], vec![])?;
    实例.borrow_mut()
        .字典字段
        .borrow_mut()
        .insert(键值.to_string(), 已构造.clone());
    默认字典_标记(实例, 键值);
    Ok(已构造)
}

pub(crate) fn 默认字典_顺序(实例: &Rc<RefCell<crate::值模块::实例>>) -> Vec<String> {
    let d = 实例.borrow();
    let 字典 = d.字典字段.borrow();
    match 字典.get("键序") {
        Some(值::列表(项目)) => 项目
            .borrow()
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn 默认字典_标记(实例: &Rc<RefCell<crate::值模块::实例>>, 键值: &str) {
    let mut 顺序值 = 默认字典_顺序(实例);
    if !顺序值.iter().any(|k| k == 键值) {
        顺序值.push(键值.to_string());
    }
    let 值集: Vec<值> = 顺序值
        .iter()
        .map(|k| 值::文本(Rc::from(k.clone())))
        .collect();
    实例.borrow_mut()
        .字典字段
        .borrow_mut()
        .insert("键序".to_string(), 值::新建列表(值集));
}

pub(crate) fn 默认字典取项(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 键值 = 默认字典_键(&实参)?;
    if let Some(v) = 实例.borrow().字典字段.borrow().get(&键值).cloned() {
        return Ok(v);
    }
    默认字典_工厂(虚拟机, &实例, &键值)
}

pub(crate) fn 默认字典设项(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 键值 = 默认字典_键(&实参)?;
    let 值 = 取实参(&实参, 2)?;
    实例.borrow_mut()
        .字典字段
        .borrow_mut()
        .insert(键值.clone(), 值);
    默认字典_标记(&实例, &键值);
    Ok(值::空)
}

pub(crate) fn 默认字典删项(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 键值 = 默认字典_键(&实参)?;
    实例.borrow_mut().字典字段.borrow_mut().remove(&键值);
    let 顺序值 = 默认字典_顺序(&实例);
    let 值集: Vec<值> = 顺序值
        .iter()
        .filter(|k| **k != 键值)
        .map(|k| 值::文本(Rc::from(k.clone())))
        .collect();
    实例.borrow_mut()
        .字典字段
        .borrow_mut()
        .insert("键序".to_string(), 值::新建列表(值集));
    Ok(值::空)
}

pub(crate) fn 默认字典包含(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 键值 = 默认字典_键(&实参)?;
    let 已有值 = 实例.borrow().字典字段.borrow().contains_key(&键值);
    Ok(值::布尔(已有值))
}

pub(crate) fn 默认字典长度(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    Ok(值::整数(默认字典_顺序(&实例).len() as i64))
}

pub(crate) fn 默认字典迭代(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 输出: Vec<值> = 默认字典_顺序(&实例)
        .iter()
        .map(|k| 值::文本(Rc::from(k.clone())))
        .collect();
    Ok(序列迭代(输出))
}

pub(crate) fn 默认字典表示(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 默认字典_实例(&实参)?;
    let 工厂值 = 实例.borrow().字典字段.borrow().get("工厂").cloned();
    let 文件名2 = match 工厂值 {
        Some(值::内建(f)) => f.名称.clone(),
        Some(其他) => 虚拟机.表示(&其他)?,
        None => "空".to_string(),
    };
    let 顺序值 = 默认字典_顺序(&实例);
    let entries: Vec<(String, 值)> = {
        let d = 实例.borrow();
        let 字典 = d.字典字段.borrow();
        顺序值
            .iter()
            .filter_map(|k| 字典.get(k).map(|v| (k.clone(), v.clone())))
            .collect()
    };
    let mut 片段: Vec<String> = Vec::new();
    for (k, v) in entries {
        片段.push(format!(
            "\"{}\": {}",
            k,
            虚拟机.表示(&v)?
        ));
    }
    Ok(文本值(format!("默认字典({}, {{{}}})", 文件名2, 片段.join(", "))))
}

pub(crate) fn 建默认字典(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 工厂值 = 取实参(&实参, 0)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("工厂".to_string(), 工厂值);
    字段集.insert("键序".to_string(), 值::新建列表(Vec::new()));
    let t = 默认字典类型(虚拟机)?;
    Ok(值::新建实例带字典(&t, 字段集))
}
