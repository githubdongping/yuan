//! `集合工具.链式映射`（CPython `collections.ChainMap`）：把几个字典串成一层层的链，
//! 查找时从前往后挨个问，写入只落到最前面那个字典。
//!
//! 典型用途：一层命令行参数、一层环境变量、一层默认值——查的时候按优先级
//! 顺序自然叠加，改的时候不该动下层（默认值不能被用户参数污染）。

use super::*;
use crate::类型对象::{新建类型, 类型对象, 类型种类};

thread_local! {
    static 链式映射型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
}

/// 生成一个方法值。
fn 方法值(中文: &str, 英文: &str, 函数: crate::值模块::原生函数, 说明: &str) -> 值 {
    值::内建(内建函数对象::新建(中文, 英文, 函数, 说明))
}

fn 链式映射类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 链式映射型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let 方法: Vec<(&str, &str, crate::值模块::原生函数, &str)> = vec![
        ("__获取项__", "__getitem__", 链式_获取项, "按下标取：沿链找第一个命中的字典"),
        ("__设置项__", "__setitem__", 链式_设置项, "写下标：只写进最前面那个字典"),
        ("__包含__", "__contains__", 链式_包含, "按下标判断在不在链上"),
        ("__长度__", "__len__", 链式_长度, "整条链上不同键的个数"),
        ("取", "get", 链式_取, "取键的值，没有就用给定缺省"),
        ("有键", "contains", 链式_有键, "判断键在不在链上"),
        ("键", "keys", 链式_键, "所有键（保持链上的先后顺序）"),
        ("值列", "values", 链式_值列, "与 键 一一对应的值"),
        ("项", "items", 链式_项, "所有键值对，形如 [[键, 值], …]"),
        ("新子", "new_child", 链式_新子, "在最前面插一层，得到新链"),
        ("映射列表", "maps", 链式_映射列表, "底层字典列表（从优先级高到低）"),
    ];
    let mut 表: HashMap<String, 值> = HashMap::new();
    for (中文, 英文, 函数, 说明) in 方法 {
        表.insert(中文.to_string(), 方法值(中文, 英文, 函数, 说明));
    }
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("链式映射", &[基准], 表, 类型种类::对象, false)?;
    链式映射型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

fn 空字典() -> 值 {
    值::新建字典(字典::新建())
}

fn 取字段(自身: &值, 名: &str) -> Result<值, 运行时错误> {
    if let 值::实例(实) = 自身 {
        if let Some(v) = 实.borrow().字典字段.borrow().get(名).cloned() {
            return Ok(v);
        }
    }
    Err(运行时错误::新建(
        "TypeError",
        format!("这不是链式映射（缺字段 {}）", 名),
    ))
}

fn 取映射(自身: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    match 取字段(自身, "映射")? {
        值::列表(l) => Ok(l),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("链式映射的「映射」字段不是列表，而是 {}", 其他.类型名()),
        )),
    }
}

/// 按链的顺序遍历所有键（重复键只留第一次）。
fn 全部键(映射: &[值]) -> Vec<值> {
    let mut 输出: Vec<值> = Vec::new();
    for m in 映射 {
        if let 值::字典(d) = m {
            for (k, _) in d.borrow().项() {
                if !输出.iter().any(|已有| *已有 == k) {
                    输出.push(k);
                }
            }
        }
    }
    输出
}

fn 查一个(映射: &[值], 键: &值) -> Option<值> {
    for m in 映射 {
        if let 值::字典(d) = m {
            if let Some(v) = d.borrow().取(键) {
                return Some(v.clone());
            }
        }
    }
    None
}

// -- 实例协议 ------------------------------------------------------------

fn 链式_获取项(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 键 = 取实参(&实参, 1)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    match 查一个(&映射, &键) {
        Some(v) => Ok(v),
        None => Err(运行时错误::新建("KeyError", "键不存在")),
    }
}

