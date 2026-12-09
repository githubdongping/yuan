use super::*;
pub(crate) fn 日期_差(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 1)? - 数值实参(&实参, 0)?))
}

pub(crate) fn 日期_加天(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)? + 数值实参(&实参, 1)? * 86_400.0))
}

pub(crate) fn 日期_加秒(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)? + 数值实参(&实参, 1)?))
}

pub(crate) fn 日期_是否闰年(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 数值实参(&实参, 0)? as i64;
    Ok(值::布尔((y % 4 == 0 && y % 100 != 0) || y % 400 == 0))
}

pub(crate) fn 日期_现在(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(当前秒数()))
}

pub(crate) fn 日期_今天(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 当前秒数().floor() as i64;
    Ok(浮点值((秒集.div_euclid(86_400) * 86_400) as f64))
}

pub(crate) fn 数据类_字段(秒集: f64) -> (i64, u32, u32, u32, u32, u32, i64) {
    let 合计 = 秒集.floor() as i64;
    let 天数 = 合计.div_euclid(86_400);
    let 余数 = 合计.rem_euclid(86_400);
    let (y, m, d) = 天数转日期(天数);
    (
        y,
        m,
        d,
        (余数 / 3600) as u32,
        ((余数 % 3600) / 60) as u32,
        (余数 % 60) as u32,
        天数,
    )
}

pub(crate) fn 日期_构造(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 数值实参(&实参, 0)? as i64;
    let 月值 = 数值实参(&实参, 1)? as u32;
    let d = 数值实参(&实参, 2)? as u32;
    let h = if 实参.len() > 3 { 数值实参(&实参, 3)? as i64 } else { 0 };
    let 成员索引 = if 实参.len() > 4 { 数值实参(&实参, 4)? as i64 } else { 0 };
    let 集合值 = if 实参.len() > 5 { 数值实参(&实参, 5)? as i64 } else { 0 };
    if !(1..=12).contains(&月值) {
        return Err(运行时错误::新建("ValueError", "月份必须在 1..12 之间"));
    }
    if !(1..=31).contains(&d) {
        return Err(运行时错误::新建("ValueError", "日必须在 1..31 之间"));
    }
    let 天数 = 日期转天数(y, 月值, d);
    Ok(浮点值((天数 * 86_400 + h * 3600 + 成员索引 * 60 + 集合值) as f64))
}

pub(crate) fn 日期_格式化(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    Ok(文本值(格式化纪元(秒集, &fmt)))
}

pub(crate) fn 日期_解析(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "日期.解析 需要一个文本参数")),
    };
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    let 字: Vec<char> = 文本错误.chars().collect();
    let 格式: Vec<char> = fmt.chars().collect();
    let (mut y, mut 月值, mut d, mut h, mut 成员索引, mut 集合值) = (1970i64, 1u32, 1u32, 0i64, 0i64, 0i64);
    let mut 位置 = 0usize;
    let mut i = 0usize;
    while i < 格式.len() {
        let c = 格式[i];
        if c == '%' {
            i += 1;
            if i >= 格式.len() {
                return Err(运行时错误::新建("ValueError", "日期.解析 的格式串不完整"));
            }
            let 说明 = 格式[i];
            let 宽 = if 说明 == 'Y' { 4 } else { 2 };
            let 起 = 位置;
            while 位置 < 字.len() && 位置 - 起 < 宽 && 字[位置].is_ascii_digit() {
                位置 += 1;
            }
            if 位置 == 起 {
                return Err(运行时错误::新建("ValueError", "日期.解析：文本与格式不匹配"));
            }
            let 数: i64 = 字[起..位置].iter().collect::<String>().parse().unwrap_or(0);
            match 说明 {
                'Y' => y = 数,
                'm' => 月值 = 数 as u32,
                'd' => d = 数 as u32,
                'H' => h = 数,
                'M' => 成员索引 = 数,
                'S' => 集合值 = 数,
                _ => return Err(运行时错误::新建("ValueError", "日期.解析 不支持的格式说明")),
            }
            i += 1;
            continue;
        }
        if 位置 < 字.len() && 字[位置] == c {
            位置 += 1;
        } else if c.is_whitespace() {
            while 位置 < 字.len() && 字[位置].is_whitespace() {
                位置 += 1;
            }
        } else {
            return Err(运行时错误::新建("ValueError", "日期.解析：文本与格式不匹配"));
        }
        i += 1;
    }
    let 天数 = 日期转天数(y, 月值, d);
    Ok(浮点值((天数 * 86_400 + h * 3600 + 成员索引 * 60 + 集合值) as f64))
}

