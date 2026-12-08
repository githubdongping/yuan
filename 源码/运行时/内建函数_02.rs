use super::*;

pub(crate) fn 求和(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "sum")?)?;
    let 起点 = 实参.get(1).cloned().unwrap_or(值::整数(0));
    // 整数相加保持精确整数（CPython 3.12+ 对整数仍是精确累加）。
    let 全部整数 = matches!(起点, 值::整数(_)) && 项目.iter().all(|v| matches!(v, 值::整数(_)));
    if 全部整数 {
        let mut 累加器: i128 = match 起点 {
            值::整数(n) => n as i128,
            _ => 0,
        };
        for 迭代项 in &项目 {
            if let 值::整数(n) = 迭代项 {
                累加器 += *n as i128;
            }
        }
        if let Ok(v) = i64::try_from(累加器) {
            return Ok(值::整数(v));
        }
    }
    // 浮点情形用 Neumaier 补偿求和，匹配 CPython 3.12+ 的 `sum([0.1, 0.2, 0.3]) == 0.6`。
    let 全部数值 = matches!(起点, 值::整数(_) | 值::浮点(_))
        && 项目.iter().all(|v| matches!(v, 值::整数(_) | 值::浮点(_)));
    if 全部数值 {
        let 任意值浮点 = matches!(起点, 值::浮点(_)) || 项目.iter().any(|v| matches!(v, 值::浮点(_)));
        let mut s = match 起点 {
            值::整数(n) => n as f64,
            值::浮点(f) => f,
            _ => 0.0,
        };
        let mut c = 0.0f64;
        for 迭代项 in &项目 {
            let x = match 迭代项.取数值() {
                Some(n) => n.取浮点(),
                None => 0.0,
            };
            let t = s + x;
            if s.abs() >= x.abs() {
                c += (s - t) + x;
            } else {
                c += (x - t) + s;
            }
            s = t;
        }
        let 合计 = s + c;
        if !任意值浮点 {
            let r = 合计.round();
            if (合计 - r).abs() <= 1e-9 * 合计.abs().max(1.0) {
                return Ok(值::浮点(r));
            }
        }
        return Ok(值::浮点(合计));
    }
    let mut 累加器 = 起点;
    for 迭代项 in &项目 {
        累加器 = 虚机.二元运算(crate::语法树::二元运算::加, &累加器, 迭代项)?;
    }
    Ok(累加器)
}

pub(crate) fn 排序(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "sorted")?)?;
    let mut 反转值 = if 实参.len() > 2 {
        虚机.为真(&实参[2])?
    } else {
        false
    };
    // 第二参数是「键函数」，第三参数是「是否倒序」；也接受关键字 `键=`/`key=`、`逆序=`/`reverse=`。
    let mut 键值 = 实参.get(1).cloned().filter(|v| !matches!(v, 值::空));
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    for (k, v) in 关键字 {
        match k.as_str() {
            "键" | "key" => 键值 = Some(v),
            "逆序" | "reverse" => 反转值 = 虚机.为真(&v)?,
            _ => return Err(类型错误(format!("排序() 不支持关键字参数 “{}”", k))),
        }
    }
    let mut 带键值: Vec<(值, 值)> = Vec::with_capacity(项目.len());
    for 迭代项 in 项目 {
        let k = match &键值 {
            Some(f) => 虚机.调用值(f, vec![迭代项.clone()], vec![])?,
            None => 迭代项.clone(),
        };
        带键值.push((k, 迭代项));
    }
    let n = 带键值.len();
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            // 逆序时比较方向反过来，但相等键不交换——保持稳定（与 CPython 的 reverse=True 一致）。
            let 交换值 = if 反转值 {
                虚机
                    .比较(比较运算::小于, &带键值[j - 1].0, &带键值[j].0)?
                    .为真()
            } else {
                虚机
                    .比较(比较运算::小于, &带键值[j].0, &带键值[j - 1].0)?
                    .为真()
            };
            if !交换值 {
                break;
            }
            带键值.swap(j, j - 1);
            j -= 1;
        }
    }
    Ok(值::新建列表(带键值.into_iter().map(|(_, v)| v).collect()))
}

