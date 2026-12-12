//! `日期时间` 包：CPython `datetime.datetime` 的最小实现（真对象，不是时间戳）。
//!
//! 设计取舍：
//! - `日期` 是**真类**（`值::实例`），字段直接放在实例字典里：`年/月/日/时/分/秒/微秒/星期几`，
//!   所以 `甲.年` 是属性访问，`甲.格式化("%Y-%m-%d")` 是方法调用；
//! - 内部换算用「1970-01-01 起的秒数」（UTC，不做时区），与 `时间` 包的 `时间戳()` 一致；
//! - 与 `时间跨度` 的桥接先只做「日期 ± 秒数」和「日期 - 日期 = 秒数」两件事，
//!   真正的 `timedelta` 互操作留给后续（`时间跨度` 包里已有 `加到日期`/`减去日期`/`日期差`）。

use super::*;
use super::时间跨度;
use crate::类型对象::{新建类型, 类型对象, 类型种类};

thread_local! {
    static 日期型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
}

/// 一个时刻的全部字段（UTC 语义，无时区）。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct 时刻 {
    年: i64,
    月: u32,
    日: u32,
    时: u32,
    分: u32,
    秒: u32,
    微秒: u32,
}

const 每月天数: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn 是闰年(年: i64) -> bool {
    (年 % 4 == 0 && 年 % 100 != 0) || 年 % 400 == 0
}

fn 当月天数(年: i64, 月: u32) -> u32 {
    if 月 == 2 && 是闰年(年) {
        29
    } else {
        每月天数[(月 - 1) as usize]
    }
}

/// 公历日期 → 1970-01-01 起的天数（Howard Hinnant 的 `days_from_civil`）。
fn 到天数(年: i64, 月: u32, 日: u32) -> i64 {
    let 年 = if 月 <= 2 { 年 - 1 } else { 年 };
    let 纪元 = 年.div_euclid(400);
    let 年内 = 年.rem_euclid(400);
    let 月偏 = if 月 > 2 { 月 - 3 } else { 月 + 9 } as i64;
    let 年内天数 = (153 * 月偏 + 2) / 5 + 日 as i64 - 1;
    let 闰日 = 年内 / 4 - 年内 / 100 + 年内 / 400;
    纪元 * 146_097 + 年内 * 365 + 闰日 + 年内天数 - 719_468
}

/// 天数 → 公历日期（`civil_from_days`）。
fn 从天数(天: i64) -> (i64, u32, u32) {
    let 天 = 天 + 719_468;
    let 纪元 = 天.div_euclid(146_097);
    let 纪元内 = 天.rem_euclid(146_097);
    let 年偏 = (纪元内 - 纪元内 / 1460 + 纪元内 / 36_524 - 纪元内 / 146_096) / 365;
    let 年 = 年偏 + 纪元 * 400;
    let 年内 = 纪元内 - (365 * 年偏 + 年偏 / 4 - 年偏 / 100);
    let 月偏 = (5 * 年内 + 2) / 153;
    let 日 = (年内 - (153 * 月偏 + 2) / 5 + 1) as u32;
    let 月 = if 月偏 < 10 { 月偏 + 3 } else { 月偏 - 9 } as u32;
    (if 月 <= 2 { 年 + 1 } else { 年 }, 月, 日)
}

impl 时刻 {
    /// 换算成「1970-01-01 00:00:00 起的秒数」。
    fn 到秒(&self) -> i64 {
        到天数(self.年, self.月, self.日) * 86_400
            + self.时 as i64 * 3_600
            + self.分 as i64 * 60
            + self.秒 as i64
    }

    fn 到微秒(&self) -> i128 {
        self.到秒() as i128 * 1_000_000 + self.微秒 as i128
    }

    fn 从秒(秒: i64, 微秒: u32) -> 时刻 {
        let 天 = 秒.div_euclid(86_400);
        let 日内 = 秒.rem_euclid(86_400);
        let (年, 月, 日) = 从天数(天);
        时刻 {
            年,
            月,
            日,
            时: (日内 / 3_600) as u32,
            分: ((日内 % 3_600) / 60) as u32,
            秒: (日内 % 60) as u32,
            微秒,
        }
    }

