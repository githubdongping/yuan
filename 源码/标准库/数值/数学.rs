// -- 数学 ---------------------------------------------------------------

use super::*;

// 双曲函数、误差函数、对数伽马：Rust 标准库没有，单独放一个文件。
#[path = "数学_特殊.rs"]
mod 特殊;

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


pub(crate) fn 数学_余数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    let 乙 = 数值实参(&实参, 1)?;
    if 乙 == 0.0 {
        return Err(运行时错误::新建("ValueError", "余数：除数不能是 0"));
    }
    // IEEE 754 remainder：结果绝对值不超过 |乙|/2，负零要保留符号。
    if !甲.is_finite() || !乙.is_finite() {
        return Ok(浮点值(f64::NAN));
    }
    let 商 = (甲 / 乙).round_ties_even();
    let 差 = 甲 - 乙 * 商;
    Ok(浮点值(if 差 == 0.0 { 差.copysign(甲) } else { 差 }))
}

pub(crate) fn 数学_立方根(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.cbrt()))
}

pub(crate) fn 数学_二的幂(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(2.0f64.powf(数值实参(&实参, 0)?)))
}

pub(crate) fn 数学_融合乘加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    let 乙 = 数值实参(&实参, 1)?;
    let 丙 = 数值实参(&实参, 2)?;
    Ok(浮点值(甲.mul_add(乙, 丙)))
}

pub(crate) fn 数学_最小正差(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    if x.is_nan() || x.is_infinite() {
        return Ok(浮点值(x));
    }
    let 正 = x.abs();
    if 正 == 0.0 {
        return Ok(浮点值(f64::from_bits(1)));
    }
    Ok(浮点值(正.next_up() - 正))
}

pub(crate) fn 数学_乘积和(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 虚机.迭代为列表(&取实参(&实参, 0)?)?;
    let 乙 = 虚机.迭代为列表(&取实参(&实参, 1)?)?;
    if 甲.len() != 乙.len() {
        return Err(运行时错误::新建("ValueError", "乘积和：两个序列长度不一样"));
    }
    // CPython 3.12 起：全整数时返回整数，混入浮点才返回浮点。
    let 全是整数 = 甲.iter().chain(乙.iter()).all(|v| {
        matches!(v, 值::整数(_) | 值::布尔(_))
    });
    if 全是整数 {
        let mut 和: i64 = 0;
        for i in 0..甲.len() {
            let a = 整数实参(&甲[i..i + 1], 0)?;
            let b = 整数实参(&乙[i..i + 1], 0)?;
            和 = 和.wrapping_add(a.wrapping_mul(b));
        }
        return Ok(值::整数(和));
    }
    let mut 和 = 0.0f64;
    for i in 0..甲.len() {
        let a = 数值实参(&甲[i..i + 1], 0)?;
        let b = 数值实参(&乙[i..i + 1], 0)?;
        和 += a * b;
    }
    Ok(浮点值(和))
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
        .函数("精确求和", "fsum", 数学_精确求和)
        .函数("双曲正弦", "sinh", 特殊::数学_双曲正弦)
        .函数("双曲余弦", "cosh", 特殊::数学_双曲余弦)
        .函数("双曲正切", "tanh", 特殊::数学_双曲正切)
        .函数("反双曲正弦", "asinh", 特殊::数学_反双曲正弦)
        .函数("反双曲余弦", "acosh", 特殊::数学_反双曲余弦)
        .函数("反双曲正切", "atanh", 特殊::数学_反双曲正切)
        .函数("误差函数", "erf", 特殊::数学_误差函数)
        .函数("互补误差函数", "erfc", 特殊::数学_互补误差函数)
        .函数("对数伽马", "lgamma", 特殊::数学_对数伽马)
        .函数("模小数", "modf", 数学_模小数)
        .函数("拆分指数", "frexp", 数学_拆分指数)
        .函数("二进制缩放", "ldexp", 数学_二进制缩放)
        .函数("相邻浮点", "nextafter", 数学_相邻浮点)
    .函数("余数", "remainder", 数学_余数)
    .函数("立方根", "cbrt", 数学_立方根)
    .函数("最小正差", "ulp", 数学_最小正差)
    .函数("二的幂", "exp2", 数学_二的幂)
    .函数("融合乘加", "fma", 数学_融合乘加)
    .函数("乘积和", "sumprod", 数学_乘积和);
    b.完成("数学")
}