pub(crate) fn 日期_年(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).0))
}

pub(crate) fn 日期_月(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).1 as i64))
}

pub(crate) fn 日期_日(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).2 as i64))
}

pub(crate) fn 日期_时(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).3 as i64))
}

pub(crate) fn 日期_分(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).4 as i64))
}

pub(crate) fn 日期_秒(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).5 as i64))
}

pub(crate) fn 日期_星期(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 天数 = 数据类_字段(数值实参(&实参, 0)?).6;
    // 1970-01-01 是星期四；以周一为 0。
    Ok(值::整数((天数 + 3).rem_euclid(7)))
}

pub(crate) fn 日期_星期名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 天数 = 数据类_字段(数值实参(&实参, 0)?).6;
    let 下标 = (天数 + 3).rem_euclid(7) as usize;
    const 名称表: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
    Ok(文本值(名称表[下标]))
}

/// 霍华德·辛顿的 `(year, month, day) -> 1970-01-01 起的天数`（`天数转日期` 的逆）。// —— 迭代工具（itertools 的核心部分） ——

use std::cell::RefCell;

use crate::语法树::二元运算;
use crate::值模块::{迭代来源, 迭代器对象};

pub(crate) fn 序列迭代(项目: Vec<值>) -> 值 {
    值::迭代器(Rc::new(RefCell::new(迭代器对象 {
        来源: 迭代来源::序列 {
                    项目,
                    下标2: 0,
                    活: None,
                },
    })))
}