    /// 星期一 = 0，与 CPython 的 `weekday()` 一致。
    fn 星期几(&self) -> u32 {
        (到天数(self.年, self.月, self.日) + 3).rem_euclid(7) as u32
    }

    fn 校验(&self) -> Result<(), 运行时错误> {
        if !(1..=12).contains(&self.月) {
            return Err(值错误(format!("月份必须在 1..12，得到 {}", self.月)));
        }
        if self.日 < 1 || self.日 > 当月天数(self.年, self.月) {
            return Err(值错误(format!(
                "{} 年 {} 月没有 {} 日",
                self.年, self.月, self.日
            )));
        }
        if self.时 > 23 || self.分 > 59 || self.秒 > 59 || self.微秒 > 999_999 {
            return Err(值错误("时/分/秒/微秒超出范围".to_string()));
        }
        Ok(())
    }
}

fn 类型错误(消息: String) -> 运行时错误 {
    运行时错误::新建("TypeError", 消息)
}

fn 值错误(消息: String) -> 运行时错误 {
    运行时错误::新建("ValueError", 消息)
}

fn 方法值(中文: &str, 英文: &str, 函数: crate::值模块::原生函数, 说明: &str) -> 值 {
    值::内建(内建函数对象::新建(中文, 英文, 函数, 说明))
}

fn 日期类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 日期型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let 表: Vec<(&str, &str, crate::值模块::原生函数, &str)> = vec![
        ("__初始化__", "__init__", 时刻_初始化, "日期(年, 月, 日[, 时[, 分[, 秒[, 微秒]]]])"),
        ("格式化", "strftime", 时刻_格式化, "按模板转文本（%Y %m %d %H %M %S %f %j %A %B %a %b %%）"),
        ("时间戳", "timestamp", 时刻_时间戳, "返回 1970-01-01 起的秒数（浮点）"),
        ("加秒", "add_seconds", 时刻_加秒, "返回若干秒之后的新日期"),
        ("加天", "add_days", 时刻_加天, "返回若干天之后的新日期"),
        ("替换", "replace", 时刻_替换, "返回替换若干字段后的新日期"),
        ("星期名", "weekday_name", 时刻_星期名, "「星期一」这样的中文名"),
        ("是否闰年", "is_leap", 时刻_是否闰年, "这一年是不是闰年"),
        ("今天", "today", 日期_今天, "今天的日期（类方法：可以 `日期.今天()`）"),
        ("__字符串__", "__str__", 时刻_字符串, "2024-01-02 03:04:05"),
        ("__表示__", "__repr__", 时刻_表示, "日期(2024, 1, 2, 3, 4, 5, 0)"),
        ("__等于__", "__eq__", 时刻_相等, "逐字段比较"),
        ("__小于__", "__lt__", 时刻_小于, "按时间先后"),
        ("__小于等于__", "__le__", 时刻_小于等于, "按时间先后"),
        ("__大于__", "__gt__", 时刻_大于, "按时间先后"),
        ("__大于等于__", "__ge__", 时刻_大于等于, "按时间先后"),
        ("__加法__", "__add__", 时刻_加, "日期 + 秒数"),
        ("__反向加法__", "__radd__", 时刻_反向加, "秒数 + 日期"),
        ("__减法__", "__sub__", 时刻_减, "日期 - 日期 = 秒数；日期 - 秒数 = 日期"),
    ];
    let mut 方法表: HashMap<String, 值> = HashMap::new();
    for (中文, 英文, 函数, 说明) in 表 {
        方法表.insert(中文.to_string(), 方法值(中文, 英文, 函数, 说明));
    }
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("日期", &[基准], 方法表, 类型种类::对象, false)?;
    日期型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// `日期.今天()`：今天的日期（零点）。
///
/// CPython 里 `date.today()` 是类方法，所以 `日期.今天()` 和 `某天.今天()` 都能用。
/// 这里放在类型的方法表里：实例调用时实参[0] 是实例，类型调用时实参是空的，
/// 两种情况都返回今天。
pub(crate) fn 日期_今天(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒 = 现在秒数();
    let 天 = 秒.div_euclid(86_400);
    造日期(虚机, 时刻::从秒(天 * 86_400, 0))
}

