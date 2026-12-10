// -- 随机 ---------------------------------------------------------------

use super::*;
thread_local! {
    /// xorshift64* 状态：种子来自系统时间，够用且零依赖。
    static 随机状态: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn 播种() -> u64 {
    随机状态.with(|c| {
        let mut s = c.get();
        if s == 0 {
            let 纳秒值 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9_7F4A_7C15);
            s = 纳秒值 | 1;
            c.set(s);
        }
        s
    })
}

pub(crate) fn 下一个随机数() -> u64 {
    随机状态.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = 播种() | 1;
        }
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        c.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    })
}

pub(crate) fn 随机_随机浮点(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let x = 下一个随机数() >> 11; // 53 位
    Ok(浮点值(x as f64 / (1u64 << 53) as f64))
}

pub(crate) fn 随机_随机整数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 整数实参(&实参, 0)?;
    let b = 整数实参(&实参, 1)?;
    if a > b {
        return Err(运行时错误::新建(
            "ValueError",
            "随机整数：下界大于上界",
        ));
    }
    let 跨度 = (b - a + 1) as u64;
    Ok(值::整数(a + (下一个随机数() % 跨度) as i64))
}

pub(crate) fn 随机_随机整数范围(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.len() {
        1 => {
            let b = 整数实参(&实参, 0)?;
            if b <= 0 {
                return Err(运行时错误::新建("ValueError", "随机范围：上界必须为正"));
            }
            Ok(值::整数((下一个随机数() % b as u64) as i64))
        }
        _ => {
            let a = 整数实参(&实参, 0)?;
            let b = 整数实参(&实参, 1)?;
            if a >= b {
                return Err(运行时错误::新建("ValueError", "随机范围：下界须小于上界"));
            }
            Ok(值::整数(a + (下一个随机数() % (b - a) as u64) as i64))
        }
    }
}

pub(crate) fn 随机_均匀(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 数值实参(&实参, 0)?;
    let b = 数值实参(&实参, 1)?;
    let x = (下一个随机数() >> 11) as f64 / (1u64 << 53) as f64;
    Ok(浮点值(a + (b - a) * x))
}

pub(crate) fn 随机_选择(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 序列值 = 取实参(&实参, 0)?;
    match &序列值 {
        值::列表(l) => {
            let l = l.borrow();
            if l.is_empty() {
                return Err(运行时错误::新建("IndexError", "随机选择：序列是空的"));
            }
            Ok(l[(下一个随机数() % l.len() as u64) as usize].clone())
        }
        值::元组(t) => {
            if t.is_empty() {
                return Err(运行时错误::新建("IndexError", "随机选择：序列是空的"));
            }
            Ok(t[(下一个随机数() % t.len() as u64) as usize].clone())
        }
        值::文本(s) => {
            let chars: Vec<char> = s.chars().collect();
            if chars.is_empty() {
                return Err(运行时错误::新建("IndexError", "随机选择：文本是空的"));
            }
            let c = chars[(下一个随机数() % chars.len() as u64) as usize];
            Ok(文本值(c.to_string()))
        }
        其他 => Err(文本错误(format!(
            "随机选择：需要序列，却得到 {}",
            其他.类型名()
        ))),
    }
}

pub(crate) fn 随机_打乱(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 序列值 = 取实参(&实参, 0)?;
    match &序列值 {
        值::列表(l) => {
            let mut l = l.borrow_mut();
            let n = l.len();
            for i in (1..n).rev() {
                let j = (下一个随机数() % (i as u64 + 1)) as usize;
                l.swap(i, j);
            }
            Ok(值::空)
        }
        其他 => Err(文本错误(format!(
            "打乱：只能打乱列表，却得到 {}",
            其他.类型名()
        ))),
    }
}

