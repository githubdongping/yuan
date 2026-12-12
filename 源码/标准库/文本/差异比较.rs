//! 差异比较：`difflib` 的相似度子集（`ratio` / `get_close_matches`）。
use std::rc::Rc;

use crate::标准库::公共::{浮点值, 取实参, 字符串, 文本值};
use crate::错误::运行时错误;
use crate::值模块::值;
use crate::虚拟机::虚拟机;

/// `difflib.SequenceMatcher(None, 甲, 乙).ratio()`：2 * 匹配数 / 总长度。
///
/// 用的是真正的「最长匹配块」算法（见 `差异比较_序列匹配.rs`），
/// 不是最长公共子序列 —— 两者结果常常一样，但并不总是。
fn 比值(甲: &[char], 乙: &[char]) -> f64 {
    let 匹配 = super::差异比较_序列匹配::匹配器::<char>::新建(甲.to_vec(), 乙.to_vec(), None);
    匹配.比值()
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
        // CPython 是拿候选当甲、词当乙来比的（`set_seq2(word)` 在前）。
        let 匹配 =
            super::差异比较_序列匹配::匹配器::<char>::新建(候选字符, 词字符.clone(), None);
        if 匹配.真快速比() >= 阈值值 && 匹配.快速比() >= 阈值值 && 匹配.比值() >= 阈值值 {
            结果.push((匹配.比值(), 候选词));
        }
    }
    // 分数高的在前；分数一样时，候选串大的在前（跟 CPython 的 `_nlargest` 一样）。
    结果.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.1.cmp(&a.1))
    });
    结果.truncate(个数值.max(0) as usize);
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        结果
            .into_iter()
            .map(|(_, s)| 文本值(s))
            .collect::<Vec<值>>(),
    ))))
}

/// 一行的差异操作：0 相同、1 删、2 增。
#[derive(Clone, Copy, PartialEq, Eq)]
enum 操作 {
    相同,
    删除,
    增加,
}

fn 拆行(文本: &str) -> Vec<String> {
    if 文本.is_empty() {
        return Vec::new();
    }
    let mut 行: Vec<String> = 文本.split('\n').map(|段| 段.to_string()).collect();
    // 末尾换行会多切出一个空串，与 `splitlines()` 对齐要丢掉它。
    if 文本.ends_with('\n') {
        行.pop();
    }
    行
}

