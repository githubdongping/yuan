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

/// 分位数 quantile(序列, q)：q 取 0 到 1 之间，按线性插值求分位点。
///
/// 例：quantile([1, 2, 3, 4], 0.5) = 2.5。
pub(crate) fn 统计_中位数分组(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有中位数"));
    }
    let 间隔 = match 实参.get(1) {
        None | Some(值::空) => 1.0,
        Some(_) => 数值实参(&实参, 1)?,
    };
    if !(间隔 > 0.0) {
        return Err(运行时错误::新建("ValueError", "中位数分组：间隔必须大于 0"));
    }
    值集.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = 值集.len() as f64;
    let 中位 = 值集[值集.len() / 2];
    let 下界 = 中位 - 间隔 / 2.0;
    let 在中位之前 = 值集.iter().filter(|v| **v < 中位).count();
    let 不超过中位 = 值集.iter().filter(|v| **v <= 中位).count();
    let 频数 = (不超过中位 - 在中位之前) as f64;
    if 频数 == 0.0 {
        return Ok(值::浮点(下界));
    }
    Ok(值::浮点(
        下界 + 间隔 * (n / 2.0 - 在中位之前 as f64) / 频数,
    ))
}

pub(crate) fn 统计_分位数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    let q = 数值实参(&实参, 1)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有分位数"));
    }
    if !(0.0..=1.0).contains(&q) {
        return Err(运行时错误::新建("ValueError", "分位数：q 必须在 0 到 1 之间"));
    }
    值集.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = 值集.len();
    if n == 1 {
        return Ok(统计数值(值集[0]));
    }
    let 位置 = q * (n - 1) as f64;
    let 下标 = 位置.floor() as usize;
    let 比例 = 位置 - 下标 as f64;
    let 结果 = if 下标 + 1 >= n {
        值集[n - 1]
    } else {
        值集[下标] + 比例 * (值集[下标 + 1] - 值集[下标])
    };
    Ok(统计数值(结果))
}

/// 几何平均 geometric_mean(序列) = (所有数之积) 的 1/n 次方。
///
/// 数值上等价于 exp(Σln(x)/n)，这样既不会连乘溢出，序列里有 0 时也自然得到 0。
/// 与 CPython 的 statistics.geometric_mean 一致：负数报错，0 允许。
pub(crate) fn 统计_几何平均(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建(
            "StatisticsError",
            "几何平均至少需要一个数据",
        ));
    }
    for x in 值集.iter() {
        if *x < 0.0 {
            return Err(运行时错误::新建(
                "StatisticsError",
                "几何平均不接受负数",
            ));
        }
    }
    let mut 对数和 = 0.0f64;
    for x in 值集.iter() {
        if *x == 0.0 {
            // 有一个 0，积就是 0。
            return Ok(统计数值(0.0));
        }
        对数和 += x.ln();
    }
    Ok(统计数值((对数和 / 值集.len() as f64).exp()))
}

/// 调和平均 harmonic_mean(序列) = n / (1/x₁ + 1/x₂ + …)。
///
/// 与 CPython 的 statistics.harmonic_mean 一致：负数报错。
/// 已知差异：序列里有 0 时 CPython 会抛 ZeroDivisionError，这里按 0 处理返回 0。
pub(crate) fn 统计_调和平均(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建(
            "StatisticsError",
            "调和平均至少需要一个数据",
        ));
    }
    for x in 值集.iter() {
        if *x < 0.0 {
            return Err(运行时错误::新建(
                "StatisticsError",
                "调和平均不接受负数",
            ));
        }
    }
    let 倒数和 = 值集.iter().map(|x| 1.0 / x).sum::<f64>();
    if 倒数和.is_infinite() {
        // 序列里有 0，倒数求和成了无穷，这里按 0 处理（与 CPython 的 ZeroDivisionError 有差异）。
        return Ok(统计数值(0.0));
    }
    Ok(统计数值(值集.len() as f64 / 倒数和))
}

