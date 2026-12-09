// ———————————————————————————————————————————————————————————
// 枚举 / 数据类（第 87 轮：恢复后的补回实现）
// ———————————————————————————————————————————————————————————

use super::*;
pub(crate) fn 枚举成员字典(v: &值) -> Result<Rc<RefCell<字典>>, 运行时错误> {
    if let 值::字典(d) = v {
        Ok(d.clone())
    } else {
        Err(文本错误("枚举对象的「成员」必须是字典"))
    }
}

/// `枚举(名字, {"红": 1, …})` → `{"名字": …, "成员": {…}, "红": 1, …}`。
///
/// 把成员平铺到外层字典里，这样 `颜色.红` 这种点号访问能直接命中
/// （字典点号访问是源语言的语言扩展）。
pub(crate) fn 枚举构造(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    let 来源 = 取实参(&实参, 1)?;
    let 项目 = match &来源 {
        值::字典(d) => d.borrow().项(),
        _ => return Err(文本错误("枚举() 的成员必须是字典")),
    };
    let mut d = 字典::新建();
    for (k, v) in 项目 {
        d.插入(k, v);
    }
    d.插入(值::文本(Rc::from("名字")), 值::文本(Rc::from(名称.as_str())));
    d.插入(值::文本(Rc::from("成员")), 来源);
    Ok(值::新建字典(d))
}

pub(crate) fn 枚举名字(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 枚举成员字典(&取实参(&实参, 0)?)?;
    let 内部 = d.borrow().取(&值::文本(Rc::from("成员"))).cloned();
    let 内部 = match 内部 {
        Some(v) => 枚举成员字典(&v)?,
        None => return Err(文本错误("枚举对象缺少「成员」")),
    };
    let 名称集: Vec<值> = 内部.borrow().键();
    Ok(值::新建列表(名称集))
}

pub(crate) fn 枚举值(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 枚举成员字典(&取实参(&实参, 0)?)?;
    let 内部 = d.borrow().取(&值::文本(Rc::from("成员"))).cloned();
    let 内部 = match 内部 {
        Some(v) => 枚举成员字典(&v)?,
        None => return Err(文本错误("枚举对象缺少「成员」")),
    };
    let values: Vec<值> = 内部.borrow().值();
    Ok(值::新建列表(values))
}

pub(crate) fn 建枚举() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("枚举", "Enum", 枚举构造)
        .函数("成员", "names", 枚举名字)
        .函数("值", "values", 枚举值);
    b.完成("枚举")
}

// —— 数据类 ——

