use super::*;

pub(crate) fn 整数_偶数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取整数参数(&实参, "is_even")? % 2 == 0))
}

pub(crate) fn 整数_奇数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取整数参数(&实参, "is_odd")? % 2 != 0))
}

pub(crate) fn 整数_转文本(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取整数参数(&实参, "to_string")?.to_string()))
}

pub(crate) fn 整数_绝对值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(取整数参数(&实参, "abs")?.abs()))
}

pub(crate) fn 整数_位长(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "bit_length")?;
    let v = (n as i128).abs();
    Ok(值::整数(if v == 0 { 0 } else { v.ilog2() as i64 + 1 }))
}

pub(crate) fn 整数_是整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 取整数参数(&实参, "is_integer")?;
    Ok(值::布尔(true))
}

pub(crate) fn 整数_整数比(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "as_integer_ratio")?;
    Ok(值::元组(std::rc::Rc::new(vec![
        值::整数(n),
        值::整数(1),
    ])))
}

pub(crate) fn 整数_位数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "bit_count")?;
    Ok(值::整数((n as i128).abs().count_ones() as i64))
}

pub(crate) fn 整数_转字节(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "to_bytes")?;
    let 小端值 = 字节序参数(&实参, 2)?;
    let mut 有符号 = matches!(实参.get(3), Some(值::布尔(true)));
    // 关键字形式 `转字节(n, "大端", 有符号=真)`（CPython 里 signed 也是关键字专用）。
    for (键, 值) in std::mem::take(&mut 虚机.线程.待定关键字) {
        if 键 == "有符号" || 键 == "signed" {
            有符号 = matches!(值, 值::布尔(true));
        }
    }
    let 宽度 = match 实参.get(1) {
        Some(值::整数(w)) if *w > 0 => *w as usize,
        Some(值::整数(_)) => {
            return Err(运行时错误::新建("ValueError", "转字节 的长度必须是正整数"))
        }
        Some(_) => return Err(运行时错误::新建("TypeError", "转字节 的长度必须是整数")),
        None => {
            let 需要 = if n == 0 { 1 } else { ((n as i128).abs().ilog2() as usize / 8) + 1 };
            需要 + if n < 0 { 1 } else { 0 }
        }
    };
    if 宽度 > 8 {
        return Err(运行时错误::新建("OverflowError", "转字节 暂支持最多 8 字节"));
    }
    let min: i128 = if 有符号 { -(1i128 << (宽度 * 8 - 1)) } else { 0 };
    let max: i128 = if 有符号 { (1i128 << (宽度 * 8 - 1)) - 1 } else { (1i128 << (宽度 * 8)) - 1 };
    if (n as i128) < min || (n as i128) > max {
        return Err(运行时错误::新建("OverflowError", &format!("整数 {} 放不进 {} 个字节", n, 宽度)));
    }
    let 原文 = (n as i128) & ((1i128 << (宽度 * 8)) - 1);
    let mut 输出 = Vec::with_capacity(宽度);
    for k in 0..宽度 {
        let 移位值 = if 小端值 { k * 8 } else { (宽度 - 1 - k) * 8 };
        输出.push(((原文 >> 移位值) & 0xff) as u8);
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}

pub(crate) fn 整数_从字节(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // `整数.从字节(...)` 是类方法：第一个实参是类型，真正的数据在 args[1]。
    let 偏移2 = if matches!(实参.get(0), Some(值::字节串(_)) | Some(值::字节数组(_))) {
        0
    } else {
        1
    };
    let bytes = match 实参.get(偏移2) {
        Some(值::字节串(b)) => b.clone(),
        Some(值::字节数组(b)) => std::rc::Rc::new(b.borrow().clone()),
        Some(_) => return Err(运行时错误::新建("TypeError", "从字节 需要一个字节串")),
        None => return Err(运行时错误::新建("TypeError", "从字节 需要一个字节串")),
    };
    if bytes.len() > 8 {
        return Err(运行时错误::新建("OverflowError", "从字节 暂支持最多 8 字节"));
    }
    let 小端值 = 字节序参数(&实参, 偏移2 + 1)?;
    let 有符号 = matches!(实参.get(偏移2 + 2), Some(值::布尔(true)));
    let mut 原文: i128 = 0;
    for (k, b) in bytes.iter().enumerate() {
        let 移位值 = if 小端值 { k * 8 } else { (bytes.len() - 1 - k) * 8 };
        原文 |= (*b as i128) << 移位值;
    }
    if 有符号 && !bytes.is_empty() && (bytes[if 小端值 { bytes.len() - 1 } else { 0 }] & 0x80) != 0 {
        原文 -= 1i128 << (bytes.len() * 8);
    }
    Ok(值::整数(原文 as i64))
}

pub(crate) fn 浮点数_有限(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取浮点数(&实参, "is_finite")?.is_finite()))
}