/// 逐行比较，返回操作序列（与 `difflib.SequenceMatcher.get_opcodes` 同构）。
fn 逐行操作(甲: &[String], 乙: &[String]) -> Vec<(操作, usize, usize, usize, usize)> {
    let n = 甲.len();
    let m = 乙.len();
    let mut 表 = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            表[i][j] = if 甲[i] == 乙[j] {
                表[i + 1][j + 1] + 1
            } else {
                表[i + 1][j].max(表[i][j + 1])
            };
        }
    }
    let mut 输出 = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    // 先记录最长公共子序列的匹配点，再在匹配点之间补增/删块。
    let (mut 起甲, mut 起乙) = (0usize, 0usize);
    while i < n && j < m {
        if 甲[i] == 乙[j] {
            if 起甲 < i || 起乙 < j {
                if 起甲 < i && 起乙 < j {
                    // 两边都有多余行：按先删后增（CPython 也是 delete 在前）
                }
                输出.push((操作::删除, 起甲, i, 起乙, 起乙));
                输出.push((操作::增加, i, i, 起乙, j));
            }
            输出.push((操作::相同, i, i + 1, j, j + 1));
            i += 1;
            j += 1;
            起甲 = i;
            起乙 = j;
        } else if 表[i + 1][j] >= 表[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    if 起甲 < n || 起乙 < m {
        输出.push((操作::删除, 起甲, n, 起乙, 起乙));
        输出.push((操作::增加, n, n, 起乙, m));
    }
    输出
}

/// 与 `difflib._format_range_unified` 一致：长度为 1 只写起点，为 0 写 `起点-1,0`。
fn 区间(起: usize, 数: usize) -> String {
    if 数 == 1 {
        return format!("{}", 起 + 1);
    }
    if 数 == 0 {
        return format!("{},0", 起);
    }
    format!("{},{}", 起 + 1, 数)
}

/// `difflib.unified_diff(甲, 乙, 上下文)`：返回不带行尾换行的差异行列表。
pub(crate) fn 差异_差异行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲文本 = 字符串(&实参, 0)?;
    let 乙文本 = 字符串(&实参, 1)?;
    let 上下文 = match 实参.get(2) {
        Some(值::整数(n)) => (*n).max(0) as usize,
        Some(值::空) | None => 3,
        Some(_) => 3,
    };
    let 名甲 = match 实参.get(3) {
        Some(值::文本(t)) => t.to_string(),
        _ => String::new(),
    };
    let 名乙 = match 实参.get(4) {
        Some(值::文本(t)) => t.to_string(),
        _ => String::new(),
    };
    let 甲行 = 拆行(&甲文本);
    let 乙行 = 拆行(&乙文本);
    let 操作 = 逐行操作(&甲行, &乙行);
    let mut 输出: Vec<String> = Vec::new();
    let 有变化 = 操作
        .iter()
        .any(|(种, _, _, _, _)| !matches!(种, 操作::相同));
    if !有变化 {
        return Ok(值::新建列表(输出.into_iter().map(文本值).collect::<Vec<_>>()));
    }
    输出.push(format!("--- {}", 名甲));
    输出.push(format!("+++ {}", 名乙));
    // 把操作展开成「行 + 前缀」，再按上下文窗口切块。
    struct 行项 {
        前缀: char,
        文本: String,
        甲行号: usize,
        乙行号: usize,
    }
    let mut 项表: Vec<行项> = Vec::new();
    for (种, 甲起, 甲止, 乙起, 乙止) in 操作.iter().copied() {
        match 种 {
            操作::相同 => {
                for k in 0..(甲止 - 甲起) {
                    项表.push(行项 {
                        前缀: ' ',
                        文本: 甲行[甲起 + k].clone(),
                        甲行号: 甲起 + k,
                        乙行号: 乙起 + k,
                    });
                }
            }
            操作::删除 => {
                for k in 甲起..甲止 {
                    项表.push(行项 {
                        前缀: '-',
                        文本: 甲行[k].clone(),
                        甲行号: k,
                        乙行号: 乙起,
                    });
                }
            }
            操作::增加 => {
                for k in 乙起..乙止 {
                    项表.push(行项 {
                        前缀: '+',
                        文本: 乙行[k].clone(),
                        甲行号: 甲起,
                        乙行号: k,
                    });
                }
            }
        }
    }
    // 需要输出的位置：所有变化行，及其前后 `上下文` 行。
    let 长度 = 项表.len();
    let mut 要输出 = vec![false; 长度];
    for (i, 项) in 项表.iter().enumerate() {
        if 项.前缀 != ' ' {
            let 起 = i.saturating_sub(上下文);
            let 止 = (i + 上下文 + 1).min(长度);
            for k in 起..止 {
                要输出[k] = true;
            }
        }
    }
    let mut i = 0usize;
    while i < 长度 {
        if !要输出[i] {
            i += 1;
            continue;
        }
        let 块起 = i;
        let mut 块止 = i;
        while 块止 < 长度 && 要输出[块止] {
            块止 += 1;
        }
        // 块头：甲起行/行数 与 乙起行/行数
        let mut 甲起 = 0usize;
        let mut 乙起 = 0usize;
        let mut 甲数 = 0usize;
        let mut 乙数 = 0usize;
        let mut 首 = true;
        for k in 块起..块止 {
            项表[k].前缀;
            if 项表[k].前缀 != '+' {
                if 首 {
                    甲起 = 项表[k].甲行号;
                }
                甲数 += 1;
            }
            if 项表[k].前缀 != '-' {
                if 首 {
                    乙起 = 项表[k].乙行号;
                }
                乙数 += 1;
            }
            首 = false;
        }
        输出.push(format!(
            "@@ -{} +{} @@",
            区间(甲起, 甲数),
            区间(乙起, 乙数)
        ));
        for k in 块起..块止 {
            输出.push(format!("{}{}", 项表[k].前缀, 项表[k].文本));
        }
        i = 块止;
    }
    Ok(值::新建列表(输出.into_iter().map(文本值).collect::<Vec<_>>()))
}