/// 把「日期」类型本身取出来（要放进模块字典用）。
pub(crate) fn 日期类型值(虚机: &mut 虚拟机) -> Result<值, 运行时错误> {
    let t = 日期类型(虚机)?;
    Ok(值::类型(t))
}

/// 造一个日期实例，字段同时写进实例字典（这样 `甲.年` 能直接读）。
fn 造日期(虚机: &mut 虚拟机, 时: 时刻) -> Result<值, 运行时错误> {
    时.校验()?;
    let 类型 = 日期类型(虚机)?;
    let 实例 = crate::值模块::实例 {
        所属类: 类型,
        字典字段: RefCell::new(crate::快速表::新建快速表()),
        载荷: RefCell::new(None),
    };
    {
        let mut 字典 = 实例.字典字段.borrow_mut();
        字典.insert("年".to_string(), 值::整数(时.年));
        字典.insert("月".to_string(), 值::整数(时.月 as i64));
        字典.insert("日".to_string(), 值::整数(时.日 as i64));
        字典.insert("时".to_string(), 值::整数(时.时 as i64));
        字典.insert("分".to_string(), 值::整数(时.分 as i64));
        字典.insert("秒".to_string(), 值::整数(时.秒 as i64));
        字典.insert("微秒".to_string(), 值::整数(时.微秒 as i64));
        字典.insert("星期几".to_string(), 值::整数(时.星期几() as i64));
    }
    Ok(值::实例(Rc::new(RefCell::new(实例))))
}

fn 取实例(实参: &[值]) -> Result<Rc<RefCell<crate::值模块::实例>>, 运行时错误> {
    match 取实参(实参, 0)? {
        值::实例(i) => Ok(i),
        其他 => Err(类型错误(format!("需要日期对象，得到「{}」", 其他.类型名()))),
    }
}

fn 读字段(实例: &Rc<RefCell<crate::值模块::实例>>, 名: &str) -> Result<i64, 运行时错误> {
    match 实例.borrow().字典字段.borrow().get(名) {
        Some(值::整数(x)) => Ok(*x),
        _ => Err(类型错误(format!("日期对象缺少字段 “{}”", 名))),
    }
}

fn 取时刻(实参: &[值]) -> Result<时刻, 运行时错误> {
    let 实例 = 取实例(实参)?;
    Ok(时刻 {
        年: 读字段(&实例, "年")?,
        月: 读字段(&实例, "月")? as u32,
        日: 读字段(&实例, "日")? as u32,
        时: 读字段(&实例, "时")? as u32,
        分: 读字段(&实例, "分")? as u32,
        秒: 读字段(&实例, "秒")? as u32,
        微秒: 读字段(&实例, "微秒")? as u32,
    })
}

// ---------- 模块级函数 ----------

pub(crate) fn 日期时间_现在(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒 = 现在秒数();
    造日期(虚机, 时刻::从秒(秒, 0))
}

pub(crate) fn 日期时间_今天(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒 = 现在秒数();
    let 天 = 秒.div_euclid(86_400);
    造日期(虚机, 时刻::从秒(天 * 86_400, 0))
}

pub(crate) fn 日期时间_从时间戳(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    造日期(虚机, 时刻::从秒(整数实参(&实参, 0)?, 0))
}

pub(crate) fn 日期时间_构造(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 时刻 {
        年: 整数实参(&实参, 0)?,
        月: 整数实参(&实参, 1)? as u32,
        日: 整数实参(&实参, 2)? as u32,
        时: 取整数或(&实参, 3, 0)? as u32,
        分: 取整数或(&实参, 4, 0)? as u32,
        秒: 取整数或(&实参, 5, 0)? as u32,
        微秒: 取整数或(&实参, 6, 0)? as u32,
    };
    造日期(虚机, 时)
}


/// `日期时间.解析模板(文本, 模板)`：`strptime` 的子集（`%Y %y %m %d %H %M %S %f %%`）。
pub(crate) fn 日期时间_解析模板(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = match 实参.get(0) {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(类型错误("解析模板() 需要 (文本, 模板)".into())),
    };
    let 模板 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(类型错误("解析模板() 需要 (文本, 模板)".into())),
    };
    let 时 = 按模板解析(&文本, &模板)?;
    造日期(虚机, 时)
}

