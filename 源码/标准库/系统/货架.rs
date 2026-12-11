//! `货架` 包：把字典持久化到文件（对应 CPython `shelve` 的子集）。
//!
//! - `打开(路径)`：打开（或新建）一个货架，返回货架对象；
//! - 货架支持 `架[键]`、`架[键] = 值`、`删除 架[键]`、`键 在 架`、`长度(架)`、
//!   `循环 键 在 架`、`架.键表()`、`架.同步()`、`架.关闭()`，也可以
//!   `使用 货架.打开(路径) 作为 架:`（退出时自动同步并关闭）。
//!
//! 存储格式是 **JSON 文本**（不是 `dbm`），所以键必须是文本、值必须是
//! JSON 能表达的类型（`空值`/布尔/数/文本/列表/字典）。
//! 与 CPython 的差别：没有 `writeback` 缓存、没有多进程并发保护、
//! 键不是字节串、不保证与 `shelve` 生成的文件互通。

use super::*;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static 货架类型缓存: RefCell<Option<Rc<crate::类型对象::类型对象>>> = RefCell::new(None);
}

const 字段路径: &str = "_路径";
const 字段数据: &str = "_数据";

fn 取字段(自: &值, 名: &str) -> Option<值> {
    match 自 {
        值::实例(实例值) => 实例值.borrow().字典字段.borrow().get(名).cloned(),
        _ => None,
    }
}

fn 置字段(自: &值, 名: &str, 新: 值) {
    if let 值::实例(实例值) = 自 {
        实例值
            .borrow()
            .字典字段
            .borrow_mut()
            .insert(名.to_string(), 新);
    }
}

fn 取路径(自: &值) -> Result<String, 运行时错误> {
    match 取字段(自, 字段路径) {
        Some(值::文本(s)) => Ok(s.as_ref().to_string()),
        _ => Err(运行时错误::新建("类型错误", "货架已经关闭")),
    }
}

fn 取数据(自: &值) -> Result<Rc<RefCell<字典>>, 运行时错误> {
    match 取字段(自, 字段数据) {
        Some(值::字典(d)) => Ok(d),
        _ => Err(运行时错误::新建("类型错误", "货架已经关闭")),
    }
}

fn 取自(实参: &[值], 方法: &str) -> Result<值, 运行时错误> {
    实参
        .first()
        .cloned()
        .ok_or_else(|| 运行时错误::新建("类型错误", format!("{方法}() 缺少货架对象")))
}

fn 键文本(实参: &[值], 下标: usize) -> Result<值, 运行时错误> {
    match 实参.get(下标) {
        Some(值::文本(_)) => Ok(实参[下标].clone()),
        Some(其它) => Err(运行时错误::新建(
            "类型错误",
            format!("货架只能用文本当键，得到的是{}", 其它.类型名()),
        )),
        None => Err(运行时错误::新建("类型错误", "缺了键参数")),
    }
}

fn 写回(自: &值) -> Result<(), 运行时错误> {
    let 路径 = 取路径(自)?;
    let 数据 = 取数据(自)?;
    let 全文 = crate::标准库::数据交换::数据交换_编码(&值::字典(数据), 0, true)?;
    std::fs::write(&路径, 全文.as_bytes())
        .map_err(|e| 运行时错误::新建("值错误", format!("写不了货架文件「{路径}」：{e}")))?;
    Ok(())
}

fn 货架_同步(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "同步")?;
    写回(&自)?;
    Ok(值::空)
}

fn 货架_关闭(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "关闭")?;
    if 取字段(&自, 字段路径).is_some() {
        写回(&自)?;
        置字段(&自, 字段路径, 值::空);
        置字段(&自, 字段数据, 值::空);
    }
    Ok(值::空)
}

fn 货架_获取(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "获取")?;
    let 键 = 键文本(&实参, 1)?;
    let 数据 = 取数据(&自)?;
    let 找到 = 数据.borrow().取(&键).cloned();
    match 找到 {
        Some(v) => Ok(v),
        None => match 实参.get(2) {
            Some(缺省) => Ok(缺省.clone()),
            None => Err(运行时错误::新建(
                "键错误",
                format!(
                    "货架里没有这个键：{}",
                    match &键 {
                        值::文本(s) => s.as_ref().to_string(),
                        _ => "?".to_string(),
                    }
                ),
            )),
        },
    }
}

fn 货架_设置(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "设置")?;
    let 键 = 键文本(&实参, 1)?;
    let 值项 = 实参.get(2).cloned().unwrap_or(值::空);
    let 数据 = 取数据(&自)?;
    数据.borrow_mut().插入(键, 值项);
    Ok(值::空)
}