/// 与 `difflib._format_range_context` 一致。
fn 区间上下文(起: usize, 数: usize) -> String {
    if 数 == 0 {
        return format!("{},0", 起);
    }
    if 数 == 1 {
        return format!("{}", 起 + 1);
    }
    format!("{},{}", 起 + 1, 数)
}

/// 四元组形式的行操作：`' '` 相同、`'-'` 删除、`'+'` 增加、`'!'` 替换。
type 行操作 = (char, usize, usize, usize, usize);

/// 把 LCS 操作里紧挨着的「先删后增」合并成「替换」，与 `difflib` 的操作码对齐。
fn 归并替换(操作: &[(操作, usize, usize, usize, usize)]) -> Vec<行操作> {
    let mut 输出: Vec<行操作> = Vec::new();
    let mut i = 0usize;
    while i < 操作.len() {
        let (种, 甲起, 甲止, 乙起, 乙止) = 操作[i];
        // 空操作没有意义（LCS 收尾时会补一个空删除），直接丢掉。
        if 甲止 == 甲起 && 乙止 == 乙起 {
            i += 1;
            continue;
        }
        if 种 == 操作::删除
            && 甲止 > 甲起
            && i + 1 < 操作.len()
            && 操作[i + 1].0 == 操作::增加
            && 操作[i + 1].1 == 甲止
            && 操作[i + 1].3 == 乙起
            && 操作[i + 1].4 > 操作[i + 1].3
        {
            let 次 = 操作[i + 1];
            输出.push(('!', 甲起, 甲止, 乙起, 次.4));
            i += 2;
            continue;
        }
        let 记号 = match 种 {
            操作::相同 => ' ',
            操作::删除 => '-',
            操作::增加 => '+',
        };
        输出.push((记号, 甲起, 甲止, 乙起, 乙止));
        i += 1;
    }
    // 相邻且首尾相接的同种操作合并成一段（LCS 回溯是一行一条，不合并就切不出上下文组）。
    let mut 合并: Vec<行操作> = Vec::new();
    for 项 in 输出 {
        let 可并 = match 合并.last_mut() {
            Some(前) => 前.0 == 项.0 && 前.2 == 项.1 && 前.4 == 项.3 && 项.0 != '!',
            None => false,
        };
        if 可并 {
            let 前 = 合并.last_mut().unwrap();
            前.2 = 项.2;
            前.4 = 项.4;
            continue;
        }
        合并.push(项);
    }
    合并
}

/// 与 `difflib.SequenceMatcher.get_grouped_opcodes(n)` 同构。
fn 分组(操作: &[行操作], 上下文: usize) -> Vec<Vec<行操作>> {
    let mut 码 = 操作.to_vec();
    if let Some(首) = 码.first_mut() {
        if 首.0 == ' ' {
            首.1 = 首.1.max(首.2.saturating_sub(上下文));
            首.3 = 首.3.max(首.4.saturating_sub(上下文));
        }
    }
    if let Some(尾) = 码.last_mut() {
        if 尾.0 == ' ' {
            尾.2 = 尾.2.min(尾.1 + 上下文);
            尾.4 = 尾.4.min(尾.3 + 上下文);
        }
    }
    let 双倍 = 上下文 + 上下文;
    let mut 组: Vec<行操作> = Vec::new();
    let mut 结果: Vec<Vec<行操作>> = Vec::new();
    for 项 in 码 {
        let (标签, 起甲, 止甲, 起乙, 止乙) = 项;
        if 标签 == ' ' && 止甲 - 起甲 > 双倍 {
            组.push((' ', 起甲, 起甲 + 上下文, 起乙, 起乙 + 上下文));
            结果.push(std::mem::take(&mut 组));
            组.push((
                ' ',
                起甲.max(止甲.saturating_sub(上下文)),
                止甲,
                起乙.max(止乙.saturating_sub(上下文)),
                止乙,
            ));
            continue;
        }
        组.push(项);
    }
    if !组.is_empty() && !(组.len() == 1 && 组[0].0 == ' ') {
        结果.push(组);
    }
    结果
}

