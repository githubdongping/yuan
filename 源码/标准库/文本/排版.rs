//! `排版` 包：CPython `textwrap` 的子集 —— 按宽度折行、缩短、去缩进、加缩进。
//!
//! 折行规则与 CPython 一样：按空白切词、尽量塞满一行、不拆词（超长的词独占一行）；
//! 已有的换行算硬换行（分段处理）。

use std::rc::Rc;

use crate::错误::运行时错误;
use crate::标准库::模块构建器;
use crate::值模块::值;

/// 取第 `下标` 个实参。
fn 取值(实参: &[值], 下标: usize) -> Option<值> {
    实参.get(下标).cloned()
}

fn 取文本(实参: &[值], 下标: usize, 缺省: &str) -> String {
    match 实参.get(下标) {
        Some(值::文本(t)) => t.to_string(),
        _ => 缺省.to_string(),
    }
}

fn 取宽度(实参: &[值], 下标: usize, 缺省: usize) -> usize {
    match 实参.get(下标) {
        Some(值::整数(n)) if *n > 0 => *n as usize,
        Some(值::布尔(b)) => *b as usize,
        _ => 缺省,
    }
}

/// 收集关键字实参：既认「末尾的字典实参」，也认运行时暂存的 `待定关键字`。
fn 关键字(虚机: &mut crate::虚拟机::虚拟机, 实参: &[值]) -> Vec<(String, 值)> {
    let mut 项 = match 实参.last() {
        Some(值::字典(d)) => 项表(d),
        _ => Vec::new(),
    };
    for (键, 值) in crate::内建形参::取走(虚机) {
        项.push((键, 值));
    }
    项
}

/// 只认末尾字典实参的那一版（内部用）。
#[allow(dead_code)]
fn 关键字旧(实参: &[值]) -> Vec<(String, 值)> {
    match 实参.last() {
        Some(值::字典(d)) => 项表(d),
        _ => Vec::new(),
    }
}

fn 项表(d: &Rc<std::cell::RefCell<crate::值模块::字典>>) -> Vec<(String, 值)> {
    d.borrow()
        .项()
        .iter()
        .filter_map(|(k, v)| match k {
            值::文本(t) => Some((t.to_string(), v.clone())),
            _ => None,
        })
        .collect()
}

fn 从关键字(项: &[(String, 值)], 名: &str) -> Option<值> {
    项.iter().find(|(k, _)| k == 名).map(|(_, v)| v.clone())
}

fn 宽度从关键字(项: &[(String, 值)], 缺省: usize) -> usize {
    match 从关键字(项, "宽度") {
        Some(值::整数(n)) if n > 0 => n as usize,
        _ => 缺省,
    }
}

/// 文本宽度：按**字符个数**算（与 CPython `textwrap` 一致，中文也算 1 个）。
fn 显示宽度(文本: &str) -> usize {
    文本.chars().count()
}

/// 把一段（不含换行的）文本按宽度切成若干行（贪心塞词，超长的词会被拆开）。
fn 折一段(段: &str, 宽度: usize, 首行空: usize, 后续空: usize) -> Vec<String> {
    let mut 行们: Vec<String> = Vec::new();
    let mut 当前 = String::new();
    let mut 当前宽 = 0usize;
    let mut 是首行 = true;
    let 上限 = |首: bool| 宽度.saturating_sub(if 首 { 首行空 } else { 后续空 }).max(1);
    for 词 in 段.split_whitespace() {
        let mut 剩: Vec<char> = 词.chars().collect();
        while !剩.is_empty() {
            let 空 = 上限(是首行);
            if 当前.is_empty() {
                let 取 = 剩.len().min(空);
                当前 = 剩[..取].iter().collect();
                当前宽 = 取;
                剩 = 剩[取..].to_vec();
                if !剩.is_empty() {
                    行们.push(std::mem::take(&mut 当前));
                    当前宽 = 0;
                    是首行 = false;
                }
            } else if 当前宽 + 1 + 剩.len() <= 空 {
                当前.push(' ');
                当前.extend(剩.iter());
                当前宽 += 1 + 剩.len();
                剩.clear();
            } else if 空 > 当前宽 + 1 {
                let 空位 = 空 - 当前宽 - 1;
                当前.push(' ');
                当前.extend(剩[..空位].iter());
                剩 = 剩[空位..].to_vec();
                行们.push(std::mem::take(&mut 当前));
                当前宽 = 0;
                是首行 = false;
            } else {
                行们.push(std::mem::take(&mut 当前));
                当前宽 = 0;
                是首行 = false;
            }
        }
    }
    if !当前.is_empty() {
        行们.push(当前);
    }
    行们
}

