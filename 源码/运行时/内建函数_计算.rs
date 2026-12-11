//! 内建函数：数值、排序与迭代工具函数。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 绝对值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "abs")?;
    match v {
        值::整数(n) => Ok(值::整数(n.abs())),
        值::浮点(f) => Ok(值::浮点(f.abs())),
        值::复数(re, im) => Ok(值::浮点(re.hypot(*im))),
        值::大整数(b) => Ok(if b.负 { 值::自动整数(b.取负()) } else { 值::大整数(b.clone()) }),
        值::布尔(b) => Ok(值::整数(if *b { 1 } else { 0 })),
        值::实例(_) => {
            let t = 虚机.类型(v);
            match t.查特殊方法("__绝对值__", "__abs__") {
                Some(f) => 虚机.调用值(&f, vec![v.clone()], vec![]),
                None => Err(类型错误("绝对值()：对象不支持")),
            }
        }
        其他 => Err(类型错误(format!("绝对值()：不支持「{}」", 其他.类型名()))),
    }
}

/// 收集 `最大`/`最小` 的比较对象。
pub(crate) fn 收集候选(虚机: &mut 虚拟机, 实参: &[值]) -> Result<Vec<值>, 运行时错误> {
    if 实参.len() == 1 {
        逐项(虚机, &实参[0])
    } else {
        Ok(实参.to_vec())
    }
}

pub(crate) fn 取极值(虚机: &mut 虚拟机, 实参: Vec<值>, want_max: bool, 英文值: &str) -> Result<值, 运行时错误> {
    let 候选集 = 收集候选(虚机, &实参)?;
    // 关键字 `键=`/`key=`（先映射再比较）与 `默认=`/`default=`（空序列时的返回值）。
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    let mut 键值: Option<值> = None;
    let mut 默认值: Option<值> = None;
    for (k, v) in 关键字 {
        match k.as_str() {
            "键" | "key" => 键值 = Some(v),
            "默认" | "default" => 默认值 = Some(v),
            _ => return Err(类型错误(format!("{}() 不支持关键字参数 “{}”", 英文值, k))),
        }
    }
    if 候选集.is_empty() {
        if let Some(d) = 默认值 {
            return Ok(d);
        }
        return Err(运行时错误::新建(
            "ValueError",
            format!("{}()：参数为空", 英文值),
        ));
    }
    let 键函数 = |虚机: &mut 虚拟机, v: &值| -> Result<值, 运行时错误> {
        match &键值 {
            Some(f) => 虚机.调用值(f, vec![v.clone()], vec![]),
            None => Ok(v.clone()),
        }
    };
    let mut 最优值 = 候选集[0].clone();
    let mut 最优值键值 = 键函数(虚机, &最优值)?;
    for c in 候选集.iter().skip(1) {
        let 检查值 = 键函数(虚机, c)?;
        let 操作 = if want_max { 比较运算::大于 } else { 比较运算::小于 };
        if 虚机.比较(操作, &检查值, &最优值键值)?.为真() {
            最优值 = c.clone();
            最优值键值 = 检查值;
        }
    }
    Ok(最优值)
}

pub(crate) fn 最大值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, true, "max")
}

pub(crate) fn 最小值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, false, "min")
}

pub(crate) fn 求和(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚机);
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "sum")?)?;
    let 起点 = 实参
        .get(1)
        .cloned()
        .or_else(|| 关键字.get("起始").cloned())
        .unwrap_or(值::整数(0));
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
    let 关键字 = crate::内建形参::取走(虚机);
    let v = 取实参(&实参, 0, "round")?;
    let 位数实参 = 实参.get(1).cloned().or_else(|| 关键字.get("位数").cloned());
    let 数值维度 = match 位数实参 {
        None | Some(值::空) => None,
        Some(值::整数(n)) => Some(n),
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
    let 关键字 = crate::内建形参::取走(虚机);
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "enumerate")?)?;
    let 起点实参 = 实参.get(1).cloned().or_else(|| 关键字.get("起始").cloned());
    let 起点 = match 起点实参 {
        Some(值::整数(n)) => n,
        _ => 0,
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
