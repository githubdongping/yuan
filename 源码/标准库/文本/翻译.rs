//! `翻译` 包：CPython `gettext` 的最小可用子集。
//!
//! 与 CPython 的差别：
//! - 不读 `.mo` 二进制目录，改读**纯文本目录**：一行一条 `原文=译文`，`#` 开头是注释；
//! - 目录文件名固定为 `<域>.txt`（CPython 是 `<本地目录>/<语言>/LC_MESSAGES/<域>.mo`）；
//! - 复数形式只区分「1」和「不是 1」，不做 `Plural-Forms` 解析；
//! - 目录文件不存在时**返回空目录**（CPython 会抛 `FileNotFoundError`）。
//!
//! 典型用法：
//! ```text
//! 导入 翻译
//! 目录 = 翻译.翻译("消息", "语言")
//! 打印(翻译.取文本(目录, "你好"))
//! ```

use super::*;
use std::cell::RefCell;

thread_local! {
    static 当前目录: RefCell<Option<值>> = RefCell::new(None);
    static 当前域: RefCell<String> = RefCell::new(String::new());
    static 当前本地目录: RefCell<String> = RefCell::new(String::new());
}

/// 读纯文本目录文件；文件不存在返回空表，格式错报错。
fn 读目录文件(路径: &std::path::Path) -> Result<Vec<(String, String)>, 运行时错误> {
    if !路径.exists() {
        return Ok(Vec::new());
    }
    let 文本 = std::fs::read_to_string(路径)
        .map_err(|e| 文本错误(format!("读不了翻译目录 {}：{}", 路径.display(), e)))?;
    let mut 项 = Vec::new();
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.starts_with('#') {
            continue;
        }
        match 行.split_once('=') {
            Some((原, 译)) => 项.push((原.trim().to_string(), 译.trim().to_string())),
            None => {
                return Err(文本错误(format!(
                    "翻译目录 {} 里这一行没有「=」：{}",
                    路径.display(),
                    行
                )))
            }
        }
    }
    Ok(项)
}

fn 造目录(项: Vec<(String, String)>) -> 值 {
    let mut d = crate::值模块::字典::新建();
    for (原, 译) in 项 {
        d.插入(值::文本(原.into()), 值::文本(译.into()));
    }
    值::字典(std::rc::Rc::new(std::cell::RefCell::new(d)))
}

/// 查表；查不到原样返回（与 gettext 一致）。
fn 查(目录: &值, 文本: &str) -> String {
    if let 值::字典(d) = 目录 {
        let 键 = 值::文本(文本.into());
        if let Some(值::文本(t)) = d.borrow().取(&键).cloned() {
            return t.to_string();
        }
    }
    文本.to_string()
}

fn 空目录() -> 值 {
    造目录(Vec::new())
}

/// `翻译(域, 本地目录?, 语言?)`：返回目录对象（这里是字典）。
fn 翻译_翻译(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 域 = if 实参.is_empty() {
        当前域.with(|d| d.borrow().clone())
    } else {
        字符串(&实参, 0)?
    };
    let 本地目录 = if 实参.len() > 1 {
        match &实参[1] {
            值::文本(t) => t.to_string(),
            值::空 => 当前本地目录.with(|d| d.borrow().clone()),
            _ => 当前本地目录.with(|d| d.borrow().clone()),
        }
    } else {
        当前本地目录.with(|d| d.borrow().clone())
    };
    let 路径 = 目录路径(&本地目录, &域);
    Ok(造目录(读目录文件(&路径)?))
}

fn 目录路径(本地目录: &str, 域: &str) -> std::path::PathBuf {
    if 本地目录.is_empty() {
        std::path::PathBuf::from(format!("{}.txt", 域))
    } else {
        std::path::Path::new(本地目录).join(format!("{}.txt", 域))
    }
}

/// `取文本(文本)` 用当前目录；`取文本(目录, 文本)` 用给定目录。
fn 翻译_取文本(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.len() {
        0 => Err(文本错误("取文本() 至少要给一个文本")),
        1 => {
            let 文本 = 字符串(&实参, 0)?;
            let 目录 = 当前目录.with(|d| d.borrow().clone()).unwrap_or_else(空目录);
            Ok(文本值(查(&目录, &文本)))
        }
        _ => {
            let 目录 = 实参[0].clone();
            let 文本 = 字符串(&实参, 1)?;
            Ok(文本值(查(&目录, &文本)))
        }
    }
}

/// `非翻译(目录, 单数, 复数, 数)`：数是 1 用单数、否则用复数，再把 `%d` 换掉。
fn 翻译_非翻译(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 取实参(&实参, 0)?;
    let 单数 = 字符串(&实参, 1)?;
    let 复数 = 字符串(&实参, 2)?;
    let 数 = 数值实参(&实参, 3)?;
    let 选 = if 数 == 1.0 { 单数 } else { 复数 };
    let 结果 = 查(&目录, &选);
    let 数文本 = if 数.fract() == 0.0 {
        format!("{}", 数 as i64)
    } else {
        format!("{}", 数)
    };
    Ok(文本值(结果.replace("%d", &数文本)))
}

/// `安装(目录)`：设为当前目录并返回它。
fn 翻译_安装(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 取实参(&实参, 0)?;
    当前目录.with(|d| *d.borrow_mut() = Some(目录.clone()));
    Ok(目录)
}

/// `当前()`：返回当前目录（没有就给空字典）。
fn 翻译_当前(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(当前目录.with(|d| d.borrow().clone()).unwrap_or_else(空目录))
}

/// `绑定文本域(域, 本地目录)`：记住域名与本地目录。
fn 翻译_绑定文本域(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 域 = 字符串(&实参, 0)?;
    let 本地 = if 实参.len() > 1 {
        字符串(&实参, 1)?
    } else {
        String::new()
    };
    当前域.with(|d| *d.borrow_mut() = 域.clone());
    当前本地目录.with(|d| *d.borrow_mut() = 本地.clone());
    Ok(文本值(本地))
}

/// `文本域()` 取当前域名；`文本域(名)` 设置并返回旧名。
fn 翻译_文本域(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 旧 = 当前域.with(|d| d.borrow().clone());
    if let Some(名) = 实参.first() {
        let 新 = match 名 {
            值::文本(t) => t.to_string(),
            _ => return Err(文本错误("文本域() 的参数得是文本")),
        };
        当前域.with(|d| *d.borrow_mut() = 新);
    }
    Ok(文本值(旧))
}

pub(crate) fn 建翻译() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("翻译", "translation", 翻译_翻译)
        .函数("取文本", "gettext", 翻译_取文本)
        .函数("非翻译", "ngettext", 翻译_非翻译)
        .函数("安装", "install", 翻译_安装)
        .函数("当前", "current", 翻译_当前)
        .函数("绑定文本域", "bindtextdomain", 翻译_绑定文本域)
        .函数("文本域", "textdomain", 翻译_文本域);
    b.完成("翻译")
}
