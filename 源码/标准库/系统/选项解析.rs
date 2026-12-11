//! `选项解析` 包：CPython `getopt` 的最小可用子集。
//!
//! - `解析(参数, 短选项, 长选项?)`：按 `getopt` 的规则解析命令行参数；
//! - 短选项写成 `"ab:c"`：带冒号的表示后面要跟一个值；
//! - 长选项写成 `["帮助", "输出="]`：带等号的表示必须给值（`--输出=文件` 或 `--输出 文件`）；
//! - 返回 `(选项列表, 剩余参数列表)`，选项是 `(选项名, 值)` 二元组，值没有就是空文本。
//!
//! 与 CPython 的差别：出错时抛的是 `值错误`（CPython 是 `getopt.GetoptError`），
//! 消息文本也按中文习惯重写；长选项的「唯一前缀匹配」做了，但歧义时的候选列表文案不同。

use super::*;

/// 选项出错一律抛 `值错误`（对应 CPython 的 `getopt.GetoptError`）。
fn 选项错误(m: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("ValueError", m)
}

fn 取文本列表(v: &值, 位置: usize) -> Result<Vec<String>, 运行时错误> {
    match v {
        值::列表(项) => {
            let 借 = 项.borrow();
            let mut 结果 = Vec::with_capacity(借.len());
            for 项 in 借.iter() {
                match 项 {
                    值::文本(t) => 结果.push(t.to_string()),
                    其他 => {
                        return Err(选项错误(format!(
                            "解析() 的第 {} 个参数里每一项都得是文本，而得到「{}」",
                            位置 + 1,
                            其他.类型名()
                        )))
                    }
                }
            }
            Ok(结果)
        }
        值::元组(项) => {
            let mut 结果 = Vec::with_capacity(项.len());
            for 项 in 项.iter() {
                match 项 {
                    值::文本(t) => 结果.push(t.to_string()),
                    其他 => {
                        return Err(选项错误(format!(
                            "解析() 的第 {} 个参数里每一项都得是文本，而得到「{}」",
                            位置 + 1,
                            其他.类型名()
                        )))
                    }
                }
            }
            Ok(结果)
        }
        其他 => Err(选项错误(format!(
            "解析() 的第 {} 个参数得是列表，而得到「{}」",
            位置 + 1,
            其他.类型名()
        ))),
    }
}

/// 短选项里 `'x'` 后面是不是冒号（要带值）。
fn 短选项要值(短: &str, c: char) -> Option<bool> {
    let 字符: Vec<char> = 短.chars().collect();
    for i in 0..字符.len() {
        if 字符[i] == c {
            return Some(i + 1 < 字符.len() && 字符[i + 1] == ':');
        }
    }
    None
}

/// 长选项里找出匹配项，返回 `(完整名, 是否要值)`。
fn 长选项匹配(长: &[String], 名: &str) -> Result<(String, bool), 运行时错误> {
    let mut 候选: Vec<(String, bool)> = Vec::new();
    for 项 in 长 {
        let (基, 要值) = match 项.strip_suffix('=') {
            Some(s) => (s.to_string(), true),
            None => (项.clone(), false),
        };
        if 基 == 名 {
            return Ok((基, 要值));
        }
        if 基.starts_with(名) {
            候选.push((基, 要值));
        }
    }
    match 候选.len() {
        0 => Err(选项错误(format!("没有这个选项：--{}", 名))),
        1 => Ok(候选.remove(0)),
        _ => {
            let 名单: Vec<String> = 候选.iter().map(|(n, _)| format!("--{}", n)).collect();
            Err(选项错误(format!(
                "选项 --{} 有歧义：可能是 {}",
                名,
                名单.join("、")
            )))
        }
    }
}

fn 解析_解析(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 参数值 = 取实参(&实参, 0)?;
    let 参数 = 取文本列表(&参数值, 0)?;
    let 短 = 字符串(&实参, 1)?;
    let 长 = if 实参.len() > 2 {
        取文本列表(&实参[2], 2)?
    } else {
        Vec::new()
    };

    let mut 选项: Vec<值> = Vec::new();
    let mut 剩余: Vec<值> = Vec::new();
    let mut i = 0usize;
    while i < 参数.len() {
        let 当前 = 参数[i].clone();
        if 当前 == "--" {
            i += 1;
            剩余.extend(参数[i..].iter().map(|s| 文本值(s.clone())));
            break;
        }
        if let Some(体) = 当前.strip_prefix("--") {
            let (名, 直接值) = match 体.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (体.to_string(), None),
            };
            let (全名, 要值) = 长选项匹配(&长, &名)?;
            let 值文本 = match (直接值, 要值) {
                (Some(v), _) => v,
                (None, true) => {
                    i += 1;
                    if i >= 参数.len() {
                        return Err(选项错误(format!("选项 --{} 需要一个值", 全名)));
                    }
                    参数[i].clone()
                }
                (None, false) => String::new(),
            };
            选项.push(值::元组(std::rc::Rc::new(vec![
                文本值(format!("--{}", 全名)),
                文本值(值文本),
            ])));
        } else if 当前.len() > 1 && 当前.starts_with('-') {
            let 字符: Vec<char> = 当前.chars().collect();
            let mut j = 1usize;
            while j < 字符.len() {
                let c = 字符[j];
                match 短选项要值(&短, c) {
                    None => return Err(选项错误(format!("没有这个选项：-{}", c))),
                    Some(false) => {
                        选项.push(值::元组(std::rc::Rc::new(vec![
                            文本值(format!("-{}", c)),
                            文本值(String::new()),
                        ])));
                        j += 1;
                    }
                    Some(true) => {
                        let 余: String = 字符[j + 1..].iter().collect();
                        let 值文本 = if 余.is_empty() {
                            i += 1;
                            if i >= 参数.len() {
                                return Err(选项错误(format!("选项 -{} 需要一个值", c)));
                            }
                            参数[i].clone()
                        } else {
                            余
                        };
                        选项.push(值::元组(std::rc::Rc::new(vec![
                            文本值(format!("-{}", c)),
                            文本值(值文本),
                        ])));
                        j = 字符.len();
                    }
                }
            }
        } else {
            剩余.push(文本值(当前));
        }
        i += 1;
    }

    Ok(值::元组(std::rc::Rc::new(vec![
        列表值(选项),
        列表值(剩余),
    ])))
}

pub(crate) fn 建选项解析() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析", "getopt", 解析_解析);
    b.完成("选项解析")
}
