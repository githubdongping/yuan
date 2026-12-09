// -- 时间 ---------------------------------------------------------------

use super::*;
pub(crate) fn 当前秒数() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub(crate) fn 拒绝参数(实参: &[值], 中文名: &str) -> Result<(), 运行时错误> {
    if !实参.is_empty() {
        return Err(运行时错误::新建(
            "TypeError",
            format!("{}() 不接受参数", 中文名),
        ));
    }
    Ok(())
}

pub(crate) fn 时间_当前时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    拒绝参数(&实参, "时间戳")?;
    Ok(浮点值(当前秒数()))
}

pub(crate) fn 时间_单调(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    拒绝参数(&实参, "单调时钟")?;
    use std::time::Instant;
    // 进程级单调时钟，报告自首次调用以来经过的秒数。
    thread_local! {
        static 起始: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    let 已用时 = 起始.with(|c| match c.get() {
        Some(t) => t.elapsed().as_secs_f64(),
        None => {
            c.set(Some(Instant::now()));
            0.0
        }
    });
    Ok(浮点值(已用时))
}

pub(crate) fn 时间_性能计数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    时间_单调(_虚拟机, 实参)
}

pub(crate) fn 时间_睡眠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    if 秒集 < 0.0 {
        return Err(运行时错误::新建("ValueError", "睡眠：秒数不能为负数"));
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(秒集));
    Ok(值::空)
}

pub(crate) fn 时间_世界时(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    Ok(世界时字典(秒集, 0))
}

/// 把时间戳拆成时间结构字典；`偏移秒` 是相对 UTC 的偏移（本地时间用）。
pub(crate) fn 世界时字典(秒集: f64, 偏移秒: i64) -> 值 {
    let (y, 月值, d, h, 成员索引, 集合值, 天数) = 数据类_字段(秒集 + 偏移秒 as f64);
    let 年内第几天 = 天数 - 日期转天数(y, 1, 1) + 1;
    let 星期几 = (天数 + 3).rem_euclid(7);
    let mut 字典: crate::值模块::字典 = Default::default();
    字典.插入(文本值("年"), 值::整数(y));
    字典.插入(文本值("月"), 值::整数(月值 as i64));
    字典.插入(文本值("日"), 值::整数(d as i64));
    字典.插入(文本值("时"), 值::整数(h as i64));
    字典.插入(文本值("分"), 值::整数(成员索引 as i64));
    字典.插入(文本值("秒"), 值::整数(集合值 as i64));
    字典.插入(文本值("星期"), 值::整数(星期几));
    字典.插入(文本值("一年第几天"), 值::整数(年内第几天));
    值::字典(Rc::new(RefCell::new(字典)))
}

/// 本地时区相对 UTC 的偏移（秒）。Windows 上现算，其它平台暂按 0。
pub(crate) fn 本地偏移秒() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct 系统时间 {
            年: u16,
            月: u16,
            星期: u16,
            日: u16,
            时: u16,
            分: u16,
            秒: u16,
            毫秒: u16,
        }
        extern "system" {
            fn GetLocalTime(时间: *mut 系统时间);
            fn GetSystemTime(时间: *mut 系统时间);
        }
        let 空时间 = || 系统时间 {
            年: 0,
            月: 0,
            星期: 0,
            日: 0,
            时: 0,
            分: 0,
            秒: 0,
            毫秒: 0,
        };
        let 转秒 = |t: &系统时间| -> i64 {
            let 天数 = 日期转天数(t.年 as i64, 1, 1) + 自年初天数(t.年 as i64, t.月 as i64, t.日 as i64) - 1;
            天数 * 86_400 + t.时 as i64 * 3600 + t.分 as i64 * 60 + t.秒 as i64
        };
        // SAFETY: 两个都是 Win32 的填充结构体，传进去就被写满，不会读未初始化的数据。
        unsafe {
            let mut 本地 = 空时间();
            let mut 世界 = 空时间();
            GetLocalTime(&mut 本地);
            GetSystemTime(&mut 世界);
            let 差 = 转秒(&本地) - 转秒(&世界);
            // 容错：整小时取整，避开两次调用之间跨秒的抖动。
            if 差.abs() < 86_400 {
                return (差 as f64 / 3600.0).round() as i64 * 3600;
            }
            return 差;
        }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// `时间.本地时间([秒])` —— CPython `time.localtime()`。