/// 按模板逐段吃掉输入，缺省与 CPython 一致：1900-01-01 00:00:00。
fn 按模板解析(文本: &str, 模板: &str) -> Result<时刻, 运行时错误> {
    let 输入: Vec<char> = 文本.chars().collect();
    let 式: Vec<char> = 模板.chars().collect();
    let (mut 年, mut 月, mut 日) = (1900i64, 1i64, 1i64);
    let (mut 时, mut 分, mut 秒, mut 微) = (0i64, 0i64, 0i64, 0i64);
    let mut i = 0usize;
    let mut j = 0usize;
    let 取数 = |输入: &[char], 从: usize, 位: usize| -> Option<i64> {
        if 从 + 位 > 输入.len() {
            return None;
        }
        let mut 值 = 0i64;
        for k in 0..位 {
            let 位字符 = 输入[从 + k];
            let 数字 = 位字符.to_digit(10)?;
            值 = 值 * 10 + 数字 as i64;
        }
        Some(值)
    };
    while j < 式.len() {
        let 记号 = 式[j];
        if 记号 != '%' {
            if j + 1 < 式.len() && 式[j + 1] == '%' && 记号 == '%' {
                j += 2;
                continue;
            }
            if i < 输入.len() && 输入[i] == 记号 {
                i += 1;
                j += 1;
                continue;
            }
            if 记号.is_whitespace() && i < 输入.len() && 输入[i].is_whitespace() {
                i += 1;
                j += 1;
                continue;
            }
            return Err(值错误(format!(
                "按模板解析失败：第 {} 个字符应当是 “{}”，实际是 “{}”",
                 j + 1, 记号, 输入.get(i).copied().unwrap_or(' ')
            )));
        }
        let 指令 = *式.get(j + 1).ok_or_else(|| 值错误("模板末尾多了一个 %".into()))?;
        j += 2;
        match 指令 {
            '%' => {
                if i >= 输入.len() || 输入[i] != '%' {
                    return Err(值错误("按模板解析失败：期望百分号".into()));
                }
                i += 1;
            }
            'Y' => {
                年 = 取数(&输入, i, 4).ok_or_else(|| 值错误("按模板解析失败：年份不够4位".into()))?;
                i += 4;
            }
            'y' => {
                let 两位 = 取数(&输入, i, 2).ok_or_else(|| 值错误("按模板解析失败：年份不够2位".into()))?;
                年 = if 两位 >= 69 { 1900 + 两位 } else { 2000 + 两位 };
                i += 2;
            }
            'm' | 'd' | 'H' | 'M' | 'S' | 'j' => {
                let 数 = 取数(&输入, i, 2).ok_or_else(|| 值错误("按模板解析失败：数字不够2位".into()))?;
                i += 2;
                match 指令 {
                    'm' => 月 = 数,
                    'd' => 日 = 数,
                    'H' => 时 = 数,
                    'M' => 分 = 数,
                    'S' => 秒 = 数,
                    _ => {}
                }
            }
            'f' => {
                let 起点 = i;
                let mut 累 = 0i64;
                let mut 位 = 0usize;
                while i < 输入.len() && 位 < 6 {
                    match 输入[i].to_digit(10) {
                        Some(数) => {
                            累 = 累 * 10 + 数 as i64;
                            位 += 1;
                            i += 1;
                        }
                        None => break,
                    }
                }
                if i == 起点 {
                    return Err(值错误("按模板解析失败：微秒字段是空的".into()));
                }
                for _ in 位..6 {
                    累 *= 10;
                }
                微 = 累;
            }
            其他 => {
                return Err(值错误(format!("模板里有不支持的指令：%{}", 其他)));
            }
        }
    }
    let 结果 = 时刻 {
        年,
        月: 月 as u32,
        日: 日 as u32,
        时: 时 as u32,
        分: 分 as u32,
        秒: 秒 as u32,
        微秒: 微 as u32,
    };
    结果.校验()?;
    Ok(结果)
}

pub(crate) fn 日期时间_解析(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    let 时 = 解析时刻(&文本)?;
    造日期(虚机, 时)
}

