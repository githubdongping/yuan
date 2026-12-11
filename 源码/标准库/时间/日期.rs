use super::*;
pub(crate) fn 建日期() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("现在", "now", 日期_现在)
        .函数("今天", "today", 日期_今天)
        .函数("构造", "创建", 日期_构造)
        .函数("格式化", "format", 日期_格式化)
        .函数("解析", "解析为", 日期_解析)
        .函数("年", "year", 日期_年)
        .函数("月", "month", 日期_月)
        .函数("日", "day", 日期_日)
        .函数("时", "hour", 日期_时)
        .函数("分", "minute", 日期_分)
        .函数("秒", "second", 日期_秒)
        .函数("星期", "weekday", 日期_星期)
        .函数("星期名", "weekday_name", 日期_星期名)
        .函数("相差", "diff", 日期_差)
        .函数("加天", "add_days", 日期_加天)
        .函数("加秒", "add_seconds", 日期_加秒)
        .函数("是闰年", "is_leap", 日期_是否闰年);
    b.完成("日期")
}

pub(crate) fn 日期_差(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 1)? - 数值实参(&实参, 0)?))
}

pub(crate) fn 日期_加天(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)? + 数值实参(&实参, 1)? * 86_400.0))
}

pub(crate) fn 日期_加秒(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(数值实参(&实参, 0)? + 数值实参(&实参, 1)?))
}

pub(crate) fn 日期_是否闰年(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 数值实参(&实参, 0)? as i64;
    Ok(值::布尔((y % 4 == 0 && y % 100 != 0) || y % 400 == 0))
}

pub(crate) fn 日期_现在(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(浮点值(当前秒数()))
}

pub(crate) fn 日期_今天(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 当前秒数().floor() as i64;
    Ok(浮点值((秒集.div_euclid(86_400) * 86_400) as f64))
}

pub(crate) fn 数据类_字段(秒集: f64) -> (i64, u32, u32, u32, u32, u32, i64) {
    let 合计 = 秒集.floor() as i64;
    let 天数 = 合计.div_euclid(86_400);
    let 余数 = 合计.rem_euclid(86_400);
    let (y, m, d) = 天数转日期(天数);
    (
        y,
        m,
        d,
        (余数 / 3600) as u32,
        ((余数 % 3600) / 60) as u32,
        (余数 % 60) as u32,
        天数,
    )
}

pub(crate) fn 日期_构造(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let y = 数值实参(&实参, 0)? as i64;
    let 月值 = 数值实参(&实参, 1)? as u32;
    let d = 数值实参(&实参, 2)? as u32;
    let h = if 实参.len() > 3 { 数值实参(&实参, 3)? as i64 } else { 0 };
    let 成员索引 = if 实参.len() > 4 { 数值实参(&实参, 4)? as i64 } else { 0 };
    let 集合值 = if 实参.len() > 5 { 数值实参(&实参, 5)? as i64 } else { 0 };
    if !(1..=12).contains(&月值) {
        return Err(运行时错误::新建("ValueError", "月份必须在 1..12 之间"));
    }
    if !(1..=31).contains(&d) {
        return Err(运行时错误::新建("ValueError", "日必须在 1..31 之间"));
    }
    let 天数 = 日期转天数(y, 月值, d);
    Ok(浮点值((天数 * 86_400 + h * 3600 + 成员索引 * 60 + 集合值) as f64))
}

pub(crate) fn 日期_格式化(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = 数值实参(&实参, 0)?;
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    Ok(文本值(格式化纪元(秒集, &fmt)))
}

pub(crate) fn 日期_解析(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "日期.解析 需要一个文本参数")),
    };
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    let 字: Vec<char> = 文本错误.chars().collect();
    let 格式: Vec<char> = fmt.chars().collect();
    let (mut y, mut 月值, mut d, mut h, mut 成员索引, mut 集合值) = (1970i64, 1u32, 1u32, 0i64, 0i64, 0i64);
    let mut 位置 = 0usize;
    let mut i = 0usize;
    while i < 格式.len() {
        let c = 格式[i];
        if c == '%' {
            i += 1;
            if i >= 格式.len() {
                return Err(运行时错误::新建("ValueError", "日期.解析 的格式串不完整"));
            }
            let 说明 = 格式[i];
            let 宽 = if 说明 == 'Y' { 4 } else { 2 };
            let 起 = 位置;
            while 位置 < 字.len() && 位置 - 起 < 宽 && 字[位置].is_ascii_digit() {
                位置 += 1;
            }
            if 位置 == 起 {
                return Err(运行时错误::新建("ValueError", "日期.解析：文本与格式不匹配"));
            }
            let 数: i64 = 字[起..位置].iter().collect::<String>().parse().unwrap_or(0);
            match 说明 {
                'Y' => y = 数,
                'm' => 月值 = 数 as u32,
                'd' => d = 数 as u32,
                'H' => h = 数,
                'M' => 成员索引 = 数,
                'S' => 集合值 = 数,
                _ => return Err(运行时错误::新建("ValueError", "日期.解析 不支持的格式说明")),
            }
            i += 1;
            continue;
        }
        if 位置 < 字.len() && 字[位置] == c {
            位置 += 1;
        } else if c.is_whitespace() {
            while 位置 < 字.len() && 字[位置].is_whitespace() {
                位置 += 1;
            }
        } else {
            return Err(运行时错误::新建("ValueError", "日期.解析：文本与格式不匹配"));
        }
        i += 1;
    }
    let 天数 = 日期转天数(y, 月值, d);
    Ok(浮点值((天数 * 86_400 + h * 3600 + 成员索引 * 60 + 集合值) as f64))
}

pub(crate) fn 日期_年(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).0))
}

pub(crate) fn 日期_月(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).1 as i64))
}

pub(crate) fn 日期_日(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).2 as i64))
}

pub(crate) fn 日期_时(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).3 as i64))
}

pub(crate) fn 日期_分(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).4 as i64))
}

pub(crate) fn 日期_秒(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(数据类_字段(数值实参(&实参, 0)?).5 as i64))
}

pub(crate) fn 日期_星期(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 天数 = 数据类_字段(数值实参(&实参, 0)?).6;
    // 1970-01-01 是星期四；以周一为 0。
    Ok(值::整数((天数 + 3).rem_euclid(7)))
}

pub(crate) fn 日期_星期名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 天数 = 数据类_字段(数值实参(&实参, 0)?).6;
    let 下标 = (天数 + 3).rem_euclid(7) as usize;
    const 名称表: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
    Ok(文本值(名称表[下标]))
}