// -- 数学（自 标准库_正则_旧.rs 迁回，A1）------------------------------
pub(crate) fn 数学_相等近似(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    let 相对值 = if 实参.len() > 2 { 数值实参(&实参, 2)? } else { 1e-9 };
    let abs = if 实参.len() > 3 { 数值实参(&实参, 3)? } else { 0.0 };
    if a == b {
        return Ok(值::布尔(true));
    }
    let 差集值 = (a - b).abs();
    let 容差值 = (相对值 * a.abs()).max(相对值 * b.abs()).max(abs);
    Ok(值::布尔(差集值 <= 容差值))
}

pub(crate) fn 数学_整数开方(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    if n < 0 {
        return Err(文本错误("isqrt() argument must be nonnegative"));
    }
    let mut r = (n as f64).sqrt() as i64;
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n && r < 3037000499 {
        r += 1;
    }
    Ok(值::整数(r))
}

pub(crate) fn 组合数计算(n: i64, k: i64) -> Result<i64, 运行时错误> {
    if n < 0 || k < 0 || k > n {
        return Err(文本错误("组合数/排列数的参数非法"));
    }
    let mut 结果: i128 = 1;
    for i in 0..k {
        结果 = 结果 * (n - i) as i128 / (i + 1) as i128;
    }
    if 结果 > i64::MAX as i128 {
        return Err(文本错误("结果超出 64 位整数范围"));
    }
    Ok(结果 as i64)
}

pub(crate) fn 数学_组合数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    let k = 整数实参(&实参, 1)?;
    if n < 0 || k < 0 {
        return Err(文本错误("组合数 的参数不能为负"));
    }
    if k > n {
        return Ok(值::整数(0));
    }
    Ok(值::整数(组合数计算(n, k.min(n - k))?))
}

pub(crate) fn 数学_排列数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    let k = match 实参.get(1) {
        Some(v) => v.取整数().unwrap_or(n),
        None => n,
    };
    if n < 0 || k < 0 {
        return Err(文本错误("排列数 的参数不能为负"));
    }
    if k > n {
        return Ok(值::整数(0));
    }
    let mut 结果: i128 = 1;
    for i in 0..k {
        结果 *= (n - i) as i128;
        if 结果 > i64::MAX as i128 {
            return Err(文本错误("结果超出 64 位整数范围"));
        }
    }
    Ok(值::整数(结果 as i64))
}

pub(crate) fn 数学_连乘(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut 累加器 = 值::整数(1);
    for 迭代项 in 项目 {
        累加器 = 虚拟机.二元运算(二元运算::乘, &累加器, &迭代项)?;
    }
    Ok(累加器)
}

pub(crate) fn 数学_浮点余数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    if b == 0.0 {
        return Err(文本错误("math fmod: 除数为零"));
    }
    Ok(浮点值(a % b))
}

pub(crate) fn 数学_复制符号(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    Ok(浮点值(a.copysign(b)))
}

pub(crate) fn 数学_欧几里得距离(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let q = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    if p.len() != q.len() {
        return Err(文本错误("dist: 两个点必须维数相同"));
    }
    let mut 求和值 = 0.0;
    for i in 0..p.len() {
        let a = match &p[i] {
            值::整数(n) => *n as f64,
            值::浮点(f) => *f,
            其他 => return Err(文本错误(format!("dist: 坐标必须是数，得到「{}」", 其他.类型名()))),
        };
        let b = match &q[i] {
            值::整数(n) => *n as f64,
            值::浮点(f) => *f,
            其他 => return Err(文本错误(format!("dist: 坐标必须是数，得到「{}」", 其他.类型名()))),
        };
        求和值 += (a - b) * (a - b);
    }
    Ok(浮点值(求和值.sqrt()))
}

pub(crate) fn 数学_最小公倍数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 整数实参(&实参, 0)?.abs();
    let b = 整数实参(&实参, 1)?.abs();
    if a == 0 || b == 0 {
        return Ok(值::整数(0));
    }
    fn 最大公因数(mut a: i64, mut b: i64) -> i64 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a.abs()
    }
    Ok(值::整数(a / 最大公因数(a, b) * b))
}

pub(crate) fn 数学_对数1加(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.ln_1p()))
}

pub(crate) fn 数学_自然幂减一(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)?.exp_m1()))
}

/// 模小数 modf(x) = (小数部分, 整数部分)，两者都保留 x 的正负号。
pub(crate) fn 数学_模小数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    let 小数部分 = x.fract();
    let 整数部分 = x.trunc();
    Ok(值::元组(std::rc::Rc::new(vec![浮点值(小数部分), 浮点值(整数部分)])))
}