pub(crate) fn 随机_抽样(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 序列值 = 取实参(&实参, 0)?;
    let k = 整数实参(&实参, 1)?;
    let 项目: Vec<值> = match &序列值 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(文本错误(format!(
                "抽样：需要序列，却得到 {}",
                其他.类型名()
            )))
        }
    };
    if k < 0 || k as usize > 项目.len() {
        return Err(运行时错误::新建("ValueError", "抽样：样本数超出范围"));
    }
    let mut 池值 = 项目;
    let mut 输出 = Vec::new();
    for _ in 0..k {
        let 下标 = (下一个随机数() % 池值.len() as u64) as usize;
        输出.push(池值.remove(下标));
    }
    Ok(列表值(输出))
}

/// 有放回地抽 k 个（等价 `random.choices(population, weights=None, k=1)`）。
pub(crate) fn 随机_选择多个(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 池 = 取实参(&实参, 0)?;
    let 项们: Vec<值> = match &池 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        值::文本(s) => s.chars().map(|c| 文本值(c.to_string())).collect(),
        其他 => {
            return Err(文本错误(format!(
                "选择多个：需要序列，却得到 {}",
                其他.类型名()
            )))
        }
    };
    if 项们.is_empty() {
        return Err(运行时错误::新建("IndexError", "选择多个：序列是空的"));
    }
    let 权重: Option<Vec<f64>> = match 实参.get(1) {
        None | Some(值::空) => None,
        Some(v) => {
            let 列表: Vec<值> = match v {
                值::列表(l) => l.borrow().clone(),
                值::元组(t) => t.as_ref().clone(),
                _ => return Err(运行时错误::新建("TypeError", "选择多个：权重得是列表或元组")),
            };
            if 列表.len() != 项们.len() {
                return Err(运行时错误::新建("ValueError", "选择多个：权重个数与序列长度不一致"));
            }
            let mut 出 = Vec::with_capacity(列表.len());
            for 项 in &列表 {
                出.push(数值实参(&[项.clone()], 0)?);
            }
            Some(出)
        }
    };
    let k = match 实参.get(2) {
        None | Some(值::空) => 1,
        Some(_) => 整数实参(&实参, 2)?,
    };
    if k < 0 {
        return Err(运行时错误::新建("ValueError", "选择多个：个数不能是负数"));
    }
    let 总分: f64 = 权重.as_ref().map(|w| w.iter().sum()).unwrap_or(0.0);
    if let Some(w) = &权重 {
        if w.iter().any(|x| *x < 0.0) {
            return Err(运行时错误::新建("ValueError", "选择多个：权重不能是负数"));
        }
        if 总分 <= 0.0 {
            return Err(运行时错误::新建("ValueError", "选择多个：权重之和必须大于 0"));
        }
    }
    let mut 结果 = Vec::with_capacity(k as usize);
    for _ in 0..k {
        let 下标 = match &权重 {
            None => (下一个随机数() % 项们.len() as u64) as usize,
            Some(w) => {
                let mut 点 = 随机单位开区间() * 总分;
                let mut 选 = w.len() - 1;
                for (i, 权) in w.iter().enumerate() {
                    点 -= *权;
                    if 点 <= 0.0 {
                        选 = i;
                        break;
                    }
                }
                选
            }
        };
        结果.push(项们[下标].clone());
    }
    Ok(列表值(结果))
}

pub(crate) fn 随机_种子(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 整数实参(&实参, 0)? as u64;
    随机状态.with(|c| c.set(s | 1));
    Ok(值::空)
}