/// 取第 `下标` 个实参当整数，缺省就用 `缺省`（下标从 0 数，模块函数与方法的差异由调用方处理）。
fn 取整数或(实参: &[值], 下标: usize, 缺省: i64) -> Result<i64, 运行时错误> {
    match 实参.get(下标) {
        None => Ok(缺省),
        Some(值::整数(x)) => Ok(*x),
        Some(值::布尔(x)) => Ok(*x as i64),
        Some(值::浮点(f)) => Ok(*f as i64),
        Some(其他) => Err(类型错误(format!(
            "第 {} 个参数应当是整数，而得到「{}」",
            下标 + 1,
            其他.类型名()
        ))),
    }
}

/// 解析 `YYYY-MM-DD`、`YYYY-MM-DD HH:MM`、`YYYY-MM-DD HH:MM:SS[.ffffff]`（空格或 `T` 分隔）。
fn 解析时刻(文本: &str) -> Result<时刻, 运行时错误> {
    let 坏 = || 值错误(format!("无法解析日期时间：{:?}", 文本));
    let 文本 = 文本.trim();
    let (日期部分, 时间部分) = match 文本.find(['T', ' ']) {
        Some(i) => (&文本[..i], Some(&文本[i + 1..])),
        None => (文本, None),
    };
    let 日期组: Vec<&str> = 日期部分.split('-').collect();
    if 日期组.len() != 3 {
        return Err(坏());
    }
    let 年: i64 = 日期组[0].parse().map_err(|_| 坏())?;
    let 月: u32 = 日期组[1].parse().map_err(|_| 坏())?;
    let 日: u32 = 日期组[2].parse().map_err(|_| 坏())?;
    let mut 时 = 0u32;
    let mut 分 = 0u32;
    let mut 秒 = 0u32;
    let mut 微秒 = 0u32;
    if let Some(时间) = 时间部分 {
        let (主体, 小数) = match 时间.find('.') {
            Some(i) => (&时间[..i], Some(&时间[i + 1..])),
            None => (时间, None),
        };
        let 组: Vec<&str> = 主体.split(':').collect();
        if 组.is_empty() || 组.len() > 3 {
            return Err(坏());
        }
        时 = 组[0].parse().map_err(|_| 坏())?;
        if 组.len() > 1 {
            分 = 组[1].parse().map_err(|_| 坏())?;
        }
        if 组.len() > 2 {
            秒 = 组[2].parse().map_err(|_| 坏())?;
        }
        if let Some(小数) = 小数 {
            let mut 片段: String = 小数.chars().take(6).collect();
            while 片段.len() < 6 {
                片段.push('0');
            }
            微秒 = 片段.parse().map_err(|_| 坏())?;
        }
    }
    let 时 = 时刻 { 年, 月, 日, 时, 分, 秒, 微秒 };
    时.校验()?;
    Ok(时)
}

fn 现在秒数() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

// ---------- 实例方法 ----------

pub(crate) fn 时刻_初始化(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() < 4 {
        return Err(类型错误(
            "日期(年, 月, 日[, 时[, 分[, 秒[, 微秒]]]]) 至少需要 3 个参数".to_string(),
        ));
    }
    let 时 = 时刻 {
        年: 整数实参(&实参, 1)?,
        月: 整数实参(&实参, 2)? as u32,
        日: 整数实参(&实参, 3)? as u32,
        时: 取整数或(&实参, 4, 0)? as u32,
        分: 取整数或(&实参, 5, 0)? as u32,
        秒: 取整数或(&实参, 6, 0)? as u32,
        微秒: 取整数或(&实参, 7, 0)? as u32,
    };
    时.校验()?;
    let 实例 = 取实例(&实参)?;
    {
        // 字段要写进实例自己的字典（以前克隆了一份表，写进去的字段全丢了）。
        let 借 = 实例.borrow();
        let mut 字典 = 借.字典字段.borrow_mut();
        字典.insert("年".to_string(), 值::整数(时.年));
        字典.insert("月".to_string(), 值::整数(时.月 as i64));
        字典.insert("日".to_string(), 值::整数(时.日 as i64));
        字典.insert("时".to_string(), 值::整数(时.时 as i64));
        字典.insert("分".to_string(), 值::整数(时.分 as i64));
        字典.insert("秒".to_string(), 值::整数(时.秒 as i64));
        字典.insert("微秒".to_string(), 值::整数(时.微秒 as i64));
        字典.insert("星期几".to_string(), 值::整数(时.星期几() as i64));
    }
    Ok(值::空)
}