/// 线性回归 linear_regression(x列, y列) = (斜率, 截距)。
///
/// 至少要两个点，且 x 不能全都相同。
pub(crate) fn 统计_线性回归(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    let y值集 = 统计值(虚拟机, &取实参(&实参, 1)?)?;
    if x值集.len() != y值集.len() {
        return Err(运行时错误::新建(
            "ValueError",
            "线性回归：x 与 y 的点数必须相同",
        ));
    }
    if x值集.len() < 2 {
        return Err(运行时错误::新建(
            "StatisticsError",
            "线性回归至少需要两个数据点",
        ));
    }
    let n = x值集.len() as f64;
    let x均值 = x值集.iter().sum::<f64>() / n;
    let y均值 = y值集.iter().sum::<f64>() / n;
    let mut 分子 = 0.0f64;
    let mut 分母 = 0.0f64;
    for i in 0..x值集.len() {
        let 偏差x = x值集[i] - x均值;
        分子 += 偏差x * (y值集[i] - y均值);
        分母 += 偏差x * 偏差x;
    }
    if 分母 == 0.0 {
        return Err(运行时错误::新建(
            "StatisticsError",
            "线性回归：x 的取值不能全都相同",
        ));
    }
    let 斜率 = 分子 / 分母;
    let 截距 = y均值 - 斜率 * x均值;
    Ok(值::元组(std::rc::Rc::new(vec![
        浮点值(斜率),
        浮点值(截距),
    ])))
}

/// 中间偏下 median_low：偶数个时取较小的那个中间值。
pub(crate) fn 统计_中间偏下(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有中位数"));
    }
    值集.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(统计数值(值集[(值集.len() - 1) / 2]))
}

/// 中间偏上 median_high：偶数个时取较大的那个中间值。
pub(crate) fn 统计_中间偏上(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 值集 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    if 值集.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有中位数"));
    }
    值集.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(统计数值(值集[值集.len() / 2]))
}

/// 多个众数 multimode：按首次出现顺序返回所有频次最高的值。
pub(crate) fn 统计_多个众数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目: Vec<值> = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    if 项目.is_empty() {
        return Err(运行时错误::新建("StatisticsError", "空序列没有众数"));
    }
    let mut 计数: Vec<(值, usize)> = Vec::new();
    for v in &项目 {
        match 计数.iter_mut().find(|(k, _)| k == v) {
            Some((_, n)) => *n += 1,
            None => 计数.push((v.clone(), 1)),
        }
    }
    let 最高 = 计数.iter().map(|(_, n)| *n).max().unwrap_or(0);
    Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(
        计数
            .into_iter()
            .filter(|(_, n)| *n == 最高)
            .map(|(v, _)| v)
            .collect::<Vec<值>>(),
    ))))
}

/// 协方差 covariance：样本协方差，分母是 n-1。
pub(crate) fn 统计_协方差(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    let 乙 = 统计值(虚拟机, &取实参(&实参, 1)?)?;
    if 甲.len() != 乙.len() {
        return Err(运行时错误::新建(
            "StatisticsError",
            "协方差：两个序列长度必须相同",
        ));
    }
    if 甲.len() < 2 {
        return Err(运行时错误::新建(
            "StatisticsError",
            "协方差：至少要两个数据点",
        ));
    }
    let 甲均 = 甲.iter().sum::<f64>() / 甲.len() as f64;
    let 乙均 = 乙.iter().sum::<f64>() / 乙.len() as f64;
    let 和: f64 = 甲
        .iter()
        .zip(乙.iter())
        .map(|(a, b)| (a - 甲均) * (b - 乙均))
        .sum();
    Ok(值::浮点(和 / (甲.len() - 1) as f64))
}