/// 随机单位开区间：返回 (0, 1) 之间的均匀随机数（避开 0，取对数时才安全）。
pub(crate) fn 随机单位开区间() -> f64 {
    ((下一个随机数() >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0)
}

/// 正态分布（Box-Muller 变换）：均值 mu、标准差 sigma。
pub(crate) fn 随机_正态(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 均值 = 数值实参(&实参, 0)?;
    let 标准差 = 数值实参(&实参, 1)?;
    let 半径 = (-2.0 * 随机单位开区间().ln()).sqrt();
    let 角度 = 2.0 * std::f64::consts::PI * 随机单位开区间();
    Ok(浮点值(均值 + 标准差 * 半径 * 角度.cos()))
}

thread_local! {
    /// 高斯分布缓存的第二个正态值，下次调用直接复用。
    static 高斯缓存: Cell<Option<f64>> = const { Cell::new(None) };
}

/// 高斯分布（带缓存的 Box-Muller）：均值 mu、标准差 sigma。
pub(crate) fn 随机_高斯(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 均值 = 数值实参(&实参, 0)?;
    let 标准差 = 数值实参(&实参, 1)?;
    let 样本 = 高斯缓存.with(|c| match c.take() {
        Some(缓存值) => 缓存值,
        None => {
            let 半径 = (-2.0 * 随机单位开区间().ln()).sqrt();
            let 角度 = 2.0 * std::f64::consts::PI * 随机单位开区间();
            c.set(Some(半径 * 角度.sin()));
            半径 * 角度.cos()
        }
    });
    Ok(浮点值(均值 + 标准差 * 样本))
}

/// 把序列里的每一项转成 f64（权重用）。
fn 浮点列表(序列值: &值, 用途: &str) -> Result<Vec<f64>, 运行时错误> {
    let 项目: Vec<值> = match 序列值 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(文本错误(format!(
                "{}：需要序列，却得到 {}",
                用途,
                其他.类型名()
            )))
        }
    };
    let mut 结果 = Vec::with_capacity(项目.len());
    for 项 in 项目.iter() {
        let 数 = 项
            .取数值()
            .map(|n| n.取浮点())
            .ok_or_else(|| 文本错误(format!("{}：元素必须是数字", 用途)))?;
        结果.push(数);
    }
    Ok(结果)
}

/// 加权选择：从序列里按权重抽取 k 个元素（权重可不给，默认等权）。
///
/// 用法：加权选择(序列, 权重列表, 次数)。
pub(crate) fn 随机_加权选择(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 序列值 = 取实参(&实参, 0)?;
    let 项目: Vec<值> = match &序列值 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(文本错误(format!(
                "加权选择：需要序列，却得到 {}",
                其他.类型名()
            )))
        }
    };
    if 项目.is_empty() {
        return Err(运行时错误::新建("IndexError", "加权选择：序列是空的"));
    }
    let 权重: Vec<f64> = match 实参.get(1) {
        Some(权重值) => 浮点列表(权重值, "加权选择")?,
        None => vec![1.0; 项目.len()],
    };
    if 权重.len() != 项目.len() {
        return Err(文本错误("加权选择：权重个数必须与序列长度相同"));
    }
    let 次数 = match 实参.get(2) {
        Some(次数值) => 整数实参(&[次数值.clone()], 0)?,
        None => 1,
    };
    if 次数 < 0 {
        return Err(运行时错误::新建("ValueError", "加权选择：次数不能为负数"));
    }
    let mut 累积 = Vec::with_capacity(权重.len());
    let mut 总和 = 0.0f64;
    for 权重数 in 权重.iter() {
        if *权重数 < 0.0 {
            return Err(运行时错误::新建("ValueError", "加权选择：权重不能为负数"));
        }
        总和 += *权重数;
        累积.push(总和);
    }
    if 总和 <= 0.0 {
        return Err(运行时错误::新建("ValueError", "加权选择：权重总和必须大于零"));
    }
    let mut 输出 = Vec::with_capacity(次数 as usize);
    for _ in 0..次数 {
        let 目标 = 随机单位开区间() * 总和;
        let 下标 = 累积
            .iter()
            .position(|累计| *累计 > 目标)
            .unwrap_or(累积.len() - 1);
        输出.push(项目[下标].clone());
    }
    Ok(列表值(输出))
}

/// 全排列：返回打乱后的新列表，原序列不动。
pub(crate) fn 随机_全排列(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 序列值 = 取实参(&实参, 0)?;
    let mut 项目: Vec<值> = match &序列值 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(文本错误(format!(
                "全排列：需要序列，却得到 {}",
                其他.类型名()
            )))
        }
    };
    let 长度 = 项目.len();
    for i in (1..长度).rev() {
        let j = (下一个随机数() % (i as u64 + 1)) as usize;
        项目.swap(i, j);
    }
    Ok(列表值(项目))
}