pub(crate) fn 时刻_格式化(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    let 模板 = 字符串(&实参, 1)?;
    Ok(值::文本(格式化时刻(&时, &模板).into()))
}

pub(crate) fn 时刻_时间戳(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    Ok(值::浮点(时.到秒() as f64 + 时.微秒 as f64 / 1_000_000.0))
}

pub(crate) fn 时刻_加秒(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    let 偏移 = 数值实参(&实参, 1)?.trunc() as i64;
    let 秒 = 时.到秒() + 偏移;
    造日期(虚机, 时刻::从秒(秒, 时.微秒))
}

pub(crate) fn 时刻_加天(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    let 天 = 数值实参(&实参, 1)?.trunc() as i64;
    let 秒 = 时.到秒() + 天 * 86_400;
    造日期(虚机, 时刻::从秒(秒, 时.微秒))
}

pub(crate) fn 时刻_替换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 时 = 取时刻(&实参)?;
    // 替换只接受关键字实参（与 CPython 的 `replace` 一致）。
    for (键, 值) in std::mem::take(&mut 虚机.线程.待定关键字) {
        let 数字 = match 值 {
            值::整数(x) => x,
            值::布尔(x) => x as i64,
            _ => return Err(类型错误(format!("替换的 “{}” 必须是整数", 键))),
        };
        match 键.as_str() {
            "年" => 时.年 = 数字,
            "月" => 时.月 = 数字 as u32,
            "日" => 时.日 = 数字 as u32,
            "时" => 时.时 = 数字 as u32,
            "分" => 时.分 = 数字 as u32,
            "秒" => 时.秒 = 数字 as u32,
            "微秒" => 时.微秒 = 数字 as u32,
            其他 => return Err(类型错误(format!("替换不支持字段 “{}”", 其他))),
        }
    }
    if 实参.len() > 1 {
        return Err(类型错误("替换 只接受关键字实参，例如 甲.替换(年=2025)".to_string()));
    }
    造日期(虚机, 时)
}

pub(crate) fn 时刻_星期名(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    const 名字: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
    let 时 = 取时刻(&实参)?;
    Ok(值::文本(名字[时.星期几() as usize].into()))
}

pub(crate) fn 时刻_是否闰年(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    Ok(值::布尔(是闰年(时.年)))
}

pub(crate) fn 时刻_字符串(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    Ok(值::文本(格式化时刻(&时, "%Y-%m-%d %H:%M:%S").into()))
}

pub(crate) fn 时刻_表示(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    Ok(值::文本(
        format!(
            "日期({}, {}, {}, {}, {}, {}, {})",
            时.年, 时.月, 时.日, 时.时, 时.分, 时.秒, 时.微秒
        )
        .into(),
    ))
}

pub(crate) fn 时刻_相等(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 取时刻(&实参)?;
    let 乙 = match 实参.get(1) {
        Some(值::实例(_)) => match 取时刻(&实参[1..]) {
            Ok(乙) => 乙,
            // 跟不是日期的对象（比如「时间跨度」）比，结果就是不相等。
            Err(_) => return Ok(值::布尔(false)),
        },
        _ => return Ok(值::未实现),
    };
    Ok(值::布尔(甲 == 乙))
}

fn 比较(实参: &[值], f: fn(时刻, 时刻) -> bool) -> Result<值, 运行时错误> {
    let 甲 = 取时刻(实参)?;
    let 乙 = require_date(实参.get(1))?;
    Ok(值::布尔(f(甲, 乙)))
}

fn require_date(v: Option<&值>) -> Result<时刻, 运行时错误> {
    match v {
        Some(值::实例(_)) => 取时刻(std::slice::from_ref(v.unwrap())),
        _ => Err(类型错误("比较的另一边不是日期对象".to_string())),
    }
}

pub(crate) fn 时刻_小于(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    比较(&实参, |甲, 乙| 甲.到微秒() < 乙.到微秒())
}

pub(crate) fn 时刻_小于等于(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    比较(&实参, |甲, 乙| 甲.到微秒() <= 乙.到微秒())
}