pub(crate) fn 全部为真(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    for 迭代项 in 逐项(虚机, 取实参(&实参, 0, "all")?)? {
        if !虚机.为真(&迭代项)? {
            return Ok(值::布尔(false));
        }
    }
    Ok(值::布尔(true))
}

pub(crate) fn 任一为真(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    for 迭代项 in 逐项(虚机, 取实参(&实参, 0, "any")?)? {
        if 虚机.为真(&迭代项)? {
            return Ok(值::布尔(true));
        }
    }
    Ok(值::布尔(false))
}

pub(crate) fn 舍入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "round")?;
    let 数值维度 = match 实参.get(1) {
        None | Some(值::空) => None,
        Some(值::整数(n)) => Some(*n),
        Some(其他) => {
            return Err(类型错误(format!(
                "舍入() 的位数必须是整数，收到「{}」",
                其他.类型名()
            )))
        }
    };
    let _ = 虚机;
    match v {
        值::整数(n) => match 数值维度 {
            None => Ok(值::整数(*n)),
            Some(d) if d >= 0 => Ok(值::整数(*n)),
            Some(d) => {
                let m = 10i64.checked_pow((-d).min(18) as u32);
                match m {
                    Some(m) => {
                        let q = (*n as f64) / (m as f64);
                        Ok(值::整数(q.round_ties_even() as i64 * m))
                    }
                    None => Ok(值::整数(0)),
                }
            }
        },
        值::浮点(f) => Ok(match 数值维度 {
            None => 值::整数(f.round_ties_even() as i64),
            Some(d) if d >= 0 => {
                let p = d.min(17) as usize;
                let s = format!("{:.*}", p, f);
                match s.parse::<f64>() {
                    Ok(x) => 值::浮点(x),
                    Err(_) => 值::浮点(*f),
                }
            }
            Some(d) => {
                let m = 10f64.powi((-d).min(308) as i32);
                // CPython：浮点只要给了位数（哪怕负数）结果仍是浮点。
                值::浮点((f / m).round_ties_even() * m)
            }
        }),
        其他 => Err(类型错误(format!("舍入()：不支持「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 哈希值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    use std::hash::{Hash, Hasher};
    let v = 取实参(&实参, 0, "hash")?;
    // 自定义对象的哈希走 `__哈希__` 槽；其余按值本身。
    if let 值::实例(i) = v {
        let t = i.borrow().所属类.clone();
        if let Some(f) = t.查特殊方法("__哈希__", "__hash__") {
            let r = 虚机.调用值(&f, vec![v.clone()], vec![])?;
            return match r {
                值::整数(n) => Ok(值::整数(n)),
                值::布尔(b) => Ok(值::整数(b as i64)),
                值::浮点(x) => Ok(值::整数(x as i64)),
                其他 => Err(运行时错误::新建(
                    "TypeError",
                    format!(
                        "__哈希__ 必须返回整数，却返回了 {}",
                        其他.类型名()
                    ),
                )),
            };
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    Ok(值::整数(h.finish() as i64))
}

pub(crate) fn 枚举(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "enumerate")?)?;
    let 起点 = if 实参.len() > 1 {
        match &实参[1] {
            值::整数(n) => *n,
            _ => 0,
        }
    } else {
        0
    };
    let mut 输出: Vec<值> = Vec::with_capacity(项目.len());
    for (i, 迭代项) in 项目.into_iter().enumerate() {
        输出.push(值::元组(Rc::new(vec![值::整数(起点 + i as i64), 迭代项])));
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 压缩(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 序列集: Vec<Vec<值>> = Vec::with_capacity(实参.len());
    for a in &实参 {
        序列集.push(逐项(虚机, a)?);
    }
    let n = 序列集.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut 输出: Vec<值> = Vec::with_capacity(n);
    for i in 0..n {
        let mut 行项: Vec<值> = Vec::with_capacity(序列集.len());
        for s in &序列集 {
            行项.push(s[i].clone());
        }
        输出.push(值::元组(Rc::new(行项)));
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 映射(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0, "map")?.clone();
    let mut 序列集: Vec<Vec<值>> = Vec::with_capacity(实参.len() - 1);
    for a in &实参[1..] {
        序列集.push(逐项(虚机, a)?);
    }
    let n = 序列集.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut 输出: Vec<值> = Vec::with_capacity(n);
    for i in 0..n {
        let 行项: Vec<值> = 序列集.iter().map(|s| s[i].clone()).collect();
        输出.push(虚机.调用值(&f, 行项, vec![])?);
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 过滤(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0, "filter")?.clone();
    let 项目 = 逐项(虚机, 取实参(&实参, 1, "filter")?)?;
    let mut 输出: Vec<值> = Vec::new();
    for 迭代项 in 项目 {
        let 保留值 = match f {
            值::空 => 虚机.为真(&迭代项)?,
            _ => {
                let r = 虚机.调用值(&f, vec![迭代项.clone()], vec![])?;
                虚机.为真(&r)?
            }
        };
        if 保留值 {
            输出.push(迭代项);
        }
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 格式化(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参
        .first()
        .cloned()
        .ok_or_else(|| 类型错误("格式() 需要至少一个参数"))?;
    let 说明 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        None => String::new(),
        Some(其他) => {
            return Err(类型错误(format!(
                "格式() 的格式说明符必须是文本，得到「{}」",
                其他.类型名()
            )))
        }
    };
    let 输出 = crate::内建类型::应用格式说明(虚机, &v, &说明)?;
    Ok(值::文本(Rc::from(输出)))
}

pub(crate) fn 商余(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() != 2 {
        return Err(类型错误("商余() 需要两个参数"));
    }
    let a = 虚机.二元运算(crate::语法树::二元运算::整除, &实参[0], &实参[1])?;
    let b = 虚机.二元运算(crate::语法树::二元运算::取模, &实参[0], &实参[1])?;
    Ok(值::元组(Rc::new(vec![a, b])))
}

pub(crate) fn 模幂(mut 基准: i128, mut exp: i128, m: i128) -> i128 {
    let mut 结果值: i128 = 1 % m;
    基准 %= m;
    while exp > 0 {
        if exp & 1 == 1 {
            结果值 = (结果值 * 基准) % m;
        }
        基准 = (基准 * 基准) % m;
        exp >>= 1;
    }
    结果值
}

pub(crate) fn 幂(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() < 2 || 实参.len() > 3 {
        return Err(类型错误("幂() 需要 2 或 3 个参数"));
    }
    if 实参.len() == 2 {
        return 虚机.二元运算(crate::语法树::二元运算::幂, &实参[0], &实参[1]);
    }
    let 到序号 = |v: &值| -> Result<i128, 运行时错误> {
        match v {
            值::整数(i) => Ok(*i as i128),
            _ => Err(类型错误("幂() 的三参数形式只支持整数")),
        }
    };
    let 基准 = 到序号(&实参[0])?;
    let exp = 到序号(&实参[1])?;
    let m = 到序号(&实参[2])?;
    if m == 0 {
        return Err(运行时错误::新建("ValueError", "幂() 的模不能为零".to_string()));
    }
    let r = 模幂(基准, exp, m);
    Ok(值::整数(r as i64))
}

pub(crate) fn 变量(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.first() {
        None => 局部变量(虚机, 实参),
        Some(值::字典(d)) => Ok(值::字典(d.clone())),
        Some(值::实例(实例)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = 实例
                .borrow()
                .字典字段
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(值::类型(t)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = t.成员快照();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(其他) => Err(类型错误(format!(
            "变量() 不支持「{}」",
            其他.类型名()
        ))),
    }
}

/// 对象的标识：能拿到 `Rc` 指针的就用指针地址，其余用内容哈希。
pub(crate) fn 标识值(v: &值) -> i64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let 细值 = |p: *const u8| p as usize as i64;
    match v {
        值::大整数(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::内存视图(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::部分(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::文本(r) => 细值(r.as_ptr()),
        值::字节串(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字节数组(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::列表(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::元组(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字典(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字典视图(r, _) => 细值(Rc::as_ptr(r) as *const u8),
        值::集合(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::冻结集合(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::实例(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::类型(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::函数(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::内建(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::绑定方法(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::模块(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::迭代器(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::生成器(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::未来(r) => 细值(Rc::as_ptr(r) as *const u8),
        _ => {
            let mut h = DefaultHasher::new();
            v.hash(&mut h);
            h.finish() as i64
        }
    }
}

pub(crate) fn 标识(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参
        .first()
        .ok_or_else(|| 类型错误("标识() 需要一个参数"))?;
    Ok(值::整数(标识值(v)))
}

pub(crate) fn 切片(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选项 = |v: Option<&值>| -> Option<Box<值>> {
        match v {
            None | Some(值::空) => None,
            Some(v) => Some(Box::new(v.clone())),
        }
    };
    if 实参.len() > 3 {
        return Err(类型错误("切片() 最多三个参数"));
    }
    Ok(值::切片 {
        下界: 选项(实参.first()),
        上界: 选项(实参.get(1)),
        step: 选项(实参.get(2)),
    })
}

pub(crate) fn 全局变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = 虚机
        .解释器
        .全局变量表
        .borrow()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

pub(crate) fn 局部变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = match 虚机.线程.帧列表.last() {
        Some(f) if f.代码.名称 != "<模块>" => f
            .代码
            .变量名表
            .iter()
            .cloned()
            .zip(f.局部.iter().cloned())
            .collect(),
        _ => 虚机
            .解释器
            .全局变量表
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

pub(crate) fn 收集类名(类: &Rc<crate::类型对象::类型对象>, 输出: &mut Vec<String>) {
    for t in 类.方法解析顺序.borrow().iter() {
        输出.extend(t.成员快照().into_iter().map(|(k, _)| k));
    }
}

pub(crate) fn 目录项(对象: &值) -> Vec<String> {
    match 对象 {
        值::实例(实例) => {
            let (类, keys) = {
                let i = 实例.borrow();
                let keys: Vec<String> = i.字典字段.borrow().keys().cloned().collect();
                (i.所属类.clone(), keys)
            };
            let mut 输出 = keys;
            收集类名(&类, &mut 输出);
            输出
        }
        值::类型(t) => {
            let mut 输出 = Vec::new();
            收集类名(t, &mut 输出);
            输出
        }
        值::模块(m) => m.borrow().字典字段.borrow().keys().cloned().collect(),
        值::字典(d) => d
            .borrow()
            .键()
            .into_iter()
            .map(|k| match k {
                值::文本(s) => s.to_string(),
                其他 => format!("{:?}", 其他),
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn 目录(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 名称集: Vec<String> = match 实参.first() {
        None => {
            let mut 输出: Vec<String> = Vec::new();
            if let Some(f) = 虚机.线程.帧列表.last() {
                输出.extend(f.代码.变量名表.iter().cloned());
            }
            输出.extend(虚机.解释器.全局变量表.borrow().keys().cloned());
            输出
        }
        Some(v) => {
            let mut 输出 = 目录项(v);
            let t = 虚机.类型(v);
            收集类名(&t, &mut 输出);
            输出
        }
    };
    名称集.sort();
    名称集.dedup();
    let 项目: Vec<值> = 名称集.into_iter().map(|n| 值::文本(Rc::from(n))).collect();
    Ok(值::新建列表(项目))
}

pub(crate) fn 注解(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    // CPython：模块级 `__annotations__` 是字典；这里返回注解表的快照。
    let mut d = 字典::新建();
    for (k, v) in 虚机.解释器.注解表.条目.iter() {
        if let 值::文本(名) = k {
            d.插入(值::文本(Rc::from(名.as_ref())), v.clone());
        }
    }
    Ok(值::新建字典(d))
}

/// 内部用：`注解记录(注解, 名称)`，编译器在 `x: T` 后发一条。
pub(crate) fn 注解记录(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        _ => return Err(类型错误("__记录注解__ 的名字必须是文本")),
    };
    let 注解值 = 实参
        .get(1)
        .cloned()
        .ok_or_else(|| 类型错误("__记录注解__ 需要两个参数"))?;
    虚机
        .解释器
        .注解表
        .插入(值::文本(Rc::from(名称.as_str())), 注解值);
    Ok(值::空)
}

pub(crate) fn 属性列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        // CPython 的 `dir()`：不传参数时返回当前作用域里的名字。
        let mut 名单: Vec<String> = Vec::new();
        if let Some(帧) = 虚机.线程.帧列表.last() {
            for 名 in 帧.代码.变量名表.iter() {
                名单.push(名.clone());
            }
            for (名, _) in 帧.全局变量表.borrow().iter() {
                名单.push(名.clone());
            }
        }
        名单.sort();
        名单.dedup();
        let 项目: Vec<值> = 名单
            .iter()
            .map(|名| 值::文本(Rc::from(名.as_str())))
            .collect();
        return Ok(值::新建列表(项目));
    }
    目录(虚机, 实参)
}

pub(crate) fn 反转(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 项目 = 逐项(虚机, 取实参(&实参, 0, "reversed")?)?;
    项目.reverse();
    Ok(值::新建列表(项目))
}

pub(crate) fn 迭代器(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    虚机.取迭代器(取实参(&实参, 0, "迭代器")?)
}

pub(crate) fn 下一项(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 迭代项 = 取实参(&实参, 0, "next")?;
    let step = match 迭代项 {
        值::生成器(g) => 虚机.恢复生成器(&g.clone())?,
        _ => 虚机.迭代下一项(迭代项)?,
    };
    match step {
        Some(v) => Ok(v),
        None => match 实参.get(1) {
            Some(d) => Ok(d.clone()),
            None => Err(运行时错误::新建("StopIteration", "迭代结束")),
        },
    }
}

pub(crate) fn 表示(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(虚机.表示(取实参(&实参, 0, "repr")?)?))
}

pub(crate) fn 取属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "getattr")?;
    let 名称 = match 取实参(&实参, 1, "getattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("获取属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    match 虚机.取属性(对象, &名称) {
        Ok(v) => Ok(v),
        Err(e) => {
            if 实参.len() >= 3 {
                Ok(实参[2].clone())
            } else {
                Err(e)
            }
        }
    }
}

pub(crate) fn 设属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "setattr")?;
    let 名称 = match 取实参(&实参, 1, "setattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("设置属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    let 值 = 取实参(&实参, 2, "setattr")?.clone();
    虚机.设属性(对象, &名称, 值)?;
    Ok(值::空)
}

pub(crate) fn 有属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "hasattr")?;
    let 名称 = match 取实参(&实参, 1, "hasattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("有属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    Ok(值::布尔(虚机.取属性(对象, &名称).is_ok()))
}

pub(crate) fn 删属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "delattr")?.clone();
    let 名称 = match 取实参(&实参, 1, "delattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("删除属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    虚机.删属性(&对象, &名称)?;
    Ok(值::空)
}

pub(crate) fn 可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "callable")?.clone();
    let 结果 = match &对象 {
        值::函数(_) | 值::内建(_) | 值::扩展函数(_) | 值::绑定方法(_) | 值::类型(_) => true,
        值::实例(_) => 虚机.取属性(&对象, "__调用__").is_ok(),
        _ => false,
    };
    Ok(值::布尔(结果))
}

pub(crate) fn 码位(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let 文本 = match 取实参(&实参, 0, "ord")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("码位() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let mut 字符 = 文本.chars();
    match (字符.next(), 字符.next()) {
        (Some(c), None) => Ok(值::整数(c as i64)),
        _ => Err(类型错误(format!("码位() 需要一个字符，而不是 {} 个", 文本.chars().count()))),
    }
}

pub(crate) fn 编译动态源码(来源: &str, 文件名: &str) -> Result<Rc<crate::字节码::代码对象>, 运行时错误> {
    let 语法树2 = crate::解析器::解析_源码(来源, 文件名)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))?;
    let 表 = crate::符号表::构建(&语法树2);
    crate::编译器::编译器对象::新建(表, 文件名)
        .编译源码(&语法树2)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))
}

/// 与 CPython 的 `exec`/`eval` 对齐：把当前帧的局部变量叠进一份临时全局表，
/// 让动态编译的代码能看到调用者的局部名字（赋值不回写）。
fn 合并调用者命名空间(虚机: &虚拟机) -> std::collections::HashMap<String, 值> {
    let mut 表 = 虚机.解释器.全局变量表.borrow().clone();
    if let Some(帧) = 虚机.线程.帧列表.last() {
        for (i, 名) in 帧.代码.变量名表.iter().enumerate() {
            if let Some(v) = 帧.局部.get(i) {
                if !matches!(v, 值::未绑定) {
                    表.insert(名.clone(), v.clone());
                }
            }
        }
    }
    表
}

pub(crate) fn 执行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "exec")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("执行() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<执行>")?;
    if 虚机.线程.帧列表.len() <= 1 {
        // 模块级：等价于在当前全局命名空间里执行，赋值写回。
        虚机.运行代码(代码值)?;
    } else {
        let 临时表 = std::rc::Rc::new(std::cell::RefCell::new(合并调用者命名空间(虚机)));
        let 原表 = std::mem::replace(&mut 虚机.解释器.全局变量表, 临时表);
        let 结果 = 虚机.运行代码(代码值);
        虚机.解释器.全局变量表 = 原表;
        结果?;
    }
    Ok(值::空)
}

pub(crate) fn 求值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "eval")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("求值() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<求值>")?;
    if 虚机.线程.帧列表.len() <= 1 {
        虚机.运行交互代码(代码值)
    } else {
        let 临时表 = std::rc::Rc::new(std::cell::RefCell::new(合并调用者命名空间(虚机)));
        let 原表 = std::mem::replace(&mut 虚机.解释器.全局变量表, 临时表);
        let 结果 = 虚机.运行交互代码(代码值);
        虚机.解释器.全局变量表 = 原表;
        结果
    }
}

pub(crate) fn 转进制(mut n: u64, 基准: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let 数字集 = b"0123456789abcdef";
    let mut 缓冲: Vec<u8> = Vec::new();
    while n > 0 {
        缓冲.push(数字集[(n % 基准 as u64) as usize]);
        n /= 基准 as u64;
    }
    缓冲.reverse();
    String::from_utf8(缓冲).unwrap_or_default()
}

pub(crate) fn 整数进制文本(虚机: &mut 虚拟机, 实参: Vec<值>, 前缀: &str, 进制: u32, radix_base: &str) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, radix_base)? {
        值::整数(n) => *n,
        值::布尔(b) => *b as i64,
        其他 => return Err(类型错误(format!("{}()：不支持「{}」", radix_base, 其他.类型名()))),
    };
    let 负向值 = n < 0;
    let abs = if 负向值 { (n as i128).unsigned_abs() as u64 } else { n as u64 };
    let 文本2 = format!("{}{}{}", if 负向值 { "-" } else { "" }, 前缀, 转进制(abs, 进制));
    Ok(值::文本(Rc::from(文本2)))
}

pub(crate) fn 取十六进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0x", 16, "hex")
}

pub(crate) fn 取八进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0o", 8, "oct")
}

pub(crate) fn 取二进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0b", 2, "bin")
}

pub(crate) fn 字符转码点(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    match 取实参(&实参, 0, "ord")? {
        值::文本(s) => {
            let mut 迭代项 = s.chars();
            match (迭代项.next(), 迭代项.next()) {
                (Some(c), None) => Ok(值::整数(c as i64)),
                _ => Err(类型错误("序号()：参数必须是单个字符")),
            }
        }
        其他 => Err(类型错误(format!("序号()：不支持「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 码点转字符(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, "chr")? {
        值::整数(n) => *n,
        其他 => return Err(类型错误(format!("字符()：不支持「{}」", 其他.类型名()))),
    };
    match char::from_u32(n as u32) {
        Some(c) => Ok(文本值(c.to_string())),
        None => Err(运行时错误::新建(
            "ValueError",
            format!("字符()：{} 不是合法的字符编码", n),
        )),
    }
}