/// 随机字节：返回指定字节数的随机字节串。
pub(crate) fn 随机_随机字节(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数量 = 整数实参(&实参, 0)?;
    if 数量 < 0 {
        return Err(运行时错误::新建("ValueError", "随机字节：字节数不能为负数"));
    }
    let mut 字节 = vec![0u8; 数量 as usize];
    for 块 in 字节.chunks_mut(8) {
        let 随机块 = 下一个随机数().to_le_bytes();
        块.copy_from_slice(&随机块[..块.len()]);
    }
    Ok(值::字节串(std::rc::Rc::new(字节)))
}


/// getrandbits(k)：返回 k 位随机整数。
pub(crate) fn 随机_随机位(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let k = 整数实参(&实参, 0)?;
    if k < 0 {
        return Err(运行时错误::新建(
            "ValueError",
            "随机位：位数不能是负数",
        ));
    }
    if k > 63 {
        return Err(运行时错误::新建(
            "ValueError",
            "随机位：本实现最多 63 位（整数是 64 位有符号）",
        ));
    }
    if k == 0 {
        return Ok(值::整数(0));
    }
    let 掩码 = (1u64 << k) - 1;
    Ok(值::整数((下一个随机数() & 掩码) as i64))
}

/// expovariate(lambd)：指数分布，lambd 是单位时间的发生次数。
pub(crate) fn 随机_指数分布(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 强度 = 数值实参(&实参, 0)?;
    if 强度 <= 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "指数分布：强度必须大于 0",
        ));
    }
    Ok(浮点值(-随机单位开区间().ln() / 强度))
}

/// triangular(low, high, mode)：三角分布，mode 缺省等于 low。
pub(crate) fn 随机_三角分布(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 下界 = if 实参.is_empty() { 0.0 } else { 数值实参(&实参, 0)? };
    let 上界 = if 实参.len() < 2 { 1.0 } else { 数值实参(&实参, 1)? };
    let 众数 = if 实参.len() < 3 { 下界 } else { 数值实参(&实参, 2)? };
    if 上界 < 下界 {
        return Err(运行时错误::新建(
            "ValueError",
            "三角分布：上界小于下界",
        ));
    }
    if !(下界 <= 众数 && 众数 <= 上界) {
        return Err(运行时错误::新建(
            "ValueError",
            "三角分布：众数不在 [下界, 上界] 里",
        ));
    }
    let u = 随机单位开区间();
    if 上界 == 下界 {
        return Ok(浮点值(下界));
    }
    let 分界 = (众数 - 下界) / (上界 - 下界);
    let 结果 = if u <= 分界 {
        下界 + (u * (上界 - 下界) * (众数 - 下界)).sqrt()
    } else {
        上界 - ((1.0 - u) * (上界 - 下界) * (上界 - 众数)).sqrt()
    };
    Ok(浮点值(结果))
}

/// lognormvariate(mu, sigma)：对数正态分布（e 的正态幂）。
pub(crate) fn 随机_对数正态(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 均值 = 数值实参(&实参, 0)?;
    let 标准差 = 数值实参(&实参, 1)?;
    let 半径 = (-2.0 * 随机单位开区间().ln()).sqrt();
    let 角度 = 2.0 * std::f64::consts::PI * 随机单位开区间();
    Ok(浮点值((均值 + 标准差 * 半径 * 角度.cos()).exp()))
}

/// gammavariate(alpha, beta)：伽马分布（Marsaglia & Tsang 方法）。
fn 伽马样本(形状: f64) -> f64 {
    // 要求 形状 >= 1；形状 < 1 时用「提升到 形状+1 再开方」回到原分布。
    if 形状 < 1.0 {
        let u = 随机单位开区间();
        return 伽马样本(形状 + 1.0) * u.powf(1.0 / 形状);
    }
    let d = 形状 - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let x = 标准正态();
        let v = 1.0 + c * x;
        if v <= 0.0 {
            continue;
        }
        let v = v * v * v;
        let u = 随机单位开区间();
        if u < 1.0 - 0.0331 * x * x * x * x {
            return d * v;
        }
        if u.ln() < 0.5 * x * x + d * (1.0 - v + v.ln()) {
            return d * v;
        }
    }
}