pub(crate) fn 时刻_大于(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    比较(&实参, |甲, 乙| 甲.到微秒() > 乙.到微秒())
}

pub(crate) fn 时刻_大于等于(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    比较(&实参, |甲, 乙| 甲.到微秒() >= 乙.到微秒())
}

pub(crate) fn 时刻_加(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    if let Some(微秒) = 跨度微秒(实参.get(1)) {
        return 加微秒(虚机, &时, 微秒);
    }
    let 偏移 = 数值实参(&实参, 1)?.trunc() as i64;
    造日期(虚机, 时刻::从秒(时.到秒() + 偏移, 时.微秒))
}

pub(crate) fn 时刻_反向加(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 反向加法里 实参[0] 是日期、实参[1] 是左边的数（也可以是「时间跨度」）。
    let 时 = 取时刻(&实参)?;
    // `跨度 + 日期`：`跨度.__加法__` 让位之后由这里接手。
    if let Some(微秒) = 跨度微秒(实参.get(1)) {
        return 加微秒(虚机, &时, 微秒);
    }
    let 偏移 = 数值实参(&实参, 1)?.trunc() as i64;
    造日期(虚机, 时刻::从秒(时.到秒() + 偏移, 时.微秒))
}

pub(crate) fn 时刻_减(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 时 = 取时刻(&实参)?;
    match 实参.get(1) {
        Some(值::实例(_)) if 跨度微秒(实参.get(1)).is_some() => {
            let 微秒 = 跨度微秒(实参.get(1)).unwrap_or(0);
            加微秒(虚机, &时, -微秒)
        }
        Some(值::实例(_)) => {
            let 另 = 取时刻(&实参[1..])?;
            let 差 = 时.到微秒() - 另.到微秒();
            // CPython 里「日期 - 日期」给的是 `timedelta`（也就是 `时间跨度`），这里对齐。
            let 天 = 差.div_euclid(86_400_000_000) as i64;
            let 余 = 差.rem_euclid(86_400_000_000) as i64;
            时间跨度::造跨度(虚机, 天, 余 / 1_000_000, 余 % 1_000_000)
        }
        Some(值::整数(_)) | Some(值::浮点(_)) | Some(值::布尔(_)) => {
            let 偏移 = 数值实参(&实参, 1)?.trunc() as i64;
            造日期(虚机, 时刻::从秒(时.到秒() - 偏移, 时.微秒))
        }
        _ => Ok(值::未实现),
    }
}

/// 从 `值` 里认出「时间跨度」实例，算出它一共是多少微秒。
fn 跨度微秒(v: Option<&值>) -> Option<i64> {
    let v = v?;
    // `取跨度` 是严格的：不是跨度就报错，这里把错误当成「不是跨度」。
    let (天, 秒, 微) = 时间跨度::取跨度(v).ok()?;
    Some(天 * 86_400_000_000 + 秒 * 1_000_000 + 微)
}

/// 在原日期上加（或减，传负值）若干微秒。
fn 加微秒(虚机: &mut 虚拟机, 时: &时刻, 微秒: i64) -> Result<值, 运行时错误> {
    let 总 = 时.到微秒().saturating_add(微秒 as i128);
    造日期(
        虚机,
        时刻::从秒(总.div_euclid(1_000_000) as i64, 总.rem_euclid(1_000_000) as u32),
    )
}

/// `跨度间(甲, 乙)`：两个日期之间差多久，返回 `时间跨度`（对应 `甲 - 乙` 的 timedelta 版本）。
pub(crate) fn 时刻_跨度间(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 取时刻(&实参)?;
    let 乙 = 取时刻(&实参[1..])?;
    let 差 = 甲.到微秒().saturating_sub(乙.到微秒());
    let 天 = 差.div_euclid(86_400_000_000) as i64;
    let 余 = 差.rem_euclid(86_400_000_000) as i64;
    时间跨度::造跨度(虚机, 天, 余 / 1_000_000, 余 % 1_000_000)
}

// ---------- 格式化 ----------