/// `difflib.context_diff(甲, 乙, 上下文)`：返回不带行尾换行的差异行列表。
pub(crate) fn 差异_上下文行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲文本 = 字符串(&实参, 0)?;
    let 乙文本 = 字符串(&实参, 1)?;
    let 上下文 = match 实参.get(2) {
        Some(值::整数(n)) => (*n).max(0) as usize,
        _ => 3,
    };
    let 名甲 = match 实参.get(3) {
        Some(值::文本(t)) => t.to_string(),
        _ => String::new(),
    };
    let 名乙 = match 实参.get(4) {
        Some(值::文本(t)) => t.to_string(),
        _ => String::new(),
    };
    let 甲行 = 拆行(&甲文本);
    let 乙行 = 拆行(&乙文本);
    let 码 = 归并替换(&逐行操作(&甲行, &乙行));
    let mut 输出: Vec<String> = Vec::new();
    if !码.iter().any(|(记号, _, _, _, _)| *记号 != ' ') {
        return Ok(值::新建列表(输出.into_iter().map(文本值).collect::<Vec<_>>()));
    }
    输出.push(format!("*** {}", 名甲));
    输出.push(format!("--- {}", 名乙));
    for 组 in 分组(&码, 上下文) {
        let 首 = *组.first().unwrap();
        let 尾 = *组.last().unwrap();
        输出.push("***************".to_string());
        输出.push(format!("*** {} ****", 区间上下文(首.1, 尾.2)));
        let 有删改 = 组.iter().any(|(记号, _, _, _, _)| *记号 == '-' || *记号 == '!');
        if 有删改 {
            for (记号, 起甲, 止甲, _, _) in 组.iter().copied() {
                if 记号 == '+' {
                    continue;
                }
                for k in 起甲..止甲 {
                    输出.push(format!("{} {}", 记号, 甲行[k]));
                }
            }
        }
        输出.push(format!("--- {} ----", 区间上下文(首.3, 尾.4)));
        let 有增改 = 组.iter().any(|(记号, _, _, _, _)| *记号 == '+' || *记号 == '!');
        if 有增改 {
            for (记号, _, _, 起乙, 止乙) in 组.iter().copied() {
                if 记号 == '-' {
                    continue;
                }
                for k in 起乙..止乙 {
                    输出.push(format!("{} {}", 记号, 乙行[k]));
                }
            }
        }
    }
    Ok(值::新建列表(输出.into_iter().map(文本值).collect::<Vec<_>>()))
}

/// `difflib.ndiff(甲, 乙)`：给出可读的逐行差异（`- 行`、`? 标记`、`+ 行`）。
pub(crate) fn 差异_逐行差异(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 文本列表(&实参, 0, "逐行差异")?;
    let 乙 = 文本列表(&实参, 1, "逐行差异")?;
    let 输出 = super::差异比较_序列匹配::逐行比较(&甲, &乙);
    Ok(值::新建列表(输出.into_iter().map(文本值).collect::<Vec<_>>()))
}

/// 取「列表或元组」里的文本元素。
fn 文本列表(实参: &[值], 下标: usize, 名字: &str) -> Result<Vec<String>, 运行时错误> {
    let 原值 = 取实参(实参, 下标)?;
    let 取文本 = |项: &值| -> Result<String, 运行时错误> {
        match 项 {
            值::文本(s) => Ok(s.to_string()),
            其它 => Err(运行时错误::新建(
                "TypeError",
                format!("{}：元素得是文本，却得到 {}", 名字, 其它.类型名()),
            )),
        }
    };
    match &原值 {
        值::列表(表) => 表.borrow().iter().map(取文本).collect(),
        值::元组(表) => 表.as_ref().iter().map(取文本).collect(),
        其它 => Err(运行时错误::新建(
            "TypeError",
            format!("{}：得是列表或元组，却得到 {}", 名字, 其它.类型名()),
        )),
    }
}

pub(crate) fn 建差异比较() -> 值 {
    let mut b = super::模块构建器::新建();
    b.函数("相似度", "ratio", 差异_相似度);
    b.函数("是否接近", "close_match", 差异_是否接近);
    b.函数("最佳匹配", "get_close_matches", 差异_最佳匹配);
    b.函数("差异行", "unified_diff", 差异_差异行);
    b.函数("上下文差异", "context_diff", 差异_上下文行);
    b.函数("逐行差异", "ndiff", 差异_逐行差异);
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
