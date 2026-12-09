// —— 统计（statistics 的常用函数） ——

use super::*;
pub(crate) fn 统计值(虚拟机: &mut 虚拟机, v: &值) -> Result<Vec<f64>, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(v)?;
    let mut 输出 = Vec::with_capacity(项目.len());
    for 迭代项 in &项目 {
        let f = match 迭代项 {
            值::整数(i) => *i as f64,
            值::浮点(f) => *f,
            值::布尔(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    "统计函数只接受数值序列",
                ))
            }
        };
        输出.push(f);
    }
    Ok(输出)
}

pub(crate) fn 统计数值(x: f64) -> 值 {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.2e18 {
        值::整数(x as i64)
    } else {
        值::浮点(x)
    }
}

pub(crate) fn 统计_平均值(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有平均值"));
    }
    Ok(统计数值(值集.iter().sum::<f64>() / 值集.len() as f64))
}

pub(crate) fn 统计_中位数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有中位数"));
    }
    值集.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = 值集.len();
    if n % 2 == 1 {
        Ok(统计数值(值集[n / 2]))
    } else {
        Ok(统计数值((值集[n / 2 - 1] + 值集[n / 2]) / 2.0))
    }
}

pub(crate) fn 统计_方差(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.len() < 2 {
        return Err(运行时错误::新建("StatisticsError", "方差至少需要两个数据"));
    }
    let 平均值 = 值集.iter().sum::<f64>() / 值集.len() as f64;
    let 状态集值: f64 = 值集.iter().map(|x| (x - 平均值) * (x - 平均值)).sum();
    Ok(统计数值(状态集值 / (值集.len() - 1) as f64))
}

pub(crate) fn 统计_总体方差(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "总体方差至少需要一个数据"));
    }
    let 平均值 = 值集.iter().sum::<f64>() / 值集.len() as f64;
    let 状态集值: f64 = 值集.iter().map(|x| (x - 平均值) * (x - 平均值)).sum();
    Ok(统计数值(状态集值 / 值集.len() as f64))
}

pub(crate) fn 统计_标准差(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 统计_方差(虚拟机, 实参)? {
        值::浮点(f) => Ok(值::浮点(f.sqrt())),
        值::整数(i) => Ok(值::浮点((i as f64).sqrt())),
        _ => Err(运行时错误::新建("StatisticsError", "标准差计算失败")),
    }
}

pub(crate) fn 统计_总体标准差(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 统计_总体方差(虚拟机, 实参)? {
        值::浮点(f) => Ok(值::浮点(f.sqrt())),
        值::整数(i) => Ok(值::浮点((i as f64).sqrt())),
        _ => Err(运行时错误::新建("StatisticsError", "总体标准差计算失败")),
    }
}

pub(crate) fn 统计_众数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目: Vec<值> = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    if 项目.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有众数"));
    }
    let mut 最优值: Option<(值, usize)> = None;
    for v in &项目 {
        let n = 项目.iter().filter(|x| *x == v).count();
        if 最优值.as_ref().map(|(_, b)| n > *b).unwrap_or(true) {
            最优值 = Some((v.clone(), n));
        }
    }
    Ok(最优值.map(|(v, _)| v).unwrap_or(值::空))
}

pub(crate) fn 建统计() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("平均值", "mean", 统计_平均值);
    b.函数("中位数", "median", 统计_中位数);
    b.函数("众数", "mode", 统计_众数);
    b.函数("方差", "variance", 统计_方差);
    b.函数("总体方差", "pvariance", 统计_总体方差);
    b.函数("标准差", "stdev", 统计_标准差);
    b.函数("总体标准差", "pstdev", 统计_总体标准差);
    b.完成("统计")
}