fn 格式化时刻(时: &时刻, 模板: &str) -> String {
    let 天 = 到天数(时.年, 时.月, 时.日);
    let 是年 = 到天数(时.年, 1, 1);
    let mut 输出 = String::new();
    let mut 字符 = 模板.chars();
    while let Some(c) = 字符.next() {
        if c != '%' {
            输出.push(c);
            continue;
        }
        match 字符.next() {
            Some('Y') => 输出.push_str(&格式年(时.年, 4)),
            Some('y') => 输出.push_str(&format!("{:02}", 时.年.rem_euclid(100))),
            Some('m') => 输出.push_str(&format!("{:02}", 时.月)),
            Some('d') => 输出.push_str(&format!("{:02}", 时.日)),
            Some('H') => 输出.push_str(&format!("{:02}", 时.时)),
            Some('M') => 输出.push_str(&format!("{:02}", 时.分)),
            Some('S') => 输出.push_str(&format!("{:02}", 时.秒)),
            Some('f') => 输出.push_str(&format!("{:06}", 时.微秒)),
            Some('j') => 输出.push_str(&format!("{:03}", 天 - 是年 + 1)),
            Some('A') => 输出.push_str(星期全名(时.星期几())),
            Some('a') => 输出.push_str(星期短名(时.星期几())),
            Some('B') => 输出.push_str(月份全名(时.月)),
            Some('b') => 输出.push_str(月份短名(时.月)),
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

fn 格式年(年: i64, 宽: usize) -> String {
    if 年 < 0 {
        format!("-{:0宽$}", -年, 宽 = 宽)
    } else {
        format!("{:0宽$}", 年, 宽 = 宽)
    }
}

fn 星期全名(几: u32) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][几 as usize]
}

fn 星期短名(几: u32) -> &'static str {
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][几 as usize]
}

fn 月份全名(月: u32) -> &'static str {
    [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ][(月 - 1) as usize]
}

fn 月份短名(月: u32) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        [(月 - 1) as usize]
}

/// 组装 `日期时间` 模块（导出 8 项，见说明书）。
pub(crate) fn 建日期时间() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("现在", "now", 日期时间_现在)
        .函数("今天", "today", 日期时间_今天)
        .函数("构造", "create", 日期时间_构造)
        .函数("从时间戳", "fromtimestamp", 日期时间_从时间戳)
        .函数("解析", "fromisoformat", 日期时间_解析)
        .函数("解析模板", "strptime", 日期时间_解析模板)
        .函数("跨度间", "diff", 时刻_跨度间);
    b.完成("日期时间")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 天数换算可逆() {
        for 天 in [-1000, -1, 0, 1, 719_468, 20_000] {
            let (年, 月, 日) = 从天数(天);
            assert_eq!(到天数(年, 月, 日), 天, "天={} → {}-{}-{}", 天, 年, 月, 日);
        }
    }

    #[test]
    fn 纪元当天是星期四() {
        let 时 = 时刻::从秒(0, 0);
        assert_eq!((时.年, 时.月, 时.日), (1970, 1, 1));
        assert_eq!(时.星期几(), 3); // 1970-01-01 是星期四（星期一 = 0）
    }

    #[test]
    fn 闰年二月二十九() {
        assert_eq!(当月天数(2024, 2), 29);
        assert_eq!(当月天数(2023, 2), 28);
        assert!(是闰年(2000));
        assert!(!是闰年(1900));
    }

    #[test]
    fn 秒与字段互换() {
        let 时 = 时刻 { 年: 2024, 月: 3, 日: 5, 时: 6, 分: 7, 秒: 8, 微秒: 9 };
        assert_eq!(时刻::从秒(时.到秒(), 9), 时);
    }

    #[test]
    fn 解析与格式化往返() {
        let 时 = 解析时刻("2024-01-02 03:04:05.678901").expect("解析");
        assert_eq!(格式化时刻(&时, "%Y-%m-%d %H:%M:%S.%f"), "2024-01-02 03:04:05.678901");
        assert_eq!(格式化时刻(&时, "%j"), "002");
        assert_eq!(格式化时刻(&时, "%A"), "Tuesday");
        assert_eq!(格式化时刻(&时, "%B"), "January");
    }

    #[test]
    fn 越界日期报错() {
        let 时 = 时刻 { 年: 2023, 月: 2, 日: 29, 时: 0, 分: 0, 秒: 0, 微秒: 0 };
        assert!(时.校验().is_err());
    }
}