/// 相关系数 correlation：皮尔逊相关系数（样本标准差归一）。
pub(crate) fn 统计_相关系数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 统计值(虚拟机, &取实参(&实参, 0)?)?;
    let 乙 = 统计值(虚拟机, &取实参(&实参, 1)?)?;
    if 甲.len() != 乙.len() {
        return Err(运行时错误::新建(
            "StatisticsError",
            "相关系数：两个序列长度必须相同",
        ));
    }
    if 甲.len() < 2 {
        return Err(运行时错误::新建(
            "StatisticsError",
            "相关系数：至少要两个数据点",
        ));
    }
    let 甲均 = 甲.iter().sum::<f64>() / 甲.len() as f64;
    let 乙均 = 乙.iter().sum::<f64>() / 乙.len() as f64;
    let mut 甲差 = 0.0;
    let mut 乙差 = 0.0;
    let mut 交叉 = 0.0;
    for (a, b) in 甲.iter().zip(乙.iter()) {
        甲差 += (a - 甲均) * (a - 甲均);
        乙差 += (b - 乙均) * (b - 乙均);
        交叉 += (a - 甲均) * (b - 乙均);
    }
    if 甲差 == 0.0 || 乙差 == 0.0 {
        return Err(运行时错误::新建(
            "StatisticsError",
            "相关系数：序列里全是同一个值，算不出相关系数",
        ));
    }
    Ok(值::浮点(交叉 / (甲差 * 乙差).sqrt()))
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
    b.函数("中间偏下", "median_low", 统计_中间偏下);
    b.函数("中间偏上", "median_high", 统计_中间偏上);
    b.函数("多个众数", "multimode", 统计_多个众数);
    b.函数("协方差", "covariance", 统计_协方差);
    b.函数("相关系数", "correlation", 统计_相关系数);
    b.函数("分位数", "quantile", 统计_分位数);
    b.函数("中位数分组", "median_grouped", 统计_中位数分组);
    b.函数("几何平均", "geometric_mean", 统计_几何平均);
    b.函数("调和平均", "harmonic_mean", 统计_调和平均);
    b.函数("线性回归", "linear_regression", 统计_线性回归);
    b.完成("统计")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 列表(项目: &[f64]) -> 值 {
        列表值(项目.iter().map(|x| 浮点值(*x)).collect())
    }

    fn 接近(实际: f64, 期望: f64, 容差: f64) -> bool {
        (实际 - 期望).abs() <= 容差
    }

    #[test]
    fn 分位数线性插值正确() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 序列 = 列表(&[1.0, 2.0, 3.0, 4.0]);
        let 结果 = 统计_分位数(&mut 虚拟机, vec![序列.clone(), 浮点值(0.5)]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 2.5, 1e-12));
        let 结果 = 统计_分位数(&mut 虚拟机, vec![序列.clone(), 浮点值(0.0)]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 1.0, 1e-12));
        let 结果 = 统计_分位数(&mut 虚拟机, vec![序列, 浮点值(1.0)]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 4.0, 1e-12));
        // q 越界要报错
        assert!(统计_分位数(&mut 虚拟机, vec![列表(&[1.0]), 浮点值(1.5)]).is_err());
    }

    #[test]
    fn 几何平均正确() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 结果 = 统计_几何平均(&mut 虚拟机, vec![列表(&[1.0, 2.0, 4.0])]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 2.0, 1e-12));
        let 结果 = 统计_几何平均(&mut 虚拟机, vec![列表(&[2.0, 8.0])]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 4.0, 1e-12));
        // 空序列与负数都要报错
        assert!(统计_几何平均(&mut 虚拟机, vec![列表(&[])]).is_err());
        assert!(统计_几何平均(&mut 虚拟机, vec![列表(&[-1.0, 2.0])]).is_err());
    }

    #[test]
    fn 调和平均正确() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 结果 = 统计_调和平均(&mut 虚拟机, vec![列表(&[1.0, 2.0, 4.0])]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 1.714_285_714_285_714_2, 1e-12));
        let 结果 = 统计_调和平均(&mut 虚拟机, vec![列表(&[2.0, 2.0])]).unwrap();
        assert!(接近(结果.取数值().unwrap().取浮点(), 2.0, 1e-12));
        assert!(统计_调和平均(&mut 虚拟机, vec![列表(&[])]).is_err());
        assert!(统计_调和平均(&mut 虚拟机, vec![列表(&[-1.0, 2.0])]).is_err());
    }

    #[test]
    fn 线性回归正确() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 结果 = 统计_线性回归(
            &mut 虚拟机,
            vec![列表(&[1.0, 2.0, 3.0]), 列表(&[2.0, 4.0, 6.0])],
        )
        .unwrap();
        match 结果 {
            值::元组(对) => {
                let 对项 = 对.as_ref().clone();
                assert!(接近(对项[0].取数值().unwrap().取浮点(), 2.0, 1e-12));
                assert!(接近(对项[1].取数值().unwrap().取浮点(), 0.0, 1e-12));
            }
            其他 => panic!("线性回归应当返回二元组，却得到 {}", 其他.类型名()),
        }
        // 点数不足要报错
        assert!(统计_线性回归(&mut 虚拟机, vec![列表(&[1.0]), 列表(&[2.0])]).is_err());
        // x 全同要报错
        assert!(统计_线性回归(
            &mut 虚拟机,
            vec![列表(&[1.0, 1.0]), 列表(&[2.0, 3.0])]
        )
        .is_err());
    }
}