pub(crate) fn 时间_本地时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 取秒或结构(&实参, 0)?;
    Ok(世界时字典(秒集, 本地偏移秒()))
}

/// `时间.构成时间(结构)` —— CPython `time.mktime()`：把本地时间结构变成时间戳。
pub(crate) fn 时间_构成时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 本地秒 = 取秒或结构(&实参, 0)?;
    Ok(值::浮点(本地秒 - 本地偏移秒() as f64))
}

/// `时间.时区偏移()` —— CPython `time.timezone` 的负值（我们给「本地相对 UTC 的秒数」）。
pub(crate) fn 时间_时区偏移(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    拒绝参数(&实参, "时区偏移")?;
    Ok(值::整数(本地偏移秒()))
}

/// 参数既可以是时间戳，也可以是 `世界时`/`解析时间` 返回的时间结构字典。
pub(crate) fn 取秒或结构(实参: &[值], 下标: usize) -> Result<f64, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    match &v {
        值::字典(d) => {
            let b = d.borrow();
            let 取数 = |名: &str| -> Option<i64> {
                match b.取(&文本值(名)) {
                    Some(值::整数(n)) => Some(*n),
                    Some(值::浮点(x)) => Some(x.floor() as i64),
                    _ => None,
                }
            };
            let (年, 月值, 日) = match (取数("年"), 取数("月"), 取数("日")) {
                (Some(y), Some(m), Some(d)) => (y, m, d),
                _ => {
                    return Err(运行时错误::新建(
                        "TypeError",
                        "时间结构字典缺少 年/月/日 字段",
                    ))
                }
            };
            let 秒数 = 取数("时").unwrap_or(0) * 3600
                + 取数("分").unwrap_or(0) * 60
                + 取数("秒").unwrap_or(0);
            Ok((日期转天数(年, 1, 1) + (自年初天数(年, 月值, 日) - 1)) as f64 * 86400.0
                + 秒数 as f64)
        }
        _ => 数值实参(实参, 下标),
    }
}

/// 某年某月某日是当年第几天（1 起）。
pub(crate) fn 自年初天数(年: i64, 月值: i64, 日: i64) -> i64 {
    let 各月 = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let 闰 = (年 % 4 == 0 && 年 % 100 != 0) || 年 % 400 == 0;
    let mut 天 = 日;
    for 月2 in 1..月值 {
        let 索引 = 月2.clamp(1, 12) as usize;
        天 += 各月[索引];
        if 月2 == 2 && 闰 {
            天 += 1;
        }
    }
    天
}

pub(crate) fn 时间_格式化时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 兼容两种顺序：`格式化时间(时间戳, 格式)` 与 `格式化时间(格式, 时间戳)`。
    // 第二个参数也可以是 `世界时`/`解析时间` 的时间结构字典（对应 time.strftime(fmt, t)）。
    let (秒集, fmt) = if matches!(&实参.first(), Some(值::文本(_))) {
        let fmt = 字符串(&实参, 0)?;
        if 实参.len() > 1 {
            (取秒或结构(&实参, 1)?, fmt)
        } else {
            (当前秒数(), fmt)
        }
    } else {
        let 秒 = 取秒或结构(&实参, 0)?;
        let fmt = match 实参.get(1) {
            Some(值::文本(t)) => t.to_string(),
            Some(_) => {
                return Err(运行时错误::新建(
                    "TypeError",
                    "格式化时间的格式参数必须是文本",
                ))
            }
            None => "%Y-%m-%d %H:%M:%S".to_string(),
        };
        (秒, fmt)
    };
    Ok(文本值(格式化纪元(秒集, &fmt)))
}