pub(crate) fn 字段名列表(t: &Rc<crate::类型对象::类型对象>) -> Vec<String> {
    match t.取成员("__字段__") {
        Some(值::列表(l)) => l
            .borrow()
            .iter()
            .filter_map(|x| if let 值::文本(s) = x { Some(s.to_string()) } else { None })
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn 数据类实例(实参: &[值]) -> Result<Rc<RefCell<crate::值模块::实例>>, 运行时错误> {
    match 取实参(实参, 0)? {
        值::实例(i) => Ok(i),
        其他 => Err(文本错误(format!("需要数据类实例，得到「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 数据类初始化(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 数据类实例(&实参)?;
    let 字段集 = 字段名列表(&实例.borrow().所属类);
    let 类名 = 实例.borrow().所属类.名称.borrow().clone();
    // 与 CPython 的 `@dataclass` 生成的 `__init__` 一致：位置实参与关键字实参
    // 都可以，重复给值、未知字段、缺字段都要报错，而不是静默填空值。
    let mut 值表: HashMap<String, 值> = HashMap::new();
    for (i, 名字) in 字段集.iter().enumerate() {
        if let Some(v) = 实参.get(i + 1) {
            值表.insert(名字.clone(), v.clone());
        }
    }
    if 实参.len() - 1 > 字段集.len() {
        return Err(文本错误(format!(
            "{}: 需要 {} 个字段，给了 {} 个位置实参",
            类名,
            字段集.len(),
            实参.len() - 1
        )));
    }
    for (键, v) in std::mem::take(&mut 虚拟机.线程.待定关键字) {
        if !字段集.contains(&键) {
            return Err(文本错误(format!("{} 没有字段 “{}”", 类名, 键)));
        }
        if 值表.contains_key(&键) {
            return Err(文本错误(format!("{} 的字段 “{}” 被重复赋值", 类名, 键)));
        }
        值表.insert(键, v);
    }
    for 名字 in &字段集 {
        if !值表.contains_key(名字) {
            return Err(文本错误(format!(
                "{} 缺少字段 “{}”（字段：{}）",
                类名,
                名字,
                字段集.join(", ")
            )));
        }
    }
    {
        let 实例 = 实例.borrow_mut();
        let mut 字典 = 实例.字典字段.borrow_mut();
        for (名字, v) in 值表 {
            字典.insert(名字, v);
        }
    }
    Ok(值::空)
}

pub(crate) fn 数据类表示(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 数据类实例(&实参)?;
    let 名称 = 实例.borrow().所属类.名称.borrow().clone();
    let 字段集 = 字段名列表(&实例.borrow().所属类);
    let mut 片段: Vec<String> = Vec::new();
    for f in &字段集 {
        let v = 实例
            .borrow()
            .字典字段
            .borrow()
            .get(f)
            .cloned()
            .unwrap_or(值::空);
        片段.push(format!("{}={}", f, 虚机.表示(&v)?));
    }
    Ok(文本值(format!("{}({})", 名称, 片段.join(", "))))
}

pub(crate) fn 数据类字段(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 数据类实例(&实参)?;
    let 字段集 = 字段名列表(&实例.borrow().所属类);
    let 输出: Vec<值> = 字段集
        .iter()
        .map(|f| 值::文本(Rc::from(f.as_str())))
        .collect();
    Ok(值::新建列表(输出))
}

pub(crate) fn 数据类替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 实例 = 数据类实例(&实参)?;
    let 类 = 实例.borrow().所属类.clone();
    let 字段集 = 字段名列表(&类);
    let mut values: HashMap<String, 值> =
        crate::快速表::还原(实例.borrow().字典字段.borrow().clone());
    let 关键字实参 = std::mem::take(&mut 虚机.线程.待定关键字);
    for (k, v) in 关键字实参 {
        if 字段集.contains(&k) {
            values.insert(k, v);
        } else {
            return Err(文本错误(format!("{} 没有字段 “{}”", 类.名称.borrow(), k)));
        }
    }
    Ok(值::新建实例带字典(&类, values))
}

pub(crate) fn 数据类构造(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    let 字段列表 = match 取实参(&实参, 1)? {
        值::列表(l) => l.borrow().clone(),
        _ => return Err(文本错误("数据类() 的字段必须是列表")),
    };
    let 字段集: Vec<值> = 字段列表
        .iter()
        .map(|x| match x {
            值::文本(s) => Ok(值::文本(s.clone())),
            _ => Err(文本错误("数据类() 的字段名必须是文本")),
        })
        .collect::<Result<_, _>>()?;
    let mut d: HashMap<String, 值> = HashMap::new();
    d.insert("__字段__".to_string(), 值::新建列表(字段集));
    d.insert(
        "__初始化__".to_string(),
        值::内建(内建函数对象::新建("初始化", "init", 数据类初始化, "")),
    );
    d.insert(
        "__表示__".to_string(),
        值::内建(内建函数对象::新建("表示", "repr", 数据类表示, "")),
    );
    d.insert(
        "字段".to_string(),
        值::内建(内建函数对象::新建("字段", "fields", 数据类字段, "")),
    );
    d.insert(
        "替换".to_string(),
        值::内建(内建函数对象::新建("替换", "replace", 数据类替换, "")),
    );
    let t = crate::类型对象::新建类型(
        &名称,
        &[虚机.解释器.内建类型表.对象类型.clone()],
        d,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    Ok(值::类型(t))
}

pub(crate) fn 建数据类() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("数据类", "dataclass", 数据类构造)
        .函数("字段", "fields", 数据类字段)
        .函数("替换", "replace", 数据类替换);
    b.完成("数据类")
}