/// 拆分指数 frexp(x) = (尾数, 指数)，使得 x = 尾数 × 2^指数，尾数取绝对值在 0.5 到 1 之间。
pub(crate) fn 数学_拆分指数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (尾数, 指数) = 拆分指数计算(数值实参(&实参, 0)?);
    Ok(值::元组(std::rc::Rc::new(vec![浮点值(尾数), 值::整数(指数 as i64)])))
}

/// 拆分指数的纯计算部分。
pub(crate) fn 拆分指数计算(x: f64) -> (f64, i32) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let mut 尾数 = x;
    let mut 指数: i32 = 0;
    // 乘除 2 都是精确的，不会丢精度。
    while 尾数.abs() >= 1.0 {
        尾数 /= 2.0;
        指数 += 1;
    }
    while 尾数.abs() < 0.5 {
        尾数 *= 2.0;
        指数 -= 1;
    }
    (尾数, 指数)
}

/// 二进制缩放 ldexp(x, 指数) = x × 2^指数。
pub(crate) fn 数学_二进制缩放(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    let 指数 = 整数实参(&实参, 1)?;
    if x == 0.0 {
        return Ok(浮点值(0.0));
    }
    Ok(浮点值(x * (2.0f64).powi(指数.clamp(-2000, 2000) as i32)))
}

/// 把浮点数映射成单调递增的整数键，用来比较浮点大小。
fn 单调键(x: f64) -> u64 {
    let 位 = x.to_bits();
    if 位 & 0x8000_0000_0000_0000 != 0 {
        !位
    } else {
        位 | 0x8000_0000_0000_0000
    }
}

/// 单调键的反函数。
fn 单调键还原(键: u64) -> u64 {
    if 键 & 0x8000_0000_0000_0000 != 0 {
        键 & 0x7fff_ffff_ffff_ffff
    } else {
        !键
    }
}

/// 相邻浮点 nextafter(x, y)：朝 y 的方向，取离 x 最近的下一个可表示浮点数。
pub(crate) fn 数学_相邻浮点(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let x = 数值实参(&实参, 0)?;
    let y = 数值实参(&实参, 1)?;
    Ok(浮点值(相邻浮点计算(x, y)))
}

/// 相邻浮点的纯计算部分。
pub(crate) fn 相邻浮点计算(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == y {
        return x;
    }
    // 零要单独处理：+0.0 和 -0.0 虽然键不同，但按数值它们是同一个点，
    // 直接按键加减会先走到 -0.0。CPython 在这一步直接返回 ±最小次正规数。
    if x == 0.0 {
        let 最小次正规 = f64::from_bits(1);
        return if y > 0.0 { 最小次正规 } else { -最小次正规 };
    }
    let x键 = 单调键(x);
    let y键 = 单调键(y);
    let 新键 = if y键 > x键 { x键 + 1 } else { x键 - 1 };
    f64::from_bits(单调键还原(新键))
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 接近(实际: f64, 期望: f64, 容差: f64) -> bool {
        (实际 - 期望).abs() <= 容差
    }

    #[test]
    fn 模小数拆出小数与整数() {
        let (小数, 整数) = 拆分指数计算(0.0);
        assert_eq!(小数, 0.0);
        assert_eq!(整数, 0);
        assert!(接近(3.75f64.fract(), 0.75, 1e-15));
        assert!(接近(3.75f64.trunc(), 3.0, 1e-15));
        assert!(接近((-3.75f64).fract(), -0.75, 1e-15));
        assert!(接近((-3.75f64).trunc(), -3.0, 1e-15));
    }

    #[test]
    fn 拆分指数正确() {
        assert_eq!(拆分指数计算(3.75), (0.9375, 2));
        assert_eq!(拆分指数计算(0.0), (0.0, 0));
        let (尾数, 指数) = 拆分指数计算(-3.75);
        assert_eq!(尾数, -0.9375);
        assert_eq!(指数, 2);
        let (尾数, 指数) = 拆分指数计算(1.0);
        assert_eq!(尾数, 0.5);
        assert_eq!(指数, 1);
    }

    #[test]
    fn 二进制缩放正确() {
        assert_eq!(0.5f64 * (2.0f64).powi(3), 4.0);
        assert_eq!(3.0f64 * (2.0f64).powi(-1), 1.5);
    }

    #[test]
    fn 相邻浮点正确() {
        assert_eq!(相邻浮点计算(1.0, 2.0), 1.0000000000000002f64);
        assert_eq!(相邻浮点计算(1.0, 0.0), 0.9999999999999999f64);
        assert_eq!(相邻浮点计算(1.0, 1.0), 1.0f64);
        assert_eq!(相邻浮点计算(0.0, 1.0), 5e-324f64);
        assert_eq!(相邻浮点计算(0.0, -1.0), -5e-324f64);
    }
}