/// 把 Unix 时间戳按格式串渲染。支持 `%Y %y %m %d %e %H %M %S %j %w %I %p %a %A %b %B %h %%`。
pub(crate) fn 格式化纪元(秒集: f64, fmt: &str) -> String {
    let 合计 = 秒集.floor() as i64;
    let 天数 = 合计.div_euclid(86_400);
    let 余数 = 合计.rem_euclid(86_400);
    let (hour, 成员索引, 秒值) = (余数 / 3600, (余数 % 3600) / 60, 余数 % 60);
    let (年值, 月值, 日值) = 天数转日期(天数);
    let mut 输出 = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            输出.push(c);
            continue;
        }
        match chars.next() {
            Some('Y') => 输出.push_str(&年值.to_string()),
            Some('m') => 输出.push_str(&format!("{:02}", 月值)),
            Some('d') => 输出.push_str(&format!("{:02}", 日值)),
            Some('H') => 输出.push_str(&format!("{:02}", hour)),
            Some('M') => 输出.push_str(&format!("{:02}", 成员索引)),
            Some('S') => 输出.push_str(&format!("{:02}", 秒值)),
            Some('y') => 输出.push_str(&format!("{:02}", 年值.rem_euclid(100))),
            Some('j') => {
                let 年内第几天 = 天数 - 日期转天数(年值, 1, 1) + 1;
                输出.push_str(&format!("{:03}", 年内第几天));
            }
            Some('w') => 输出.push_str(&((天数 + 4).rem_euclid(7)).to_string()), // %w 星期日=0
            Some('I') => {
                let 头十二 = if hour % 12 == 0 { 12 } else { hour % 12 };
                输出.push_str(&format!("{:02}", 头十二));
            }
            Some('p') => 输出.push_str(if hour < 12 { "AM" } else { "PM" }),
            Some('a') => {
                let 名 = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
                输出.push_str(名[((天数 + 4).rem_euclid(7)) as usize]);
            }
            Some('A') => {
                let 名 = [
                    "Sunday",
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                ];
                输出.push_str(名[((天数 + 4).rem_euclid(7)) as usize]);
            }
            Some('b') | Some('h') => {
                let 名 = [
                    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                    "Dec",
                ];
                输出.push_str(名[(月值 as usize).clamp(1, 12) - 1]);
            }
            Some('B') => {
                let 名 = [
                    "January",
                    "February",
                    "March",
                    "April",
                    "May",
                    "June",
                    "July",
                    "August",
                    "September",
                    "October",
                    "November",
                    "December",
                ];
                输出.push_str(名[(月值 as usize).clamp(1, 12) - 1]);
            }
            Some('e') => 输出.push_str(&format!("{:2}", 日值)),
            Some('U') => {
                // %U：以星期日为周首；%W：以星期一为周首（0..53）。
                let 年积日 = 天数 - 日期转天数(年值, 1, 1);
                let 周内序 = (天数 + 4).rem_euclid(7); // 星期日 = 0
                let 周数 = (年积日 + 6 - 周内序).div_euclid(7);
                输出.push_str(&format!("{:02}", 周数.clamp(0, 53)));
            }
            Some('W') => {
                let 年积日 = 天数 - 日期转天数(年值, 1, 1);
                let 周内序 = (天数 + 4).rem_euclid(7); // 星期日 = 0
                let 周一序 = (周内序 + 6).rem_euclid(7);
                let 周数 = (年积日 + 6 - 周一序).div_euclid(7);
                输出.push_str(&format!("{:02}", 周数.clamp(0, 53)));
            }
            Some('c') => 输出.push_str(&格式化纪元(秒集, "%a %b %e %H:%M:%S %Y")),
            Some('x') => 输出.push_str(&格式化纪元(秒集, "%m/%d/%y")),
            Some('X') => 输出.push_str(&格式化纪元(秒集, "%H:%M:%S")),
            Some('%') => 输出.push('%'),
            Some(其他) => {
                输出.push('%');
                输出.push(其他);
            }
            None => 输出.push('%'),
        }
    }
    输出
}