fn 货架_删除(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "删除")?;
    let 键 = 键文本(&实参, 1)?;
    let 数据 = 取数据(&自)?;
    let 旧 = 数据.borrow_mut().移除(&键);
    match 旧 {
        Some(v) => Ok(v),
        None => Err(运行时错误::新建(
            "键错误",
            format!(
                    "货架里没有这个键：{}",
                    match &键 {
                        值::文本(s) => s.as_ref().to_string(),
                        _ => "?".to_string(),
                    }
                ),
        )),
    }
}

fn 货架_包含(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "包含")?;
    let 键 = 键文本(&实参, 1)?;
    let 数据 = 取数据(&自)?;
    let 有 = 数据.borrow().有键(&键);
    Ok(值::布尔(有))
}

fn 货架_长度(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "长度")?;
    let 数据 = 取数据(&自)?;
    let 数 = 数据.borrow().长度();
    Ok(值::整数(数 as i64))
}

fn 货架_键表(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "键表")?;
    let 数据 = 取数据(&自)?;
    let mut 键: Vec<值> = 数据.borrow().键();
    键.sort_by(|甲, 乙| match (甲, 乙) {
        (值::文本(a), 值::文本(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    });
    Ok(值::列表(Rc::new(RefCell::new(键))))
}

fn 货架_项表(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "项表")?;
    let 数据 = 取数据(&自)?;
    let mut 项: Vec<(值, 值)> = 数据.borrow().项();
    项.sort_by(|甲, 乙| match (&甲.0, &乙.0) {
        (值::文本(a), 值::文本(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    });
    let 结果: Vec<值> = 项
        .into_iter()
        .map(|(k, v)| 值::元组(Rc::new(vec![k, v])))
        .collect();
    Ok(值::列表(Rc::new(RefCell::new(结果))))
}

fn 货架_进入(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取自(&实参, "__进入__")
}

fn 货架_退出(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "__退出__")?;
    写回(&自)?;
    Ok(值::布尔(false))
}

fn 货架_迭代(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自 = 取自(&实参, "__迭代__")?;
    let 键表 = 货架_键表(虚机, vec![自])?;
    虚机.取迭代器(&键表)
}

pub(crate) fn 货架类型(虚机: &mut 虚拟机) -> Result<Rc<crate::类型对象::类型对象>, 运行时错误> {
    if let Some(t) = 货架类型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 方法: HashMap<String, 值> = HashMap::new();
    macro_rules! 注册 {
        ($名:expr, $英:expr, $函数:expr) => {
            方法.insert(
                $名.to_string(),
                值::内建(内建函数对象::新建($名, $英, $函数, "")),
            );
        };
    }
    注册!("获取", "get", 货架_获取);
    注册!("设置", "set", 货架_设置);
    注册!("删除", "delete", 货架_删除);
    注册!("包含", "has", 货架_包含);
    注册!("长度", "len", 货架_长度);
    注册!("键表", "keys", 货架_键表);
    注册!("项表", "items", 货架_项表);
    注册!("同步", "sync", 货架_同步);
    注册!("关闭", "close", 货架_关闭);
    注册!("__获取项__", "__getitem__", 货架_获取);
    注册!("__设置项__", "__setitem__", 货架_设置);
    注册!("__删除项__", "__delitem__", 货架_删除);
    注册!("__包含__", "__contains__", 货架_包含);
    注册!("__长度__", "__len__", 货架_长度);
    注册!("__迭代__", "__iter__", 货架_迭代);
    注册!("__进入__", "__enter__", 货架_进入);
    注册!("__退出__", "__exit__", 货架_退出);
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = crate::类型对象::新建类型(
        "货架",
        &[基准],
        方法,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    货架类型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

fn 货架_打开(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = match 实参.first() {
        Some(值::文本(s)) => s.as_ref().to_string(),
        _ => {
            return Err(运行时错误::新建(
                "类型错误",
                "打开(路径) 的第一个参数应当是文件路径",
            ))
        }
    };
    let 数据 = match std::fs::read_to_string(&路径) {
        Ok(全文) => crate::标准库::数据交换::数据交换_从文本(
            虚机,
            vec![值::文本(Rc::from(全文.as_str()))],
        )?,
        Err(_) => 值::字典(Rc::new(RefCell::new(字典::新建()))),
    };
    let 数据 = match 数据 {
        值::字典(d) => d,
        _ => {
            return Err(运行时错误::新建(
                "值错误",
                format!("货架文件「{路径}」里不是 JSON 对象"),
            ))
        }
    };
    let 类 = 货架类型(虚机)?;
    Ok(值::新建实例带字典(
        &类,
        vec![
            (字段路径.to_string(), 值::文本(Rc::from(路径.as_str()))),
            (字段数据.to_string(), 值::字典(数据)),
        ],
    ))
}

pub(crate) fn 建货架() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打开", "open", 货架_打开);
    b.完成("货架")
}