pub(crate) fn 浮点数_是整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取浮点数(&实参, "is_integer")?.fract() == 0.0))
}

pub(crate) fn 浮点数_是非数值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "is_nan")?;
    Ok(值::布尔(f.is_nan()))
}

pub(crate) fn 浮点数_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "hex")?;
    if !f.is_finite() {
        return Ok(值::文本(
            if f.is_nan() {
                "nan"
            } else if f > 0.0 {
                "inf"
            } else {
                "-inf"
            }
            .into(),
        ));
    }
    // 与 CPython 的 float.hex 一致：0x1.<尾数>p±<指数>，尾数去掉末尾 0。
    let 符号值 = if f.is_sign_negative() { "-" } else { "" };
    let 位集 = f.abs().to_bits();
    let exp = ((位集 >> 52) & 0x7ff) as i64;
    let 尾数 = 位集 & ((1u64 << 52) - 1);
    if f == 0.0 {
        return Ok(值::文本(format!("{}0x0.0p+0", 符号值).into()));
    }
    let (lead, e) = if exp == 0 {
        (0u64, -1022i64)
    } else {
        (1u64, exp - 1023)
    };
    let mut 分数值 = format!("{:013x}", 尾数);
    if 尾数 == 0 && lead == 0 {
        分数值 = "0".to_string();
    }
    Ok(值::文本(format!("{}0x{}.{}p{}{}", 符号值, lead, 分数值, if e < 0 { "-" } else { "+" }, e.abs()).into()))
}

pub(crate) fn 浮点数_整数比(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "as_integer_ratio")?;
    if !f.is_finite() {
        return Err(运行时错误::新建("OverflowError", "不能把无穷大或非数值转换为整数比"));
    }
    let mut num = f;
    let mut 分母 = 1.0f64;
    while num.fract() != 0.0 && 分母 < 1e18 {
        num *= 2.0;
        分母 *= 2.0;
    }
    let n = num as i64;
    let d = 分母 as i64;
    let mut a = n.abs();
    let mut b = d;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let g = if a == 0 { 1 } else { a };
    Ok(值::元组(std::rc::Rc::new(vec![
        值::整数(n / g),
        值::整数(d / g),
    ])))
}

pub(crate) fn 浮点数_转文本(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "to_string")?;
    Ok(文本值(格式化浮点(f)))
}

pub(crate) fn 复数_共轭(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 取实参(&实参, 0, "conjugate")? {
        值::复数(re, im) => Ok(值::复数(*re, -*im)),
        其他 => Err(类型错误(
            "conjugate",
            format!("对象应当是复数，而得到「{}」", 其他.类型名()),
        )),
    }
}

pub(crate) fn 分数_向下取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (num, 分母) = match 实参.first() {
        Some(值::分数(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“向下取整”需要分数实参",
            ))
        }
    };
    let q = num.div_euclid(分母);
    match i64::try_from(q) {
        Ok(v) => Ok(值::整数(v)),
        Err(_) => Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围")),
    }
}

pub(crate) fn 分数_向上取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (num, 分母) = match 实参.first() {
        Some(值::分数(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“向上取整”需要分数实参",
            ))
        }
    };
    // ceil(num/den) = -floor(-num/den)
    let q = -(-num).div_euclid(分母);
    match i64::try_from(q) {
        Ok(v) => Ok(值::整数(v)),
        Err(_) => Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围")),
    }
}

pub(crate) fn 十进制_部分(v: &值) -> Result<(i128, u32), 运行时错误> {
    match v {
        值::十进制(d) => Ok((d.系数, d.小数位)),
        _ => Err(运行时错误::新建("TypeError", "需要十进制实参")),
    }
}

/// 四舍五入到目标小数位数（银行家舍入，与 CPython `ROUND_HALF_EVEN` 一致）。
pub(crate) fn 十进制_舍入到(值: i128, 比例值: u32, 目标: u32) -> Option<i128> {
    if 目标 >= 比例值 {
        let k = 目标 - 比例值;
        let p = 十进制十的幂(k)?;
        return 值.checked_mul(p);
    }
    let k = 比例值 - 目标;
    let p = 十进制十的幂(k)?;
    let q = 值 / p;
    let r = 值 % p;
    let 两倍值 = (r.unsigned_abs()).checked_mul(2)?;
    let 绝对值指针值 = p.unsigned_abs();
    let 已舍入 = if 两倍值 > 绝对值指针值
        || (两倍值 == 绝对值指针值 && q % 2 != 0)
    {
        q + if 值 >= 0 { 1 } else { -1 }
    } else {
        q
    };
    Some(已舍入)
}