pub(crate) fn 迭代工具_链(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 输出 = Vec::new();
    for a in 实参.iter() {
        输出.extend(虚拟机.迭代为列表(a)?);
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_切片(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let n = 项目.len() as i64;
    let (起点, 停止值, step) = match 实参.len() {
        2 => (0, 整数实参(&实参, 1)?, 1),
        3 => (整数实参(&实参, 1)?, 整数实参(&实参, 2)?, 1),
        _ => (整数实参(&实参, 1)?, 整数实参(&实参, 2)?, 整数实参(&实参, 3)?),
    };
    if step <= 0 {
        return Err(文本错误("切片迭代 的步长必须为正整数"));
    }
    let mut 输出 = Vec::new();
    let mut i = 起点.max(0);
    let 停止值 = 停止值.min(n);
    while i < 停止值 && i < n {
        输出.push(项目[i as usize].clone());
        i += step;
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_重复(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    let n = 整数实参(&实参, 1)?;
    if n < 0 {
        return Err(文本错误("重复 的次数不能为负"));
    }
    Ok(序列迭代(vec![v; n as usize]))
}

pub(crate) fn 迭代工具_累加(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let 函数 = 实参.get(1).cloned().filter(|v| !matches!(v, 值::空));
    let mut 输出 = Vec::with_capacity(项目.len());
    let mut 累加器: Option<值> = None;
    for 迭代项 in 项目 {
        累加器 = Some(match 累加器 {
            None => 迭代项,
            Some(prev) => match &函数 {
                Some(f) => 虚拟机.调用值(f, vec![prev, 迭代项], vec![])?,
                None => 虚拟机.二元运算(二元运算::加, &prev, &迭代项)?,
            },
        });
        输出.push(累加器.clone().unwrap());
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_压缩(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        return Ok(序列迭代(Vec::new()));
    }
    let mut 填充字符 = 值::空;
    let 关键字 = std::mem::take(&mut 虚拟机.线程.待定关键字);
    for (k, v) in 关键字 {
        if k == "填充值" || k == "填充" || k == "fillvalue" {
            填充字符 = v;
        }
    }
    let mut 列表集: Vec<Vec<值>> = Vec::new();
    for a in 实参.iter() {
        列表集.push(虚拟机.迭代为列表(a)?);
    }
    let n = 列表集.iter().map(|l| l.len()).max().unwrap_or(0);
    let mut 输出 = Vec::new();
    for i in 0..n {
        let mut 行项 = Vec::new();
        for l in &列表集 {
            行项.push(l.get(i).cloned().unwrap_or(填充字符.clone()));
        }
        输出.push(值::元组(Rc::new(行项)));
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_组合(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let r = 整数实参(&实参, 1)?;
    if r < 0 || r as usize > 项目.len() {
        return Ok(序列迭代(Vec::new()));
    }
    let r = r as usize;
    let n = 项目.len();
    let mut 输出 = Vec::new();
    let mut 下标: Vec<usize> = (0..r).collect();
    loop {
        输出.push(值::元组(Rc::new(
            下标.iter().map(|i| 项目[*i].clone()).collect(),
        )));
        if r == 0 {
            break;
        }
        let mut i = r - 1;
        loop {
            if 下标[i] != i + n - r {
                下标[i] += 1;
                for j in (i + 1)..r {
                    下标[j] = 下标[j - 1] + 1;
                }
                break;
            }
            if i == 0 {
                return Ok(序列迭代(输出));
            }
            i -= 1;
        }
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_排列(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let r = match 实参.get(1) {
        Some(v) => v.取整数().unwrap_or(项目.len() as i64),
        None => 项目.len() as i64,
    };
    if r < 0 || r as usize > 项目.len() {
        return Ok(序列迭代(Vec::new()));
    }
    let mut 输出 = Vec::new();
    let mut 当前 = Vec::new();
    let mut 已使用 = vec![false; 项目.len()];
    fn 遍历(
        项目: &[值],
        r: usize,
        已使用: &mut [bool],
        当前: &mut Vec<值>,
        输出: &mut Vec<值>,
    ) {
        if 当前.len() == r {
            输出.push(值::元组(Rc::new(当前.clone())));
            return;
        }
        for i in 0..项目.len() {
            if 已使用[i] {
                continue;
            }
            已使用[i] = true;
            当前.push(项目[i].clone());
            遍历(项目, r, 已使用, 当前, 输出);
            当前.pop();
            已使用[i] = false;
        }
    }
    遍历(&项目, r as usize, &mut 已使用, &mut 当前, &mut 输出);
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_乘积(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 列表集: Vec<Vec<值>> = Vec::new();
    for a in 实参.iter() {
        列表集.push(虚拟机.迭代为列表(a)?);
    }
    let mut 行集: Vec<Vec<值>> = vec![Vec::new()];
    for l in &列表集 {
        let mut next = Vec::new();
        for 行项 in &行集 {
            for 条目值 in l {
                let mut r = 行项.clone();
                r.push(条目值.clone());
                next.push(r);
            }
        }
        行集 = next;
    }
    Ok(序列迭代(
        行集.into_iter()
            .map(|r| 值::元组(Rc::new(r)))
            .collect(),
    ))
}

pub(crate) fn 迭代工具_星图(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0)?;
    let 行集 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出 = Vec::new();
    for 行项 in 行集 {
        let 项目 = 虚拟机.迭代为列表(&行项)?;
        输出.push(虚拟机.调用值(&f, 项目, vec![])?);
    }
    Ok(序列迭代(输出))
}

/// 取出「默认字典」这个类型本身。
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
