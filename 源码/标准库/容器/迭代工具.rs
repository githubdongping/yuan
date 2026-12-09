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

#[path = "迭代工具_补全.rs"]
mod 迭代工具_补全;
pub(crate) use 迭代工具_补全::*;
