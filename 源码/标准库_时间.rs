// -- 时间 ---------------------------------------------------------------

fn 当前秒数() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn 时间_当前时间(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(当前秒数()))
}

fn 时间_单调(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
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

fn 时间_性能计数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    时间_单调(_虚拟机, 实参)
}

fn 时间_睡眠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    if 秒集 < 0.0 {
        return Err(运行时错误::新建("ValueError", "睡眠：秒数不能为负数"));
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(秒集));
    Ok(值::空)
}

fn 时间_世界时(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    let (y, 月值, d, h, 成员索引, 集合值, 天数) = 数据类_字段(秒集);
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
    Ok(值::字典(Rc::new(RefCell::new(字典))))
}

fn 时间_格式化时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    let fmt = if 实参.len() > 1 {
        字符串(&实参, 1)?
    } else {
        "%Y-%m-%d %H:%M:%S".to_string()
    };
    Ok(文本值(格式化纪元(秒集, &fmt)))
}

/// 把 Unix 时间戳按格式串渲染。只支持 `%Y %m %d %H %M %S` 六个转换符。
fn 格式化纪元(秒集: f64, fmt: &str) -> String {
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
            Some('e') => 输出.push_str(&format!("{:2}", 日值)),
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
fn 天数转日期(z: i64) -> (i64, u32, u32) {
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


fn 时间_纳秒时间戳(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数((当前秒数() * 1_000_000_000.0) as i64))
}

fn 单调纳秒() -> i64 {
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

fn 时间_单调纳秒(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(单调纳秒()))
}

fn 时间_性能计数纳秒(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(单调纳秒()))
}

fn 时间_时间文本(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    let 合计 = 秒集.floor() as i64;
    let 天数 = 合计.div_euclid(86_400);
    let 余数 = 合计.rem_euclid(86_400);
    let (hour, 成员索引, 秒值) = (余数 / 3600, (余数 % 3600) / 60, 余数 % 60);
    let (年值, 月值, 日值) = 天数转日期(天数);
    let 星期 = ["一", "二", "三", "四", "五", "六", "日"];
    let w = (天数 + 3).rem_euclid(7) as usize;
    Ok(文本值(format!(
        "{} 月 {:02} {:02} {:02}:{:02}:{:02} {}",
        星期[w], 月值, 日值, hour, 成员索引, 秒值, 年值
    )))
}

/// `strptime` 的最小子集：`%Y %m %d %H %M %S %j`，返回与世界时同形的字典。
fn 时间_解析时间(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let fmt = 字符串(&实参, 0)?;
    let 文本错误 = 字符串(&实参, 1)?;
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

fn 建时间() -> 值 {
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
        .函数("时间文本", "ctime", 时间_时间文本);
    b.完成("时间")
}