fn 标准正态() -> f64 {
    let 半径 = (-2.0 * 随机单位开区间().ln()).sqrt();
    let 角度 = 2.0 * std::f64::consts::PI * 随机单位开区间();
    半径 * 角度.cos()
}

/// gammavariate(alpha, beta)
pub(crate) fn 随机_伽马(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 形状 = 数值实参(&实参, 0)?;
    let 尺度 = 数值实参(&实参, 1)?;
    if 形状 <= 0.0 || 尺度 <= 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "伽马分布：形状和尺度都必须大于 0",
        ));
    }
    Ok(浮点值(伽马样本(形状) * 尺度))
}

/// betavariate(alpha, beta)
pub(crate) fn 随机_贝塔(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    let 乙 = 数值实参(&实参, 1)?;
    if 甲 <= 0.0 || 乙 <= 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "贝塔分布：两个参数都必须大于 0",
        ));
    }
    let 甲样本 = 伽马样本(甲);
    let 乙样本 = 伽马样本(乙);
    Ok(浮点值(甲样本 / (甲样本 + 乙样本)))
}

/// paretovariate(alpha)
pub(crate) fn 随机_帕累托(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    if 甲 <= 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "帕累托分布：参数必须大于 0",
        ));
    }
    Ok(浮点值(1.0 / 随机单位开区间().powf(1.0 / 甲)))
}

/// weibullvariate(alpha, beta)
pub(crate) fn 随机_威布尔(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    let 乙 = 数值实参(&实参, 1)?;
    if 甲 <= 0.0 || 乙 <= 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "威布尔分布：两个参数都必须大于 0",
        ));
    }
    Ok(浮点值(甲 * (-随机单位开区间().ln()).powf(1.0 / 乙)))
}

/// vonmisesvariate(mu, kappa)：冯·米塞斯分布（Best & Fisher 1979）。
pub(crate) fn 随机_冯米塞斯(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 数值实参(&实参, 0)?;
    let 乙 = 数值实参(&实参, 1)?;
    if 乙 < 0.0 {
        return Err(运行时错误::新建(
            "ValueError",
            "冯米塞斯分布：集中度不能是负数",
        ));
    }
    let 两派 = std::f64::consts::TAU;
    if 乙 <= 1e-6 {
        return Ok(浮点值(两派 * 随机单位开区间()));
    }
    let 甲 = 甲 % 两派;
    let a = 1.0 + (1.0 + 4.0 * 乙 * 乙).sqrt();
    let b = (a - (2.0 * a).sqrt()) / (2.0 * 乙);
    let r = (1.0 + b * b) / (2.0 * b);
    let mut f = 0.0;
    for _ in 0..1000 {
        let u1 = 随机单位开区间();
        let z = (std::f64::consts::PI * u1).cos();
        f = (1.0 + r * z) / (r + z);
        let c = 乙 * (r - f);
        let u2 = 随机单位开区间();
        if !(u2 >= c * (2.0 - c) && u2 > c * (1.0 - c).exp()) {
            break;
        }
    }
    let 夹角 = f.clamp(-1.0, 1.0).acos();
    let 结果 = if 随机单位开区间() > 0.5 {
        甲 + 夹角
    } else {
        甲 - 夹角
    };
    Ok(浮点值(结果.rem_euclid(两派)))
}

