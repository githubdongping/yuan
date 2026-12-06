// —— 日历（calendar 的核心查询） ——

use super::*;
pub(crate) fn 取年月(实参: &[值]) -> Result<(i64, u32), 运行时错误> {
    let y = 整数实参(&实参, 0)?;
    let m = 整数实参(&实参, 1)?;
    if !(1..=12).contains(&m) {
        return Err(运行时错误::新建("ValueError", "月份必须在 1 到 12 之间"));
    }
    Ok((y, m as u32))
}

pub(crate) fn 日历_月天数判断(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

pub(crate) fn 日历_月天数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (y, m) = 取年月(&实参)?;
    Ok(值::整数(日历_月天数判断(y, m) as i64))
}

pub(crate) fn 日历_一年天数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 整数实参(&实参, 0)?;
    let 跨年值 = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    Ok(值::整数(if 跨年值 { 366 } else { 365 }))
}

pub(crate) fn 日历_月首星期(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (y, m) = 取年月(&实参)?;
    let 天数 = 日期转天数(y, m, 1);
    // 1970-01-01 是星期四，按「周一 = 0」的 CPython 约定换算。
    let 宽度值2 = (天数 + 3).rem_euclid(7);
    Ok(值::整数(宽度值2))
}

pub(crate) fn 日历_星期几(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 整数实参(&实参, 0)?;
    let m = 整数实参(&实参, 1)?;
    let d = 整数实参(&实参, 2)?;
    let 天数 = 日期转天数(y, m as u32, d as u32);
    Ok(值::整数((天数 + 3).rem_euclid(7)))
}


pub(crate) fn 日历_月各周(年值: i64, 月值: i64) -> Vec<String> {
    let first = 日期转天数(年值, 月值 as u32, 1);
    let 起点 = (first + 3).rem_euclid(7) as usize;
    let 维度 = 日历_月天数判断(年值, 月值 as u32) as usize;
    let mut 周集 = Vec::new();
    let mut 日值 = 1usize;
    let mut cell = 0usize;
    while 日值 <= 维度 {
        let mut 行 = String::new();
        for _ in 0..7 {
            if cell < 起点 || 日值 > 维度 {
                行.push_str("  ");
            } else {
                行.push_str(&format!("{:2}", 日值));
                日值 += 1;
            }
            cell += 1;
            if cell % 7 != 0 {
                行.push(' ');
            }
        }
        周集.push(行);
    }
    周集
}

pub(crate) fn 日历_月块(年值: i64, 月值: i64) -> Vec<String> {
    let 名称集 = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let 标题值 = format!("{} {}", 名称集[(月值 - 1) as usize], 年值);
    let mut 块集 = vec![format!("{:^20}", 标题值)];
    块集.push("Mo Tu We Th Fr Sa Su".to_string());
    块集.extend(日历_月各周(年值, 月值));
    块集
}

pub(crate) fn 日历_月历文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 年值 = 取实参(&实参, 0)?.取整数().unwrap_or(1970);
    let 月值 = 取实参(&实参, 1)?.取整数().unwrap_or(1);
    if !(1..=12).contains(&月值) {
        return Err(运行时错误::新建("ValueError", "月份必须在 1 到 12 之间"));
    }
    let mut 输出 = String::new();
    for 行 in 日历_月块(年值, 月值) {
        输出.push_str(行.trim_end());
        输出.push('\n');
    }
    Ok(文本值(输出))
}

pub(crate) fn 日历_年历文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 年值 = 取实参(&实参, 0)?.取整数().unwrap_or(1970);
    let 名称集 = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let mut 输出 = String::new();
    输出.push_str(format!("{:^72}", 年值.to_string()).trim_end());
    输出.push('\n');
    for 月份集 in [[1i64, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]] {
        let 块集: Vec<Vec<String>> = 月份集
            .iter()
            .map(|m| {
                let mut b = vec![format!("{:^20}", 名称集[(*m - 1) as usize])];
                b.push("Mo Tu We Th Fr Sa Su".to_string());
                b.extend(日历_月各周(年值, *m));
                b
            })
            .collect();
        输出.push('\n');
        let mut 片段: Vec<String> = Vec::new();
        for b in &块集 {
            片段.push(b[0].clone());
        }
        输出.push_str(片段.join("      ").trim_end());
        输出.push('\n');
        片段.clear();
        for b in &块集 {
            片段.push(b[1].clone());
        }
        输出.push_str(片段.join("      ").trim_end());
        输出.push('\n');
        let 高度值 = 块集.iter().map(|b| b.len() - 2).max().unwrap_or(0);
        for j in 0..高度值 {
            let mut 片段: Vec<String> = Vec::new();
            for b in &块集 {
                if j + 2 < b.len() {
                    片段.push(b[j + 2].clone());
                } else {
                    片段.push(" ".repeat(20));
                }
            }
            输出.push_str(片段.join("      ").trim_end());
            输出.push('\n');
        }
    }
    Ok(文本值(输出.trim_end_matches('\n').to_string()))
}

pub(crate) fn 日期转天数(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let 纪元 = if y >= 0 { y } else { y - 399 } / 400;
    let 年结束 = y - 纪元 * 400;
    let 映射值 = (m as i64 + 9) % 12;
    let 年内第几天2 = (153 * 映射值 + 2) / 5 + d as i64 - 1;
    let 已判定 = 年结束 * 365 + 年结束 / 4 - 年结束 / 100 + 年内第几天2;
    纪元 * 146097 + 已判定 - 719468
}

pub(crate) fn 日历_年总天数(y: i64) -> i64 {
    if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
        366
    } else {
        365
    }
}

pub(crate) fn 建日历() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("月天数", "month_days", 日历_月天数);
    b.函数("一年天数", "year_days", 日历_一年天数);
    b.函数("月首星期", "first_weekday", 日历_月首星期);
    b.函数("星期几", "weekday", 日历_星期几);
    b.函数("月历文本", "month_text", 日历_月历文本);
    b.函数("年历文本", "year_text", 日历_年历文本);
    b.完成("日历")
}
