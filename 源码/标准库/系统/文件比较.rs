//! `文件比较` 包：比较文件与目录（对应 CPython `filecmp` 的子集）。
//!
//! - `比较(甲, 乙[, 浅])`：两个路径是否相同；`浅` 缺省为 `假`（比内容），
//!   为 `真` 时只比大小与修改时间（同 `filecmp.cmp` 的 `shallow=True`）；
//! - `比较目录(甲目录, 乙目录, 文件列表)`：在给定名字列表里逐个比较，
//!   返回 `(相同, 不同, 出错)` 三个列表（同 `filecmp.cmpfiles`）。
//!
//! 与 CPython 的差别：没有 `dircmp` 类；`比较` 不做缓存；不比较权限位。

use super::*;
use std::path::{Path, PathBuf};

fn 路径(实参: &[值], 下标: usize) -> Result<PathBuf, 运行时错误> {
    let 项 = 实参
        .get(下标)
        .ok_or_else(|| 运行时错误::新建("类型错误", "路径参数不够"))?;
    match 项 {
        值::文本(s) => Ok(PathBuf::from(s.as_ref())),
        _ => Err(运行时错误::新建(
            "类型错误",
            format!("第 {} 个参数应当是路径文本", 下标 + 1),
        )),
    }
}

fn 取真值(实参: &[值], 下标: usize, 缺省: bool) -> bool {
    match 实参.get(下标) {
        Some(值::布尔(b)) => *b,
        Some(值::整数(i)) => *i != 0,
        Some(值::空) | None => 缺省,
        _ => 缺省,
    }
}

fn 读全部(路径: &Path) -> Result<Vec<u8>, std::io::Error> {
    std::fs::read(路径)
}

fn 比较两文件(甲: &Path, 乙: &Path, 浅: bool) -> Result<bool, 运行时错误> {
    let 甲元 = std::fs::metadata(甲)
        .map_err(|e| 运行时错误::新建("值错误", format!("读不了「{}」：{e}", 甲.display())))?;
    let 乙元 = std::fs::metadata(乙)
        .map_err(|e| 运行时错误::新建("值错误", format!("读不了「{}」：{e}", 乙.display())))?;
    if 甲元.len() != 乙元.len() {
        return Ok(false);
    }
    if 浅 {
        return Ok(甲元.modified().ok() == 乙元.modified().ok());
    }
    let 甲内容 = 读全部(甲).map_err(|e| 运行时错误::新建("值错误", format!("读不了「{}」：{e}", 甲.display())))?;
    let 乙内容 = 读全部(乙).map_err(|e| 运行时错误::新建("值错误", format!("读不了「{}」：{e}", 乙.display())))?;
    Ok(甲内容 == 乙内容)
}

fn 文件比较_比较(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 路径(&实参, 0)?;
    let 乙 = 路径(&实参, 1)?;
    let 浅 = 取真值(&实参, 2, false);
    Ok(值::布尔(比较两文件(&甲, &乙, 浅)?))
}

fn 文件比较_比较目录(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲目录 = 路径(&实参, 0)?;
    let 乙目录 = 路径(&实参, 1)?;
    let 名单 = match 实参.get(2) {
        Some(值::列表(项)) => 项.borrow().clone(),
        Some(值::元组(项)) => 项.as_ref().clone(),
        _ => {
            return Err(运行时错误::新建("类型错误", "第三个参数应当是名字列表"))
        }
    };
    let mut 相同 = Vec::new();
    let mut 不同 = Vec::new();
    let mut 出错 = Vec::new();
    for 项 in 名单 {
        let 名 = match &项 {
            值::文本(s) => s.as_ref().to_string(),
            _ => {
                return Err(运行时错误::新建("类型错误", "名字列表里只能放文本"))
            }
        };
        match 比较两文件(&甲目录.join(&名), &乙目录.join(&名), false) {
            Ok(true) => 相同.push(值::文本(Rc::from(名.as_str()))),
            Ok(false) => 不同.push(值::文本(Rc::from(名.as_str()))),
            Err(_) => 出错.push(值::文本(Rc::from(名.as_str()))),
        }
    }
    Ok(值::元组(Rc::new(vec![
        值::列表(Rc::new(RefCell::new(相同))),
        值::列表(Rc::new(RefCell::new(不同))),
        值::列表(Rc::new(RefCell::new(出错))),
    ])))
}

pub(crate) fn 建文件比较() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("比较", "compare", 文件比较_比较)
        .函数("比较目录", "compare_dirs", 文件比较_比较目录);
    b.完成("文件比较")
}