pub(crate) fn 建随机() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("随机浮点", "random", 随机_随机浮点)
        .函数("选择多个", "choices", 随机_选择多个)
        .函数("随机整数", "randint", 随机_随机整数)
        .函数("随机范围", "randrange", 随机_随机整数范围)
        .函数("均匀", "uniform", 随机_均匀)
        .函数("选择", "choice", 随机_选择)
        .函数("打乱", "shuffle", 随机_打乱)
        .函数("抽样", "sample", 随机_抽样)
        .函数("种子", "seed", 随机_种子)
        .函数("正态", "normalvariate", 随机_正态)
        .函数("高斯", "gauss", 随机_高斯)
        .函数("加权选择", "weighted_choices", 随机_加权选择)
        .函数("全排列", "permutation", 随机_全排列)
        .函数("随机字节", "randbytes", 随机_随机字节)
    .函数("随机位", "getrandbits", 随机_随机位)
    .函数("指数分布", "expovariate", 随机_指数分布)
    .函数("三角分布", "triangular", 随机_三角分布)
    .函数("对数正态", "lognormvariate", 随机_对数正态)
    .函数("伽马分布", "gammavariate", 随机_伽马)
    .函数("贝塔分布", "betavariate", 随机_贝塔)
    .函数("帕累托分布", "paretovariate", 随机_帕累托)
    .函数("威布尔分布", "weibullvariate", 随机_威布尔);
    b.函数("冯米塞斯", "vonmisesvariate", 随机_冯米塞斯);
    b.完成("随机")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 随机字节长度正确() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        for 数量 in [0i64, 1, 5, 9] {
            let 结果 = 随机_随机字节(&mut 虚拟机, vec![值::整数(数量)]).unwrap();
            match 结果 {
                值::字节串(字节) => assert_eq!(字节.len(), 数量 as usize),
                其他 => panic!("随机字节应当返回字节串，却得到 {}", 其他.类型名()),
            }
        }
    }

    #[test]
    fn 全排列不改原列表() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 原列表 = 列表值(vec![值::整数(1), 值::整数(2), 值::整数(3)]);
        let 结果 = 随机_全排列(&mut 虚拟机, vec![原列表.clone()]).unwrap();
        match 结果 {
            值::列表(新列表) => {
                let 新项目 = 新列表.borrow().clone();
                assert_eq!(新项目.len(), 3);
                let mut 排序 = 新项目.clone();
                排序.sort_by_key(|项| 项.取整数().unwrap_or(0));
                assert_eq!(排序, vec![值::整数(1), 值::整数(2), 值::整数(3)]);
            }
            其他 => panic!("全排列应当返回列表，却得到 {}", 其他.类型名()),
        }
        // 原列表必须原封不动
        match 原列表 {
            值::列表(原) => assert_eq!(
                原.borrow().clone(),
                vec![值::整数(1), 值::整数(2), 值::整数(3)]
            ),
            _ => unreachable!(),
        }
    }

    #[test]
    fn 加权选择返回指定个数() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let 序列 = 列表值(vec![值::文本("甲".into()), 值::文本("乙".into())]);
        let 权重 = 列表值(vec![值::整数(1), 值::整数(0)]);
        let 结果 = 随机_加权选择(&mut 虚拟机, vec![序列, 权重, 值::整数(4)]).unwrap();
        match 结果 {
            值::列表(输出) => {
                let 输出项 = 输出.borrow().clone();
                assert_eq!(输出项.len(), 4);
                for 项 in 输出项.iter() {
                    assert_eq!(项, &值::文本("甲".into()));
                }
            }
            其他 => panic!("加权选择应当返回列表，却得到 {}", 其他.类型名()),
        }
    }

    #[test]
    fn 正态与高斯均值接近设定值() {
        let mut 虚拟机 = 虚拟机::新建().unwrap();
        let mut 总和 = 0.0f64;
        let 次数 = 2000;
        for _ in 0..次数 {
            let 值 = 随机_正态(&mut 虚拟机, vec![值::浮点(10.0), 值::浮点(1.0)]).unwrap();
            总和 += 值.取数值().unwrap().取浮点();
        }
        let 均值 = 总和 / 次数 as f64;
        assert!(均值 > 9.8 && 均值 < 10.2, "正态均值 = {}", 均值);

        let mut 总和 = 0.0f64;
        for _ in 0..次数 {
            let 值 = 随机_高斯(&mut 虚拟机, vec![值::浮点(0.0), 值::浮点(2.0)]).unwrap();
            总和 += 值.取数值().unwrap().取浮点();
        }
        let 均值 = 总和 / 次数 as f64;
        assert!(均值 > -0.3 && 均值 < 0.3, "高斯均值 = {}", 均值);
    }
}