fn 链式_设置项(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 键 = 取实参(&实参, 1)?;
    let 值参 = 取实参(&实参, 2)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    let 第一层 = 映射
        .first()
        .ok_or_else(|| 文本错误("链式映射是空的"))?
        .clone();
    match 第一层 {
        值::字典(d) => {
            d.borrow_mut().插入(键, 值参);
            Ok(值::空)
        }
        _ => Err(文本错误("链式映射的第一层不是字典")),
    }
}

fn 链式_包含(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 键 = 取实参(&实参, 1)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    Ok(值::布尔(查一个(&映射, &键).is_some()))
}

fn 链式_长度(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    Ok(值::整数(全部键(&映射).len() as i64))
}

// -- 普通方法 ------------------------------------------------------------

fn 链式_取(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 键 = 取实参(&实参, 1)?;
    let 缺省 = 实参.get(2).cloned().unwrap_or(值::空);
    let 映射 = 取映射(&自身)?.borrow().clone();
    Ok(查一个(&映射, &键).unwrap_or(缺省))
}

fn 链式_有键(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    链式_包含(_虚机, 实参)
}

fn 链式_键(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    Ok(值::新建列表(全部键(&映射)))
}

fn 链式_值列(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    let 输出: Vec<值> = 全部键(&映射)
        .iter()
        .map(|k| 查一个(&映射, k).unwrap_or(值::空))
        .collect();
    Ok(值::新建列表(输出))
}

fn 链式_项(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    输出成对(&映射)
}

fn 输出成对(映射: &[值]) -> Result<值, 运行时错误> {
    let 输出: Vec<值> = 全部键(映射)
        .into_iter()
        .map(|k| {
            let v = 查一个(映射, &k).unwrap_or(值::空);
            值::元组(Rc::new(vec![k, v]))
        })
        .collect();
    Ok(值::新建列表(输出))
}

fn 链式_新子(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 新层 = match 实参.get(1) {
        Some(值::字典(_)) => 实参[1].clone(),
        None => 空字典(),
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("新子 需要字典，却得到 {}", 其他.类型名()),
            ))
        }
    };
    let 旧 = 取映射(&自身)?.borrow().clone();
    let mut 新的: Vec<值> = Vec::with_capacity(旧.len() + 1);
    新的.push(新层);
    新的.extend(旧);
    let 类型 = 链式映射类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [("映射".to_string(), 值::新建列表(新的))],
    ))
}

fn 链式_映射列表(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 映射 = 取映射(&自身)?.borrow().clone();
    Ok(值::新建列表(映射))
}

// -- 构造 ----------------------------------------------------------------

pub(crate) fn 集合工具_链式映射(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 映射: Vec<值> = Vec::new();
    if 实参.is_empty() {
        映射.push(空字典());
    } else if 实参.len() == 1 {
        match &实参[0] {
            值::字典(_) => 映射.push(实参[0].clone()),
            值::列表(l) => {
                let 层 = l.borrow().clone();
                收层(&mut 映射, 层)?;
            }
            值::元组(t) => {
                let 层 = t.as_ref().clone();
                收层(&mut 映射, 层)?;
            }
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!(
                        "链式映射 需要字典或字典列表，却得到 {}",
                        实参[0].类型名()
                    ),
                ))
            }
        }
    } else {
        for m in 实参 {
            if !matches!(m, 值::字典(_)) {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("链式映射 的每一层都得是字典，却得到 {}", m.类型名()),
                ));
            }
            映射.push(m);
        }
    }
    if 映射.is_empty() {
        映射.push(空字典());
    }
    let 类型 = 链式映射类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [("映射".to_string(), 值::新建列表(映射))],
    ))
}

fn 收层(映射: &mut Vec<值>, 层: Vec<值>) -> Result<(), 运行时错误> {
    for m in 层 {
        if !matches!(m, 值::字典(_)) {
            return Err(运行时错误::新建(
                "TypeError",
                format!("链式映射 的每一层都得是字典，却得到 {}", m.类型名()),
            ));
        }
        映射.push(m);
    }
    Ok(())
}
