/// 命名元组实例的 `__新建__`：按字段顺序接收实参并存进实例字典。
use super::*;
pub(crate) fn 命名元组新建(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 第一个实参是类型本身（`__新建__` 的调用约定）。
    let t = 取实参(&实参, 0)?;
    let 其余: Vec<值> = 实参[1..].to_vec();
    let 类 = match &t {
        值::类型(tt) => tt.clone(),
        其他 => {
            return Err(文本错误(format!(
                "命名元组 的类型不对，得到「{}」",
                其他.类型名()
            )))
        }
    };
    let 名称集 = 命名元组字段名(&类);
    if 其余.len() != 名称集.len() {
        return Err(文本错误(format!(
            "{} 需要 {} 个字段，却给了 {} 个",
            类.名称.borrow(),
            名称集.len(),
            其余.len()
        )));
    }
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    for (i, n) in 名称集.iter().enumerate() {
        字段集.insert(n.clone(), 其余[i].clone());
    }
    let _ = 虚拟机;
    Ok(值::新建实例带字典(&类, 字段集))
}

/// 取命名元组的字段名列表。
pub(crate) fn 命名元组字段名(t: &Rc<crate::类型对象::类型对象>) -> Vec<String> {
    match t.在继承链查找("字段名") {
        Some(值::列表(l)) => l
            .borrow()
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .collect(),
        _ => Vec::new(),
    }
}

/// 取命名元组实例的字段值（按字段顺序）。
pub(crate) fn 命名元组值(对象: &值) -> Vec<值> {
    match 对象 {
        值::实例(实例) => {
            let 名称集: Vec<String> = {
                let 类 = 实例.borrow().所属类.clone();
                命名元组字段名(&类)
            };
            let 字段集 = 实例.borrow().字典字段.borrow().clone();
            名称集
                .iter()
                .map(|n| 字段集.get(n).cloned().unwrap_or(值::空))
                .collect()
        }
        值::元组(t) => t.as_ref().clone(),
        _ => Vec::new(),
    }
}

/// 命名元组的 `__获取项__`：整数下标取字段值，文本下标取字段名。
pub(crate) fn 命名元组取项(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 下标 = 取实参(&实参, 1)?;
    let values = 命名元组值(&对象);
    match &下标 {
        值::整数(i) => {
            let n = values.len() as i64;
            let i = if *i < 0 { i + n } else { *i };
            if i < 0 || i as usize >= values.len() {
                return Err(文本错误(format!("命名元组 索引越界：{}", i)));
            }
            Ok(values[i as usize].clone())
        }
        值::文本(s) => {
            // `点["字段名"]` 也允许。
            let 名称集: Vec<String> = match &对象 {
                值::实例(实例) => {
                    let 类 = 实例.borrow().所属类.clone();
                    命名元组字段名(&类)
                }
                _ => Vec::new(),
            };
            let 目标 = s.to_string();
            match 名称集.iter().position(|n| *n == 目标) {
                Some(i) => Ok(values[i].clone()),
                None => Err(文本错误(format!("命名元组 没有字段 “{}”", s))),
            }
        }
        值::切片 { .. } => Ok(值::新建列表(values)),
        其他 => Err(文本错误(format!(
            "命名元组 的索引必须是整数或文本，得到「{}」",
            其他.类型名()
        ))),
    }
}

/// 命名元组的 `__长度__`。
pub(crate) fn 命名元组长度(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    Ok(值::整数(命名元组值(&对象).len() as i64))
}

/// 命名元组的 `__迭代器__`。
pub(crate) fn 命名元组迭代(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    Ok(序列迭代(命名元组值(&对象)))
}

/// 命名元组的 `__表示__`：显示成 `名称(甲=1, 乙=2)`（与 CPython 一致）。
pub(crate) fn 命名元组表示(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let (名称, 名称集) = match &对象 {
        值::实例(实例) => {
            let 类 = 实例.borrow().所属类.clone();
            let 名称值 = 类.名称.borrow().clone();
            (名称值, 命名元组字段名(&类))
        }
        _ => ("命名元组".to_string(), Vec::new()),
    };
    let values = 命名元组值(&对象);
    let mut 片段: Vec<String> = Vec::new();
    for (i, v) in values.iter().enumerate() {
        let 对比值 = 虚拟机.表示(v)?;
        let 标签 = match 名称集.get(i) {
            Some(n) => format!("{}={}", n, 对比值),
            None => 对比值,
        };
        片段.push(标签);
    }
    Ok(文本值(format!("{}({})", 名称, 片段.join(", "))))
}

/// 命名元组的「字段」属性：返回字段名元组。
pub(crate) fn 命名元组字段(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 名称集 = match &对象 {
        值::实例(实例) => {
            let 类 = 实例.borrow().所属类.clone();
            命名元组字段名(&类)
        }
        _ => Vec::new(),
    };
    Ok(值::元组(Rc::new(
        名称集.iter().map(|n| 文本值(n.clone())).collect(),
    )))
}

/// 命名元组的「转字典」：返回字段名字典。
pub(crate) fn 命名元组转字典(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 名称集 = match &对象 {
        值::实例(实例) => {
            let 类 = 实例.borrow().所属类.clone();
            命名元组字段名(&类)
        }
        _ => Vec::new(),
    };
    let values = 命名元组值(&对象);
    let mut d = 字典::新建();
    for (i, n) in 名称集.iter().enumerate() {
        d.插入(文本值(n.clone()), values.get(i).cloned().unwrap_or(值::空));
    }
    Ok(值::新建字典(d))
}

/// 命名元组的「替换」：返回改了指定字段的新实例。
pub(crate) fn 命名元组替换(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 变更集 = 取实参(&实参, 1)?;
    let 名称集 = match &对象 {
        值::实例(实例) => {
            let 类 = 实例.borrow().所属类.clone();
            命名元组字段名(&类)
        }
        _ => Vec::new(),
    };
    let mut values = 命名元组值(&对象);
    let 类 = match &对象 {
        值::实例(实例) => 实例.borrow().所属类.clone(),
        _ => return Err(文本错误("替换 只能用在命名元组上")),
    };
    if let 值::字典(d) = &变更集 {
        for (k, v) in d.borrow().项() {
            let 名称 = k.as_str().unwrap_or("").to_string();
            match 名称集.iter().position(|n| *n == 名称) {
                Some(i) => values[i] = v.clone(),
                None => {
                    return Err(文本错误(format!(
                        "命名元组 {} 没有字段 “{}”",
                        类.名称.borrow(),
                        名称
                    )))
                }
            }
        }
    }
    let _ = 虚拟机;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    for (i, n) in 名称集.iter().enumerate() {
        字段集.insert(n.clone(), values.get(i).cloned().unwrap_or(值::空));
    }
    Ok(值::新建实例带字典(&类, 字段集))
}



/// 真正的双端队列：两端都能进出，元素从哪端进出有区别。
///
/// 用「列表 + 头指针」实现，追加到左端时把元素插到列表头。
pub(crate) fn 建双端队列(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        Some(v) if !matches!(v, 值::空) => 虚拟机.迭代为列表(v)?,
        _ => Vec::new(),
    };
    Ok(值::新建列表(项目))
}