/// `折行(文本[, 宽度][, 缩进=…][, 后续缩进=…])` → 行列表。
pub(crate) fn 排版_折行(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 取文本(&实参, 0, "");
    let 项 = 关键字(_虚机, &实参);
    let 宽度 = if 项.is_empty() {
        取宽度(&实参, 1, 70)
    } else {
        宽度从关键字(&项, 取宽度(&实参, 1, 70))
    };
    let 缩进 = match 从关键字(&项, "缩进") {
        Some(值::文本(t)) => t.to_string(),
        _ => String::new(),
    };
    let 后续缩进 = match 从关键字(&项, "后续缩进") {
        Some(值::文本(t)) => t.to_string(),
        _ => 缩进.clone(),
    };
    let mut 结果: Vec<值> = Vec::new();
    分段处理(&文本, 宽度, &缩进, &后续缩进, &mut 结果)?;
    Ok(值::列表(Rc::new(std::cell::RefCell::new(结果))))
}

/// 按硬换行分段，每段折行后加缩进。
fn 分段处理(
    文本: &str,
    宽度: usize,
    缩进: &str,
    后续缩进: &str,
    输出: &mut Vec<值>,
) -> Result<(), 运行时错误> {
    let 首空 = 显示宽度(缩进);
    let 后空 = 显示宽度(后续缩进);
    let 段们: Vec<&str> = 文本.split('\n').collect();
    for 段 in 段们 {
        if 段.trim().is_empty() {
            输出.push(值::文本(Rc::from("")));
            continue;
        }
        for (序号, 行) in 折一段(段, 宽度, 首空, 后空).into_iter().enumerate() {
            let 前缀 = if 序号 == 0 { 缩进 } else { 后续缩进 };
            输出.push(值::文本(Rc::from(format!("{}{}", 前缀, 行).as_str())));
        }
    }
    Ok(())
}

/// `填充(文本[, 宽度][, 缩进=…][, 后续缩进=…])` → 一段文本（行间用 `\n`）。
pub(crate) fn 排版_填充(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 行们 = 排版_折行(_虚机, 实参)?;
    let 拼接 = match 行们 {
        值::列表(l) => l
            .borrow()
            .iter()
            .map(|v| match v {
                值::文本(t) => t.to_string(),
                _ => String::new(),
            })
            .collect::<Vec<String>>()
            .join("\n"),
        _ => String::new(),
    };
    Ok(值::文本(Rc::from(拼接.as_str())))
}

/// `缩短(文本[, 宽度][, 占位="..."])` —— 太长就截断，结尾换占位符。
pub(crate) fn 排版_缩短(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 取文本(&实参, 0, "");
    let 项 = 关键字(_虚机, &实参);
    let 宽度 = 宽度从关键字(&项, 取宽度(&实参, 1, 70));
    let 占位 = match 从关键字(&项, "占位") {
        Some(值::文本(t)) => t.to_string(),
        _ => match 实参.get(2) {
            Some(值::文本(t)) => t.to_string(),
            _ => " [...]".to_string(),
        },
    };
    let 干净 = 文本.split_whitespace().collect::<Vec<_>>().join(" ");
    if 显示宽度(&干净) <= 宽度 {
        return Ok(值::文本(Rc::from(干净.as_str())));
    }
    let 占位宽 = 显示宽度(&占位);
    let mut 结果 = String::new();
    for 词 in 干净.split_whitespace() {
        let 候选 = if 结果.is_empty() {
            词.to_string()
        } else {
            format!("{} {}", 结果, 词)
        };
        if 显示宽度(&候选) + 占位宽 <= 宽度 {
            结果 = 候选;
        } else {
            break;
        }
    }
    let 输出 = if 结果.is_empty() {
        占位.trim_start().to_string()
    } else {
        format!("{}{}", 结果, 占位)
    };
    Ok(值::文本(Rc::from(输出.as_str())))
}