pub(crate) fn 十进制_量化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let (_, 目标) = match 实参.get(1) {
        Some(值::十进制(d)) => (v, d.小数位),
        Some(值::整数(t)) => (v, *t as u32),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“量化”需要十进制或整数作为目标位数",
            ))
        }
    };
    match 十进制_舍入到(v, s, 目标) {
        Some(n) => Ok(值::新建十进制(n, 目标)),
        None => Err(运行时错误::新建("OverflowError", "量化结果超出范围")),
    }
}

pub(crate) fn 十进制_向下取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let p = match 十进制十的幂(s) {
        Some(p) => p,
        None => return Err(运行时错误::新建("OverflowError", "十进制小数位数过大")),
    };
    let q = v.div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(值::整数(q as i64))
}

pub(crate) fn 十进制_向上取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let p = match 十进制十的幂(s) {
        Some(p) => p,
        None => return Err(运行时错误::新建("OverflowError", "十进制小数位数过大")),
    };
    // ceil(v/p) = -floor(-v/p)
    let q = -(-v).div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(值::整数(q as i64))
}

// —— 整数、浮点数、复数的实部虚部等（补齐 CPython 的能力）——

pub(crate) fn 整数_共轭(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(取实参(&实参, 0, "conjugate")?.clone())
}

pub(crate) fn 整数_分子(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(取实参(&实参, 0, "numerator")?.clone())
}

pub(crate) fn 整数_分母(_虚拟机: &mut crate::虚拟机::虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(1))
}

pub(crate) fn 整数_虚部(_虚拟机: &mut crate::虚拟机::虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(0))
}

pub(crate) fn 整数_实部(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(取实参(&实参, 0, "real")?.clone())
}

pub(crate) fn 浮点数_共轭(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(取实参(&实参, 0, "conjugate")?.clone())
}

pub(crate) fn 浮点数_实部(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(取实参(&实参, 0, "real")?.clone())
}

pub(crate) fn 浮点数_虚部(_虚拟机: &mut crate::虚拟机::虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::浮点(0.0))
}

/// `浮点数.从十六进制("0x1.8p3")`：按 CPython 的十六进制浮点语法解析。
pub(crate) fn 浮点数_从十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = crate::标准库::字符串(&实参, 0)?;
    Ok(值::浮点(解析十六进制浮点(&文本)?))
}

pub(crate) fn 解析十六进制浮点(文本: &str) -> Result<f64, 运行时错误> {
    let 小写 = 文本.trim().to_ascii_lowercase();
    let mut 符号值 = 1.0f64;
    let mut 主体 = 小写.as_str();
    if let Some(其余) = 主体.strip_prefix('-') {
        符号值 = -1.0;
        主体 = 其余;
    } else if let Some(其余) = 主体.strip_prefix('+') {
        主体 = 其余;
    }
    if 主体 == "inf" || 主体 == "infinity" {
        return Ok(符号值 * f64::INFINITY);
    }
    if 主体 == "nan" {
        return Ok(f64::NAN);
    }
    let 去掉前缀 = match 主体.strip_prefix("0x") {
        Some(r) => r,
        None => {
            return Err(运行时错误::新建(
                "ValueError",
                "从十六进制：必须是 0x 开头的十六进制浮点数",
            ))
        }
    };
    let (尾数部分, 指数部分) = match 去掉前缀.split_once('p') {
        Some((m, e)) => (m, Some(e)),
        None => (去掉前缀, None),
    };
    let (整数部分, 小数部分) = match 尾数部分.split_once('.') {
        Some((i, f)) => (i, f),
        None => (尾数部分, ""),
    };
    let 数字错 = || 运行时错误::新建("ValueError", "从十六进制：含非十六进制字符");
    let mut 结果 = 0.0f64;
    for c in 整数部分.chars() {
        let d = c.to_digit(16).ok_or_else(数字错)?;
        结果 = 结果 * 16.0 + d as f64;
    }
    let mut 小数因子 = 1.0f64 / 16.0;
    for c in 小数部分.chars() {
        let d = c.to_digit(16).ok_or_else(数字错)?;
        结果 += d as f64 * 小数因子;
        小数因子 /= 16.0;
    }
    let 指数 = match 指数部分 {
        Some(e) => e
            .parse::<i32>()
            .map_err(|_| 运行时错误::新建("ValueError", "从十六进制：指数不对"))?,
        None => 0,
    };
    Ok(符号值 * 结果 * 2.0f64.powi(指数))
}

pub(crate) fn 复数_虚部(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 取实参(&实参, 0, "imag")? {
        值::复数(_, im) => Ok(值::浮点(*im)),
        其他 => Err(类型错误(
            "imag",
            format!("对象应当是复数，而得到「{}」", 其他.类型名()),
        )),
    }
}

pub(crate) fn 复数_实部(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 取实参(&实参, 0, "real")? {
        值::复数(re, _) => Ok(值::浮点(*re)),
        其他 => Err(类型错误(
            "real",
            format!("对象应当是复数，而得到「{}」", 其他.类型名()),
        )),
    }
}
