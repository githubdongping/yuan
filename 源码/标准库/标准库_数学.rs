// -- 数学 ---------------------------------------------------------------

use super::*;
pub(crate) fn 数学_平方根(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    if x < 0.0 {
        return Err(运行时错误::新建("ValueError", "开方：不能对负数开平方"));
    }
    Ok(浮点值(x.sqrt()))
}

pub(crate) fn 数学_乘方(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.powf(数值实参(&实参, 1)?)))
}

pub(crate) fn 数学_截断(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.first() {
        Some(v @ 值::整数(_)) => Ok(v.clone()),
        Some(值::浮点(x)) => {
            if x.is_nan() {
                return Err(运行时错误::新建("ValueError", "截断：无法把 NaN 转成整数"));
            }
            if x.is_infinite() {
                return Err(运行时错误::新建("OverflowError", "截断：无法把无穷大转成整数"));
            }
            let 截断值 = x.trunc();
            if 截断值.abs() < 9.2e18 {
                Ok(值::整数(截断值 as i64))
            } else {
                Ok(浮点值(截断值))
            }
        }
        Some(v) => Ok(浮点值(数值实参(&[v.clone()], 0)?.trunc())),
        None => Err(运行时错误::新建("TypeError", "截断：需要 1 个参数")),
    }
}

pub(crate) fn 数学_向上取整(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数值实参(&实参, 0)?.ceil() as i64))
}

pub(crate) fn 数学_向下取整(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数值实参(&实参, 0)?.floor() as i64))
}

pub(crate) fn 数学_绝对值(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.abs()))
}

pub(crate) fn 数学_对数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    let 基准 = if 实参.len() > 1 { Some(数值实参(&实参, 1)?) } else { None };
    if x <= 0.0 {
        return Err(运行时错误::新建("ValueError", "对数：参数必须为正数"));
    }
    Ok(浮点值(match 基准 {
        Some(b) => x.ln() / b.ln(),
        None => x.ln(),
    }))
}

pub(crate) fn 数学_对数2(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    if x <= 0.0 {
        return Err(运行时错误::新建("ValueError", "对数：参数必须为正数"));
    }
    Ok(浮点值(x.log2()))
}

pub(crate) fn 数学_对数10(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    if x <= 0.0 {
        return Err(运行时错误::新建("ValueError", "对数：参数必须为正数"));
    }
    Ok(浮点值(x.log10()))
}

pub(crate) fn 数学_正弦(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.sin()))
}

pub(crate) fn 数学_余弦(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.cos()))
}

pub(crate) fn 数学_正切(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.tan()))
}

pub(crate) fn 数学_反正弦(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.asin()))
}

pub(crate) fn 数学_反余弦(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.acos()))
}

pub(crate) fn 数学_反正切(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.atan()))
}

pub(crate) fn 数学_反正切2(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.atan2(数值实参(&实参, 1)?)))
}

pub(crate) fn 数学_斜边(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.hypot(数值实参(&实参, 1)?)))
}

pub(crate) fn 数学_角度(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.to_degrees()))
}

pub(crate) fn 数学_弧度(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.to_radians()))
}

pub(crate) fn 数学_最大公约数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut a = 整数实参(&实参, 0)?.abs();
    let mut b = 整数实参(&实参, 1)?.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    Ok(值::整数(a))
}

pub(crate) fn 数学_阶乘(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    if n < 0 {
        return Err(运行时错误::新建("ValueError", "阶乘：参数不能为负数"));
    }
    let mut 累加器: i64 = 1;
    for i in 2..=n {
        累加器 = 累加器.saturating_mul(i);
    }
    Ok(值::整数(累加器))
}

pub(crate) fn 数学_有限(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(数值实参(&实参, 0)?.is_finite()))
}

pub(crate) fn 数学_非数值(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(数值实参(&实参, 0)?.is_nan()))
}

pub(crate) fn 数学_无穷(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(数值实参(&实参, 0)?.is_infinite()))
}

/// 指数。
pub(crate) fn 数学_指数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.exp()))
}

