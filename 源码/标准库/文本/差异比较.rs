//! 差异比较：`difflib` 的相似度子集（`ratio` / `get_close_matches`）。
use std::rc::Rc;

use crate::标准库::公共::{浮点值, 取实参, 字符串, 文本值};
use crate::错误::运行时错误;
use crate::值模块::值;
use crate::虚拟机::虚拟机;

/// 两个字符序列的最长公共子序列长度（动态规划，按字符比）。
fn 最长公共长度(甲: &[char], 乙: &[char]) -> usize {
    let n = 甲.len();
    let m = 乙.len();
    if n == 0 || m == 0 {
        return 0;
    }
    let mut 上一行 = vec![0u32; m + 1];
    let mut 本行 = vec![0u32; m + 1];
    for i in 1..=n {
        for j in 1..=m {
            本行[j] = if 甲[i - 1] == 乙[j - 1] {
                上一行[j - 1] + 1
            } else {
                上一行[j].max(本行[j - 1])
            };
        }
        std::mem::swap(&mut 上一行, &mut 本行);
        for v in 本行.iter_mut() {
            *v = 0;
        }
    }
    上一行[m] as usize
}

/// `difflib.SequenceMatcher(None, 甲, 乙).ratio()`：2 * 匹配数 / 总长度。
fn 比值(甲: &[char], 乙: &[char]) -> f64 {
    let 总 = 甲.len() + 乙.len();
    if 总 == 0 {
        return 1.0;
    }
    2.0 * (最长公共长度(甲, 乙) as f64) / (总 as f64)
}

pub(crate) fn 差异_相似度(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 字符串(&实参, 0)?;
    let 乙 = 字符串(&实参, 1)?;
    let 甲字符: Vec<char> = 甲.chars().collect();
    let 乙字符: Vec<char> = 乙.chars().collect();
    Ok(浮点值(比值(&甲字符, &乙字符)))
}

pub(crate) fn 差异_是否接近(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 字符串(&实参, 0)?;
    let 乙 = 字符串(&实参, 1)?;
    let 甲字符: Vec<char> = 甲.chars().collect();
    let 乙字符: Vec<char> = 乙.chars().collect();
    let mut 阈值 = 0.6f64;
    if let Some(阈值值) = 实参.get(2) {
        match 阈值值 {
            值::浮点(f) => 阈值 = *f,
            值::整数(i) => 阈值 = *i as f64,
            值::布尔(b) => 阈值 = if *b { 1.0 } else { 0.0 },
            其它 => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("是否接近：阈值得是数字，却得到 {}", 其它.类型名()),
                ))
            }
        }
    }
    Ok(值::布尔(比值(&甲字符, &乙字符) >= 阈值))
}

pub(crate) fn 差异_最佳匹配(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 词 = 字符串(&实参, 0)?;
    let 候选值 = 取实参(&实参, 1)?;
    let 候选: Vec<String> = match &候选值 {
        值::列表(l) => l
            .borrow()
            .iter()
            .map(|v| match v {
                值::文本(s) => Ok(s.to_string()),
                其它 => Err(运行时错误::新建(
                    "TypeError",
                    format!("最佳匹配：候选里得是文本，却得到 {}", 其它.类型名()),
                )),
            })
            .collect::<Result<Vec<String>, 运行时错误>>()?,
        值::元组(t) => t
            .as_ref()
            .iter()
            .map(|v| match v {
                值::文本(s) => Ok(s.to_string()),
                其它 => Err(运行时错误::新建(
                    "TypeError",
                    format!("最佳匹配：候选里得是文本，却得到 {}", 其它.类型名()),
                )),
            })
            .collect::<Result<Vec<String>, 运行时错误>>()?,
        其它 => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("最佳匹配：候选得是列表或元组，却得到 {}", 其它.类型名()),
            ))
        }
    };
    let 个数值 = match 实参.get(2) {
        Some(值::整数(n)) => *n,
        Some(值::空) | None => 3,
        Some(其它) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("最佳匹配：个数得是整数，却得到 {}", 其它.类型名()),
            ))
        }
    };
    let 阈值值 = match 实参.get(3) {
        Some(值::浮点(f)) => *f,
        Some(值::整数(i)) => *i as f64,
        Some(值::空) | None => 0.6,
        Some(其它) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("最佳匹配：阈值得是数字，却得到 {}", 其它.类型名()),
            ))
        }
    };
    let 词字符: Vec<char> = 词.chars().collect();
    let mut 结果: Vec<(f64, String)> = Vec::new();
    for 候选词 in 候选 {
        let 候选字符: Vec<char> = 候选词.chars().collect();
        let 比 = 比值(&词字符, &候选字符);
        if 比 >= 阈值值 {
            结果.push((比, 候选词));
        }
    }
    结果.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    结果.truncate(个数值.max(0) as usize);
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        结果
            .into_iter()
            .map(|(_, s)| 文本值(s))
            .collect::<Vec<值>>(),
    ))))
}

pub(crate) fn 建差异比较() -> 值 {
    let mut b = super::模块构建器::新建();
    b.函数("相似度", "ratio", 差异_相似度);
    b.函数("是否接近", "close_match", 差异_是否接近);
    b.函数("最佳匹配", "get_close_matches", 差异_最佳匹配);
    b.完成("差异比较")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 完全一样相似度是一() {
        let a: Vec<char> = "甲乙".chars().collect();
        assert!((比值(&a, &a) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn 相似度按两倍匹配数算() {
        let a: Vec<char> = "abcd".chars().collect();
        let b: Vec<char> = "abxd".chars().collect();
        // 最长公共子序列长度 3，2*3/8
        assert!((比值(&a, &b) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn 都不相同是零() {
        let a: Vec<char> = "甲乙".chars().collect();
        let b: Vec<char> = "丙丁".chars().collect();
        assert_eq!(比值(&a, &b), 0.0);
    }
}