/// 霍华德·辛顿的 `days -> (year, month, day)` 算法（1970-01-01 起的天数）。
pub(crate) fn 天数转日期(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let 纪元 = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let 已判定 = (z - 纪元 * 146_097) as i64;
    let 年结束 = (已判定 - 已判定 / 1460 + 已判定 / 36_524 - 已判定 / 146_096) / 365;
    let y = 年结束 + 纪元 * 400;
    let 年内第几天2 = 已判定 - (365 * 年结束 + 年结束 / 4 - 年结束 / 100);
    let 映射值 = (5 * 年内第几天2 + 2) / 153;
    let d = (年内第几天2 - (153 * 映射值 + 2) / 5 + 1) as u32;
    let m = if 映射值 < 10 { 映射值 + 3 } else { 映射值 - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}


pub(crate) fn 时间_纳秒时间戳(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    拒绝参数(&实参, "纳秒时间戳")?;
    Ok(值::整数((当前秒数() * 1_000_000_000.0) as i64))
}

pub(crate) fn 单调纳秒() -> i64 {
    use std::time::Instant;
    thread_local! {
        static 起始: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    起始.with(|c| match c.get() {
        Some(t) => t.elapsed().as_nanos() as i64,
        None => {
            c.set(Some(Instant::now()));
            0
        }
    })
}

pub(crate) fn 时间_单调纳秒(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(单调纳秒()))
}

pub(crate) fn 时间_性能计数纳秒(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(单调纳秒()))
}

pub(crate) fn 时间_时间文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 与 C 的 `ctime` / Python `time.ctime` 同形：`Thu Jan  1 00:00:00 1970`
    let 秒集 = 取秒或结构(&实参, 0)?;
    Ok(文本值(格式化纪元(秒集, "%a %b %e %H:%M:%S %Y")))
}

/// `strptime` 的最小子集：`%Y %m %d %H %M %S %j`，返回与世界时同形的字典。
pub(crate) fn 时间_解析时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 兼容两种顺序：`解析时间(格式, 文本)`（旧）与 `解析时间(文本, 格式)`（Python strptime）。
    let 首参 = 字符串(&实参, 0)?;
    let 次参 = 字符串(&实参, 1)?;
    let (fmt, 文本错误) = if 首参.contains('%') { (首参, 次参) } else { (次参, 首参) };
    let 文件计数: Vec<char> = fmt.chars().collect();
    let 表值二: Vec<char> = 文本错误.chars().collect();
    let mut 文件丙 = 0usize;
    let mut 时间索引 = 0usize;
    let mut 年 = 1970i64;
    let mut 月 = 1i64;
    let mut 日 = 1i64;
    let mut 时 = 0i64;
    let mut 分 = 0i64;
    let mut 秒 = 0i64;
    fn 读数(表值二: &[char], 时间索引: &mut usize, 位数: usize) -> Option<i64> {
        let mut s = String::new();
        while *时间索引 < 表值二.len() && s.len() < 位数 && 表值二[*时间索引].is_ascii_digit() {
            s.push(表值二[*时间索引]);
            *时间索引 += 1;
        }
        s.parse::<i64>().ok()
    }
    while 文件丙 < 文件计数.len() {
        if 文件计数[文件丙] != '%' {
            if 时间索引 < 表值二.len() && 表值二[时间索引] == 文件计数[文件丙] {
                文件丙 += 1;
                时间索引 += 1;
                continue;
            }
            return Err(运行时错误::新建("ValueError", "解析时间：文本与格式不匹配"));
        }
        文件丙 += 1;
        if 文件丙 >= 文件计数.len() {
            break;
        }
        let c = 文件计数[文件丙];
        文件丙 += 1;
        match c {
            'Y' => {
                年 = 读数(&表值二, &mut 时间索引, 4).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少年"))?
            }
            'm' => {
                月 = 读数(&表值二, &mut 时间索引, 2).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少月"))?
            }
            'd' => {
                日 = 读数(&表值二, &mut 时间索引, 2).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少日"))?
            }
            'H' => {
                时 = 读数(&表值二, &mut 时间索引, 2).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少时"))?
            }
            'M' => {
                分 = 读数(&表值二, &mut 时间索引, 2).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少分"))?
            }
            'S' => {
                秒 = 读数(&表值二, &mut 时间索引, 2).ok_or_else(|| 运行时错误::新建("ValueError", "解析时间：缺少秒"))?
            }
            'j' => {
                let _ = 读数(&表值二, &mut 时间索引, 3);
            }
            '%' => {
                if 时间索引 < 表值二.len() && 表值二[时间索引] == '%' {
                    时间索引 += 1;
                }
            }
            _ => return Err(运行时错误::新建("ValueError", "解析时间：不支持的转换符")),
        }
    }
    let 天数 = 日期转天数(年, 月 as u32, 日 as u32);
    let 年内第几天 = 天数 - 日期转天数(年, 1, 1) + 1;
    let 星期几 = (天数 + 3).rem_euclid(7);
    let mut 字典: crate::值模块::字典 = Default::default();
    字典.插入(文本值("年"), 值::整数(年));
    字典.插入(文本值("月"), 值::整数(月));
    字典.插入(文本值("日"), 值::整数(日));
    字典.插入(文本值("时"), 值::整数(时));
    字典.插入(文本值("分"), 值::整数(分));
    字典.插入(文本值("秒"), 值::整数(秒));
    字典.插入(文本值("星期"), 值::整数(星期几));
    字典.插入(文本值("一年第几天"), 值::整数(年内第几天));
    Ok(值::字典(Rc::new(RefCell::new(字典))))
}