/// 伽马函数（Lanczos 近似，与 CPython 的 lgamma 同量级精度）。
pub(crate) fn 数学_伽马(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    if x == 0.0 || (x < 0.0 && x.fract() == 0.0) {
        return Err(运行时错误::新建("ValueError", "math domain error"));
    }
    let g = 伽马近似(x);
    // 整数值的阶乘在 Lanczos 近似下会有 1e-15 量级的偏差，贴近整数时取整，
    // 与 CPython（tgamma）的 `gamma(5) == 24.0` 一致。
    let r = g.round();
    if (g - r).abs() <= 1e-12 * g.abs().max(1.0) {
        return Ok(浮点值(r));
    }
    Ok(浮点值(g))
}

pub(crate) fn 伽马近似(x: f64) -> f64 {
    const 哈希G表: f64 = 7.0;
    const 哈希常量表: [f64; 9] = [
        0.999_999_999_999_809_93,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * 伽马近似(1.0 - x));
    }
    let x = x - 1.0;
    let mut a = 哈希常量表[0];
    let t = x + 哈希G表 + 0.5;
    for (i, c) in 哈希常量表.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    std::f64::consts::TAU.sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// 精确求和（Kahan 补偿，`数学.fsum([0.1, 0.2, 0.3]) == 0.6`）。
pub(crate) fn 数学_精确求和(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 取迭代项(虚拟机, 实参.get(0).ok_or_else(|| 运行时错误::新建("TypeError", "精确求和 需要一个可迭代对象"))?)?;
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    for 迭代项 in &项目 {
        let x = 迭代项.取数值().map(|n| n.取浮点()).ok_or_else(|| 运行时错误::新建("TypeError", "精确求和 的元素必须是数值"))?;
        let y = x - c;
        let t = s + y;
        c = (t - s) - y;
        s = t;
    }
    Ok(浮点值(s))
}

pub(crate) fn 建数学() -> 值 {
    let mut b = 模块构建器::新建();
    b.值("圆周率", "pi", 浮点值(std::f64::consts::PI))
        .值("自然常数", "e", 浮点值(std::f64::consts::E))
        .值("无穷", "inf", 浮点值(f64::INFINITY))
        .值("非数值", "nan", 浮点值(f64::NAN))
        .值("二倍圆周率", "tau", 浮点值(std::f64::consts::TAU))
        .函数("开方", "sqrt", 数学_平方根)
        .函数("幂", "pow", 数学_乘方)
        .函数("截断", "trunc", 数学_截断)
        .函数("向上取整", "ceil", 数学_向上取整)
        .函数("向下取整", "floor", 数学_向下取整)
        .函数("绝对值", "fabs", 数学_绝对值)
        .函数("对数", "log", 数学_对数)
        .函数("以二为底对数", "log2", 数学_对数2)
        .函数("以十为底对数", "log10", 数学_对数10)
        .函数("正弦", "sin", 数学_正弦)
        .函数("余弦", "cos", 数学_余弦)
        .函数("正切", "tan", 数学_正切)
        .函数("反正弦", "asin", 数学_反正弦)
        .函数("反余弦", "acos", 数学_反余弦)
        .函数("反正切", "atan", 数学_反正切)
        .函数("反正切2", "atan2", 数学_反正切2)
        .函数("勾股", "hypot", 数学_斜边)
        .函数("度转弧度", "radians", 数学_弧度)
        .函数("弧度转度", "degrees", 数学_角度)
        .函数("最大公约数", "最大公因数", 数学_最大公约数)
        .函数("阶乘", "factorial", 数学_阶乘)
        .函数("是否有限", "isfinite", 数学_有限)
        .函数("是否非数值", "isnan", 数学_非数值)
        .函数("是否无穷", "isinf", 数学_无穷)
        .函数("是否近似", "isclose", 数学_相等近似)
        .函数("整数开方", "isqrt", 数学_整数开方)
        .函数("组合数", "comb", 数学_组合数)
        .函数("排列数", "perm", 数学_排列数)
        .函数("连乘", "prod", 数学_连乘)
        .函数("浮点余数", "fmod", 数学_浮点余数)
        .函数("复制符号", "copysign", 数学_复制符号)
        .函数("欧几里得距离", "dist", 数学_欧几里得距离)
        .函数("最小公倍数", "lcm", 数学_最小公倍数)
        .函数("对数1加", "log1p", 数学_对数1加)
        .函数("自然幂减一", "expm1", 数学_自然幂减一)
        .函数("指数", "exp", 数学_指数)
        .函数("伽马", "gamma", 数学_伽马)
        .函数("精确求和", "fsum", 数学_精确求和);
    b.完成("数学")
}
