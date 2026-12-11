/// 按键把连续相同的元素分组。
use super::*;
pub(crate) fn 迭代工具_分组连续(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let 键值函数 = 实参.get(1).cloned();
    let mut 输出: Vec<值> = Vec::new();
    let mut 键值: Option<值> = None;
    let mut 分组值: Vec<值> = Vec::new();
    fn 完成(键值: 值, 分组值: &mut Vec<值>, 输出: &mut Vec<值>) {
        let 项目 = 值::元组(Rc::new(std::mem::take(分组值)));
        输出.push(值::元组(Rc::new(vec![键值, 项目])));
    }
    for 条目值 in 项目 {
        let k = match &键值函数 {
            Some(f) => 虚拟机.调用值(f, vec![条目值.clone()], vec![])?,
            None => 条目值.clone(),
        };
        let 相同值 = match &键值 {
            Some(当前) => *当前 == k,
            None => false,
        };
        if 相同值 {
            分组值.push(条目值);
        } else {
            if let Some(当前) = 键值.take() {
                完成(当前, &mut 分组值, &mut 输出);
            }
            键值 = Some(k);
            分组值.clear();
            分组值.push(条目值);
        }
    }
    if let Some(当前) = 键值 {
        完成(当前, &mut 分组值, &mut 输出);
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_循环(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let n = match 实参.get(1) {
        Some(值::空) | None => 1i64,
        Some(v) => v.取整数().unwrap_or(0),
    };
    let mut 输出: Vec<值> = Vec::new();
    for _ in 0..n {
        输出.extend(来源值.iter().cloned());
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_取到(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 谓词值 = 取实参(&实参, 0)?;
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出: Vec<值> = Vec::new();
    for v in 来源值 {
        let t = 虚拟机.调用值(&谓词值, vec![v.clone()], vec![])?;
        if !t.为真() { break; }
        输出.push(v);
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_丢弃到(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 谓词值 = 取实参(&实参, 0)?;
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出: Vec<值> = Vec::new();
    let mut 已丢弃 = false;
    for v in 来源值 {
        if !已丢弃 {
            let t = 虚拟机.调用值(&谓词值, vec![v.clone()], vec![])?;
            if t.为真() { continue; }
            已丢弃 = true;
        }
        输出.push(v);
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_配对(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut 输出: Vec<值> = Vec::new();
    for w in 来源值.windows(2) {
        输出.push(值::元组(std::rc::Rc::new(vec![w[0].clone(), w[1].clone()])));
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_分叉(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let n = match 实参.get(1) {
        Some(值::空) | None => 2i64,
        Some(v) => v.取整数().unwrap_or(2),
    }
    .max(0);
    let mut 输出: Vec<值> = Vec::new();
    for _ in 0..n {
        输出.push(序列迭代(来源值.clone()));
    }
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
}

pub(crate) fn 迭代工具_过滤假(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 谓词值 = 取实参(&实参, 0)?;
    let 来源值 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出: Vec<值> = Vec::new();
    for v in 来源值 {
        let t = 虚拟机.调用值(&谓词值, vec![v.clone()], vec![])?;
        if !t.为真() {
            输出.push(v);
        }
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 迭代工具_压缩选择(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let 选择器值 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出: Vec<值> = Vec::new();
    for (d, s) in 数据.into_iter().zip(选择器值.into_iter()) {
        if s.为真() {
            输出.push(d);
        }
    }
    Ok(序列迭代(输出))
}

pub(crate) fn 建迭代工具() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("链", "chain", 迭代工具_链);
    b.函数("切片迭代", "islice", 迭代工具_切片);
    b.函数("重复", "repeat", 迭代工具_重复);
    b.函数("累加", "accumulate", 迭代工具_累加);
    b.函数("压缩", "zip_longest", 迭代工具_压缩);
    b.函数("组合", "combinations", 迭代工具_组合);
    b.函数("排列", "permutations", 迭代工具_排列);
    b.函数("乘积", "product", 迭代工具_乘积);
    b.函数("星图", "starmap", 迭代工具_星图);
    b.函数("循环", "cycle", 迭代工具_循环);
    b.函数("取到", "takewhile", 迭代工具_取到);
    b.函数("丢弃到", "dropwhile", 迭代工具_丢弃到);
    b.函数("分组连续", "groupby", 迭代工具_分组连续);
    b.函数("配对", "pairwise", 迭代工具_配对);
    b.函数("分叉", "tee", 迭代工具_分叉);
    b.函数("过滤假", "filterfalse", 迭代工具_过滤假);
    b.函数("压缩选择", "compress", 迭代工具_压缩选择);
    b.函数("组合可重复", "combinations_with_replacement", 迭代工具_组合可重复);
    b.函数("分批", "batched", 迭代工具_分批);
    b.完成("迭代工具")
}



// —— 迭代工具（itertools 的核心部分） ——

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

/// 迭代工具的补充项：可重复组合、分批。

/// `组合可重复(可迭代, r)` —— 与 `组合` 相同，但同一个元素可以重复取。
pub(crate) fn 迭代工具_组合可重复(
    虚拟机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let r = 整数实参(&实参, 1)?;
    if r < 0 {
        return Ok(序列迭代(Vec::new()));
    }
    let r = r as usize;
    let n = 项目.len();
    let mut 输出 = Vec::new();
    if r == 0 {
        输出.push(值::元组(Rc::new(Vec::new())));
        return Ok(序列迭代(输出));
    }
    if n == 0 {
        return Ok(序列迭代(Vec::new()));
    }
    let mut 下标 = vec![0usize; r];
    loop {
        输出.push(值::元组(Rc::new(
            下标.iter().map(|i| 项目[*i].clone()).collect(),
        )));
        let mut i = r - 1;
        loop {
            if 下标[i] + 1 < n {
                下标[i] += 1;
                for j in (i + 1)..r {
                    下标[j] = 下标[i];
                }
                break;
            }
            if i == 0 {
                return Ok(序列迭代(输出));
            }
            i -= 1;
        }
    }
}

/// `分批(可迭代, n)` —— 每 n 个元素一组，最后一组可能不满。
pub(crate) fn 迭代工具_分批(
    虚拟机: &mut 虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let n = 整数实参(&实参, 1)?;
    if n < 1 {
        return Err(运行时错误::新建("ValueError", "分批 的个数必须至少是 1"));
    }
    let n = n as usize;
    let mut 输出 = Vec::new();
    let mut 行: Vec<值> = Vec::new();
    for 条目值 in 项目 {
        行.push(条目值);
        if 行.len() == n {
            输出.push(值::元组(Rc::new(std::mem::take(&mut 行))));
        }
    }
    if !行.is_empty() {
        输出.push(值::元组(Rc::new(行)));
    }
    Ok(序列迭代(输出))
}
