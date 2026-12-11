//! `行缓存` 包：按行号从文件里取源码行，带缓存（对应 CPython `linecache`）。
//!
//! - `取行(文件路径, 行号)`：返回第 N 行（含换行符）；越界或读不到返回空文本；
//! - `取行列表(文件路径)`：返回整份文件的各行（含换行符）；
//! - `更新缓存(文件路径)`：丢掉这个文件的缓存，下次重新读；
//! - `清理缓存()`：清空全部缓存。
//!
//! 与 CPython 的差别：不读 `sys.path` 里的模块源码、不做编码探测
//! （一律按 UTF-8 读，读不了就当空文件）、没有 `lazycache`。

use super::*;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    static 行缓存表: RefCell<HashMap<String, Rc<Vec<String>>>> = RefCell::new(HashMap::new());
}

fn 读行(路径: &str) -> Rc<Vec<String>> {
    let 文本 = std::fs::read_to_string(路径).unwrap_or_default();
    let mut 行: Vec<String> = Vec::new();
    for 段 in 文本.split_inclusive('\n') {
        行.push(段.to_string());
    }
    if !文本.is_empty() && !文本.ends_with('\n') && 行.is_empty() {
        行.push(文本.clone());
    }
    Rc::new(行)
}

fn 取缓存(路径: &str) -> Rc<Vec<String>> {
    if let Some(v) = 行缓存表.with(|c| c.borrow().get(路径).cloned()) {
        return v;
    }
    let 新 = 读行(路径);
    行缓存表.with(|c| {
        c.borrow_mut().insert(路径.to_string(), 新.clone());
        新
    })
}

fn 路径实参(实参: &[值], 下标: usize) -> Result<String, 运行时错误> {
    match 实参.get(下标) {
        Some(值::文本(s)) => Ok(s.as_ref().to_string()),
        _ => Err(运行时错误::新建(
            "类型错误",
            format!("第 {} 个参数应当是文件路径文本", 下标 + 1),
        )),
    }
}

fn 行缓存_取行(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 路径实参(&实参, 0)?;
    let 行号 = match 实参.get(1) {
        Some(值::整数(n)) => *n,
        Some(值::布尔(b)) => *b as i64,
        _ => {
            return Err(运行时错误::新建(
                "类型错误",
                "第二个参数应当是行号（整数）",
            ))
        }
    };
    let 行 = 取缓存(&路径);
    if 行号 < 1 || (行号 as usize) > 行.len() {
        return Ok(值::文本(Rc::from("")));
    }
    Ok(值::文本(Rc::from(行[(行号 - 1) as usize].as_str())))
}

fn 行缓存_取行列表(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 路径实参(&实参, 0)?;
    let 行 = 取缓存(&路径);
    let 结果: Vec<值> = 行
        .iter()
        .map(|l| 值::文本(Rc::from(l.as_str())))
        .collect();
    Ok(值::列表(Rc::new(RefCell::new(结果))))
}

fn 行缓存_更新缓存(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 路径实参(&实参, 0)?;
    let 新 = 读行(&路径);
    行缓存表.with(|c| {
        c.borrow_mut().insert(路径, 新);
    });
    Ok(值::空)
}

fn 行缓存_清理缓存(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    行缓存表.with(|c| c.borrow_mut().clear());
    Ok(值::空)
}

pub(crate) fn 建行缓存() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("取行", "getline", 行缓存_取行)
        .函数("取行列表", "getlines", 行缓存_取行列表)
        .函数("更新缓存", "updatecache", 行缓存_更新缓存)
        .函数("清理缓存", "clearcache", 行缓存_清理缓存);
    b.完成("行缓存")
}
