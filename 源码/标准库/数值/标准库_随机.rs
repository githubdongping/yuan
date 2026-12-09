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

pub(crate) fn 随机_种子(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 整数实参(&实参, 0)? as u64;
    随机状态.with(|c| c.set(s | 1));
    Ok(值::空)
}

pub(crate) fn 建随机() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("随机浮点", "random", 随机_随机浮点)
        .函数("随机整数", "randint", 随机_随机整数)
        .函数("随机范围", "randrange", 随机_随机整数范围)
        .函数("均匀", "uniform", 随机_均匀)
        .函数("选择", "choice", 随机_选择)
        .函数("打乱", "shuffle", 随机_打乱)
        .函数("抽样", "sample", 随机_抽样)
        .函数("种子", "seed", 随机_种子);
    b.完成("随机")
}