pub(crate) fn 建时间() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("时间戳", "time", 时间_当前时间)
        .函数("单调时钟", "monotonic", 时间_单调)
        .函数("性能计数", "perf_counter", 时间_性能计数)
        .函数("睡眠", "sleep", 时间_睡眠)
        .函数("格式化时间", "strftime", 时间_格式化时间)
        .函数("世界时", "gmtime", 时间_世界时)
        .函数("纳秒时间戳", "time_ns", 时间_纳秒时间戳)
        .函数("单调纳秒", "monotonic_ns", 时间_单调纳秒)
        .函数("性能计数纳秒", "perf_counter_ns", 时间_性能计数纳秒)
        .函数("解析时间", "strptime", 时间_解析时间)
        .函数("时间文本", "ctime", 时间_时间文本)
        .函数("本地时间", "localtime", 时间_本地时间)
        .函数("构成时间", "mktime", 时间_构成时间)
        .函数("时区偏移", "timezone", 时间_时区偏移);
    b.完成("时间")
}

#[cfg(test)]
mod 扩展测试 {
    use super::*;

    #[test]
    fn 本地偏移是整小时() {
        let 偏移 = 本地偏移秒();
        assert_eq!(偏移 % 3600, 0, "偏移应当是整小时，实际 {}", 偏移);
        assert!(偏移.abs() <= 14 * 3600);
    }

    #[test]
    fn 世界时字典带年与星期() {
        match 世界时字典(0.0, 0) {
            值::字典(d) => {
                let b = d.borrow();
                match b.取(&文本值("年")) {
                    Some(值::整数(y)) => assert_eq!(*y, 1970),
                    _ => panic!("年 必须是整数"),
                }
                match b.取(&文本值("星期")) {
                    Some(值::整数(w)) => assert_eq!(*w, 3),
                    _ => panic!("星期 必须是整数"),
                }
            }
            _ => panic!("世界时字典 必须返回字典"),
        }
    }

    #[test]
    fn 构成时间与本地时间往返一致() {
        let mut 虚机 = crate::虚拟机::虚拟机::新建().expect("虚拟机应当能建出来");
        let 结构 = 时间_本地时间(&mut 虚机, vec![值::浮点(1_700_000_000.0)]).unwrap();
        let 秒 = 时间_构成时间(&mut 虚机, vec![结构]).unwrap();
        match 秒 {
            值::浮点(x) => assert!((x - 1_700_000_000.0).abs() < 1.0),
            _ => panic!("构成时间 必须返回浮点"),
        }
    }
}