/// `去缩进(文本)` —— 去掉每行最少的公共前缀空白。
pub(crate) fn 排版_去缩进(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 取文本(&实参, 0, "");
    let 行们: Vec<&str> = 文本.split('\n').collect();
    let mut 公共: Option<String> = None;
    for 行 in &行们 {
        if 行.trim().is_empty() {
            continue;
        }
        let 空白: String = 行.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        match &公共 {
            None => 公共 = Some(空白),
            Some(旧) => {
                let 新: String = 旧
                    .chars()
                    .zip(空白.chars())
                    .take_while(|(a, b)| a == b)
                    .map(|(a, _)| a)
                    .collect();
                公共 = Some(新);
            }
        }
    }
    let 前缀 = 公共.unwrap_or_default();
    let 结果: Vec<String> = 行们
        .iter()
        .map(|行| {
            if 行.trim().is_empty() {
                String::new()
            } else {
                行.strip_prefix(&前缀).unwrap_or(行).to_string()
            }
        })
        .collect();
    Ok(值::文本(Rc::from(结果.join("\n").as_str())))
}

/// `缩进(文本, 前缀)` —— 每行（非空行）前面加前缀。
pub(crate) fn 排版_缩进(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 取文本(&实参, 0, "");
    let 前缀 = 取文本(&实参, 1, "  ");
    let 结果: Vec<String> = 文本
        .split('\n')
        .map(|行| {
            if 行.is_empty() {
                String::new()
            } else {
                format!("{}{}", 前缀, 行)
            }
        })
        .collect();
    Ok(值::文本(Rc::from(结果.join("\n").as_str())))
}

pub(crate) fn 建排版() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("折行", "wrap", 排版_折行)
        .函数("填充", "fill", 排版_填充)
        .函数("缩短", "shorten", 排版_缩短)
        .函数("去缩进", "dedent", 排版_去缩进)
        .函数("缩进", "indent", 排版_缩进);
    let _ = 取值 as fn(&[值], usize) -> Option<值>;
    b.完成("排版")
}

#[cfg(test)]
mod 测试 {
    use super::*;
    use crate::虚拟机::虚拟机;

    fn 跑(名: &str, 实参: Vec<值>) -> 值 {
        let mut vm = 虚拟机::新建().unwrap();
        match 名 {
            "折行" => 排版_折行(&mut vm, 实参).unwrap(),
            "填充" => 排版_填充(&mut vm, 实参).unwrap(),
            "缩短" => 排版_缩短(&mut vm, 实参).unwrap(),
            "去缩进" => 排版_去缩进(&mut vm, 实参).unwrap(),
            _ => 排版_缩进(&mut vm, 实参).unwrap(),
        }
    }

    fn 文本列表(v: &值) -> Vec<String> {
        match v {
            值::列表(l) => l
                .borrow()
                .iter()
                .map(|x| match x {
                    值::文本(t) => t.to_string(),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn 文本值(v: &值) -> String {
        match v {
            值::文本(t) => t.to_string(),
            _ => String::new(),
        }
    }

    #[test]
    fn 折行按宽度切() {
        let r = 跑(
            "折行",
            vec![值::文本(Rc::from("一到冬天，谁都愿意在暖和的屋子里待着。" )), 值::整数(10)],
        );
        let 行们 = 文本列表(&r);
        assert_eq!(行们.len(), 2);
        assert_eq!(行们[0], "一到冬天，谁都愿意在");
    }

    #[test]
    fn 填充用换行连接() {
        let r = 跑(
            "填充",
            vec![值::文本(Rc::from("the quick brown fox")), 值::整数(10)],
        );
        assert_eq!(文本值(&r), "the quick\nbrown fox");
    }

    #[test]
    fn 缩短会换占位符() {
        let r = 跑(
            "缩短",
            vec![值::文本(Rc::from("the quick brown fox")), 值::整数(12)],
        );
        assert_eq!(文本值(&r), "the [...]");
        // 中文没有空格分隔，整句算一个词，装不下就只剩占位符（与 CPython 一致）
        let r2 = 跑(
            "缩短",
            vec![值::文本(Rc::from("这是一个很长的句子")), 值::整数(8)],
        );
        assert_eq!(文本值(&r2), "[...]");
    }

    #[test]
    fn 去缩进() {
        let r = 跑(
            "去缩进",
            vec![值::文本(Rc::from("    甲\n      乙\n    丙"))],
        );
        assert_eq!(文本值(&r), "甲\n  乙\n丙");
    }

    #[test]
    fn 缩进() {
        let r = 跑(
            "缩进",
            vec![值::文本(Rc::from("甲\n\n乙")), 值::文本(Rc::from(">> "))],
        );
        assert_eq!(文本值(&r), ">> 甲\n\n>> 乙");
    }
}
