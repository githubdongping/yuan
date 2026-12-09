/// 迭代工具的补充项：可重复组合、分批。
use super::*;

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
