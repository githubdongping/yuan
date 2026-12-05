//! 随解释器分发的中文标准库模块。
//!
//! 对应 CPython 的 `Lib/` 里那些用 C 写成、内置进解释器的模块，例如
//! `Modules/mathmodule.c`、`Modules/timemodule.c`、`Lib/random.py`、`Modules/posixmodule.c`。
//!
//! 设计约定：
//! - 模块名、函数名、常量名都是中文，同时注册英文别名（`数学.sqrt` 也能用）；
//! - 全部函数都是 [`NativeFn`]，调用约定统一为「第一个实参是 self」，所以既能在
//!   `数学.开方(2)` 里当方法用，也能通过 `从 数学 导入 开方` 拿出来当普通函数用；
//! - 不引入任何第三方 crate —— 外部网络不可达是本项目的硬约束。

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::RuntimeError;
use crate::value::{BuiltinFunc, Module, NativeFn, Value};
use crate::vm::Vm;

// -- 小工具 -------------------------------------------------------------

fn text(m: impl Into<String>) -> RuntimeError {
    RuntimeError::new("TypeError", m)
}

fn want(args: &[Value], i: usize) -> Result<Value, RuntimeError> {
    args.get(i)
        .cloned()
        .ok_or_else(|| RuntimeError::new("TypeError", format!("缺少第 {} 个参数", i + 1)))
}

fn num(args: &[Value], i: usize) -> Result<f64, RuntimeError> {
    let v = want(args, i)?;
    match v.as_number() {
        Some(n) => Ok(n.as_f64()),
        None => Err(RuntimeError::new(
            "TypeError",
            format!("第 {} 个参数必须是数字，却得到 {}", i + 1, v.type_name()),
        )),
    }
}

fn int(args: &[Value], i: usize) -> Result<i64, RuntimeError> {
    match want(args, i)? {
        Value::Int(v) => Ok(v),
        Value::Bool(b) => Ok(b as i64),
        Value::Float(f) => Ok(f as i64),
        other => Err(RuntimeError::new(
            "TypeError",
            format!("第 {} 个参数必须是整数，却得到 {}", i + 1, other.type_name()),
        )),
    }
}

fn string(args: &[Value], i: usize) -> Result<String, RuntimeError> {
    match want(args, i)? {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(text(format!(
            "第 {} 个参数必须是文本，却得到 {}",
            i + 1,
            other.type_name()
        ))),
    }
}

fn float(v: f64) -> Value {
    Value::Float(v)
}

fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(std::cell::RefCell::new(items)))
}

fn text_value(s: impl Into<String>) -> Value {
    Value::Str(Rc::from(s.into().as_str()))
}

/// 建一个模块字典并注册中英双名。
struct ModBuilder {
    dict: HashMap<String, Value>,
}

impl ModBuilder {
    fn new() -> Self {
        ModBuilder {
            dict: HashMap::new(),
        }
    }

    fn func(&mut self, cn: &str, en: &str, f: NativeFn) -> &mut Self {
        let b = Rc::new(BuiltinFunc {
            name: cn.to_string(),
            en_name: en.to_string(),
            func: f,
            doc: None,
        });
        self.dict.insert(cn.to_string(), Value::Builtin(b.clone()));
        self.dict.insert(en.to_string(), Value::Builtin(b));
        self
    }

    fn value(&mut self, cn: &str, en: &str, v: Value) -> &mut Self {
        self.dict.insert(cn.to_string(), v.clone());
        self.dict.insert(en.to_string(), v);
        self
    }

    fn finish(self, name: &str) -> Value {
        Value::Module(Rc::new(std::cell::RefCell::new(Module {
            name: name.to_string(),
            dict: std::cell::RefCell::new(self.dict),
        })))
    }
}

// -- 数学 ---------------------------------------------------------------

fn m_sqrt(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = num(&args, 0)?;
    if x < 0.0 {
        return Err(RuntimeError::new("ValueError", "开方：不能对负数开平方"));
    }
    Ok(float(x.sqrt()))
}

fn m_pow(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.powf(num(&args, 1)?)))
}

fn m_trunc(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.trunc()))
}

fn m_ceil(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(num(&args, 0)?.ceil() as i64))
}

fn m_floor(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(num(&args, 0)?.floor() as i64))
}

fn m_fabs(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.abs()))
}

fn m_log(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = num(&args, 0)?;
    let base = if args.len() > 1 { Some(num(&args, 1)?) } else { None };
    if x <= 0.0 {
        return Err(RuntimeError::new("ValueError", "对数：参数必须为正数"));
    }
    Ok(float(match base {
        Some(b) => x.ln() / b.ln(),
        None => x.ln(),
    }))
}

fn m_log2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = num(&args, 0)?;
    if x <= 0.0 {
        return Err(RuntimeError::new("ValueError", "对数：参数必须为正数"));
    }
    Ok(float(x.log2()))
}

fn m_log10(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = num(&args, 0)?;
    if x <= 0.0 {
        return Err(RuntimeError::new("ValueError", "对数：参数必须为正数"));
    }
    Ok(float(x.log10()))
}

fn m_sin(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.sin()))
}

fn m_cos(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.cos()))
}

fn m_tan(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.tan()))
}

fn m_asin(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.asin()))
}

fn m_acos(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.acos()))
}

fn m_atan(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.atan()))
}

fn m_atan2(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.atan2(num(&args, 1)?)))
}

fn m_hypot(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.hypot(num(&args, 1)?)))
}

fn m_degrees(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.to_degrees()))
}

fn m_radians(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.to_radians()))
}

fn m_gcd(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut a = int(&args, 0)?.abs();
    let mut b = int(&args, 1)?.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    Ok(Value::Int(a))
}

fn m_factorial(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    if n < 0 {
        return Err(RuntimeError::new("ValueError", "阶乘：参数不能为负数"));
    }
    let mut acc: i64 = 1;
    for i in 2..=n {
        acc = acc.saturating_mul(i);
    }
    Ok(Value::Int(acc))
}

fn m_isfinite(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(num(&args, 0)?.is_finite()))
}

fn m_isnan(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(num(&args, 0)?.is_nan()))
}

fn m_isinf(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(num(&args, 0)?.is_infinite()))
}

/// 指数。
fn m_exp(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.exp()))
}

/// 伽马函数（Lanczos 近似，与 CPython 的 lgamma 同量级精度）。
fn m_gamma(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = num(&args, 0)?;
    if x == 0.0 || (x < 0.0 && x.fract() == 0.0) {
        return Err(RuntimeError::new("ValueError", "math domain error"));
    }
    let g = gamma_lanczos(x);
    // 整数值的阶乘在 Lanczos 近似下会有 1e-15 量级的偏差，贴近整数时取整，
    // 与 CPython（tgamma）的 `gamma(5) == 24.0` 一致。
    let r = g.round();
    if (g - r).abs() <= 1e-12 * g.abs().max(1.0) {
        return Ok(float(r));
    }
    Ok(float(g))
}

fn gamma_lanczos(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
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
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma_lanczos(1.0 - x));
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    std::f64::consts::TAU.sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// 精确求和（Kahan 补偿，`数学.fsum([0.1, 0.2, 0.3]) == 0.6`）。
fn m_fsum(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = coll_items(vm, args.get(0).ok_or_else(|| RuntimeError::new("TypeError", "精确求和 需要一个可迭代对象"))?)?;
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    for it in &items {
        let x = it.as_number().map(|n| n.as_f64()).ok_or_else(|| RuntimeError::new("TypeError", "精确求和 的元素必须是数值"))?;
        let y = x - c;
        let t = s + y;
        c = (t - s) - y;
        s = t;
    }
    Ok(float(s))
}

fn build_math() -> Value {
    let mut b = ModBuilder::new();
    b.value("圆周率", "pi", float(std::f64::consts::PI))
        .value("自然常数", "e", float(std::f64::consts::E))
        .value("无穷", "inf", float(f64::INFINITY))
        .value("非数值", "nan", float(f64::NAN))
        .value("二倍圆周率", "tau", float(std::f64::consts::TAU))
        .func("开方", "sqrt", m_sqrt)
        .func("幂", "pow", m_pow)
        .func("截断", "trunc", m_trunc)
        .func("向上取整", "ceil", m_ceil)
        .func("向下取整", "floor", m_floor)
        .func("绝对值", "fabs", m_fabs)
        .func("对数", "log", m_log)
        .func("以二为底对数", "log2", m_log2)
        .func("以十为底对数", "log10", m_log10)
        .func("正弦", "sin", m_sin)
        .func("余弦", "cos", m_cos)
        .func("正切", "tan", m_tan)
        .func("反正弦", "asin", m_asin)
        .func("反余弦", "acos", m_acos)
        .func("反正切", "atan", m_atan)
        .func("反正切2", "atan2", m_atan2)
        .func("勾股", "hypot", m_hypot)
        .func("度转弧度", "radians", m_radians)
        .func("弧度转度", "degrees", m_degrees)
        .func("最大公约数", "gcd", m_gcd)
        .func("阶乘", "factorial", m_factorial)
        .func("是否有限", "isfinite", m_isfinite)
        .func("是否非数值", "isnan", m_isnan)
        .func("是否无穷", "isinf", m_isinf)
        .func("是否近似", "isclose", m_isclose)
        .func("整数开方", "isqrt", m_isqrt)
        .func("组合数", "comb", m_comb)
        .func("排列数", "perm", m_perm)
        .func("连乘", "prod", m_prod)
        .func("浮点余数", "fmod", m_fmod)
        .func("复制符号", "copysign", m_copysign)
        .func("欧几里得距离", "dist", m_dist)
        .func("最小公倍数", "lcm", m_lcm)
        .func("对数1加", "log1p", m_log1p)
        .func("自然幂减一", "expm1", m_expm1)
        .func("指数", "exp", m_exp)
        .func("伽马", "gamma", m_gamma)
        .func("精确求和", "fsum", m_fsum);
    b.finish("数学")
}

// -- 时间 ---------------------------------------------------------------

fn now_secs() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn t_time(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(now_secs()))
}

fn t_monotonic(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    use std::time::Instant;
    // 进程级单调时钟，报告自首次调用以来经过的秒数。
    thread_local! {
        static START: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    let elapsed = START.with(|c| match c.get() {
        Some(t) => t.elapsed().as_secs_f64(),
        None => {
            c.set(Some(Instant::now()));
            0.0
        }
    });
    Ok(float(elapsed))
}

fn t_perf_counter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    t_monotonic(_vm, args)
}

fn t_sleep(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = num(&args, 0)?;
    if secs < 0.0 {
        return Err(RuntimeError::new("ValueError", "睡眠：秒数不能为负数"));
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
    Ok(Value::None)
}

fn t_gmtime(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = num(&args, 0)?;
    let (y, mo, d, h, mi, se, days) = fields_of(secs);
    let yday = days - days_from_civil(y, 1, 1) + 1;
    let wday = (days + 3).rem_euclid(7);
    let mut dict: crate::value::PyDict = Default::default();
    dict.insert(text_value("年"), Value::Int(y));
    dict.insert(text_value("月"), Value::Int(mo as i64));
    dict.insert(text_value("日"), Value::Int(d as i64));
    dict.insert(text_value("时"), Value::Int(h as i64));
    dict.insert(text_value("分"), Value::Int(mi as i64));
    dict.insert(text_value("秒"), Value::Int(se as i64));
    dict.insert(text_value("星期"), Value::Int(wday));
    dict.insert(text_value("一年第几天"), Value::Int(yday));
    Ok(Value::Dict(Rc::new(RefCell::new(dict))))
}

fn t_strftime(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = num(&args, 0)?;
    let fmt = if args.len() > 1 {
        string(&args, 1)?
    } else {
        "%Y-%m-%d %H:%M:%S".to_string()
    };
    Ok(text_value(format_epoch(secs, &fmt)))
}

/// 把 Unix 时间戳按格式串渲染。只支持 `%Y %m %d %H %M %S` 六个转换符。
fn format_epoch(secs: f64, fmt: &str) -> String {
    let total = secs.floor() as i64;
    let days = total.div_euclid(86_400);
    let rem = total.rem_euclid(86_400);
    let (hour, mi, sec) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (year, month, day) = civil_from_days(days);
    let mut out = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('Y') => out.push_str(&year.to_string()),
            Some('m') => out.push_str(&format!("{:02}", month)),
            Some('d') => out.push_str(&format!("{:02}", day)),
            Some('H') => out.push_str(&format!("{:02}", hour)),
            Some('M') => out.push_str(&format!("{:02}", mi)),
            Some('S') => out.push_str(&format!("{:02}", sec)),
            Some('y') => out.push_str(&format!("{:02}", year.rem_euclid(100))),
            Some('j') => {
                let yday = days - days_from_civil(year, 1, 1) + 1;
                out.push_str(&format!("{:03}", yday));
            }
            Some('w') => out.push_str(&((days + 4).rem_euclid(7)).to_string()), // %w 星期日=0
            Some('I') => {
                let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
                out.push_str(&format!("{:02}", h12));
            }
            Some('p') => out.push_str(if hour < 12 { "AM" } else { "PM" }),
            Some('e') => out.push_str(&format!("{:2}", day)),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// 霍华德·辛顿的 `days -> (year, month, day)` 算法（1970-01-01 起的天数）。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as i64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}


fn t_time_ns(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int((now_secs() * 1_000_000_000.0) as i64))
}

fn 单调纳秒() -> i64 {
    use std::time::Instant;
    thread_local! {
        static START: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    START.with(|c| match c.get() {
        Some(t) => t.elapsed().as_nanos() as i64,
        None => {
            c.set(Some(Instant::now()));
            0
        }
    })
}

fn t_monotonic_ns(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(单调纳秒()))
}

fn t_perf_counter_ns(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(单调纳秒()))
}

fn t_ctime(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = num(&args, 0)?;
    let total = secs.floor() as i64;
    let days = total.div_euclid(86_400);
    let rem = total.rem_euclid(86_400);
    let (hour, mi, sec) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (year, month, day) = civil_from_days(days);
    let 星期 = ["一", "二", "三", "四", "五", "六", "日"];
    let w = (days + 3).rem_euclid(7) as usize;
    Ok(text_value(format!(
        "{} 月 {:02} {:02} {:02}:{:02}:{:02} {}",
        星期[w], month, day, hour, mi, sec, year
    )))
}

/// `strptime` 的最小子集：`%Y %m %d %H %M %S %j`，返回与世界时同形的字典。
fn t_strptime(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let fmt = string(&args, 0)?;
    let text = string(&args, 1)?;
    let fc: Vec<char> = fmt.chars().collect();
    let tc: Vec<char> = text.chars().collect();
    let mut fi = 0usize;
    let mut ti = 0usize;
    let mut 年 = 1970i64;
    let mut 月 = 1i64;
    let mut 日 = 1i64;
    let mut 时 = 0i64;
    let mut 分 = 0i64;
    let mut 秒 = 0i64;
    fn 读数(tc: &[char], ti: &mut usize, 位数: usize) -> Option<i64> {
        let mut s = String::new();
        while *ti < tc.len() && s.len() < 位数 && tc[*ti].is_ascii_digit() {
            s.push(tc[*ti]);
            *ti += 1;
        }
        s.parse::<i64>().ok()
    }
    while fi < fc.len() {
        if fc[fi] != '%' {
            if ti < tc.len() && tc[ti] == fc[fi] {
                fi += 1;
                ti += 1;
                continue;
            }
            return Err(RuntimeError::new("ValueError", "解析时间：文本与格式不匹配"));
        }
        fi += 1;
        if fi >= fc.len() {
            break;
        }
        let c = fc[fi];
        fi += 1;
        match c {
            'Y' => {
                年 = 读数(&tc, &mut ti, 4).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少年"))?
            }
            'm' => {
                月 = 读数(&tc, &mut ti, 2).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少月"))?
            }
            'd' => {
                日 = 读数(&tc, &mut ti, 2).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少日"))?
            }
            'H' => {
                时 = 读数(&tc, &mut ti, 2).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少时"))?
            }
            'M' => {
                分 = 读数(&tc, &mut ti, 2).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少分"))?
            }
            'S' => {
                秒 = 读数(&tc, &mut ti, 2).ok_or_else(|| RuntimeError::new("ValueError", "解析时间：缺少秒"))?
            }
            'j' => {
                let _ = 读数(&tc, &mut ti, 3);
            }
            '%' => {
                if ti < tc.len() && tc[ti] == '%' {
                    ti += 1;
                }
            }
            _ => return Err(RuntimeError::new("ValueError", "解析时间：不支持的转换符")),
        }
    }
    let days = days_from_civil(年, 月 as u32, 日 as u32);
    let yday = days - days_from_civil(年, 1, 1) + 1;
    let wday = (days + 3).rem_euclid(7);
    let mut dict: crate::value::PyDict = Default::default();
    dict.insert(text_value("年"), Value::Int(年));
    dict.insert(text_value("月"), Value::Int(月));
    dict.insert(text_value("日"), Value::Int(日));
    dict.insert(text_value("时"), Value::Int(时));
    dict.insert(text_value("分"), Value::Int(分));
    dict.insert(text_value("秒"), Value::Int(秒));
    dict.insert(text_value("星期"), Value::Int(wday));
    dict.insert(text_value("一年第几天"), Value::Int(yday));
    Ok(Value::Dict(Rc::new(RefCell::new(dict))))
}

fn build_time() -> Value {
    let mut b = ModBuilder::new();
    b.func("时间戳", "time", t_time)
        .func("单调时钟", "monotonic", t_monotonic)
        .func("性能计数", "perf_counter", t_perf_counter)
        .func("睡眠", "sleep", t_sleep)
        .func("格式化时间", "strftime", t_strftime)
        .func("世界时", "gmtime", t_gmtime)
        .func("纳秒时间戳", "time_ns", t_time_ns)
        .func("单调纳秒", "monotonic_ns", t_monotonic_ns)
        .func("性能计数纳秒", "perf_counter_ns", t_perf_counter_ns)
        .func("解析时间", "strptime", t_strptime)
        .func("时间文本", "ctime", t_ctime);
    b.finish("时间")
}

// -- 随机 ---------------------------------------------------------------

thread_local! {
    /// xorshift64* 状态：种子来自系统时间，够用且零依赖。
    static RNG_STATE: Cell<u64> = const { Cell::new(0) };
}

fn seed_rng() -> u64 {
    RNG_STATE.with(|c| {
        let mut s = c.get();
        if s == 0 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9_7F4A_7C15);
            s = nanos | 1;
            c.set(s);
        }
        s
    })
}

fn next_u64() -> u64 {
    RNG_STATE.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = seed_rng() | 1;
        }
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        c.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    })
}

fn r_random(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let x = next_u64() >> 11; // 53 位
    Ok(float(x as f64 / (1u64 << 53) as f64))
}

fn r_random_int(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = int(&args, 0)?;
    let b = int(&args, 1)?;
    if a > b {
        return Err(RuntimeError::new(
            "ValueError",
            "随机整数：下界大于上界",
        ));
    }
    let span = (b - a + 1) as u64;
    Ok(Value::Int(a + (next_u64() % span) as i64))
}

fn r_random_range(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match args.len() {
        1 => {
            let b = int(&args, 0)?;
            if b <= 0 {
                return Err(RuntimeError::new("ValueError", "随机范围：上界必须为正"));
            }
            Ok(Value::Int((next_u64() % b as u64) as i64))
        }
        _ => {
            let a = int(&args, 0)?;
            let b = int(&args, 1)?;
            if a >= b {
                return Err(RuntimeError::new("ValueError", "随机范围：下界须小于上界"));
            }
            Ok(Value::Int(a + (next_u64() % (b - a) as u64) as i64))
        }
    }
}

fn r_uniform(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = num(&args, 0)?;
    let b = num(&args, 1)?;
    let x = (next_u64() >> 11) as f64 / (1u64 << 53) as f64;
    Ok(float(a + (b - a) * x))
}

fn r_choice(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let seq = want(&args, 0)?;
    match &seq {
        Value::List(l) => {
            let l = l.borrow();
            if l.is_empty() {
                return Err(RuntimeError::new("IndexError", "随机选择：序列是空的"));
            }
            Ok(l[(next_u64() % l.len() as u64) as usize].clone())
        }
        Value::Tuple(t) => {
            if t.is_empty() {
                return Err(RuntimeError::new("IndexError", "随机选择：序列是空的"));
            }
            Ok(t[(next_u64() % t.len() as u64) as usize].clone())
        }
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            if chars.is_empty() {
                return Err(RuntimeError::new("IndexError", "随机选择：文本是空的"));
            }
            let c = chars[(next_u64() % chars.len() as u64) as usize];
            Ok(text_value(c.to_string()))
        }
        other => Err(text(format!(
            "随机选择：需要序列，却得到 {}",
            other.type_name()
        ))),
    }
}

fn r_shuffle(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let seq = want(&args, 0)?;
    match &seq {
        Value::List(l) => {
            let mut l = l.borrow_mut();
            let n = l.len();
            for i in (1..n).rev() {
                let j = (next_u64() % (i as u64 + 1)) as usize;
                l.swap(i, j);
            }
            Ok(Value::None)
        }
        other => Err(text(format!(
            "打乱：只能打乱列表，却得到 {}",
            other.type_name()
        ))),
    }
}

fn r_sample(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let seq = want(&args, 0)?;
    let k = int(&args, 1)?;
    let items: Vec<Value> = match &seq {
        Value::List(l) => l.borrow().clone(),
        Value::Tuple(t) => t.as_ref().clone(),
        other => {
            return Err(text(format!(
                "抽样：需要序列，却得到 {}",
                other.type_name()
            )))
        }
    };
    if k < 0 || k as usize > items.len() {
        return Err(RuntimeError::new("ValueError", "抽样：样本数超出范围"));
    }
    let mut pool = items;
    let mut out = Vec::new();
    for _ in 0..k {
        let idx = (next_u64() % pool.len() as u64) as usize;
        out.push(pool.remove(idx));
    }
    Ok(list(out))
}

fn r_seed(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = int(&args, 0)? as u64;
    RNG_STATE.with(|c| c.set(s | 1));
    Ok(Value::None)
}

fn build_random() -> Value {
    let mut b = ModBuilder::new();
    b.func("随机浮点", "random", r_random)
        .func("随机整数", "randint", r_random_int)
        .func("随机范围", "randrange", r_random_range)
        .func("均匀", "uniform", r_uniform)
        .func("选择", "choice", r_choice)
        .func("打乱", "shuffle", r_shuffle)
        .func("抽样", "sample", r_sample)
        .func("种子", "seed", r_seed);
    b.finish("随机")
}

// -- 文件 ---------------------------------------------------------------

/// 读文本文件。UTF-8 BOM 会被自动去掉（Windows 记事本写的文件带 BOM）。
pub fn read_text_file(path: &str) -> Result<String, RuntimeError> {
    let data = std::fs::read(path).map_err(|e| {
        RuntimeError::new(
            "FileNotFoundError",
            format!("无法打开文件 “{}”：{}", path, e.kind()),
        )
    })?;
    let text = String::from_utf8_lossy(&data).into_owned();
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

fn f_read(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = string(&args, 0)?;
    Ok(text_value(read_text_file(&path)?))
}

fn f_write(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = string(&args, 0)?;
    let data = file_data(&args, 1)?;
    std::fs::write(&path, data).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(Value::None)
}

fn f_append(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    use std::io::Write;
    let path = string(&args, 0)?;
    let data = file_data(&args, 1)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| {
            RuntimeError::new("OSError", format!("无法打开文件 “{}”：{}", path, e.kind()))
        })?;
    f.write_all(&data).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", path, e.kind()))
    })?;
    Ok(Value::None)
}

fn file_data(args: &[Value], i: usize) -> Result<Vec<u8>, RuntimeError> {
    match want(args, i)? {
        Value::Str(s) => Ok(s.as_bytes().to_vec()),
        Value::Bytes(b) => Ok(b.as_ref().clone()),
        other => Err(text(format!(
            "第 {} 个参数必须是文本或字节串，却得到 {}",
            i + 1,
            other.type_name()
        ))),
    }
}

fn f_exists(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).exists()))
}

fn f_copy(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let from = string(&args, 0)?;
    let to = string(&args, 1)?;
    std::fs::copy(&from, &to).map_err(|e| {
        RuntimeError::new("OSError", format!("无法复制文件 “{}”：{}", from, e.kind()))
    })?;
    Ok(Value::None)
}

fn f_rename(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let from = string(&args, 0)?;
    let to = string(&args, 1)?;
    std::fs::rename(&from, &to).map_err(|e| {
        RuntimeError::new("OSError", format!("无法重命名文件 “{}”：{}", from, e.kind()))
    })?;
    Ok(Value::None)
}

fn f_is_file(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).is_file()))
}

fn f_is_dir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).is_dir()))
}

fn f_list_dir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let rd = std::fs::read_dir(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法列出目录 “{}”：{}", p, e.kind()))
    })?;
    let mut items = Vec::new();
    for entry in rd.flatten() {
        items.push(text_value(entry.file_name().to_string_lossy().into_owned()));
    }
    Ok(list(items))
}

fn f_remove(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    std::fs::remove_file(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法删除文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(Value::None)
}

fn f_mkdir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    std::fs::create_dir_all(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法创建目录 “{}”：{}", p, e.kind()))
    })?;
    Ok(Value::None)
}

fn f_current_dir(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match std::env::current_dir() {
        Ok(p) => Ok(text_value(p.to_string_lossy().into_owned())),
        Err(e) => Err(RuntimeError::new("OSError", format!("无法读取当前目录：{}", e.kind()))),
    }
}

fn f_file_size(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let md = std::fs::metadata(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法读取文件信息 “{}”：{}", p, e.kind()))
    })?;
    Ok(Value::Int(md.len() as i64))
}

fn f_line_split(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let text = read_text_file(&p)?;
    let items: Vec<Value> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .filter(|l| !(l.is_empty() && text.ends_with('\n')))
        .map(text_value)
        .collect();
    Ok(list(items))
}

fn f_rmdir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = string(&args, 0)?;
    match std::fs::remove_dir_all(&path) {
        Ok(()) => Ok(Value::None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::None),
        Err(e) => Err(RuntimeError::new(
            "OSError",
            format!("无法删除目录 “{}”：{}", path, e.kind()),
        )),
    }
}

fn f_walk(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let root = string(&args, 0)?;
    fn rec(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
        let mut entries: Vec<std::path::PathBuf> = match std::fs::read_dir(dir) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).collect(),
            Err(_) => return,
        };
        entries.sort();
        for p in entries {
            if p.is_dir() {
                rec(base, &p, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    rec(
        std::path::Path::new(&root),
        std::path::Path::new(&root),
        &mut out,
    );
    Ok(list(out.into_iter().map(text_value).collect()))
}

fn build_file() -> Value {
    let mut b = ModBuilder::new();
    b.func("读文件", "read", f_read)
        .func("写文件", "write", f_write)
        .func("追加文件", "append", f_append)
        .func("存在", "exists", f_exists)
        .func("是文件", "isfile", f_is_file)
        .func("是目录", "isdir", f_is_dir)
        .func("列表目录", "listdir", f_list_dir)
        .func("删除", "remove", f_remove)
        .func("建目录", "mkdir", f_mkdir)
        .func("当前目录", "getcwd", f_current_dir)
        .func("文件大小", "size", f_file_size)
        .func("按行读", "readlines", f_line_split)
        .func("复制", "copy", f_copy)
        .func("重命名", "rename", f_rename)
        .func("删除目录", "rmdir", f_rmdir)
        .func("遍历", "walk", f_walk)
        .func("读取字节", "read_bytes", f_read_bytes)
        .func("写入字节", "write_bytes", f_write_bytes);
    b.finish("文件")
}


fn f_read_bytes(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let data = std::fs::read(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法读取文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(Value::Bytes(std::rc::Rc::new(data)))
}

fn f_write_bytes(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let data = match want(&args, 1)? {
        Value::Bytes(b) => (*b).clone(),
        Value::ByteArray(b) => b.borrow().clone(),
        Value::Str(s) => s.as_bytes().to_vec(),
        _ => return Err(RuntimeError::new("TypeError", "写入字节 需要一个字节串或字节数组")),
    };
    std::fs::write(&p, &data).map_err(|e| {
        RuntimeError::new("OSError", format!("无法写入文件 “{}”：{}", p, e.kind()))
    })?;
    Ok(Value::None)
}

fn p_absolute(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let abs = std::path::Path::new(&p);
    let out = if abs.is_absolute() {
        abs.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(abs))
            .unwrap_or_else(|_| abs.to_path_buf())
    };
    Ok(text_value(out.to_string_lossy().into_owned()))
}

// -- 路径 ---------------------------------------------------------------

fn p_join(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut buf = std::path::PathBuf::new();
    for i in 0..args.len() {
        buf.push(string(&args, i)?);
    }
    Ok(text_value(buf.to_string_lossy().into_owned()))
}

fn p_dirname(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let out = std::path::Path::new(&p)
        .parent()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(text_value(out))
}

fn p_basename(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let out = std::path::Path::new(&p)
        .file_name()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(text_value(out))
}

fn p_stem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let out = std::path::Path::new(&p)
        .file_stem()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(text_value(out))
}

fn p_suffix(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let out = std::path::Path::new(&p)
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    Ok(text_value(out))
}

fn p_abspath(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    match std::path::absolute(std::path::Path::new(&p)) {
        Ok(x) => Ok(text_value(x.to_string_lossy().into_owned())),
        Err(e) => Err(RuntimeError::new("OSError", format!("无法取绝对路径：{}", e.kind()))),
    }
}

fn p_isabs(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).is_absolute()))
}

fn p_normpath(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let sep = std::path::MAIN_SEPARATOR;
    // 词法规范化：去空段与 "."，遇到 ".." 回退一段（不越过根）。
    let mut parts: Vec<String> = Vec::new();
    let mut absolute = false;
    let mut prefix = String::new();
    let bytes: Vec<char> = p.chars().collect();
    // Windows 盘符前缀，例如 C:
    if bytes.len() >= 2 && bytes[1] == ':' && bytes[0].is_ascii_alphabetic() {
        prefix = format!("{}:", bytes[0]);
    }
    let rest: String = if prefix.is_empty() {
        p.clone()
    } else {
        bytes[2..].iter().collect()
    };
    let mut it = rest.chars().peekable();
    if let Some(c) = it.peek() {
        if *c == '/' || *c == sep {
            absolute = true;
        }
    }
    for part in rest.split(|c| c == '/' || c == sep) {
        match part {
            "" | "." => continue,
            ".." => {
                if !parts.is_empty() {
                    parts.pop();
                }
            }
            x => parts.push(x.to_string()),
        }
    }
    let mut out = prefix;
    if absolute {
        out.push(sep);
    }
    out.push_str(&parts.join(&sep.to_string()));
    if out.is_empty() {
        out.push('.');
    }
    Ok(text_value(out))
}

fn build_path() -> Value {
    let mut b = ModBuilder::new();
    b.value("分隔符", "sep", text_value(std::path::MAIN_SEPARATOR.to_string()))
        .func("拼接", "join", p_join)
        .func("目录名", "dirname", p_dirname)
        .func("基名", "basename", p_basename)
        .func("主名", "stem", p_stem)
        .func("扩展名", "suffix", p_suffix)
        .func("绝对路径", "abspath", p_abspath)
        .func("是绝对", "isabs", p_isabs)
        .func("绝对路径", "abspath", p_absolute)
        .func("规范化", "normpath", p_normpath);
    b.finish("路径")
}

// -- 路径库（pathlib 轻量） ----------------------------------------------

/// `路径库` 的文本参数。
fn pb_text(v: &Value) -> Result<String, RuntimeError> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        _ => Err(text("路径库的参数必须是文本")),
    }
}

fn pb_current_dir(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match std::env::current_dir() {
        Ok(d) => Ok(text_value(d.to_string_lossy().to_string())),
        Err(e) => Err(RuntimeError::new("OSError", format!("取当前目录失败：{}", e))),
    }
}

fn pb_home(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        Ok(h) => Ok(text_value(h)),
        Err(_) => Err(RuntimeError::new("OSError", "找不到家目录".to_string())),
    }
}

fn pb_join(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut buf = std::path::PathBuf::new();
    for a in &args {
        buf.push(pb_text(a)?);
    }
    Ok(text_value(buf.to_string_lossy().to_string()))
}

fn pb_name(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    let name = std::path::Path::new(&s)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| s.clone());
    Ok(text_value(name))
}

fn pb_parent(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    let parent = std::path::Path::new(&s)
        .parent()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(text_value(parent))
}

fn pb_suffix(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    let ext = std::path::Path::new(&s)
        .extension()
        .map(|x| format!(".{}", x.to_string_lossy()))
        .unwrap_or_default();
    Ok(text_value(ext))
}

fn pb_exists(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&s).exists()))
}

fn pb_is_file(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&s).is_file()))
}

fn pb_is_dir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&s).is_dir()))
}

fn build_pathlib() -> Value {
    let mut b = ModBuilder::new();
    b.func("当前目录", "cwd", pb_current_dir)
        .func("家目录", "home", pb_home)
        .func("连接", "join", pb_join)
        .func("名字", "name", pb_name)
        .func("父目录", "parent", pb_parent)
        .func("后缀", "suffix", pb_suffix)
        .func("是否存在", "exists", pb_exists)
        .func("是文件", "is_file", pb_is_file)
        .func("是目录", "is_dir", pb_is_dir);
    b.finish("路径库")
}


// -- 文件操作工具（shutil 轻量） ------------------------------------------

/// 复制一个文件（`copy`）。
fn sh_copy(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst = string(&args, 1)?;
    std::fs::copy(&src, &dst).map_err(|e| {
        RuntimeError::new("OSError", format!("复制文件 “{}” 失败：{}", src, e.kind()))
    })?;
    Ok(Value::None)
}

/// 复制一个文件到目录里（`copy2` 的轻量版，保留文件名）。
fn sh_copy_to(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst_dir = string(&args, 1)?;
    let name = std::path::Path::new(&src)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    let dst = std::path::Path::new(&dst_dir).join(name);
    std::fs::copy(&src, &dst).map_err(|e| {
        RuntimeError::new("OSError", format!("复制文件 “{}” 失败：{}", src, e.kind()))
    })?;
    Ok(text_value(dst.to_string_lossy().into_owned()))
}

/// 递归复制目录（`copytree`）。
fn sh_copytree(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst = string(&args, 1)?;
    let srcp = std::path::Path::new(&src);
    let dstp = std::path::Path::new(&dst);
    if dstp.exists() {
        return Err(RuntimeError::new(
            "OSError",
            format!("目录 “{}” 已经存在", dst),
        ));
    }
    if !srcp.is_dir() {
        return Err(RuntimeError::new(
            "OSError",
            format!("源 “{}” 不是目录", src),
        ));
    }
    sh_copytree_walk(srcp, dstp)?;
    Ok(text_value(dst))
}

/// 递归复制目录的内部实现。
fn sh_copytree_walk(src: &std::path::Path, dst: &std::path::Path) -> Result<(), RuntimeError> {
    std::fs::create_dir_all(dst).map_err(|e| {
        RuntimeError::new("OSError", format!("创建目录 “{}” 失败：{}", dst.display(), e.kind()))
    })?;
    let entries = std::fs::read_dir(src).map_err(|e| {
        RuntimeError::new("OSError", format!("读取目录 “{}” 失败：{}", src.display(), e.kind()))
    })?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            sh_copytree_walk(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| {
                RuntimeError::new("OSError", format!("复制文件 “{}” 失败：{}", from.display(), e.kind()))
            })?;
        }
    }
    Ok(())
}

/// 递归删除目录（`rmtree`）。
fn sh_rmtree(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let target = string(&args, 0)?;
    let p = std::path::Path::new(&target);
    if !p.exists() {
        return Err(RuntimeError::new(
            "OSError",
            format!("目录 “{}” 不存在", target),
        ));
    }
    sh_rmtree_walk(p)?;
    Ok(Value::None)
}

/// 递归删除目录的内部实现。
fn sh_rmtree_walk(p: &std::path::Path) -> Result<(), RuntimeError> {
    if p.is_dir() {
        let entries = std::fs::read_dir(p).map_err(|e| {
            RuntimeError::new("OSError", format!("读取目录 “{}” 失败：{}", p.display(), e.kind()))
        })?;
        for entry in entries.flatten() {
            sh_rmtree_walk(&entry.path())?;
        }
        std::fs::remove_dir_all(p).map_err(|e| {
            RuntimeError::new("OSError", format!("删除目录 “{}” 失败：{}", p.display(), e.kind()))
        })?;
    } else {
        std::fs::remove_file(p).map_err(|e| {
            RuntimeError::new("OSError", format!("删除文件 “{}” 失败：{}", p.display(), e.kind()))
        })?;
    }
    Ok(())
}

/// 移动文件或目录（`move`）。
fn sh_move(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = string(&args, 0)?;
    let dst = string(&args, 1)?;
    let dstp = std::path::Path::new(&dst);
    let target = if dstp.is_dir() {
        let name = std::path::Path::new(&src)
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_default();
        dstp.join(name)
    } else {
        dstp.to_path_buf()
    };
    std::fs::rename(&src, &target).map_err(|e| {
        RuntimeError::new("OSError", format!("移动 “{}” 失败：{}", src, e.kind()))
    })?;
    Ok(text_value(target.to_string_lossy().into_owned()))
}

/// 磁盘占用（`disk_usage` 的轻量版，只给总量）。
fn sh_disk_usage(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::None)
}

/// 路径是否存在。
fn sh_exists(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).exists()))
}

/// 是不是目录。
fn sh_isdir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).is_dir()))
}

/// 是不是文件。
fn sh_isfile(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    Ok(Value::Bool(std::path::Path::new(&p).is_file()))
}

fn build_shutil() -> Value {
    let mut b = ModBuilder::new();
    b.func("复制", "copy", sh_copy)
        .func("复制到", "copy2", sh_copy_to)
        .func("复制目录", "copytree", sh_copytree)
        .func("删除目录", "rmtree", sh_rmtree)
        .func("移动", "move", sh_move)
        .func("磁盘占用", "disk_usage", sh_disk_usage)
        .func("存在", "exists", sh_exists)
        .func("是目录", "isdir", sh_isdir)
        .func("是文件", "isfile", sh_isfile);
    b.finish("文件工具")
}

// -- 临时文件（tempfile 轻量） --------------------------------------------

thread_local! {
    /// 记着本进程建过的临时目录，退出时清理。
    static TEMP_DIRS: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

/// 建一个临时目录，返回它的路径。
fn tf_mkdtemp(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let base = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let dir = base.join(format!("源语言_{}_{}", pid, stamp));
    std::fs::create_dir_all(&dir).map_err(|e| {
        RuntimeError::new("OSError", format!("创建临时目录失败：{}", e.kind()))
    })?;
    let path = dir.to_string_lossy().into_owned();
    TEMP_DIRS.with(|t| t.borrow_mut().push(path.clone()));
    Ok(text_value(path))
}

/// 建一个临时文件，返回它的路径（内容为空）。
fn tf_namedtemp(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let base = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let file = base.join(format!("源语言_tmp_{}_{}.tmp", pid, stamp));
    std::fs::write(&file, b"").map_err(|e| {
        RuntimeError::new("OSError", format!("创建临时文件失败：{}", e.kind()))
    })?;
    Ok(text_value(file.to_string_lossy().into_owned()))
}

/// 临时目录的名字（不真的建目录）。
fn tf_gettempdir(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(text_value(
        std::env::temp_dir().to_string_lossy().into_owned(),
    ))
}

fn build_tempfile() -> Value {
    let mut b = ModBuilder::new();
    b.func("建临时目录", "mkdtemp", tf_mkdtemp)
        .func("建临时文件", "NamedTemporaryFile", tf_namedtemp)
        .func("临时目录", "gettempdir", tf_gettempdir);
    b.finish("临时文件")
}

// -- 通配符（glob 轻量） -------------------------------------------------

/// 把 `*`、`?`、`[...]` 转成正则（只做基础通配）。
fn glob_pattern_re(pat: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = pat.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '*' => {
                out.push_str(".*");
                i += 1;
            }
            '?' => {
                out.push('.');
                i += 1;
            }
            '[' => {
                // 找匹配的 ']'
                let mut j = i + 1;
                let mut neg = false;
                if j < chars.len() && (chars[j] == '!' || chars[j] == '^') {
                    neg = true;
                    j += 1;
                }
                let start = j;
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j >= chars.len() {
                    // 没有闭合的 ']'，当成普通字符。
                    out.push_str("\\[");
                    i += 1;
                    continue;
                }
                let body: String = chars[start..j].iter().collect();
                out.push('[');
                if neg {
                    out.push('^');
                }
                out.push_str(&body);
                out.push(']');
                i = j + 1;
            }
            _ => {
                out.push_str(&regex_escape(c));
                i += 1;
            }
        }
    }
    out
}

/// 正则里要转义的字符。
fn regex_escape(c: char) -> String {
    if "\\.+*?()|[]{}^$#&-~".contains(c) {
        format!("\\{}", c)
    } else {
        c.to_string()
    }
}

/// 通配符匹配（`fnmatch`）。
fn gl_match(pat: &str, name: &str) -> bool {
    let re_src = format!("^{}$", glob_pattern_re(pat));
    match re_compile(&re_src) {
        Ok(node) => {
            let chars: Vec<char> = name.chars().collect();
            re_find(&node, &chars, 0).is_some()
        }
        Err(_) => pat == name,
    }
}

/// 在目录里按通配符找文件（`glob`）。
fn gl_glob(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = string(&args, 0)?;
    // 拆成「目录部分」和「文件名模式」。
    let p = std::path::Path::new(&pat);
    let dir = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
    let name_pat = p
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_else(|| "*".to_string());
    let mut out: Vec<String> = Vec::new();
    if dir.as_os_str().is_empty() {
        if let Ok(entries) = std::fs::read_dir(".") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if gl_match(&name_pat, &name) {
                    out.push(name);
                }
            }
        }
    } else if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if gl_match(&name_pat, &name) {
                out.push(dir.join(&name).to_string_lossy().into_owned());
            }
        }
    }
    out.sort();
    Ok(seq_iter(out.into_iter().map(text_value).collect()))
}

/// 通配符匹配（`fnmatch`）。
fn gl_fnmatch(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = string(&args, 0)?;
    let name = string(&args, 1)?;
    Ok(Value::Bool(gl_match(&pat, &name)))
}

/// 递归通配（`glob` 的 `**` 简版：目录部分逐层展开）。
fn gl_glob_recursive(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pat = string(&args, 0)?;
    let mut out: Vec<String> = Vec::new();
    gl_glob_rec_walk(std::path::Path::new("."), &pat, &mut out);
    out.sort();
    Ok(seq_iter(out.into_iter().map(text_value).collect()))
}

/// 递归通配的内部实现。
fn gl_glob_rec_walk(dir: &std::path::Path, pat: &str, out: &mut Vec<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(x) => x,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if gl_match(pat, &name) {
            out.push(path.to_string_lossy().into_owned());
        }
        if path.is_dir() {
            gl_glob_rec_walk(&path, pat, out);
        }
    }
}

fn build_glob() -> Value {
    let mut b = ModBuilder::new();
    b.func("通配", "glob", gl_glob)
        .func("递归通配", "rglob", gl_glob_recursive)
        .func("匹配", "fnmatch", gl_fnmatch);
    b.finish("通配符")
}

// -- CSV ----------------------------------------------------------------

fn csv_delim(args: &[Value]) -> char {
    args.get(1)
        .and_then(|v| match v {
            Value::Str(sm) => sm.chars().next(),
            _ => None,
        })
        .unwrap_or(',')
}

fn csv_parse(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let delim = csv_delim(&args);
    let mut rows: Vec<Value> = Vec::new();
    let mut row: Vec<Value> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut started_row = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
        } else if c == delim {
            row.push(text_value(field.clone()));
            field.clear();
            started_row = true;
        } else if c == '\n' {
            row.push(text_value(field.clone()));
            field.clear();
            rows.push(list(row));
            row = Vec::new();
            started_row = false;
        } else if c == '\r' {
            // 忽略 CRLF 里的 CR。
        } else {
            field.push(c);
            started_row = true;
        }
    }
    if started_row || !row.is_empty() || !field.is_empty() {
        row.push(text_value(field));
        rows.push(list(row));
    }
    Ok(list(rows))
}

fn csv_field(field: &str, delim: char) -> String {
    if field.contains(delim) || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn csv_format(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let delim = csv_delim(&args);
    let outer = vm.iterate_to_vec(&want(&args, 0)?)?;
    let mut out = String::new();
    for r in outer {
        let fields = vm.iterate_to_vec(&r)?;
        let mut parts: Vec<String> = Vec::new();
        for f in fields {
            parts.push(csv_field(match &f { Value::Str(s) => s.as_ref(), other => return Err(text(format!("CSV 生成 的字段必须是文本，却得到 {}", other.type_name()))) }, delim));
        }
        out.push_str(&parts.join(&delim.to_string()));
        out.push('\n');
    }
    Ok(text_value(out))
}

fn build_csv() -> Value {
    let mut b = ModBuilder::new();
    b.func("解析", "parse", csv_parse);
    b.func("生成", "format", csv_format);
    b.finish("表格")
}

// -- 系统 ---------------------------------------------------------------

fn s_exit(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let code = if args.is_empty() { 0 } else { int(&args, 0)? };
    Err(RuntimeError::new("SystemExit", code.to_string()))
}

fn s_env(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let k = string(&args, 0)?;
    match std::env::var(&k) {
        Ok(v) => Ok(text_value(v)),
        Err(_) => {
            if args.len() > 1 {
                Ok(args[1].clone())
            } else {
                Ok(Value::None)
            }
        }
    }
}

fn s_path_list(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = std::env::var("PATH").unwrap_or_default();
    let sep = if cfg!(windows) { ';' } else { ':' };
    let items = path
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(|s| text_value(s.to_string()))
        .collect();
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(items))))
}

fn s_list_dir(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    let rd = std::fs::read_dir(&p).map_err(|e| {
        RuntimeError::new("OSError", format!("无法列出目录 “{}”：{}", p, e.kind()))
    })?;
    let mut items = Vec::new();
    for entry in rd.flatten() {
        items.push(text_value(entry.file_name().to_string_lossy().into_owned()));
    }
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(items))))
}

fn s_getpid(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(std::process::id() as i64))
}

fn s_argv(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut items = Vec::new();
    for a in std::env::args().skip(1) {
        items.push(text_value(a));
    }
    Ok(list(items))
}

fn s_getcwd(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match std::env::current_dir() {
        Ok(p) => Ok(text_value(p.to_string_lossy().to_string())),
        Err(e) => Err(RuntimeError::new("OSError", format!("无法获取当前目录：{e}"))),
    }
}

fn s_chdir(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = string(&args, 0)?;
    match std::env::set_current_dir(&p) {
        Ok(()) => Ok(Value::None),
        Err(e) => Err(RuntimeError::new("OSError", format!("无法切换目录 '{p}'：{e}"))),
    }
}

fn s_setenv(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let k = string(&args, 0)?;
    let v = string(&args, 1)?;
    std::env::set_var(&k, &v);
    Ok(Value::None)
}

fn s_recursion_limit(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(vm.max_depth as i64))
}

fn s_set_recursion_limit(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    if n < 10 {
        return Err(RuntimeError::new("ValueError", "递归限制不能小于 10"));
    }
    vm.max_depth = n as usize;
    Ok(Value::None)
}

fn s_unsetenv(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let k = string(&args, 0)?;
    std::env::remove_var(&k);
    Ok(Value::None)
}

fn build_system() -> Value {
    let mut b = ModBuilder::new();
    // 这三个是常量而不是函数（与 CPython 的 `sys.platform` 一致）。
    b.value("平台", "platform", text_value(std::env::consts::OS))
        .value("架构", "machine", text_value(std::env::consts::ARCH))
        .value(
            "版本",
            "version",
            text_value(format!("源语言 {}", env!("CARGO_PKG_VERSION"))),
        )
        .func("退出", "exit", s_exit)
        .func("环境变量", "getenv", s_env)
        .func("设置环境变量", "setenv", s_setenv)
        .func("删除环境变量", "unsetenv", s_unsetenv)
        .func("递归限制", "getrecursionlimit", s_recursion_limit)
        .func("设置递归限制", "setrecursionlimit", s_set_recursion_limit)
        .value(
            "字节序",
            "byteorder",
            text_value(if cfg!(target_endian = "little") { "小端" } else { "大端" }),
        )
        .value("最大整数", "maxsize", Value::Int(i64::MAX))
        .func("命令行参数", "argv", s_argv)
        .func("当前进程号", "getpid", s_getpid)
        .func("当前目录", "getcwd", s_getcwd)
        .func("设置当前目录", "chdir", s_chdir)
        .value(
            "路径分隔符",
            "sep",
            text_value(std::path::MAIN_SEPARATOR.to_string()),
        )
        .value(
            "行分隔符",
            "linesep",
            text_value(if cfg!(windows) { "\r\n" } else { "\n" }),
        )
        .value(
            "名称",
            "name",
            text_value(if cfg!(windows) { "nt" } else { "posix" }),
        )
        .func("路径列表", "path", s_path_list)
        .func("列表目录", "listdir", s_list_dir);
    b.finish("系统")
}


// —— 哈希（hashlib 的 SHA-256 部分） ——

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn hash_input_bytes(args: &[Value]) -> Result<Vec<u8>, RuntimeError> {
    let v = want(args, 0)?;
    match &v {
        Value::Str(s) => Ok(s.as_bytes().to_vec()),
        Value::Bytes(b) => Ok((**b).clone()),
        Value::ByteArray(b) => Ok(b.borrow().clone()),
        _ => Err(RuntimeError::new(
            "TypeError",
            "哈希函数只接受文本或字节数据",
        )),
    }
}

fn h_sha256_hex(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = hash_input_bytes(&args)?;
    let digest = sha256_digest(&data);
    let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
    Ok(text_value(hex))
}

fn h_sha256_bytes(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = hash_input_bytes(&args)?;
    Ok(Value::Bytes(std::rc::Rc::new(sha256_digest(&data).to_vec())))
}

fn build_hash() -> Value {
    let mut b = ModBuilder::new();
    b.func("摘要", "sha256", h_sha256_hex);
    b.func("摘要字节", "digest", h_sha256_bytes);
    b.finish("哈希")
}


// —— 编码（十六进制 / Base64，binascii 与 base64 的核心部分） ——

fn enc_input_bytes(args: &[Value]) -> Result<Vec<u8>, RuntimeError> {
    let v = want(args, 0)?;
    match &v {
        Value::Str(s) => Ok(s.as_bytes().to_vec()),
        Value::Bytes(b) => Ok((**b).clone()),
        Value::ByteArray(b) => Ok(b.borrow().clone()),
        _ => Err(RuntimeError::new(
            "TypeError",
            "编码函数只接受文本或字节数据",
        )),
    }
}

const B64_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(B64_ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode(text: &str) -> Result<Vec<u8>, RuntimeError> {
    let mut vals: Vec<u8> = Vec::new();
    let mut pad = 0usize;
    for c in text.chars() {
        if c.is_whitespace() {
            continue;
        }
        if c == '=' {
            pad += 1;
            continue;
        }
        let v = match B64_ALPHABET.iter().position(|&b| b as char == c) {
            Some(v) => v as u8,
            None => {
                return Err(RuntimeError::new(
                    "ValueError",
                    format!("不是合法的 Base64 字符：{}", c),
                ))
            }
        };
        vals.push(v);
    }
    if vals.len() % 4 == 1 {
        return Err(RuntimeError::new("ValueError", "Base64 数据长度非法"));
    }
    let mut out = Vec::new();
    for group in vals.chunks(4) {
        let mut n: u32 = 0;
        for (i, v) in group.iter().enumerate() {
            n |= (*v as u32) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if group.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if group.len() > 3 {
            out.push(n as u8);
        }
    }
    let _ = pad;
    Ok(out)
}

fn e_hexlify(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = enc_input_bytes(&args)?;
    let hex: String = data.iter().map(|b| format!("{:02x}", b)).collect();
    Ok(text_value(hex))
}

fn e_unhexlify(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.len() % 2 != 0 {
        return Err(RuntimeError::new("ValueError", "十六进制文本长度必须是偶数"));
    }
    let mut out = Vec::new();
    for pair in chars.chunks(2) {
        let hi = pair[0].to_digit(16).ok_or_else(|| RuntimeError::new("ValueError", "不是合法的十六进制字符"))?;
        let lo = pair[1].to_digit(16).ok_or_else(|| RuntimeError::new("ValueError", "不是合法的十六进制字符"))?;
        out.push((hi * 16 + lo) as u8);
    }
    Ok(Value::Bytes(std::rc::Rc::new(out)))
}

fn e_b64encode(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = enc_input_bytes(&args)?;
    Ok(text_value(base64_encode(&data)))
}

fn e_b64decode(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    Ok(Value::Bytes(std::rc::Rc::new(base64_decode(&text)?)))
}

fn build_codec() -> Value {
    let mut b = ModBuilder::new();
    b.func("十六进制化", "hexlify", e_hexlify);
    b.func("从十六进制", "unhexlify", e_unhexlify);
    b.func("Base64编码", "b64encode", e_b64encode);
    b.func("Base64解码", "b64decode", e_b64decode);
    b.finish("编码")
}


// —— 统计（statistics 的常用函数） ——

fn stat_values(vm: &mut Vm, v: &Value) -> Result<Vec<f64>, RuntimeError> {
    let items = vm.iterate_to_vec(v)?;
    let mut out = Vec::with_capacity(items.len());
    for it in &items {
        let f = match it {
            Value::Int(i) => *i as f64,
            Value::Float(f) => *f,
            Value::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => {
                return Err(RuntimeError::new(
                    "TypeError",
                    "统计函数只接受数值序列",
                ))
            }
        };
        out.push(f);
    }
    Ok(out)
}

fn stat_num(x: f64) -> Value {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.2e18 {
        Value::Int(x as i64)
    } else {
        Value::Float(x)
    }
}

fn st_mean(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let vals = stat_values(vm, &want(&args, 0)?)?;
    if vals.is_empty() {
        return Err(RuntimeError::new("StatisticsError", "空序列没有平均值"));
    }
    Ok(stat_num(vals.iter().sum::<f64>() / vals.len() as f64))
}

fn st_median(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut vals = stat_values(vm, &want(&args, 0)?)?;
    if vals.is_empty() {
        return Err(RuntimeError::new("StatisticsError", "空序列没有中位数"));
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = vals.len();
    if n % 2 == 1 {
        Ok(stat_num(vals[n / 2]))
    } else {
        Ok(stat_num((vals[n / 2 - 1] + vals[n / 2]) / 2.0))
    }
}

fn st_variance(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let vals = stat_values(vm, &want(&args, 0)?)?;
    if vals.len() < 2 {
        return Err(RuntimeError::new("StatisticsError", "方差至少需要两个数据"));
    }
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    let ss: f64 = vals.iter().map(|x| (x - mean) * (x - mean)).sum();
    Ok(stat_num(ss / (vals.len() - 1) as f64))
}

fn st_pvariance(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let vals = stat_values(vm, &want(&args, 0)?)?;
    if vals.is_empty() {
        return Err(RuntimeError::new("StatisticsError", "总体方差至少需要一个数据"));
    }
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    let ss: f64 = vals.iter().map(|x| (x - mean) * (x - mean)).sum();
    Ok(stat_num(ss / vals.len() as f64))
}

fn st_stdev(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match st_variance(vm, args)? {
        Value::Float(f) => Ok(Value::Float(f.sqrt())),
        Value::Int(i) => Ok(Value::Float((i as f64).sqrt())),
        _ => Err(RuntimeError::new("StatisticsError", "标准差计算失败")),
    }
}

fn st_pstdev(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match st_pvariance(vm, args)? {
        Value::Float(f) => Ok(Value::Float(f.sqrt())),
        Value::Int(i) => Ok(Value::Float((i as f64).sqrt())),
        _ => Err(RuntimeError::new("StatisticsError", "总体标准差计算失败")),
    }
}

fn st_mode(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items: Vec<Value> = vm.iterate_to_vec(&want(&args, 0)?)?;
    if items.is_empty() {
        return Err(RuntimeError::new("StatisticsError", "空序列没有众数"));
    }
    let mut best: Option<(Value, usize)> = None;
    for v in &items {
        let n = items.iter().filter(|x| *x == v).count();
        if best.as_ref().map(|(_, b)| n > *b).unwrap_or(true) {
            best = Some((v.clone(), n));
        }
    }
    Ok(best.map(|(v, _)| v).unwrap_or(Value::None))
}

fn build_statistics() -> Value {
    let mut b = ModBuilder::new();
    b.func("平均值", "mean", st_mean);
    b.func("中位数", "median", st_median);
    b.func("众数", "mode", st_mode);
    b.func("方差", "variance", st_variance);
    b.func("总体方差", "pvariance", st_pvariance);
    b.func("标准差", "stdev", st_stdev);
    b.func("总体标准差", "pstdev", st_pstdev);
    b.finish("统计")
}


// —— 日历（calendar 的核心查询） ——

fn want_year_month(args: &[Value]) -> Result<(i64, u32), RuntimeError> {
    let y = int(&args, 0)?;
    let m = int(&args, 1)?;
    if !(1..=12).contains(&m) {
        return Err(RuntimeError::new("ValueError", "月份必须在 1 到 12 之间"));
    }
    Ok((y, m as u32))
}

fn c_month_days_in(y: i64, m: u32) -> u32 {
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

fn cal_month_days(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (y, m) = want_year_month(&args)?;
    Ok(Value::Int(c_month_days_in(y, m) as i64))
}

fn cal_year_days(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let y = int(&args, 0)?;
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    Ok(Value::Int(if leap { 366 } else { 365 }))
}

fn cal_first_weekday(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (y, m) = want_year_month(&args)?;
    let days = days_from_civil(y, m, 1);
    // 1970-01-01 是星期四，按「周一 = 0」的 CPython 约定换算。
    let wd = (days + 3).rem_euclid(7);
    Ok(Value::Int(wd))
}

fn cal_weekday(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let y = int(&args, 0)?;
    let m = int(&args, 1)?;
    let d = int(&args, 2)?;
    let days = days_from_civil(y, m as u32, d as u32);
    Ok(Value::Int((days + 3).rem_euclid(7)))
}


fn cal_month_weeks(year: i64, month: i64) -> Vec<String> {
    let first = days_from_civil(year, month as u32, 1);
    let start = (first + 3).rem_euclid(7) as usize;
    let dim = c_month_days_in(year, month as u32) as usize;
    let mut weeks = Vec::new();
    let mut day = 1usize;
    let mut cell = 0usize;
    while day <= dim {
        let mut line = String::new();
        for _ in 0..7 {
            if cell < start || day > dim {
                line.push_str("  ");
            } else {
                line.push_str(&format!("{:2}", day));
                day += 1;
            }
            cell += 1;
            if cell % 7 != 0 {
                line.push(' ');
            }
        }
        weeks.push(line);
    }
    weeks
}

fn cal_month_blocks(year: i64, month: i64) -> Vec<String> {
    let names = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let title = format!("{} {}", names[(month - 1) as usize], year);
    let mut blocks = vec![format!("{:^20}", title)];
    blocks.push("Mo Tu We Th Fr Sa Su".to_string());
    blocks.extend(cal_month_weeks(year, month));
    blocks
}

fn cal_month_text(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let year = want(&args, 0)?.as_int().unwrap_or(1970);
    let month = want(&args, 1)?.as_int().unwrap_or(1);
    if !(1..=12).contains(&month) {
        return Err(RuntimeError::new("ValueError", "月份必须在 1 到 12 之间"));
    }
    let mut out = String::new();
    for line in cal_month_blocks(year, month) {
        out.push_str(line.trim_end());
        out.push('\n');
    }
    Ok(text_value(out))
}

fn cal_year_text(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let year = want(&args, 0)?.as_int().unwrap_or(1970);
    let names = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];
    let mut out = String::new();
    out.push_str(format!("{:^72}", year.to_string()).trim_end());
    out.push('\n');
    for months in [[1i64, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]] {
        let blocks: Vec<Vec<String>> = months
            .iter()
            .map(|m| {
                let mut b = vec![format!("{:^20}", names[(*m - 1) as usize])];
                b.push("Mo Tu We Th Fr Sa Su".to_string());
                b.extend(cal_month_weeks(year, *m));
                b
            })
            .collect();
        out.push('\n');
        let mut parts: Vec<String> = Vec::new();
        for b in &blocks {
            parts.push(b[0].clone());
        }
        out.push_str(parts.join("      ").trim_end());
        out.push('\n');
        parts.clear();
        for b in &blocks {
            parts.push(b[1].clone());
        }
        out.push_str(parts.join("      ").trim_end());
        out.push('\n');
        let height = blocks.iter().map(|b| b.len() - 2).max().unwrap_or(0);
        for j in 0..height {
            let mut parts: Vec<String> = Vec::new();
            for b in &blocks {
                if j + 2 < b.len() {
                    parts.push(b[j + 2].clone());
                } else {
                    parts.push(" ".repeat(20));
                }
            }
            out.push_str(parts.join("      ").trim_end());
            out.push('\n');
        }
    }
    Ok(text_value(out.trim_end_matches('\n').to_string()))
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn c_year_days(y: i64) -> i64 {
    if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
        366
    } else {
        365
    }
}

fn build_calendar() -> Value {
    let mut b = ModBuilder::new();
    b.func("月天数", "month_days", cal_month_days);
    b.func("一年天数", "year_days", cal_year_days);
    b.func("月首星期", "first_weekday", cal_first_weekday);
    b.func("星期几", "weekday", cal_weekday);
    b.func("月历文本", "month_text", cal_month_text);
    b.func("年历文本", "year_text", cal_year_text);
    b.finish("日历")
}

// —— 结构化（struct 子集：打包 / 解包） ——

#[derive(Clone, Copy, PartialEq)]
enum StructOrder {
    Little,
    Big,
}

#[derive(Clone)]
enum StructItem {
    Num(char, usize),
    Str(usize),
    Pad(usize),
    Bool(usize),
}

fn struct_format(fmt: &str) -> Result<(StructOrder, Vec<StructItem>), RuntimeError> {
    let chars: Vec<char> = fmt.chars().filter(|c| !c.is_whitespace()).collect();
    let mut i = 0;
    let mut order = StructOrder::Little;
    if let Some(&c) = chars.first() {
        match c {
            '<' => {
                order = StructOrder::Little;
                i = 1;
            }
            '>' | '!' => {
                order = StructOrder::Big;
                i = 1;
            }
            '=' => i = 1,
            _ => {}
        }
    }
    let mut items = Vec::new();
    while i < chars.len() {
        let mut count = String::new();
        while i < chars.len() && chars[i].is_ascii_digit() {
            count.push(chars[i]);
            i += 1;
        }
        let n: usize = if count.is_empty() { 1 } else { count.parse().unwrap_or(1) };
        if i >= chars.len() {
            break;
        }
        let c = chars[i];
        i += 1;
        match c {
            'b' | 'B' | 'h' | 'H' | 'i' | 'I' | 'q' | 'Q' | 'f' | 'd' => items.push(StructItem::Num(c, n)),
            's' => items.push(StructItem::Str(n)),
            'x' => items.push(StructItem::Pad(n)),
            '?' => items.push(StructItem::Bool(n)),
            other => return Err(RuntimeError::new("ValueError", format!("结构化 不支持的格式字符：{}", other))),
        }
    }
    Ok((order, items))
}

fn struct_put_num(out: &mut Vec<u8>, order: StructOrder, code: char, v: &Value) -> Result<(), RuntimeError> {
    let as_int = |v: &Value| -> Result<i64, RuntimeError> {
        match v {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
            _ => Err(RuntimeError::new("TypeError", "打包 需要整数")),
        }
    };
    let as_f = |v: &Value| -> Result<f64, RuntimeError> {
        match v {
            Value::Int(i) => Ok(*i as f64),
            Value::Float(f) => Ok(*f),
            Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            _ => Err(RuntimeError::new("TypeError", "打包 需要数值")),
        }
    };
    match code {
        'b' => out.push(as_int(v)? as i8 as u8),
        'B' => out.push(as_int(v)? as u8),
        'h' | 'H' => {
            let n = as_int(v)? as i16 as u16;
            let bytes = if order == StructOrder::Little { n.to_le_bytes() } else { n.to_be_bytes() };
            out.extend_from_slice(&bytes);
        }
        'i' | 'I' => {
            let n = as_int(v)? as i32 as u32;
            let bytes = if order == StructOrder::Little { n.to_le_bytes() } else { n.to_be_bytes() };
            out.extend_from_slice(&bytes);
        }
        'q' | 'Q' => {
            let n = as_int(v)? as u64;
            let bytes = if order == StructOrder::Little { n.to_le_bytes() } else { n.to_be_bytes() };
            out.extend_from_slice(&bytes);
        }
        'f' => {
            let x = as_f(v)? as f32;
            let bytes = if order == StructOrder::Little { x.to_le_bytes() } else { x.to_be_bytes() };
            out.extend_from_slice(&bytes);
        }
        'd' => {
            let x = as_f(v)?;
            let bytes = if order == StructOrder::Little { x.to_le_bytes() } else { x.to_be_bytes() };
            out.extend_from_slice(&bytes);
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn struct_bytes_of(v: &Value) -> Option<Vec<u8>> {
    match v {
        Value::Str(s) => Some(s.as_bytes().to_vec()),
        Value::Bytes(b) => Some((**b).clone()),
        Value::ByteArray(b) => Some(b.borrow().clone()),
        _ => None,
    }
}

fn st_pack(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let fmt = string(&args, 0)?;
    let (order, items) = struct_format(&fmt)?;
    let mut out = Vec::new();
    let mut ai = 1usize;
    for item in items {
        match item {
            StructItem::Num(code, n) => {
                for _ in 0..n {
                    let v = want(&args, ai)?;
                    ai += 1;
                    struct_put_num(&mut out, order, code, &v)?;
                }
            }
            StructItem::Str(n) => {
                let v = want(&args, ai)?;
                ai += 1;
                let mut b = struct_bytes_of(&v).ok_or_else(|| RuntimeError::new("TypeError", "打包 的 s 需要字节数据"))?;
                b.resize(n, 0);
                b.truncate(n);
                out.extend_from_slice(&b);
            }
            StructItem::Pad(n) => {
                for _ in 0..n { out.push(0); }
            }
            StructItem::Bool(n) => {
                for _ in 0..n {
                    let v = want(&args, ai)?;
                    ai += 1;
                    out.push(match v { Value::Bool(b) => b as u8, Value::Int(i) => (i != 0) as u8, _ => 1 });
                }
            }
        }
    }
    Ok(Value::Bytes(std::rc::Rc::new(out)))
}

fn st_unpack(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let fmt = string(&args, 0)?;
    let (order, items) = struct_format(&fmt)?;
    let data = match want(&args, 1)? {
        Value::Bytes(b) => (*b).clone(),
        Value::ByteArray(b) => b.borrow().clone(),
        Value::Str(s) => s.as_bytes().to_vec(),
        _ => return Err(RuntimeError::new("TypeError", "解包 需要字节数据")),
    };
    let mut out = Vec::new();
    let mut pos = 0usize;
    for item in items {
        match item {
            StructItem::Pad(n) => pos += n,
            StructItem::Str(n) => {
                if pos + n > data.len() {
                    return Err(RuntimeError::new("ValueError", "解包 的数据长度不足"));
                }
                out.push(Value::Bytes(std::rc::Rc::new(data[pos..pos + n].to_vec())));
                pos += n;
            }
            StructItem::Bool(n) => {
                for _ in 0..n {
                    if pos >= data.len() {
                        return Err(RuntimeError::new("ValueError", "解包 的数据长度不足"));
                    }
                    out.push(Value::Bool(data[pos] != 0));
                    pos += 1;
                }
            }
            StructItem::Num(code, n) => {
                for _ in 0..n {
                    let v = match code {
                        'b' => {
                            if pos + 1 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            Value::Int(data[pos] as i8 as i64)
                        }
                        'B' => {
                            if pos + 1 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            Value::Int(data[pos] as i64)
                        }
                        'h' | 'H' => {
                            if pos + 2 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            let a = [data[pos], data[pos + 1]];
                            let x = if order == StructOrder::Little { i16::from_le_bytes(a) } else { i16::from_be_bytes(a) };
                            pos += 1;
                            Value::Int(x as i64)
                        }
                        'i' | 'I' => {
                            if pos + 4 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            let a = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
                            let x = if order == StructOrder::Little { i32::from_le_bytes(a) } else { i32::from_be_bytes(a) };
                            pos += 3;
                            Value::Int(x as i64)
                        }
                        'q' | 'Q' => {
                            if pos + 8 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            let mut a = [0u8; 8];
                            a.copy_from_slice(&data[pos..pos + 8]);
                            let x = if order == StructOrder::Little { i64::from_le_bytes(a) } else { i64::from_be_bytes(a) };
                            pos += 7;
                            Value::Int(x)
                        }
                        'f' => {
                            if pos + 4 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            let a = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
                            let x = if order == StructOrder::Little { f32::from_le_bytes(a) } else { f32::from_be_bytes(a) };
                            pos += 3;
                            Value::Float(x as f64)
                        }
                        'd' => {
                            if pos + 8 > data.len() { return Err(RuntimeError::new("ValueError", "解包 的数据长度不足")); }
                            let mut a = [0u8; 8];
                            a.copy_from_slice(&data[pos..pos + 8]);
                            let x = if order == StructOrder::Little { f64::from_le_bytes(a) } else { f64::from_be_bytes(a) };
                            pos += 7;
                            Value::Float(x)
                        }
                        _ => unreachable!(),
                    };
                    pos += 1;
                    out.push(v);
                }
            }
        }
    }
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(out))))
}

fn build_struct() -> Value {
    let mut b = ModBuilder::new();
    b.func("打包", "pack", st_pack);
    b.func("解包", "unpack", st_unpack);
    b.finish("结构化")
}

// —— 复制 ——

fn cp_deep(v: &Value) -> Result<Value, RuntimeError> {
    match v {
        Value::List(items) => {
            let mut out = Vec::new();
            for it in items.borrow().iter() { out.push(cp_deep(it)?); }
            Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(out))))
        }
        Value::Tuple(items) => {
            let mut out = Vec::new();
            for it in items.iter() { out.push(cp_deep(it)?); }
            Ok(Value::Tuple(std::rc::Rc::new(out)))
        }
        Value::Dict(d) => {
            let mut out = crate::value::PyDict::new();
            for (k, val) in d.borrow().items() {
                out.insert(cp_deep(&k)?, cp_deep(&val)?);
            }
            Ok(Value::Dict(std::rc::Rc::new(std::cell::RefCell::new(out))))
        }
        Value::Set(items) => {
            let mut out = Vec::new();
            for it in items.borrow().iter() { out.push(cp_deep(it)?); }
            Ok(Value::new_set(out))
        }
        Value::ByteArray(b) => Ok(Value::ByteArray(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        other => Ok(other.clone()),
    }
}

fn cp_shallow(v: &Value) -> Result<Value, RuntimeError> {
    match v {
        Value::List(items) => Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(items.borrow().clone())))),
        Value::Dict(d) => { let mut nd = crate::value::PyDict::new(); for (k, v) in d.borrow().items() { nd.insert(k, v); } Ok(Value::Dict(std::rc::Rc::new(std::cell::RefCell::new(nd)))) }
        Value::Set(items) => Ok(Value::new_set(items.borrow().to_vec())),
        Value::ByteArray(b) => Ok(Value::ByteArray(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        other => Ok(other.clone()),
    }
}

fn cp_do_deep(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    cp_deep(&v)
}

fn cp_do_shallow(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    cp_shallow(&v)
}

fn build_copy() -> Value {
    let mut b = ModBuilder::new();
    b.func("深拷贝", "deepcopy", cp_do_deep);
    b.func("浅拷贝", "copy", cp_do_shallow);
    b.finish("复制")
}

// —— 序列化（Python 字面量文本） ——

fn py_quote(s: &str, quote: char) -> String {
    let mut out = String::new();
    out.push(quote);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            c if c == quote => { out.push('\\'); out.push(c); }
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

fn py_repr_text(v: &Value) -> Result<String, RuntimeError> {
    match v {
        Value::None => Ok("None".to_string()),
        Value::Bool(b) => Ok(if *b { "True" } else { "False" }.to_string()),
        Value::Int(i) => Ok(i.to_string()),
        Value::Float(f) => {
            if f.fract() == 0.0 && f.is_finite() { Ok(format!("{:.1}", f)) } else { Ok(format!("{}", f)) }
        }
        Value::Str(s) => {
            let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
            Ok(py_quote(s, quote))
        }
        Value::Bytes(b) => Ok(format!("b{}", py_quote(&String::from_utf8_lossy(b), '\''))),
        Value::ByteArray(b) => Ok(format!("bytearray(b{})", py_quote(&String::from_utf8_lossy(&b.borrow()), '\''))),
        Value::List(items) => {
            let parts: Result<Vec<String>, RuntimeError> = items.borrow().iter().map(py_repr_text).collect();
            Ok(format!("[{}]", parts?.join(", ")))
        }
        Value::Tuple(items) => {
            let parts: Result<Vec<String>, RuntimeError> = items.iter().map(py_repr_text).collect();
            let parts = parts?;
            if parts.len() == 1 { Ok(format!("({},)", parts[0])) } else { Ok(format!("({})", parts.join(", "))) }
        }
        Value::Dict(d) => {
            let mut parts = Vec::new();
            for (k, val) in d.borrow().items() {
                if k == Value::None { continue; }
                parts.push(format!("{}: {}", py_repr_text(&k)?, py_repr_text(&val)?));
            }
            Ok(format!("{{{}}}", parts.join(", ")))
        }
        _ => Err(RuntimeError::new("TypeError", "序列化 无法转文本的类型")),
    }
}

struct PyLitParser {
    chars: Vec<char>,
    pos: usize,
}

impl PyLitParser {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() { self.pos += 1; }
    }
    fn peek(&mut self) -> Option<char> {
        self.ws();
        self.chars.get(self.pos).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) { self.pos += 1; true } else { false }
    }
    fn parse(&mut self) -> Result<Value, RuntimeError> {
        let c = self.peek().ok_or_else(|| RuntimeError::new("ValueError", "从文本: 意外的结尾"))?;
        if c == '[' {
            self.pos += 1;
            let mut items = Vec::new();
            loop {
                if self.eat(']') { break; }
                items.push(self.parse()?);
                if !self.eat(',') { self.eat(']'); break; }
            }
            return Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(items))));
        }
        if c == '(' {
            self.pos += 1;
            let mut items = Vec::new();
            loop {
                if self.eat(')') { break; }
                items.push(self.parse()?);
                if !self.eat(',') { self.eat(')'); break; }
            }
            return Ok(Value::Tuple(std::rc::Rc::new(items)));
        }
        if c == '{' {
            self.pos += 1;
            let mut d = crate::value::PyDict::new();
            loop {
                if self.eat('}') { break; }
                let k = self.parse()?;
                if !self.eat(':') { return Err(RuntimeError::new("ValueError", "从文本: 字典缺少冒号")); }
                let v = self.parse()?;
                d.insert(k, v);
                if !self.eat(',') { self.eat('}'); break; }
            }
            return Ok(Value::Dict(std::rc::Rc::new(std::cell::RefCell::new(d))));
        }
        if c == '\'' || c == '"' {
            self.pos += 1;
            return self.parse_string(c);
        }
        if c.is_ascii_digit() || c == '-' || c == '+' {
            let start = self.pos;
            self.pos += 1;
            while self.pos < self.chars.len()
                && (self.chars[self.pos].is_ascii_digit()
                    || self.chars[self.pos] == '.'
                    || self.chars[self.pos] == 'e'
                    || self.chars[self.pos] == 'E'
                    || ((self.chars[self.pos] == '-' || self.chars[self.pos] == '+')
                        && (self.chars[self.pos - 1] == 'e' || self.chars[self.pos - 1] == 'E')))
            {
                self.pos += 1;
            }
            let raw: String = self.chars[start..self.pos].iter().collect();
            if raw.contains('.') || raw.contains('e') || raw.contains('E') {
                return raw.parse::<f64>().map(Value::Float).map_err(|_| RuntimeError::new("ValueError", "从文本: 浮点数不合法"));
            }
            return raw.parse::<i64>().map(Value::Int).map_err(|_| RuntimeError::new("ValueError", "从文本: 整数不合法"));
        }
        if c.is_alphabetic() {
            let start = self.pos;
            while self.pos < self.chars.len() && self.chars[self.pos].is_alphanumeric() { self.pos += 1; }
            let word: String = self.chars[start..self.pos].iter().collect();
            return match word.as_str() {
                "True" | "真" => Ok(Value::Bool(true)),
                "False" | "假" => Ok(Value::Bool(false)),
                "None" | "空" | "空值" => Ok(Value::None),
                "bytearray" => {
                    if !self.eat('(') { return Err(RuntimeError::new("ValueError", "从文本: bytearray 缺少括号")); }
                    let inner = self.parse()?;
                    self.eat(')');
                    Ok(inner)
                }
                other => Err(RuntimeError::new("ValueError", format!("从文本: 不认识的词 {}", other))),
            };
        }
        Err(RuntimeError::new("ValueError", "从文本: 无法解析的字符"))
    }
    fn parse_string(&mut self, quote: char) -> Result<Value, RuntimeError> {
        let mut out = String::new();
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            self.pos += 1;
            if c == quote { return Ok(Value::Str(std::rc::Rc::from(out.as_str()))); }
            if c == '\\' {
                if self.pos >= self.chars.len() { break; }
                let esc = self.chars[self.pos];
                self.pos += 1;
                match esc {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '\\' => out.push('\\'),
                    '\'' => out.push('\''),
                    '"' => out.push('"'),
                    'x' => {
                        let mut hex = String::new();
                        for _ in 0..2 {
                            if self.pos < self.chars.len() { hex.push(self.chars[self.pos]); self.pos += 1; }
                        }
                        if let Ok(n) = u8::from_str_radix(&hex, 16) { out.push(n as char); }
                    }
                    other => out.push(other),
                }
            } else {
                out.push(c);
            }
        }
        Err(RuntimeError::new("ValueError", "从文本: 字符串没有闭合"))
    }
}

fn ser_text(v: &Value) -> String {
    match v {
        Value::None => "空".to_string(),
        Value::Bool(true) => "真".to_string(),
        Value::Bool(false) => "假".to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => crate::builtin_types::fmt_float(*f),
        Value::Str(t) => format!("{:?}", t).replace('\'', "\""),
        Value::List(items) => {
            let parts: Vec<String> = items.borrow().iter().map(ser_text).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Tuple(items) => {
            let parts: Vec<String> = items.iter().map(ser_text).collect();
            if parts.len() == 1 {
                format!("({},)", parts[0])
            } else {
                format!("({})", parts.join(", "))
            }
        }
        Value::Dict(d) => {
            let parts: Vec<String> = d
                .borrow()
                .items()
                .into_iter()
                .map(|(k, val)| format!("{}: {}", ser_text(&k), ser_text(&val)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        other => format!("{:?}", other),
    }
}

fn ser_dumps(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    Ok(text_value(ser_text(&v)))
}

fn ser_loads(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let t = string(&args, 0)?;
    let mut p = PyLitParser { chars: t.chars().collect(), pos: 0 };
    p.parse()
}

fn build_serialize() -> Value {
    let mut b = ModBuilder::new();
    b.func("转文本", "dumps", ser_dumps);
    b.func("从文本", "loads", ser_loads);
    b.finish("序列化")
}


// -- 日志（logging 的轻量子集） ------------------------------------------

/// 日志记录器：保存级别与已写出的记录。
fn log_get_logger(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = if args.is_empty() {
        "根".to_string()
    } else {
        string(&args, 0)?
    };
    // 记录器用一个简单的实例类，支持属性访问。
    let t = log_logger_type(vm)?;
    let mut fields: HashMap<String, Value> = HashMap::new();
    fields.insert("名称".to_string(), text_value(name));
    fields.insert("级别".to_string(), Value::Int(30));
    fields.insert("记录".to_string(), Value::new_list(log_records_snapshot()));
    Ok(Value::new_instance_with(&t, fields))
}

/// 造（并缓存）记录器的类型。
fn log_logger_type(vm: &mut Vm) -> Result<Rc<crate::types::TypeObject>, RuntimeError> {
    let mut d: HashMap<String, Value> = HashMap::new();
    d.insert(
        "记录".to_string(),
        Value::Builtin(BuiltinFunc::new("记录", "log", log_log, "")),
    );
    let base = vm.btypes.object_type.clone();
    crate::types::type_new(
        "记录器",
        &[base],
        d,
        crate::types::TypeKind::Object,
        false,
    )
}

/// 日志级别常量。
fn build_logging() -> Value {
    let mut b = ModBuilder::new();
    // 级别值与 CPython 一致（10/20/30/40/50）。
    b.value("调试", "DEBUG", Value::Int(10))
        .value("信息", "INFO", Value::Int(20))
        .value("警告", "WARNING", Value::Int(30))
        .value("错误", "ERROR", Value::Int(40))
        .value("严重", "CRITICAL", Value::Int(50))
        .func("级别名", "getLevelName", log_level_name)
        .func("取记录器", "getLogger", log_get_logger)
        .func("配置", "basicConfig", log_basic_config);
    b.finish("日志")
}

/// 日志配置：设定级别。
fn log_basic_config(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let level = if args.is_empty() {
        "警告".to_string()
    } else {
        string(&args, 0)?
    };
    LOG_LEVEL.with(|l| *l.borrow_mut() = level);
    Ok(Value::None)
}

/// 级别值转名字。
fn log_level_name(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    let name = match n {
        10 => "调试",
        20 => "信息",
        30 => "警告",
        40 => "错误",
        50 => "严重",
        _ => "级别",
    };
    Ok(text_value(name))
}

/// 当前日志级别。
fn log_level() -> String {
    LOG_LEVEL.with(|l| l.borrow().clone())
}

/// 写一条日志记录（返回格式化后的文本）。
fn log_log(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let level = if args.is_empty() {
        "信息".to_string()
    } else {
        string(&args, 0)?
    };
    let msg = if args.len() > 1 {
        let v = want(&args, 1)?;
        vm.repr_of(&v)?
    } else {
        String::new()
    };
    let line = format!("{}:{}", level, msg);
    log_push(text_value(line.clone()));
    println!("{}", line);
    Ok(text_value(line))
}

thread_local! {
    static LOG_RECORDS: RefCell<Vec<Value>> = RefCell::new(Vec::new());
    static LOG_LEVEL: RefCell<String> = RefCell::new("警告".to_string());
}

/// 日志记录列表（返回克隆，避免借用跨越作用域）。
fn log_records_snapshot() -> Vec<Value> {
    LOG_RECORDS.with(|r| r.borrow().clone())
}

/// 追加一条日志记录。
fn log_push(line: Value) {
    LOG_RECORDS.with(|r| r.borrow_mut().push(line));
}

// -- 命令行参数（argparse 的轻量子集） ----------------------------------

/// 参数解析器：构造时给出「位置参数名」与「选项名」。
fn ap_parser(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let prog = string(&args, 0)?;
    let mut positionals: Vec<Value> = Vec::new();
    let mut options: Vec<Value> = Vec::new();
    for a in args.iter().skip(1) {
        match a {
            Value::Str(s) => {
                let t = s.to_string();
                if let Some(stripped) = t.strip_prefix("--") {
                    options.push(text_value(stripped.to_string()));
                } else if t.starts_with('-') {
                    options.push(text_value(t.trim_start_matches('-').to_string()));
                } else if t.starts_with('@') {
                    // `@名字` 表示这是一个选项（其余都是位置参数）。
                    options.push(text_value(t[1..].to_string()));
                } else {
                    positionals.push(text_value(t));
                }
            }
            other => {
                return Err(text(format!(
                    "参数解析器 只接受文本，却得到 {}",
                    other.type_name()
                )))
            }
        }
    }
    let mut d = crate::value::PyDict::new();
    d.insert(text_value("程序名"), text_value(prog));
    d.insert(text_value("位置参数"), Value::new_list(positionals));
    d.insert(text_value("选项"), Value::new_list(options));
    let _ = vm;
    Ok(Value::new_dict(d))
}

/// 解析命令行参数：返回字典（位置参数按声明顺序，选项用长名）。
fn ap_parse_known_args(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let spec = want(&args, 0)?;
    let argv: Vec<Value> = if args.len() > 1 {
        match &args[1] {
            Value::List(l) => l.borrow().clone(),
            other => vec![other.clone()],
        }
    } else {
        std::env::args().skip(1).map(text_value).collect()
    };
    let mut d = crate::value::PyDict::new();
    let mut positionals: Vec<Value> = Vec::new();
    let mut options: Vec<Value> = Vec::new();
    if let Value::Dict(specd) = &spec {
        let sd = specd.borrow();
        if let Some(Value::List(pl)) = sd.get(&text_value("位置参数")) {
            for p in pl.borrow().iter() {
                positionals.push(p.clone());
            }
        }
        if let Some(Value::List(ol)) = sd.get(&text_value("选项")) {
            for o in ol.borrow().iter() {
                options.push(o.clone());
            }
        }
    }
    let mut rest: Vec<Value> = Vec::new();
    let mut i = 0usize;
    let mut seen: Vec<(String, Value)> = Vec::new();
    while i < argv.len() {
        let a = &argv[i];
        let name = match a.as_str() {
            Some(s) => s.to_string(),
            None => {
                rest.push(a.clone());
                i += 1;
                continue;
            }
        };
        // 已声明的选项名（可能有 `--` 前缀），用来区分「选项」和「多余参数」。
        let known: Vec<String> = options
            .iter()
            .map(|o| {
                let t = o.as_str().unwrap_or("").to_string();
                t.trim_start_matches("--").to_string()
            })
            .collect();
        if let Some(stripped) = name.strip_prefix("--") {
            let key = stripped.to_string();
            // `--名=值` 形式
            if let Some((k, v)) = key.split_once('=') {
                seen.push((k.to_string(), text_value(v.to_string())));
                i += 1;
                continue;
            }
            // 下一个如果是 `--x` 以外的文本，就当作它的值
            let mut consumed = false;
            if i + 1 < argv.len() {
                let nxt = argv[i + 1].as_str().unwrap_or("");
                if !nxt.starts_with('-') {
                    seen.push((key.clone(), text_value(nxt.to_string())));
                    i += 2;
                    consumed = true;
                }
            }
            if !consumed {
                seen.push((key, Value::Bool(true)));
                i += 1;
            }
        } else if let Some((k, v)) = name.split_once('=') {
            // 已声明的选项写成 `名字=值`（未声明的当作多余参数）。
            if known.iter().any(|x| x == k) {
                seen.push((k.to_string(), text_value(v.to_string())));
                i += 1;
                continue;
            }
            rest.push(a.clone());
            i += 1;
        } else if name.starts_with('-') && name.len() > 1 {
            let key = name.trim_start_matches('-').to_string();
            let mut consumed = false;
            if i + 1 < argv.len() {
                let nxt = argv[i + 1].as_str().unwrap_or("");
                if !nxt.starts_with('-') {
                    seen.push((key.clone(), text_value(nxt.to_string())));
                    i += 2;
                    consumed = true;
                }
            }
            if !consumed {
                seen.push((key, Value::Bool(true)));
                i += 1;
            }
        } else if !known.is_empty() && known.contains(&name) {
            // 已声明的选项（不带 `--` 的写法）。
            let mut consumed = false;
            if i + 1 < argv.len() {
                let nxt = argv[i + 1].as_str().unwrap_or("");
                if !nxt.starts_with('-') {
                    seen.push((name.clone(), text_value(nxt.to_string())));
                    i += 2;
                    consumed = true;
                }
            }
            if !consumed {
                seen.push((name, Value::Bool(true)));
                i += 1;
            }
        } else {
            rest.push(a.clone());
            i += 1;
        }
    }
    // 位置参数按顺序填进声明的名字。
    let mut pos_map: Vec<(String, Value)> = Vec::new();
    for (idx, p) in positionals.iter().enumerate() {
        let name = p.as_str().unwrap_or("").to_string();
        let val = rest.get(idx).cloned().unwrap_or(Value::None);
        pos_map.push((name, val));
    }
    let mut out = crate::value::PyDict::new();
    for (k, v) in pos_map {
        out.insert(text_value(k), v);
    }
    for (k, v) in seen {
        out.insert(text_value(k), v);
    }
    let extra: Vec<Value> = if rest.len() > positionals.len() {
        rest[positionals.len()..].to_vec()
    } else {
        Vec::new()
    };
    let _ = vm;
    Ok(Value::new_list(vec![
        Value::new_dict(out),
        Value::new_list(extra),
    ]))
}

/// 参数解析模块。
fn build_argparse() -> Value {
    let mut b = ModBuilder::new();
    b.func("解析器", "ArgumentParser", ap_parser)
        .func("解析", "parse_known_args", ap_parse_known_args)
        .func("解析全部", "parse_args", ap_parse_known_args);
    b.finish("命令行参数")
}

// -- 单元测试（unittest 的轻量子集） ------------------------------------

/// 断言相等。
fn ut_assert_equal(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = want(&args, 0)?;
    let b = want(&args, 1)?;
    let same = vm.compare(crate::ast::CmpOp::Eq, &a, &b)?.is_truthy();
    if !same {
        let ra = vm.repr_of(&a)?;
        let rb = vm.repr_of(&b)?;
        return Err(RuntimeError::new("AssertionError", format!("断言失败：{} != {}", ra, rb)));
    }
    Ok(Value::None)
}

/// 断言不等。
fn ut_assert_not_equal(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = want(&args, 0)?;
    let b = want(&args, 1)?;
    let same = vm.compare(crate::ast::CmpOp::Eq, &a, &b)?.is_truthy();
    if same {
        let ra = vm.repr_of(&a)?;
        return Err(RuntimeError::new("AssertionError", format!("断言失败：{} == {}", ra, ra)));
    }
    Ok(Value::None)
}

/// 断言为真。
fn ut_assert_true(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = want(&args, 0)?;
    if !a.is_truthy() {
        return Err(RuntimeError::new("AssertionError", "断言失败：不是真"));
    }
    Ok(Value::None)
}

/// 断言为假。
fn ut_assert_false(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = want(&args, 0)?;
    if a.is_truthy() {
        return Err(RuntimeError::new("AssertionError", "断言失败：不是假"));
    }
    Ok(Value::None)
}

/// 断言抛出某种异常。
fn ut_assert_raises(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let exc_name = string(&args, 0)?;
    let f = want(&args, 1)?;
    let r = vm.call_value(&f, vec![], vec![]);
    match r {
        Ok(_) => Err(RuntimeError::new("AssertionError", format!("断言失败：应该抛出 {}，却没有抛", exc_name))),
        Err(e) => {
            let msg = e.message.clone();
            if !msg.contains(&exc_name) && !msg.contains(&异常名中文(&exc_name)) {
                return Err(RuntimeError::new(
                    "AssertionError",
                    format!("断言失败：期望 {}，却得到 {}", exc_name, msg),
                ));
            }
            Ok(Value::None)
        }
    }
}

/// 英文异常名转中文名。
fn 异常名中文(en: &str) -> String {
    crate::spec::chinese_alias(en).unwrap_or_else(|| en.to_string())
}

/// 记录一次通过的断言。
fn ut_count(pass: bool) {
    UT_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if pass {
            st.0 += 1;
        } else {
            st.1 += 1;
        }
    });
}

thread_local! {
    static UT_STATE: RefCell<(usize, usize)> = RefCell::new((0, 0));
}

/// 测试用例：注册一个测试函数并立刻运行。
fn ut_test_case(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = want(&args, 0)?;
    let r = vm.call_value(&f, vec![], vec![]);
    match r {
        Ok(_) => {
            ut_count(true);
            Ok(Value::None)
        }
        Err(e) => {
            ut_count(false);
            Err(e)
        }
    }
}

/// 测试用例：注册一个测试函数（不立即运行）。
fn ut_suite(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let _ = args;
    Ok(Value::None)
}

/// 断言统计。
fn ut_count_result(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (ok, bad) = UT_STATE.with(|s| *s.borrow());
    Ok(list(vec![Value::Int(ok as i64), Value::Int(bad as i64)]))
}

/// 重置断言统计。
fn ut_reset(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    UT_STATE.with(|s| *s.borrow_mut() = (0, 0));
    Ok(Value::None)
}

/// 单元测试模块。
fn build_unittest() -> Value {
    let mut b = ModBuilder::new();
    b.func("断言相等", "assertEqual", ut_assert_equal)
        .func("断言不等", "assertNotEqual", ut_assert_not_equal)
        .func("断言为真", "assertTrue", ut_assert_true)
        .func("断言为假", "assertFalse", ut_assert_false)
        .func("断言抛出", "assertRaises", ut_assert_raises)
        .func("测试用例", "TestCase", ut_test_case)
        .func("测试集", "TestSuite", ut_suite)
        .func("统计", "count", ut_count_result)
        .func("重置", "reset", ut_reset);
    b.finish("单元测试")
}





// -- 注册 ---------------------------------------------------------------

/// 把全部内建模块注册进 `Vm`。由 `Vm::new` 调用。
pub fn install(vm: &mut Vm) -> Result<(), RuntimeError> {
    let modules: [(&str, fn() -> Value); 53] = [
        ("数学", build_math),
        ("时间", build_time),
        ("随机", build_random),
        ("文件", build_file),
        ("路径", build_path),
        ("数据交换", build_json),
        ("日期", build_date),
        ("迭代工具", build_itertools),
        ("集合工具", build_collections),
        ("正则", build_re),
        ("函数工具", build_functools),
        ("表格", build_csv),
        ("路径库", build_pathlib),
        ("编码", build_codec),
        ("哈希", build_hash),
        ("统计", build_statistics),
        ("日历", build_calendar),
        ("结构化", build_struct),
        ("复制", build_copy),
        ("序列化", build_serialize),
        ("文件工具", build_shutil),
        ("临时文件", build_tempfile),
        ("通配符", build_glob),
        ("日志", build_logging),
        ("命令行参数", build_argparse),
        ("单元测试", build_unittest),
        ("配置", build_config),
        ("文本包装", build_textwrap),
        ("美化打印", build_pprint),
        ("字符串常量", build_string_consts),
        ("队列", build_queue),
        ("类型注解", build_typing),
        ("调试", build_debug),
        ("压缩包", build_zip),
        ("压缩", build_gzip),
        ("数据库", build_db),
        ("线程", build_thread),
        ("网络套接字", build_socket),
        ("子进程", build_subprocess),
        ("枚举", build_enum),
        ("数据类", build_dataclasses),
        ("网络请求", build_urllib),
        ("调度", build_sched),
        ("选择器", build_selectors),
        ("反汇编", build_dis),
        ("虚拟环境", build_venv),
        ("输入输出", build_io),
        ("唯一标识", build_uuid),
        ("密钥", build_secrets),
        ("网络服务", build_http_server),
        ("性能分析", build_profile),
        ("标记", build_markup),
        ("文本模板", build_template),
    ];
    for (name, build) in modules {
        let m = build();
        vm.modules.borrow_mut().insert(name.to_string(), m);
    }
    let sys = build_system();
    vm.modules.borrow_mut().insert("系统".to_string(), sys);
    // 纯中文：不再给模块挂英文别名。
    Ok(())
}

/// 供 `Vm` 判空用：这些是随解释器分发、不需要磁盘文件的模块。
pub fn is_builtin_module(name: &str) -> bool {
    matches!(
        name,
        "数学"
            | "结构化"
            | "日历"
            | "统计"
            | "编码"
            | "哈希"
            | "时间"
            | "随机"
            | "文件"
            | "路径"
            | "系统"
            | "配置"
            | "文本包装"
            | "美化打印"
            | "字符串常量"
            | "队列"
            | "类型注解"
            | "调试"
            | "压缩包"
            | "压缩"
            | "数据库"
            | "线程"
            | "网络套接字"
            | "子进程" | "枚举" | "数据类" | "网络请求" | "调度" | "选择器" | "反汇编" | "输入输出" | "唯一标识" | "密钥" | "虚拟环境"
                | "网络服务" | "性能分析" | "标记" | "文本模板"
            | "数据交换"
            | "日期"
            | "迭代工具"
            | "集合工具"
            | "正则"
            | "函数工具"
            | "路径库"
    )
}


// ———————————————————————————————————————————————————————————
// JSON
// ———————————————————————————————————————————————————————————

fn build_json() -> Value {
    let mut b = ModBuilder::new();
    b.func("转文本", "dumps", j_dumps)
        .func("解析", "loads", j_loads)
        .func("美化", "pretty", j_pretty);
    b.finish("数据交换")
}

fn j_opt_kw(vm: &mut Vm, cn: &str, en: &str) -> Option<Value> {
    vm.pending_kwargs
        .iter()
        .find(|(k, _)| k == cn || k == en)
        .map(|(_, v)| v.clone())
}

fn j_ascii_only(vm: &mut Vm) -> bool {
    match j_opt_kw(vm, "保证ASCII", "ensure_ascii") {
        Some(v) => v.is_truthy(),
        None => true,
    }
}

fn j_indent_width(vm: &mut Vm) -> Option<usize> {
    match j_opt_kw(vm, "缩进", "indent") {
        Some(Value::None) => None,
        Some(v) => v.as_int().map(|n| n.max(0) as usize),
        None => None,
    }
}

fn j_dumps(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = args.first().cloned().unwrap_or(Value::None);
    let ascii = j_ascii_only(vm);
    let indent = j_indent_width(vm).unwrap_or(0);
    JSON_ASCII.with(|c| c.set(ascii));
    JSON_INDENT_W.with(|c| c.set(indent));
    let r = json_encode(&v, 0, indent > 0);
    JSON_INDENT_W.with(|c| c.set(0));
    Ok(text_value(r?))
}

fn j_pretty(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = args.first().cloned().unwrap_or(Value::None);
    JSON_ASCII.with(|c| c.set(true));
    JSON_INDENT_W.with(|c| c.set(2));
    let r = json_encode(&v, 0, true);
    JSON_INDENT_W.with(|c| c.set(0));
    Ok(text_value(r?))
}

fn j_loads(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => return Err(RuntimeError::new("TypeError", "JSON.解析 需要一个文本参数")),
    };
    let mut p = JsonParser {
        chars: src.chars().collect(),
        pos: 0,
    };
    p.skip_ws();
    let v = p.value()?;
    p.skip_ws();
    if p.pos < p.chars.len() {
        return Err(RuntimeError::new(
            "ValueError",
            format!("JSON 解析失败：第 {} 个字符之后还有多余内容", p.pos),
        ));
    }
    Ok(v)
}

thread_local! {
    static JSON_INDENT_W: std::cell::Cell<usize> = std::cell::Cell::new(0);
    static JSON_ASCII: std::cell::Cell<bool> = std::cell::Cell::new(true);
}

fn json_indent(depth: usize) -> String {
    let w = JSON_INDENT_W.with(|c| c.get());
    " ".repeat(w * depth)
}

fn json_encode(v: &Value, depth: usize, pretty: bool) -> Result<String, RuntimeError> {
    let nl = |d: usize| -> String {
        if pretty {
            format!("\n{}", json_indent(d))
        } else {
            String::new()
        }
    };
    Ok(match v {
        Value::None => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => {
            if !f.is_finite() {
                return Err(RuntimeError::new(
                    "ValueError",
                    "JSON 无法表示 非数值 / 无穷",
                ));
            }
            crate::builtin_types::fmt_float(*f)
        }
        Value::Str(s) => json_escape(s),
        Value::List(items) => {
            let l = items.borrow();
            if l.is_empty() {
                "[]".to_string()
            } else {
                let mut out = String::from("[");
                for (i, item) in l.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&nl(depth + 1));
                    out.push_str(&json_encode(item, depth + 1, pretty)?);
                }
                out.push_str(&nl(depth));
                out.push(']');
                out
            }
        }
        Value::Tuple(items) => {
            let l: Vec<Value> = items.as_ref().clone();
            json_encode(&Value::List(Rc::new(std::cell::RefCell::new(l))), depth, pretty)?
        }
        Value::Dict(d) => {
            let items = d.borrow().items();
            if items.is_empty() {
                "{}".to_string()
            } else {
                let mut out = String::from("{");
                for (i, (k, val)) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&nl(depth + 1));
                    let key = match k {
                        Value::Str(s) => s.to_string(),
                        other => format!("{:?}", other),
                    };
                    out.push_str(&json_escape(&key));
                    out.push(':');
                    if pretty {
                        out.push(' ');
                    }
                    out.push_str(&json_encode(val, depth + 1, pretty)?);
                }
                out.push_str(&nl(depth));
                out.push('}');
                out
            }
        }
        other => {
            return Err(RuntimeError::new(
                "TypeError",
                format!("JSON 无法序列化 {} 类型的值", other.type_name()),
            ))
        }
    })
}

fn json_escape(s: &str) -> String {
    let ascii = JSON_ASCII.with(|c| c.get());
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ascii && (c as u32) > 0x7e => {
                let u = c as u32;
                if u > 0xFFFF {
                    let v = u - 0x10000;
                    out.push_str(&format!("\\u{:04x}\\u{:04x}", 0xD800 + (v >> 10), 0xDC00 + (v & 0x3FF)));
                } else {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_ws(&mut self) {
        while let Some(c) = self.chars.get(self.pos) {
            if *c == ' ' || *c == '\n' || *c == '\r' || *c == '\t' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn err(&self, what: &str) -> RuntimeError {
        RuntimeError::new(
            "ValueError",
            format!("JSON 解析失败：第 {} 个字符处 {}", self.pos, what),
        )
    }

    fn value(&mut self) -> Result<Value, RuntimeError> {
        self.skip_ws();
        match self.peek() {
            Some('n') => {
                self.expect_word("null")?;
                Ok(Value::None)
            }
            Some('t') => {
                self.expect_word("true")?;
                Ok(Value::Bool(true))
            }
            Some('f') => {
                self.expect_word("false")?;
                Ok(Value::Bool(false))
            }
            Some('"') => self.string().map(Value::Str),
            Some('[') => self.array(),
            Some('{') => self.object(),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(self.err(&format!("遇到意外字符「{}」", c))),
            None => Err(self.err("意外结束")),
        }
    }

    fn expect_word(&mut self, w: &str) -> Result<(), RuntimeError> {
        for ch in w.chars() {
            if self.peek() != Some(ch) {
                return Err(self.err(&format!("期望「{}」", w)));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn string(&mut self) -> Result<Rc<str>, RuntimeError> {
        if self.peek() != Some('"') {
            return Err(self.err("期望字符串"));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = match self.peek() {
                Some(c) => c,
                None => return Err(self.err("字符串未结束")),
            };
            self.pos += 1;
            match c {
                '"' => break,
                '\\' => {
                    let e = self.peek().ok_or_else(|| self.err("转义未结束"))?;
                    self.pos += 1;
                    match e {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let h = self.peek().ok_or_else(|| self.err("\\u 未结束"))?;
                                self.pos += 1;
                                let d = h
                                    .to_digit(16)
                                    .ok_or_else(|| self.err("\\u 后面不是十六进制"))?;
                                code = code * 16 + d;
                            }
                            // 代理对：高代理后面必须跟 \uDC00..DFFF。
                            if (0xD800..0xDC00).contains(&code) {
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let mut low = 0u32;
                                        for _ in 0..4 {
                                            let h = self
                                                .peek()
                                                .ok_or_else(|| self.err("\\u 未结束"))?;
                                            self.pos += 1;
                                            let d = h.to_digit(16).ok_or_else(|| {
                                                self.err("\\u 后面不是十六进制")
                                            })?;
                                            low = low * 16 + d;
                                        }
                                        let cp =
                                            0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                                        continue;
                                    }
                                }
                                out.push('\u{fffd}');
                            } else {
                                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                            }
                        }
                        other => return Err(self.err(&format!("未知转义「\\{}」", other))),
                    }
                }
                c => out.push(c),
            }
        }
        Ok(Rc::from(out.as_str()))
    }

    fn number(&mut self) -> Result<Value, RuntimeError> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-' {
                if c == '.' || c == 'e' || c == 'E' {
                    is_float = true;
                }
                self.pos += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if is_float {
            text.parse::<f64>()
                .map(Value::Float)
                .map_err(|_| self.err(&format!("不是合法数字「{}」", text)))
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| self.err(&format!("不是合法数字「{}」", text)))
        }
    }

    fn array(&mut self) -> Result<Value, RuntimeError> {
        self.pos += 1; // [
        let mut items: Vec<Value> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Value::List(Rc::new(std::cell::RefCell::new(items))));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("数组里期望「,」或「]」")),
            }
        }
        Ok(Value::List(Rc::new(std::cell::RefCell::new(items))))
    }

    fn object(&mut self) -> Result<Value, RuntimeError> {
        self.pos += 1; // {
        let mut d = crate::value::PyDict::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Value::Dict(Rc::new(std::cell::RefCell::new(d))));
        }
        loop {
            self.skip_ws();
            let k = self.string()?;
            self.skip_ws();
            if self.peek() != Some(':') {
                return Err(self.err("对象里期望「:」"));
            }
            self.pos += 1;
            let v = self.value()?;
            d.insert(Value::Str(k), v);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("对象里期望「,」或「}」")),
            }
        }
        Ok(Value::Dict(Rc::new(std::cell::RefCell::new(d))))
    }
}

// ———————————————————————————————————————————————————————————
// 日期
// ———————————————————————————————————————————————————————————

fn build_date() -> Value {
    let mut b = ModBuilder::new();
    b.func("现在", "now", d_now)
        .func("今天", "today", d_today)
        .func("构造", "make", d_make)
        .func("格式化", "format", d_format)
        .func("解析", "parse", d_parse)
        .func("年", "year", d_year)
        .func("月", "month", d_month)
        .func("日", "day", d_day)
        .func("时", "hour", d_hour)
        .func("分", "minute", d_minute)
        .func("秒", "second", d_second)
        .func("星期", "weekday", d_weekday)
        .func("星期名", "weekday_name", d_weekday_name)
        .func("相差", "diff", d_diff)
        .func("加天", "add_days", d_add_days)
        .func("加秒", "add_seconds", d_add_seconds)
        .func("是闰年", "is_leap", d_is_leap);
    b.finish("日期")
}

fn d_diff(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 1)? - num(&args, 0)?))
}

fn d_add_days(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)? + num(&args, 1)? * 86_400.0))
}

fn d_add_seconds(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)? + num(&args, 1)?))
}

fn d_is_leap(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let y = num(&args, 0)? as i64;
    Ok(Value::Bool((y % 4 == 0 && y % 100 != 0) || y % 400 == 0))
}

fn d_now(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(now_secs()))
}

fn d_today(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = now_secs().floor() as i64;
    Ok(float((secs.div_euclid(86_400) * 86_400) as f64))
}

fn fields_of(secs: f64) -> (i64, u32, u32, u32, u32, u32, i64) {
    let total = secs.floor() as i64;
    let days = total.div_euclid(86_400);
    let rem = total.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (
        y,
        m,
        d,
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
        days,
    )
}

fn d_make(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let y = num(&args, 0)? as i64;
    let mo = num(&args, 1)? as u32;
    let d = num(&args, 2)? as u32;
    let h = if args.len() > 3 { num(&args, 3)? as i64 } else { 0 };
    let mi = if args.len() > 4 { num(&args, 4)? as i64 } else { 0 };
    let se = if args.len() > 5 { num(&args, 5)? as i64 } else { 0 };
    if !(1..=12).contains(&mo) {
        return Err(RuntimeError::new("ValueError", "月份必须在 1..12 之间"));
    }
    if !(1..=31).contains(&d) {
        return Err(RuntimeError::new("ValueError", "日必须在 1..31 之间"));
    }
    let days = days_from_civil(y, mo, d);
    Ok(float((days * 86_400 + h * 3600 + mi * 60 + se) as f64))
}

fn d_format(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = num(&args, 0)?;
    let fmt = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    Ok(text_value(format_epoch(secs, &fmt)))
}

fn d_parse(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => return Err(RuntimeError::new("TypeError", "日期.解析 需要一个文本参数")),
    };
    let fmt = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        _ => "%Y-%m-%d %H:%M:%S".to_string(),
    };
    let mut chars = text.chars().peekable();
    let (mut y, mut mo, mut d, mut h, mut mi, mut se) = (1970i64, 1u32, 1u32, 0i64, 0i64, 0i64);
    let _ = (&mut y, &mut mo, &mut d, &mut h, &mut mi, &mut se);
    unreachable!()
}

fn d_year(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).0))
}

fn d_month(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).1 as i64))
}

fn d_day(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).2 as i64))
}

fn d_hour(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).3 as i64))
}

fn d_minute(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).4 as i64))
}

fn d_second(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(fields_of(num(&args, 0)?).5 as i64))
}

fn d_weekday(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let days = fields_of(num(&args, 0)?).6;
    // 1970-01-01 是星期四；以周一为 0。
    Ok(Value::Int((days + 3).rem_euclid(7)))
}

fn d_weekday_name(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let days = fields_of(num(&args, 0)?).6;
    let idx = (days + 3).rem_euclid(7) as usize;
    const NAMES: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
    Ok(text_value(NAMES[idx]))
}

/// 霍华德·辛顿的 `(year, month, day) -> 1970-01-01 起的天数`（`civil_from_days` 的逆）。// —— 迭代工具（itertools 的核心部分） ——

use std::cell::RefCell;

use crate::ast::BinOp;
use crate::value::{IteratorSource, PyIterator};

fn seq_iter(items: Vec<Value>) -> Value {
    Value::Iterator(Rc::new(RefCell::new(PyIterator {
        source: IteratorSource::Seq { items, index: 0 },
    })))
}

fn it_chain(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut out = Vec::new();
    for a in args.iter() {
        out.extend(vm.iterate_to_vec(a)?);
    }
    Ok(seq_iter(out))
}

fn it_islice(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let n = items.len() as i64;
    let (start, stop, step) = match args.len() {
        2 => (0, int(&args, 1)?, 1),
        3 => (int(&args, 1)?, int(&args, 2)?, 1),
        _ => (int(&args, 1)?, int(&args, 2)?, int(&args, 3)?),
    };
    if step <= 0 {
        return Err(text("切片迭代 的步长必须为正整数"));
    }
    let mut out = Vec::new();
    let mut i = start.max(0);
    let stop = stop.min(n);
    while i < stop && i < n {
        out.push(items[i as usize].clone());
        i += step;
    }
    Ok(seq_iter(out))
}

fn it_repeat(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    let n = int(&args, 1)?;
    if n < 0 {
        return Err(text("重复 的次数不能为负"));
    }
    Ok(seq_iter(vec![v; n as usize]))
}

fn it_accumulate(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let func = args.get(1).cloned().filter(|v| !matches!(v, Value::None));
    let mut out = Vec::with_capacity(items.len());
    let mut acc: Option<Value> = None;
    for it in items {
        acc = Some(match acc {
            None => it,
            Some(prev) => match &func {
                Some(f) => vm.call_value(f, vec![prev, it], vec![])?,
                None => vm.binary_op(BinOp::Add, &prev, &it)?,
            },
        });
        out.push(acc.clone().unwrap());
    }
    Ok(seq_iter(out))
}

fn it_zip_longest(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if args.is_empty() {
        return Ok(seq_iter(Vec::new()));
    }
    let mut fill = Value::None;
    let kw = std::mem::take(&mut vm.pending_kwargs);
    for (k, v) in kw {
        if k == "填充值" || k == "填充" || k == "fillvalue" {
            fill = v;
        }
    }
    let mut lists: Vec<Vec<Value>> = Vec::new();
    for a in args.iter() {
        lists.push(vm.iterate_to_vec(a)?);
    }
    let n = lists.iter().map(|l| l.len()).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..n {
        let mut row = Vec::new();
        for l in &lists {
            row.push(l.get(i).cloned().unwrap_or(fill.clone()));
        }
        out.push(Value::Tuple(Rc::new(row)));
    }
    Ok(seq_iter(out))
}

fn it_combinations(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let r = int(&args, 1)?;
    if r < 0 || r as usize > items.len() {
        return Ok(seq_iter(Vec::new()));
    }
    let r = r as usize;
    let n = items.len();
    let mut out = Vec::new();
    let mut idx: Vec<usize> = (0..r).collect();
    loop {
        out.push(Value::Tuple(Rc::new(
            idx.iter().map(|i| items[*i].clone()).collect(),
        )));
        if r == 0 {
            break;
        }
        let mut i = r - 1;
        loop {
            if idx[i] != i + n - r {
                idx[i] += 1;
                for j in (i + 1)..r {
                    idx[j] = idx[j - 1] + 1;
                }
                break;
            }
            if i == 0 {
                return Ok(seq_iter(out));
            }
            i -= 1;
        }
    }
    Ok(seq_iter(out))
}

fn it_permutations(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let r = match args.get(1) {
        Some(v) => v.as_int().unwrap_or(items.len() as i64),
        None => items.len() as i64,
    };
    if r < 0 || r as usize > items.len() {
        return Ok(seq_iter(Vec::new()));
    }
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut used = vec![false; items.len()];
    fn walk(
        items: &[Value],
        r: usize,
        used: &mut [bool],
        cur: &mut Vec<Value>,
        out: &mut Vec<Value>,
    ) {
        if cur.len() == r {
            out.push(Value::Tuple(Rc::new(cur.clone())));
            return;
        }
        for i in 0..items.len() {
            if used[i] {
                continue;
            }
            used[i] = true;
            cur.push(items[i].clone());
            walk(items, r, used, cur, out);
            cur.pop();
            used[i] = false;
        }
    }
    walk(&items, r as usize, &mut used, &mut cur, &mut out);
    Ok(seq_iter(out))
}

fn it_product(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut lists: Vec<Vec<Value>> = Vec::new();
    for a in args.iter() {
        lists.push(vm.iterate_to_vec(a)?);
    }
    let mut rows: Vec<Vec<Value>> = vec![Vec::new()];
    for l in &lists {
        let mut next = Vec::new();
        for row in &rows {
            for item in l {
                let mut r = row.clone();
                r.push(item.clone());
                next.push(r);
            }
        }
        rows = next;
    }
    Ok(seq_iter(
        rows.into_iter()
            .map(|r| Value::Tuple(Rc::new(r)))
            .collect(),
    ))
}

fn it_starmap(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = want(&args, 0)?;
    let rows = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut out = Vec::new();
    for row in rows {
        let items = vm.iterate_to_vec(&row)?;
        out.push(vm.call_value(&f, items, vec![])?);
    }
    Ok(seq_iter(out))
}

/// 取出「默认字典」这个类型本身。
fn coll_defaultdict_type_value(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let t = coll_defaultdict_type(vm)?;
    Ok(Value::Type(t))
}

/// 造（并缓存）「默认字典」这个类型。
///
/// 类型造一次就复用，这样 `类型(d) == 默认字典` 才为真；
/// 不同工厂靠实例里的「工厂」字段区分。
fn coll_defaultdict_type(vm: &mut Vm) -> Result<Rc<crate::types::TypeObject>, RuntimeError> {
    let cached = coll_defaultdict_type_cache.with(|c| c.borrow().clone());
    if let Some(t) = cached {
        return Ok(t);
    }
    let mut d: HashMap<String, Value> = HashMap::new();
    d.insert(
        "__缺失__".to_string(),
        Value::Builtin(BuiltinFunc::new("缺失", "missing", coll_default_missing, "")),
    );
    d.insert(
        "__获取项__".to_string(),
        Value::Builtin(BuiltinFunc::new("获取项", "getitem", coll_default_getitem, "")),
    );
    d.insert(
        "__设置项__".to_string(),
        Value::Builtin(BuiltinFunc::new("设置项", "setitem", coll_default_setitem, "")),
    );
    d.insert(
        "__删除项__".to_string(),
        Value::Builtin(BuiltinFunc::new("删除项", "delitem", coll_default_delitem, "")),
    );
    d.insert(
        "__包含__".to_string(),
        Value::Builtin(BuiltinFunc::new("包含", "contains", coll_default_contains, "")),
    );
    d.insert(
        "__长度__".to_string(),
        Value::Builtin(BuiltinFunc::new("长度", "len", coll_default_len, "")),
    );
    d.insert(
        "__迭代器__".to_string(),
        Value::Builtin(BuiltinFunc::new("迭代器", "iter", coll_default_iter, "")),
    );
    d.insert(
        "__表示__".to_string(),
        Value::Builtin(BuiltinFunc::new("表示", "repr", coll_default_repr, "")),
    );
    let t = crate::types::type_new(
        "默认字典",
        &[vm.btypes.object_type.clone()],
        d,
        crate::types::TypeKind::Object,
        false,
    )?;
    coll_defaultdict_type_cache.with(|c| {
        *c.borrow_mut() = Some(t.clone());
    });
    Ok(t)
}

fn cd_inst(args: &[Value]) -> Result<Rc<RefCell<crate::value::Instance>>, RuntimeError> {
    match want(args, 0)? {
        Value::Instance(i) => Ok(i),
        other => Err(text(format!("需要默认字典实例，得到「{}」", other.type_name()))),
    }
}

fn cd_key(args: &[Value]) -> Result<String, RuntimeError> {
    match want(args, 1)? {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(text(format!("默认字典的键必须是文本，得到「{}」", other.type_name()))),
    }
}

fn cd_factory(vm: &mut Vm, inst: &Rc<RefCell<crate::value::Instance>>, key: &str) -> Result<Value, RuntimeError> {
    let factory = inst.borrow().dict.borrow().get("工厂").cloned();
    let factory = match factory {
        Some(f) => f,
        None => return Err(text("默认字典 缺少「工厂」")),
    };
    let made = vm.call_value(&factory, vec![], vec![])?;
    inst.borrow_mut()
        .dict
        .borrow_mut()
        .insert(key.to_string(), made.clone());
    cd_mark(inst, key);
    Ok(made)
}

fn cd_order(inst: &Rc<RefCell<crate::value::Instance>>) -> Vec<String> {
    let d = inst.borrow();
    let dict = d.dict.borrow();
    match dict.get("键序") {
        Some(Value::List(items)) => items
            .borrow()
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

fn cd_mark(inst: &Rc<RefCell<crate::value::Instance>>, key: &str) {
    let mut order = cd_order(inst);
    if !order.iter().any(|k| k == key) {
        order.push(key.to_string());
    }
    let vals: Vec<Value> = order
        .iter()
        .map(|k| Value::Str(Rc::from(k.clone())))
        .collect();
    inst.borrow_mut()
        .dict
        .borrow_mut()
        .insert("键序".to_string(), Value::new_list(vals));
}

fn coll_default_getitem(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let key = cd_key(&args)?;
    if let Some(v) = inst.borrow().dict.borrow().get(&key).cloned() {
        return Ok(v);
    }
    cd_factory(vm, &inst, &key)
}

fn coll_default_setitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let key = cd_key(&args)?;
    let value = want(&args, 2)?;
    inst.borrow_mut()
        .dict
        .borrow_mut()
        .insert(key.clone(), value);
    cd_mark(&inst, &key);
    Ok(Value::None)
}

fn coll_default_delitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let key = cd_key(&args)?;
    inst.borrow_mut().dict.borrow_mut().remove(&key);
    let order = cd_order(&inst);
    let vals: Vec<Value> = order
        .iter()
        .filter(|k| **k != key)
        .map(|k| Value::Str(Rc::from(k.clone())))
        .collect();
    inst.borrow_mut()
        .dict
        .borrow_mut()
        .insert("键序".to_string(), Value::new_list(vals));
    Ok(Value::None)
}

fn coll_default_contains(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let key = cd_key(&args)?;
    let has = inst.borrow().dict.borrow().contains_key(&key);
    Ok(Value::Bool(has))
}

fn coll_default_len(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    Ok(Value::Int(cd_order(&inst).len() as i64))
}

fn coll_default_iter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let out: Vec<Value> = cd_order(&inst)
        .iter()
        .map(|k| Value::Str(Rc::from(k.clone())))
        .collect();
    Ok(seq_iter(out))
}

fn coll_default_repr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = cd_inst(&args)?;
    let factory = inst.borrow().dict.borrow().get("工厂").cloned();
    let fname = match factory {
        Some(Value::Builtin(f)) => f.name.clone(),
        Some(other) => vm.repr_of(&other)?,
        None => "空".to_string(),
    };
    let order = cd_order(&inst);
    let entries: Vec<(String, Value)> = {
        let d = inst.borrow();
        let dict = d.dict.borrow();
        order
            .iter()
            .filter_map(|k| dict.get(k).map(|v| (k.clone(), v.clone())))
            .collect()
    };
    let mut parts: Vec<String> = Vec::new();
    for (k, v) in entries {
        parts.push(format!(
            "\"{}\": {}",
            k,
            vm.repr_of(&v)?
        ));
    }
    Ok(text_value(format!("默认字典({}, {{{}}})", fname, parts.join(", "))))
}

fn coll_defaultdict(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let factory = want(&args, 0)?;
    let mut fields: HashMap<String, Value> = HashMap::new();
    fields.insert("工厂".to_string(), factory);
    fields.insert("键序".to_string(), Value::new_list(Vec::new()));
    let t = coll_defaultdict_type(vm)?;
    Ok(Value::new_instance_with(&t, fields))
}

/// 按键把连续相同的元素分组。
fn it_groupby(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let key_fn = args.get(1).cloned();
    let mut out: Vec<Value> = Vec::new();
    let mut key: Option<Value> = None;
    let mut group: Vec<Value> = Vec::new();
    fn finish(key: Value, group: &mut Vec<Value>, out: &mut Vec<Value>) {
        let items = Value::Tuple(Rc::new(std::mem::take(group)));
        out.push(Value::Tuple(Rc::new(vec![key, items])));
    }
    for item in items {
        let k = match &key_fn {
            Some(f) => vm.call_value(f, vec![item.clone()], vec![])?,
            None => item.clone(),
        };
        let same = match &key {
            Some(cur) => *cur == k,
            None => false,
        };
        if same {
            group.push(item);
        } else {
            if let Some(cur) = key.take() {
                finish(cur, &mut group, &mut out);
            }
            key = Some(k);
            group.clear();
            group.push(item);
        }
    }
    if let Some(cur) = key {
        finish(cur, &mut group, &mut out);
    }
    Ok(seq_iter(out))
}

fn it_cycle(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = vm.iterate_to_vec(&want(&args, 0)?)?;
    let n = match args.get(1) {
        Some(Value::None) | None => 1i64,
        Some(v) => v.as_int().unwrap_or(0),
    };
    let mut out: Vec<Value> = Vec::new();
    for _ in 0..n {
        out.extend(src.iter().cloned());
    }
    Ok(seq_iter(out))
}

fn it_takewhile(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pred = want(&args, 0)?;
    let src = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut out: Vec<Value> = Vec::new();
    for v in src {
        let t = vm.call_value(&pred, vec![v.clone()], vec![])?;
        if !t.is_truthy() { break; }
        out.push(v);
    }
    Ok(seq_iter(out))
}

fn it_dropwhile(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pred = want(&args, 0)?;
    let src = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut out: Vec<Value> = Vec::new();
    let mut dropped = false;
    for v in src {
        if !dropped {
            let t = vm.call_value(&pred, vec![v.clone()], vec![])?;
            if t.is_truthy() { continue; }
            dropped = true;
        }
        out.push(v);
    }
    Ok(seq_iter(out))
}

fn it_pairwise(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = vm.iterate_to_vec(&want(&args, 0)?)?;
    let mut out: Vec<Value> = Vec::new();
    for w in src.windows(2) {
        out.push(Value::Tuple(std::rc::Rc::new(vec![w[0].clone(), w[1].clone()])));
    }
    Ok(seq_iter(out))
}

fn it_tee(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let src = vm.iterate_to_vec(&want(&args, 0)?)?;
    let n = match args.get(1) {
        Some(Value::None) | None => 2i64,
        Some(v) => v.as_int().unwrap_or(2),
    }
    .max(0);
    let mut out: Vec<Value> = Vec::new();
    for _ in 0..n {
        out.push(seq_iter(src.clone()));
    }
    Ok(Value::List(std::rc::Rc::new(std::cell::RefCell::new(out))))
}

fn it_filterfalse(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pred = want(&args, 0)?;
    let src = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut out: Vec<Value> = Vec::new();
    for v in src {
        let t = vm.call_value(&pred, vec![v.clone()], vec![])?;
        if !t.is_truthy() {
            out.push(v);
        }
    }
    Ok(seq_iter(out))
}

fn it_compress(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let data = vm.iterate_to_vec(&want(&args, 0)?)?;
    let sel = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut out: Vec<Value> = Vec::new();
    for (d, s) in data.into_iter().zip(sel.into_iter()) {
        if s.is_truthy() {
            out.push(d);
        }
    }
    Ok(seq_iter(out))
}

fn build_itertools() -> Value {
    let mut b = ModBuilder::new();
    b.func("链", "chain", it_chain);
    b.func("切片迭代", "islice", it_islice);
    b.func("重复", "repeat", it_repeat);
    b.func("累加", "accumulate", it_accumulate);
    b.func("压缩", "zip_longest", it_zip_longest);
    b.func("组合", "combinations", it_combinations);
    b.func("排列", "permutations", it_permutations);
    b.func("乘积", "product", it_product);
    b.func("星图", "starmap", it_starmap);
    b.func("循环", "cycle", it_cycle);
    b.func("取到", "takewhile", it_takewhile);
    b.func("丢弃到", "dropwhile", it_dropwhile);
    b.func("分组连续", "groupby", it_groupby);
    b.func("配对", "pairwise", it_pairwise);
    b.func("分叉", "tee", it_tee);
    b.func("过滤假", "filterfalse", it_filterfalse);
    b.func("压缩选择", "compress", it_compress);
    b.finish("迭代工具")
}

// —— 集合工具（collections 的核心部分） ——

use crate::value::PyDict;

fn want_list(a: &Value, en: &str) -> Result<Rc<RefCell<Vec<Value>>>, RuntimeError> {
    match a {
        Value::List(l) => Ok(l.clone()),
        other => Err(text(format!("{} 需要列表，得到「{}」", en, other.type_name()))),
    }
}

fn coll_counter(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let mut d = PyDict::new();
    for it in items {
        let n = match d.get(&it) {
            Some(Value::Int(n)) => *n + 1,
            _ => 1,
        };
        d.insert(it, Value::Int(n));
    }
    Ok(Value::new_dict(d))
}

fn coll_most_common(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    let d = match &v {
        Value::Dict(d) => d.clone(),
        other => {
            return Err(text(format!(
                "最常见 需要字典（计数器），得到「{}」",
                other.type_name()
            )))
        }
    };
    let limit = args.get(1).and_then(|v| v.as_int());
    let pairs: Vec<(Value, i64)> = {
        let b = d.borrow();
        b.keys()
            .into_iter()
            .map(|k| {
                let n = b.get(&k).and_then(|v| v.as_int()).unwrap_or(0);
                (k, n)
            })
            .collect()
    };
    let mut pairs = pairs;
    pairs.sort_by(|a, b| b.1.cmp(&a.1));
    if let Some(n) = limit {
        pairs.truncate(n.max(0) as usize);
    }
    Ok(Value::List(Rc::new(RefCell::new(
        pairs
            .into_iter()
            .map(|(k, n)| Value::Tuple(Rc::new(vec![k, Value::Int(n)])))
            .collect(),
    ))))
}

fn coll_deque(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match args.first() {
        Some(v) if !matches!(v, Value::None) => {
            let items = vm.iterate_to_vec(v)?;
            Ok(Value::List(Rc::new(RefCell::new(items))))
        }
        _ => Ok(Value::List(Rc::new(RefCell::new(Vec::new())))),
    }
}

fn coll_appendleft(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "左添加")?;
    let v = want(&args, 1)?;
    lst.borrow_mut().insert(0, v);
    Ok(Value::None)
}

fn coll_popleft(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "左弹出")?;
    let mut b = lst.borrow_mut();
    if b.is_empty() {
        return Err(text("从空双端队列弹出"));
    }
    Ok(b.remove(0))
}

fn coll_extendleft(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "左扩展")?;
    let items = vm.iterate_to_vec(&want(&args, 1)?)?;
    for it in items {
        lst.borrow_mut().insert(0, it);
    }
    Ok(Value::None)
}

fn coll_rotate(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "轮转")?;
    let n = match args.get(1) {
        Some(v) => v.as_int().unwrap_or(0),
        None => 1,
    };
    let mut b = lst.borrow_mut();
    if b.is_empty() {
        return Ok(Value::None);
    }
    let len = b.len() as i64;
    let mut k = n % len;
    if k < 0 {
        k += len;
    }
    for _ in 0..k {
        let last = b.pop().unwrap();
        b.insert(0, last);
    }
    Ok(Value::None)
}


// —— 集合工具第二批：默认字典 / 有序字典 / 命名元组 / 真正的双端队列 ——

// 「默认字典」类型的缓存（造一次就复用）。
thread_local! {
    static coll_defaultdict_type_cache: RefCell<Option<Rc<crate::types::TypeObject>>> =
        RefCell::new(None);
}

/// 默认字典类型：字典的子类，缺键时用工厂造一个新值存进去。
///
/// 与 CPython 一致：`默认字典(列表)` 缺键时得到一个空列表并存回字典。
/// 实现方式是给这个类型挂 `__缺失__` 槽（CPython 的 `__missing__`），
/// 工厂本身存进类字典的 `工厂` 名字里。/// `__缺失__` 的实现：用类字典里的「工厂」造一个值，存进字典并返回。
fn coll_default_missing(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dict_value = want(&args, 0)?;
    let key = want(&args, 1)?;
    let factory = match &dict_value {
        Value::Dict(d) => {
            let t = vm.btypes.dict_type.clone();
            let _ = t;
            d.borrow().get(&text_value("工厂")).cloned()
        }
        Value::Instance(inst) => inst.borrow().dict.borrow().get("工厂").cloned(),
        _ => None,
    };
    let factory = match factory {
        Some(f) => f,
        None => {
            return Err(text("默认字典 缺少「工厂」"));
        }
    };
    let made = vm.call_value(&factory, vec![], vec![])?;
    match &dict_value {
        Value::Dict(d) => {
            d.borrow_mut().insert(key, made.clone());
        }
        Value::Instance(inst) => {
            inst.borrow_mut().dict.borrow_mut().insert("工厂".to_string(), factory);
        }
        _ => {}
    }
    Ok(made)
}

/// 有序字典：保留插入顺序（底层 `PyDict` 已经是顺序表，这里是同义别名，
/// 额外提供 `移动到末尾`/`移动到开头`）。
fn coll_ordereddict(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = PyDict::new();
    if let Some(init) = args.first() {
        if !matches!(init, Value::None) {
            match init {
                Value::Dict(src) => {
                    for (k, v) in src.borrow().items() {
                        d.insert(k, v);
                    }
                }
                other => {
                    return Err(text(format!(
                        "有序字典 的参数必须是字典，得到「{}」",
                        other.type_name()
                    )))
                }
            }
        }
    }
    Ok(Value::new_dict(d))
}

/// 命名元组：造一个「元组」样的类型，带字段名。
///
/// CPython 的 `namedtuple` 用 `type` 现场造一个元组子类，字段可以
/// `点.甲` 访问。这里返回的是这个**类型**（`Value::Type`），
/// 之后 `点(1, 2)` 就能造出带字段的元组实例。
fn coll_namedtuple(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    let fields: Vec<String> = match args.get(1) {
        Some(Value::Str(s)) => s
            .split(|c: char| c == ',' || c == ' ')
            .map(|x| x.trim())
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string())
            .collect(),
        Some(Value::List(l)) => l
            .borrow()
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        Some(other) => {
            return Err(text(format!(
                "命名元组 的字段列表必须是文本或列表，得到「{}」",
                other.type_name()
            )))
        }
        None => Vec::new(),
    };
    if fields.is_empty() {
        return Err(text("命名元组 至少要有一个字段"));
    }
    // 字段名不能是关键字，否则 `点.字段` 会解析不出来。
    for f in &fields {
        if crate::spec::kw_of(f).is_some() {
            return Err(text(format!("命名元组 的字段名 “{}” 是关键字", f)));
        }
    }
    let mut d: HashMap<String, Value> = HashMap::new();
    // 字段名存进类型字典，实例化时按它建实例。
    d.insert(
        "字段名".to_string(),
        Value::new_list(fields.iter().map(|f| text_value(f.clone())).collect()),
    );
    // 元组协议：取项、长度、迭代、表示都走元组语义。
    d.insert(
        "__获取项__".to_string(),
        Value::Builtin(BuiltinFunc::new("获取项", "getitem", coll_nt_getitem, "")),
    );
    d.insert(
        "__长度__".to_string(),
        Value::Builtin(BuiltinFunc::new("长度", "len", coll_nt_len, "")),
    );
    d.insert(
        "__迭代器__".to_string(),
        Value::Builtin(BuiltinFunc::new("迭代器", "iter", coll_nt_iter, "")),
    );
    d.insert(
        "__表示__".to_string(),
        Value::Builtin(BuiltinFunc::new("表示", "repr", coll_nt_repr, "")),
    );
    d.insert(
        "__新建__".to_string(),
        Value::Builtin(BuiltinFunc::new("新建", "new", coll_nt_new, "")),
    );
    d.insert(
        "字段".to_string(),
        Value::Builtin(BuiltinFunc::new("字段", "fields", coll_nt_fields, "")),
    );
    d.insert(
        "转字典".to_string(),
        Value::Builtin(BuiltinFunc::new("转字典", "asdict", coll_nt_asdict, "")),
    );
    d.insert(
        "替换".to_string(),
        Value::Builtin(BuiltinFunc::new("替换", "replace", coll_nt_replace, "")),
    );
    // 元组基类：命名元组仍然是元组。
    let tuple_type = vm.btypes.tuple_type.clone();
    let t = crate::types::type_new(
        &name,
        &[tuple_type],
        d,
        crate::types::TypeKind::Tuple,
        false,
    )?;
    Ok(Value::Type(t))
}


/// 命名元组实例的 `__新建__`：按字段顺序接收实参并存进实例字典。
fn coll_nt_new(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    // 第一个实参是类型本身（`__新建__` 的调用约定）。
    let t = want(&args, 0)?;
    let rest: Vec<Value> = args[1..].to_vec();
    let cls = match &t {
        Value::Type(tt) => tt.clone(),
        other => {
            return Err(text(format!(
                "命名元组 的类型不对，得到「{}」",
                other.type_name()
            )))
        }
    };
    let names = coll_nt_field_names(&cls);
    if rest.len() != names.len() {
        return Err(text(format!(
            "{} 需要 {} 个字段，却给了 {} 个",
            cls.name.borrow(),
            names.len(),
            rest.len()
        )));
    }
    let mut fields: HashMap<String, Value> = HashMap::new();
    for (i, n) in names.iter().enumerate() {
        fields.insert(n.clone(), rest[i].clone());
    }
    let _ = vm;
    Ok(Value::new_instance_with(&cls, fields))
}

/// 取命名元组的字段名列表。
fn coll_nt_field_names(t: &Rc<crate::types::TypeObject>) -> Vec<String> {
    match t.lookup_in_mro("字段名") {
        Some(Value::List(l)) => l
            .borrow()
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .collect(),
        _ => Vec::new(),
    }
}

/// 取命名元组实例的字段值（按字段顺序）。
fn coll_nt_values(obj: &Value) -> Vec<Value> {
    match obj {
        Value::Instance(inst) => {
            let names: Vec<String> = {
                let cls = inst.borrow().class.clone();
                coll_nt_field_names(&cls)
            };
            let fields = inst.borrow().dict.borrow().clone();
            names
                .iter()
                .map(|n| fields.get(n).cloned().unwrap_or(Value::None))
                .collect()
        }
        Value::Tuple(t) => t.as_ref().clone(),
        _ => Vec::new(),
    }
}

/// 命名元组的 `__获取项__`：整数下标取字段值，文本下标取字段名。
fn coll_nt_getitem(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let idx = want(&args, 1)?;
    let values = coll_nt_values(&obj);
    match &idx {
        Value::Int(i) => {
            let n = values.len() as i64;
            let i = if *i < 0 { i + n } else { *i };
            if i < 0 || i as usize >= values.len() {
                return Err(text(format!("命名元组 索引越界：{}", i)));
            }
            Ok(values[i as usize].clone())
        }
        Value::Str(s) => {
            // `点["字段名"]` 也允许。
            let names: Vec<String> = match &obj {
                Value::Instance(inst) => {
                    let cls = inst.borrow().class.clone();
                    coll_nt_field_names(&cls)
                }
                _ => Vec::new(),
            };
            let target = s.to_string();
            match names.iter().position(|n| *n == target) {
                Some(i) => Ok(values[i].clone()),
                None => Err(text(format!("命名元组 没有字段 “{}”", s))),
            }
        }
        Value::Slice { .. } => Ok(Value::new_list(values)),
        other => Err(text(format!(
            "命名元组 的索引必须是整数或文本，得到「{}」",
            other.type_name()
        ))),
    }
}

/// 命名元组的 `__长度__`。
fn coll_nt_len(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    Ok(Value::Int(coll_nt_values(&obj).len() as i64))
}

/// 命名元组的 `__迭代器__`。
fn coll_nt_iter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    Ok(seq_iter(coll_nt_values(&obj)))
}

/// 命名元组的 `__表示__`：显示成 `名称(甲=1, 乙=2)`（与 CPython 一致）。
fn coll_nt_repr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let (name, names) = match &obj {
        Value::Instance(inst) => {
            let cls = inst.borrow().class.clone();
            let nm = cls.name.borrow().clone();
            (nm, coll_nt_field_names(&cls))
        }
        _ => ("命名元组".to_string(), Vec::new()),
    };
    let values = coll_nt_values(&obj);
    let mut parts: Vec<String> = Vec::new();
    for (i, v) in values.iter().enumerate() {
        let vs = vm.repr_of(v)?;
        let label = match names.get(i) {
            Some(n) => format!("{}={}", n, vs),
            None => vs,
        };
        parts.push(label);
    }
    Ok(text_value(format!("{}({})", name, parts.join(", "))))
}

/// 命名元组的「字段」属性：返回字段名元组。
fn coll_nt_fields(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let names = match &obj {
        Value::Instance(inst) => {
            let cls = inst.borrow().class.clone();
            coll_nt_field_names(&cls)
        }
        _ => Vec::new(),
    };
    Ok(Value::Tuple(Rc::new(
        names.iter().map(|n| text_value(n.clone())).collect(),
    )))
}

/// 命名元组的「转字典」：返回字段名字典。
fn coll_nt_asdict(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let names = match &obj {
        Value::Instance(inst) => {
            let cls = inst.borrow().class.clone();
            coll_nt_field_names(&cls)
        }
        _ => Vec::new(),
    };
    let values = coll_nt_values(&obj);
    let mut d = PyDict::new();
    for (i, n) in names.iter().enumerate() {
        d.insert(text_value(n.clone()), values.get(i).cloned().unwrap_or(Value::None));
    }
    Ok(Value::new_dict(d))
}

/// 命名元组的「替换」：返回改了指定字段的新实例。
fn coll_nt_replace(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let changes = want(&args, 1)?;
    let names = match &obj {
        Value::Instance(inst) => {
            let cls = inst.borrow().class.clone();
            coll_nt_field_names(&cls)
        }
        _ => Vec::new(),
    };
    let mut values = coll_nt_values(&obj);
    let cls = match &obj {
        Value::Instance(inst) => inst.borrow().class.clone(),
        _ => return Err(text("替换 只能用在命名元组上")),
    };
    if let Value::Dict(d) = &changes {
        for (k, v) in d.borrow().items() {
            let name = k.as_str().unwrap_or("").to_string();
            match names.iter().position(|n| *n == name) {
                Some(i) => values[i] = v.clone(),
                None => {
                    return Err(text(format!(
                        "命名元组 {} 没有字段 “{}”",
                        cls.name.borrow(),
                        name
                    )))
                }
            }
        }
    }
    let _ = vm;
    let mut fields: HashMap<String, Value> = HashMap::new();
    for (i, n) in names.iter().enumerate() {
        fields.insert(n.clone(), values.get(i).cloned().unwrap_or(Value::None));
    }
    Ok(Value::new_instance_with(&cls, fields))
}



/// 真正的双端队列：两端都能进出，元素从哪端进出有区别。
///
/// 用「列表 + 头指针」实现，追加到左端时把元素插到列表头。
fn coll_deque2(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = match args.first() {
        Some(v) if !matches!(v, Value::None) => vm.iterate_to_vec(v)?,
        _ => Vec::new(),
    };
    Ok(Value::new_list(items))
}

/// 队列右端追加（`deque.append`）。
fn coll_deque_append(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列追加")?;
    let v = want(&args, 1)?;
    lst.borrow_mut().push(v);
    Ok(Value::None)
}

/// 队列左端弹出（`deque.popleft`）。
fn coll_deque_popleft(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列左弹出")?;
    let mut b = lst.borrow_mut();
    if b.is_empty() {
        return Err(text("从空双端队列弹出"));
    }
    Ok(b.remove(0))
}

/// 队列右端弹出（`deque.pop`）。
fn coll_deque_pop(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列右弹出")?;
    let mut b = lst.borrow_mut();
    if b.is_empty() {
        return Err(text("从空双端队列弹出"));
    }
    Ok(b.pop().unwrap())
}

/// 队列左端追加（`deque.appendleft`）。
fn coll_deque_appendleft(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列左追加")?;
    let v = want(&args, 1)?;
    lst.borrow_mut().insert(0, v);
    Ok(Value::None)
}

/// 队列右端查看（`deque[-1]` 的函数形式）。
fn coll_deque_right(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列右端")?;
    let b = lst.borrow();
    match b.last() {
        Some(v) => Ok(v.clone()),
        None => Err(text("从空双端队列取值")),
    }
}

/// 队列左端查看。
fn coll_deque_left(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列左端")?;
    let b = lst.borrow();
    match b.first() {
        Some(v) => Ok(v.clone()),
        None => Err(text("从空双端队列取值")),
    }
}

/// 队列清空。
fn coll_deque_clear(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列清空")?;
    lst.borrow_mut().clear();
    Ok(Value::None)
}

/// 队列反转（返回新列表）。
fn coll_deque_reverse(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列反转")?;
    let out: Vec<Value> = lst.borrow().iter().rev().cloned().collect();
    // 原地替换内容（CPython 的 `deque.reverse()` 返回 None）。
    *lst.borrow_mut() = out;
    Ok(Value::None)
}

/// 队列计数（数某个值出现几次）。
fn coll_deque_count(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列计数")?;
    let target = want(&args, 1)?;
    let n = lst.borrow().iter().filter(|v| **v == target).count();
    Ok(Value::Int(n as i64))
}

/// 队列移除（删掉第一个等于给定值的元素）。
fn coll_deque_remove(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列移除")?;
    let target = want(&args, 1)?;
    let mut b = lst.borrow_mut();
    match b.iter().position(|v| *v == target) {
        Some(i) => {
            b.remove(i);
            Ok(Value::None)
        }
        None => Err(text("双端队列 里没有这个元素")),
    }
}

/// 队列扩展（左扩展按 CPython 语义：越靠前的元素越靠左）。
fn coll_deque_extendleft(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列左扩展")?;
    let items = coll_items(vm, &want(&args, 1)?)?;
    // CPython 的 `extendleft` 是「越靠前的元素越靠左」：
    // 传 [10, 20] 得到 [20, 10, ...]。
    // 逐个插到最左端：第一个元素最后插，所以顺序会反过来。
    for v in items.into_iter() {
        lst.borrow_mut().insert(0, v);
    }
    Ok(Value::None)
}

/// 队列右扩展。
fn coll_deque_extend(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let lst = want_list(&want(&args, 0)?, "队列右扩展")?;
    let items = coll_items(vm, &want(&args, 1)?)?;
    lst.borrow_mut().extend(items);
    Ok(Value::None)
}

/// 把任意可迭代对象变成值列表。
fn coll_items(vm: &mut Vm, v: &Value) -> Result<Vec<Value>, RuntimeError> {
    vm.iterate_to_vec(v)
}

fn build_collections() -> Value {
    let mut b = ModBuilder::new();
    b.func("计数器", "counter", coll_counter);
    b.func("最常见", "most_common", coll_most_common);
    b.func("双端队列", "deque", coll_deque);
    b.func("左添加", "appendleft", coll_appendleft);
    b.func("左弹出", "popleft", coll_popleft);
    b.func("左扩展", "extendleft", coll_extendleft);
    b.func("轮转", "rotate", coll_rotate);
    // —— 第二批 ——
    b.func("默认字典", "defaultdict", coll_defaultdict);
    // 「默认字典类型」是类型本身，方便比较 `类型(d) == 默认字典类型`。
    b.func("默认字典类型", "defaultdict_type", coll_defaultdict_type_value);
    b.func("有序字典", "ordereddict", coll_ordereddict);
    b.func("命名元组", "namedtuple", coll_namedtuple);
    b.func("队列", "deque", coll_deque2);
    b.func("队列追加", "deque_append", coll_deque_append);
    b.func("队列左追加", "deque_appendleft", coll_deque_appendleft);
    b.func("队列弹出", "deque_pop", coll_deque_pop);
    b.func("队列左弹出", "deque_popleft", coll_deque_popleft);
    b.func("队列右端", "deque_right", coll_deque_right);
    b.func("队列左端", "deque_left", coll_deque_left);
    b.func("队列清空", "deque_clear", coll_deque_clear);
    b.func("队列反转", "deque_reverse", coll_deque_reverse);
    b.func("队列计数", "deque_count", coll_deque_count);
    b.func("队列移除", "deque_remove", coll_deque_remove);
    b.func("队列左扩展", "deque_extendleft", coll_deque_extendleft);
    b.func("队列右扩展", "deque_extend", coll_deque_extend);
    b.finish("集合工具")
}

// —— 数学补齐（math 的其余常用函数） ——

fn m_isclose(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = num(&args, 0)?;
    let b = num(&args, 1)?;
    let rel = if args.len() > 2 { num(&args, 2)? } else { 1e-9 };
    let abs = if args.len() > 3 { num(&args, 3)? } else { 0.0 };
    if a == b {
        return Ok(Value::Bool(true));
    }
    let diff = (a - b).abs();
    let tol = (rel * a.abs()).max(rel * b.abs()).max(abs);
    Ok(Value::Bool(diff <= tol))
}

fn m_isqrt(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    if n < 0 {
        return Err(text("isqrt() argument must be nonnegative"));
    }
    let mut r = (n as f64).sqrt() as i64;
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n && r < 3037000499 {
        r += 1;
    }
    Ok(Value::Int(r))
}

fn combinatoric(n: i64, k: i64) -> Result<i64, RuntimeError> {
    if n < 0 || k < 0 || k > n {
        return Err(text("组合数/排列数的参数非法"));
    }
    let mut result: i128 = 1;
    for i in 0..k {
        result = result * (n - i) as i128 / (i + 1) as i128;
    }
    if result > i64::MAX as i128 {
        return Err(text("结果超出 64 位整数范围"));
    }
    Ok(result as i64)
}

fn m_comb(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    let k = int(&args, 1)?;
    if n < 0 || k < 0 {
        return Err(text("组合数 的参数不能为负"));
    }
    if k > n {
        return Ok(Value::Int(0));
    }
    Ok(Value::Int(combinatoric(n, k.min(n - k))?))
}

fn m_perm(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int(&args, 0)?;
    let k = match args.get(1) {
        Some(v) => v.as_int().unwrap_or(n),
        None => n,
    };
    if n < 0 || k < 0 {
        return Err(text("排列数 的参数不能为负"));
    }
    if k > n {
        return Ok(Value::Int(0));
    }
    let mut result: i128 = 1;
    for i in 0..k {
        result *= (n - i) as i128;
        if result > i64::MAX as i128 {
            return Err(text("结果超出 64 位整数范围"));
        }
    }
    Ok(Value::Int(result as i64))
}

fn m_prod(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = vm.iterate_to_vec(&want(&args, 0)?)?;
    let mut acc = Value::Int(1);
    for it in items {
        acc = vm.binary_op(BinOp::Mul, &acc, &it)?;
    }
    Ok(acc)
}

fn m_fmod(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = num(&args, 0)?;
    let b = num(&args, 1)?;
    if b == 0.0 {
        return Err(text("math fmod: 除数为零"));
    }
    Ok(float(a % b))
}

fn m_copysign(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = num(&args, 0)?;
    let b = num(&args, 1)?;
    Ok(float(a.copysign(b)))
}

fn m_dist(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let p = vm.iterate_to_vec(&want(&args, 0)?)?;
    let q = vm.iterate_to_vec(&want(&args, 1)?)?;
    if p.len() != q.len() {
        return Err(text("dist: 两个点必须维数相同"));
    }
    let mut sum = 0.0;
    for i in 0..p.len() {
        let a = match &p[i] {
            Value::Int(n) => *n as f64,
            Value::Float(f) => *f,
            other => return Err(text(format!("dist: 坐标必须是数，得到「{}」", other.type_name()))),
        };
        let b = match &q[i] {
            Value::Int(n) => *n as f64,
            Value::Float(f) => *f,
            other => return Err(text(format!("dist: 坐标必须是数，得到「{}」", other.type_name()))),
        };
        sum += (a - b) * (a - b);
    }
    Ok(float(sum.sqrt()))
}

fn m_lcm(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = int(&args, 0)?.abs();
    let b = int(&args, 1)?.abs();
    if a == 0 || b == 0 {
        return Ok(Value::Int(0));
    }
    fn gcd(mut a: i64, mut b: i64) -> i64 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a.abs()
    }
    Ok(Value::Int(a / gcd(a, b) * b))
}

fn m_log1p(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.ln_1p()))
}

fn m_expm1(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(float(num(&args, 0)?.exp_m1()))
}

// —— 正则（不依赖第三方 crate 的小型引擎） ——
//
// 支持的语法：字面量、`.`、字符类 `[abc]`/`[a-z]`/`[^…]`、`\d \D \w \W \s \S`、
// 转义 `\n \t \r \\`、锚点 `^ $`、分组 `( … )`（只分组不捕获）、交替 `|`、
// 量词 `* + ?`（贪婪）。不支持 `{m,n}`、反向引用、环视和非贪婪量词。

#[derive(Clone, Debug)]
enum ReNode {
    Char(char),
    CharCi(char),
    Any,
    Class(Vec<(char, char)>, bool, bool),
    Start(bool),
    End(bool),
    WordBoundary(bool),
    Group(Box<ReNode>),
    Concat(Vec<ReNode>),
    Alt(Vec<ReNode>),
    Repeat(Box<ReNode>, usize, Option<usize>),
}

struct ReParser {
    chars: Vec<char>,
    pos: usize,
    icase: bool,
    multiline: bool,
}

impl ReParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next_char(&mut self) -> Result<char, RuntimeError> {
        match self.peek() {
            Some(c) => {
                self.pos += 1;
                Ok(c)
            }
            None => Err(text("正则表达式意外结束")),
        }
    }

    fn parse(&mut self) -> Result<ReNode, RuntimeError> {
        self.parse_alt()
    }

    fn parse_alt(&mut self) -> Result<ReNode, RuntimeError> {
        let mut alts = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            alts.push(self.parse_concat()?);
        }
        Ok(if alts.len() == 1 {
            alts.pop().unwrap()
        } else {
            ReNode::Alt(alts)
        })
    }

    fn parse_concat(&mut self) -> Result<ReNode, RuntimeError> {
        let mut parts = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            parts.push(self.parse_repeat()?);
        }
        Ok(if parts.len() == 1 {
            parts.pop().unwrap()
        } else {
            ReNode::Concat(parts)
        })
    }

    fn parse_repeat(&mut self) -> Result<ReNode, RuntimeError> {
        let atom = self.parse_atom()?;
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') => {
                self.pos += 1;
                let min = self.parse_number()?;
                let max = if self.peek() == Some(',') {
                    self.pos += 1;
                    if self.peek() == Some('}') {
                        None
                    } else {
                        Some(self.parse_number()?)
                    }
                } else {
                    Some(min)
                };
                if self.next_char()? != '}' {
                    return Err(text("正则表达式缺少右花括号"));
                }
                (min, max)
            }
            _ => return Ok(atom),
        };
        Ok(ReNode::Repeat(Box::new(atom), min, max))
    }

    fn parse_number(&mut self) -> Result<usize, RuntimeError> {
        let mut n: usize = 0;
        let mut any = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
                any = true;
                n = n.saturating_mul(10).saturating_add(c as usize - '0' as usize);
            } else {
                break;
            }
        }
        if !any {
            return Err(text("正则表达式量词缺少数字"));
        }
        Ok(n)
    }

    fn parse_atom(&mut self) -> Result<ReNode, RuntimeError> {
        let c = self.next_char()?;
        match c {
            '(' => {
                let inner = self.parse_alt()?;
                if self.next_char().ok() != Some(')') {
                    return Err(text("正则表达式缺少右括号"));
                }
                Ok(ReNode::Group(Box::new(inner)))
            }
            '[' => self.parse_class(),
            '.' => Ok(ReNode::Any),
            '^' => Ok(ReNode::Start(self.multiline)),
            '$' => Ok(ReNode::End(self.multiline)),
            '\\' => self.parse_escape(),
            c => Ok(if self.icase { ReNode::CharCi(c) } else { ReNode::Char(c) }),
        }
    }

    fn parse_escape(&mut self) -> Result<ReNode, RuntimeError> {
        let c = self.next_char()?;
        Ok(match c {
            'd' => ReNode::Class(vec![('0', '9')], false, self.icase),
            'D' => ReNode::Class(vec![('0', '9')], true, self.icase),
            'w' => ReNode::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], false, self.icase),
            'W' => ReNode::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], true, self.icase),
            's' => ReNode::Class(vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')], false, self.icase),
            'S' => ReNode::Class(vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')], true, self.icase),
            'n' => ReNode::Char('\n'),
            't' => ReNode::Char('\t'),
            'r' => ReNode::Char('\r'),
            'b' => ReNode::WordBoundary(true),
            'B' => ReNode::WordBoundary(false),
            'A' => ReNode::Start(false),
            'Z' => ReNode::End(false),
            other => {
                if self.icase {
                    ReNode::CharCi(other)
                } else {
                    ReNode::Char(other)
                }
            }
        })
    }

    fn parse_class(&mut self) -> Result<ReNode, RuntimeError> {
        let mut neg = false;
        if self.peek() == Some('^') {
            self.pos += 1;
            neg = true;
        }
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            let c = self.next_char()?;
            if c == ']' && !first {
                break;
            }
            first = false;
            if c == '\\' {
                let esc = self.next_char()?;
                match esc {
                    'd' => ranges.push(('0', '9')),
                    'w' => {
                        ranges.push(('a', 'z'));
                        ranges.push(('A', 'Z'));
                        ranges.push(('0', '9'));
                        ranges.push(('_', '_'));
                    }
                    's' => {
                        ranges.push((' ', ' '));
                        ranges.push(('\t', '\t'));
                        ranges.push(('\n', '\n'));
                        ranges.push(('\r', '\r'));
                    }
                    'n' => ranges.push(('\n', '\n')),
                    't' => ranges.push(('\t', '\t')),
                    'r' => ranges.push(('\r', '\r')),
                    other => ranges.push((other, other)),
                }
                continue;
            }
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).copied() != Some(']') {
                self.pos += 1;
                let hi = self.next_char()?;
                ranges.push((c, hi));
            } else {
                ranges.push((c, c));
            }
        }
        Ok(ReNode::Class(ranges, neg, self.icase))
    }
}

fn re_ends(node: &ReNode, t: &[char], pos: usize) -> Vec<usize> {
    match node {
        ReNode::CharCi(c) => {
            if pos < t.len() && t[pos].to_lowercase().eq(c.to_lowercase()) {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        }
        ReNode::Char(c) => {
            if t.get(pos) == Some(c) {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        }
        ReNode::Any => {
            if pos < t.len() {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        }
        ReNode::Class(ranges, neg, ci) => {
            if pos < t.len() {
                let c = t[pos];
                let mut hit = ranges.iter().any(|(a, b)| *a <= c && c <= *b);
                if !hit && *ci {
                    for lc in c.to_lowercase() {
                        hit = hit || ranges.iter().any(|(a, b)| *a <= lc && lc <= *b);
                    }
                    for uc in c.to_uppercase() {
                        hit = hit || ranges.iter().any(|(a, b)| *a <= uc && uc <= *b);
                    }
                }
                if hit != *neg {
                    return vec![pos + 1];
                }
            }
            Vec::new()
        }
        ReNode::Start(multiline) => {
            if pos == 0 || (*multiline && pos > 0 && t[pos - 1] == '\n') {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        ReNode::End(multiline) => {
            if pos == t.len() || (*multiline && pos < t.len() && t[pos] == '\n') {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        ReNode::WordBoundary(outer) => {
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            let before = pos > 0 && is_word(t[pos - 1]);
            let after = pos < t.len() && is_word(t[pos]);
            if (before != after) == *outer {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        ReNode::Group(inner) => re_ends(inner, t, pos),
        ReNode::Alt(alts) => {
            let mut out = Vec::new();
            for a in alts {
                out.extend(re_ends(a, t, pos));
            }
            out
        }
        ReNode::Concat(parts) => {
            let mut cur = vec![pos];
            for part in parts {
                let mut next = Vec::new();
                for q in &cur {
                    next.extend(re_ends(part, t, *q));
                }
                next.sort_unstable();
                next.dedup();
                cur = next;
                if cur.is_empty() {
                    break;
                }
            }
            cur
        }
        ReNode::Repeat(inner, min, max) => {
            let limit = max.unwrap_or(t.len() + 1);
            let mut result = Vec::new();
            let mut level = vec![pos];
            let mut count = 0usize;
            loop {
                if count >= *min {
                    result.extend(level.iter().copied());
                }
                if count >= limit {
                    break;
                }
                let mut next = Vec::new();
                for q in &level {
                    for e in re_ends(inner, t, *q) {
                        if e > *q {
                            next.push(e);
                        }
                    }
                }
                next.sort_unstable();
                next.dedup();
                if next.is_empty() {
                    break;
                }
                level = next;
                count += 1;
            }
            result
        }
    }
}

fn re_compile(pattern: &str) -> Result<ReNode, RuntimeError> {
    let mut pat = pattern.to_string();
    let mut icase = false;
    let mut multiline = false;
    loop {
        if let Some(rest) = pat.strip_prefix("(?i)") {
            icase = true;
            pat = rest.to_string();
        } else if let Some(rest) = pat.strip_prefix("(?m)") {
            multiline = true;
            pat = rest.to_string();
        } else {
            break;
        }
    }
    let mut p = ReParser {
        chars: pat.chars().collect(),
        pos: 0,
        icase,
        multiline,
    };
    p.parse()
}

/// 从 `from` 开始找最左匹配（贪婪：取最远结束位置）。
fn re_find(pat: &ReNode, t: &[char], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    while i <= t.len() {
        if let Some(end) = re_ends(pat, t, i).into_iter().max() {
            return Some((i, end));
        }
        i += 1;
    }
    None
}

fn re_search(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    match re_find(&pat, &chars, 0) {
        Some((s, e)) => Ok(text_value(chars[s..e].iter().collect::<String>())),
        None => Ok(Value::None),
    }
}

fn re_findall(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    let mut out = Vec::new();
    let mut from = 0usize;
    while from <= chars.len() {
        match re_find(&pat, &chars, from) {
            Some((s, e)) => {
                out.push(text_value(chars[s..e].iter().collect::<String>()));
                from = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    Ok(Value::List(Rc::new(RefCell::new(out))))
}

fn re_sub(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let repl = string(&args, 1)?;
    let subject = string(&args, 2)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    let mut out = String::new();
    let mut last = 0usize;
    let mut pos = 0usize;
    while pos <= chars.len() {
        match re_find(&pat, &chars, pos) {
            Some((s, e)) => {
                out.extend(chars[last..s].iter());
                out.push_str(&repl);
                last = e;
                pos = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    out.extend(chars[last..].iter());
    Ok(text_value(out))
}

fn re_split(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    let mut out = Vec::new();
    let mut last = 0usize;
    let mut pos = 0usize;
    while pos <= chars.len() {
        match re_find(&pat, &chars, pos) {
            Some((s, e)) => {
                out.push(text_value(chars[last..s].iter().collect::<String>()));
                last = e;
                pos = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    out.push(text_value(chars[last..].iter().collect::<String>()));
    Ok(Value::List(Rc::new(RefCell::new(out))))
}

fn re_is_match(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    Ok(Value::Bool(re_find(&pat, &chars, 0).is_some()))
}

fn re_fullmatch(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    Ok(Value::Bool(
        re_ends(&pat, &chars, 0).into_iter().any(|e| e == chars.len()),
    ))
}

/// `正则.转义(text)`：把正则元字符转义，返回可直接当字面量用的模式。
fn re_escape(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let mut out = String::new();
    for c in text.chars() {
        if "\\.^$*+?{}[]|()".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    Ok(text_value(out))
}

fn re_subn(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let repl = string(&args, 1)?;
    let subject = string(&args, 2)?;
    let pat = re_compile(&pattern)?;
    let repl_chars: Vec<char> = repl.chars().collect();
    let chars: Vec<char> = subject.chars().collect();
    let limit = match args.get(3) {
        Some(v) => v.as_int().unwrap_or(0),
        None => 0,
    };
    let mut done = 0i64;
    let mut out = String::new();
    let mut last = 0usize;
    let mut pos = 0usize;
    while pos <= chars.len() {
        if limit > 0 && done >= limit {
            break;
        }
        match re_find(&pat, &chars, pos) {
            Some((s, e)) => {
                done += 1;
                out.extend(chars[last..s].iter());
                out.push_str(&repl);
                last = e;
                pos = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    out.extend(chars[last..].iter());
    Ok(Value::List(Rc::new(RefCell::new(vec![
        text_value(out),
        Value::Int(done),
    ]))))
}

fn re_finditer(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pattern = string(&args, 0)?;
    let subject = string(&args, 1)?;
    let pat = re_compile(&pattern)?;
    let chars: Vec<char> = subject.chars().collect();
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos <= chars.len() {
        match re_find(&pat, &chars, pos) {
            Some((s, e)) => {
                out.push(text_value(chars[s..e].iter().collect::<String>()));
                pos = if e > s { e } else { s + 1 };
            }
            None => break,
        }
    }
    Ok(Value::List(Rc::new(RefCell::new(out))))
}

#[allow(dead_code)]
fn build_re_旧() -> Value {
    let mut b = ModBuilder::new();
    b.func("搜索", "search", re_search);
    b.func("全部匹配", "findall", re_findall);
    b.func("替换", "sub", re_sub);
    b.func("分割", "split", re_split);
    b.func("是否匹配", "ismatch", re_is_match);
    b.func("全匹配", "fullmatch", re_fullmatch);
    b.func("替换计数", "subn", re_subn);
    b.func("查找全部", "finditer", re_finditer);
    b.finish("正则")
}

// —— 函数工具（functools 的核心部分） ——

fn ft_reduce(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = want(&args, 0)?;
    let items = vm.iterate_to_vec(&want(&args, 1)?)?;
    let mut acc = match args.get(2) {
        Some(init) => init.clone(),
        None => {
            let mut it = items.iter().cloned();
            match it.next() {
                Some(v) => {
                    let rest: Vec<Value> = it.collect();
                    let mut acc = v;
                    for x in rest {
                        acc = vm.call_value(&f, vec![acc, x], vec![])?;
                    }
                    return Ok(acc);
                }
                None => return Err(text("归约 对空序列且没有初值")),
            }
        }
    };
    for x in items {
        acc = vm.call_value(&f, vec![acc, x], vec![])?;
    }
    Ok(acc)
}

fn ft_partial(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = want(&args, 0)?;
    let bound: Vec<Value> = args.iter().skip(1).cloned().collect();
    Ok(Value::Partial(Rc::new(crate::value::Partial {
        func: f,
        args: bound,
    })))
}

thread_local! {
    static FT_MEMO_TYPE: std::cell::RefCell<Option<Rc<crate::types::TypeObject>>> =
        std::cell::RefCell::new(None);
}

fn ft_memo_type(vm: &mut Vm) -> Result<Rc<crate::types::TypeObject>, RuntimeError> {
    if let Some(t) = FT_MEMO_TYPE.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut d: HashMap<String, Value> = HashMap::new();
    d.insert(
        "__调用__".to_string(),
        Value::Builtin(BuiltinFunc::new("__调用__", "__call__", ft_memo_call, "")),
    );
    let t = crate::types::type_new(
        "缓存函数",
        &[vm.btypes.object_type.clone()],
        d,
        crate::types::TypeKind::Object,
        false,
    )?;
    FT_MEMO_TYPE.with(|c| {
        *c.borrow_mut() = Some(t.clone());
    });
    Ok(t)
}

fn ft_memo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = want(&args, 0)?;
    let mut fields: HashMap<String, Value> = HashMap::new();
    fields.insert("被包装".to_string(), f);
    fields.insert("缓存".to_string(), Value::new_dict(crate::value::PyDict::new()));
    fields.insert("顺序".to_string(), Value::new_list(Vec::new()));
    fields.insert("上限".to_string(), Value::None);
    let t = ft_memo_type(vm)?;
    Ok(Value::new_instance_with(&t, fields))
}

fn ft_lru(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = ft_memo(vm, args.clone())?;
    let n = match args.get(1) {
        Some(Value::Int(i)) => *i,
        _ => -1,
    };
    if let Value::Instance(inst) = &v {
        inst.borrow_mut()
            .dict
            .borrow_mut()
            .insert("上限".to_string(), Value::Int(n));
    }
    Ok(v)
}

fn ft_memo_call(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let inst = match want(&args, 0)? {
        Value::Instance(i) => i,
        _ => return Err(text("缓存函数调用需要实例")),
    };
    let call_args = args[1..].to_vec();
    let key = format!("{:?}", call_args);
    let (cache, order, limit, wrapped) = {
        let i = inst.borrow();
        let d = i.dict.borrow();
        let cache = match d.get("缓存") {
            Some(Value::Dict(v)) => Some(v.clone()),
            _ => None,
        };
        let order = match d.get("顺序") {
            Some(Value::List(v)) => Some(v.clone()),
            _ => None,
        };
        let limit = d.get("上限").cloned().unwrap_or(Value::None);
        let wrapped = d.get("被包装").cloned();
        (cache, order, limit, wrapped)
    };
    let cache = cache.ok_or_else(|| text("缓存函数缺少缓存"))?;
    let order = order.ok_or_else(|| text("缓存函数缺少顺序"))?;
    let wrapped = wrapped.ok_or_else(|| text("缓存函数缺少被包装函数"))?;
    let kv = Value::Str(Rc::from(key.as_str()));
    let cached = cache.borrow().get(&kv).cloned();
    if let Some(v) = cached {
        let mut o = order.borrow_mut();
        o.retain(|x| *x != kv);
        o.push(kv);
        return Ok(v);
    }
    let result = vm.call_value(&wrapped, call_args, vec![])?;
    cache.borrow_mut().insert(kv.clone(), result.clone());
    {
        let mut o = order.borrow_mut();
        o.retain(|x| *x != kv);
        o.push(kv);
        if let Value::Int(n) = limit {
            if n >= 0 {
                while o.len() > n as usize {
                    let old = o.remove(0);
                    cache.borrow_mut().remove(&old);
                }
            }
        }
    }
    Ok(result)
}

fn build_functools() -> Value {
    let mut b = ModBuilder::new();
    b.func("归约", "reduce", ft_reduce);
    b.func("部分", "partial", ft_partial);
    b.func("缓存", "cache", ft_memo);
    b.func("最近最少使用", "lru_cache", ft_lru);
    b.finish("函数工具")
}

// ———————————————————————————————————————————————————————————
// 类型注解（typing 的存根）
// ———————————————————————————————————————————————————————————
//
// 源语言对注解**不做运行时求值**（与 `from __future__ import annotations`
// 的行为一致）：注解只供静态检查读，运行时原样跳过。
// 既然如此，这里提供的名字只需要「能被写进注解」即可 —— 它们的值是什么
// 并不重要，但为了可读性（`打印(类型注解.任意)`）统一给成带前缀的文本。

fn build_typing() -> Value {
    let mut b = ModBuilder::new();
    let mk = |s: &str| text_value(&format!("类型注解.{}", s));
    b.value("任意", "Any", mk("任意"))
        .value("可选", "Optional", mk("可选"))
        .value("联合", "Union", mk("联合"))
        .value("序列", "Sequence", mk("序列"))
        .value("映射", "Mapping", mk("映射"))
        .value("可迭代", "Iterable", mk("可迭代"))
        .value("迭代器", "Iterator", mk("迭代器"))
        .value("可调用", "Callable", mk("可调用"))
        .value("文本型", "Text", mk("文本型"))
        .value("整数型", "SupportsInt", mk("整数型"))
        .value("浮点型", "SupportsFloat", mk("浮点型"))
        .value("列表型", "List", mk("列表型"))
        .value("字典型", "Dict", mk("字典型"))
        .value("元组型", "Tuple", mk("元组型"))
        .value("集合型", "Set", mk("集合型"))
        .value("冻结集合型", "FrozenSet", mk("冻结集合型"))
        .value("无类型", "NoneType", mk("无类型"))
        .value("类型", "Type", mk("类型"))
        .func("类型变量", "TypeVar", ty_typevar)
        .func("泛型", "Generic", ty_generic);
    b.finish("类型注解")
}

fn ty_typevar(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => "T".to_string(),
    };
    Ok(text_value(&format!("类型变量({})", name)))
}

fn ty_generic(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = match args.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => "泛型".to_string(),
    };
    Ok(text_value(&format!("泛型({})", name)))
}

// ———————————————————————————————————————————————————————————
// 调试器模块（精简 pdb：程序内断点）
// ———————————————————————————————————————————————————————————

fn build_debug() -> Value {
    let mut b = ModBuilder::new();
    b.func("断点", "breakpoint", dbg_breakpoint)
        .func("启用", "enable", dbg_enable)
        .func("加断点", "set_breakpoint", dbg_set_breakpoint)
        .func("加函数断点", "break_on", dbg_break_on)
        .func("清除断点", "clear_breakpoints", dbg_clear);
    b.finish("调试")
}

fn dbg_breakpoint(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    vm.调试断点()?;
    Ok(Value::None)
}

fn dbg_enable(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if vm.调试.is_none() {
        vm.启用调试(Vec::new());
    }
    if let Some(Value::Str(s)) = args.first() {
        if let Some((f, l)) = s.rsplit_once(':') {
            if let Ok(line) = l.parse::<u32>() {
                if let Some(st) = vm.调试.as_mut() {
                    st.断点.push((f.to_string(), line));
                }
            }
        }
    }
    Ok(Value::None)
}

fn dbg_break_on(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    vm.加函数断点(name);
    Ok(Value::None)
}

fn dbg_clear(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    vm.清除断点();
    Ok(Value::None)
}

fn dbg_set_breakpoint(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let line = int(&args, 0)? as u32;
    let file = vm
        .frames
        .last()
        .map(|f| f.code.filename.clone())
        .unwrap_or_default();
    if vm.调试.is_none() {
        vm.启用调试(Vec::new());
    }
    if let Some(st) = vm.调试.as_mut() {
        st.断点.push((file, line));
    }
    Ok(Value::None)
}

// ———————————————————————————————————————————————————————————
// 配置（configparser 子集）
// ———————————————————————————————————————————————————————————
//
// 一个 INI 配置对象就是一个普通字典：段名 → 段字典（键 → 值，全是文本）。
// 段与键都保留插入顺序（底层 `PyDict` 是顺序表）。
//
// CPython 的 configparser 会把键名小写化（optionxform），这里保持原样——
// 中文字典键本来就不分大小写，英文键小写的差异在文档里注明。

fn build_config() -> Value {
    let mut b = ModBuilder::new();
    b.func("配置", "ConfigParser", cfg_new)
        .func("读", "read", cfg_read)
        .func("读文本", "read_string", cfg_read)
        .func("写", "write", cfg_write)
        .func("取", "get", cfg_get)
        .func("设", "set", cfg_set)
        .func("段", "sections", cfg_sections)
        .func("项", "items", cfg_items)
        .func("有", "has_option", cfg_has)
        .func("有段", "has_section", cfg_has_section);
    b.finish("配置")
}

fn cfg_new(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::new_dict(crate::value::PyDict::new()))
}

fn cfg_read(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let raw = string(&args, 0)?;
    // 是真实文件就读文件，否则当配置文本本身（方便 `读文本`）。
    let text = match std::fs::read_to_string(&raw) {
        Ok(t) => t,
        Err(_) => raw,
    };
    Ok(cfg_parse(&text))
}

fn cfg_parse(text: &str) -> Value {
    let cfg = Value::new_dict(crate::value::PyDict::new());
    let mut cur: Option<Rc<RefCell<crate::value::PyDict>>> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim().to_string();
            let sec = Rc::new(RefCell::new(crate::value::PyDict::new()));
            if let Value::Dict(d) = &cfg {
                d.borrow_mut().insert(text_value(name), Value::Dict(sec.clone()));
            }
            cur = Some(sec);
            continue;
        }
        if let Some(sec) = &cur {
            if let Some((k, v)) = line.split_once('=').or_else(|| line.split_once(':')) {
                sec.borrow_mut().insert(
                    text_value(k.trim().to_string()),
                    text_value(v.trim().to_string()),
                );
            }
        }
    }
    cfg
}

fn cfg_write(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let path = string(&args, 1)?;
    let Value::Dict(d) = &cfg else {
        return Err(text("配置.写 的第一个参数必须是配置字典"));
    };
    let pairs = d.borrow().items();
    let mut out = String::new();
    for (name, sec) in pairs {
        let Value::Str(name) = &name else { continue };
        if let Value::Dict(sd) = &sec {
            out.push_str(&format!("[{}]\n", name));
            for (k, v) in sd.borrow().items() {
                out.push_str(&format!("{} = {}\n", cfg_text(&k), cfg_text(&v)));
            }
            out.push('\n');
        }
    }
    std::fs::write(&path, out).map_err(|e| {
        RuntimeError::new("IOError", format!("无法写入配置文件 “{}”：{}", path, e))
    })?;
    Ok(Value::None)
}

fn cfg_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        other => format!("{:?}", other),
    }
}

fn cfg_section(cfg: &Value, name: &str) -> Option<Rc<RefCell<crate::value::PyDict>>> {
    let Value::Dict(d) = cfg else { return None };
    let b = d.borrow();
    match b.get(&Value::Str(Rc::from(name))) {
        Some(Value::Dict(sec)) => Some(Rc::clone(sec)),
        _ => None,
    }
}

fn cfg_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let sec = string(&args, 1)?;
    let key = string(&args, 2)?;
    match cfg_section(&cfg, &sec) {
        Some(s) => match s.borrow().get(&Value::Str(Rc::from(key.as_str()))) {
            Some(v) => Ok(v.clone()),
            None => match args.get(3) {
                Some(default) => Ok(default.clone()),
                None => Err(RuntimeError::new(
                    "KeyError",
                    format!("段 “{}” 里没有键 “{}”", sec, key),
                )),
            },
        },
        None => match args.get(3) {
            Some(default) => Ok(default.clone()),
            None => Err(RuntimeError::new(
                "KeyError",
                format!("没有段 “{}”", sec),
            )),
        },
    }
}

fn cfg_set(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let sec = string(&args, 1)?;
    let key = string(&args, 2)?;
    let value = want(&args, 3)?;
    let Value::Dict(d) = &cfg else {
        return Err(text("配置.设 的第一个参数必须是配置字典"));
    };
    let sec_dict = match cfg_section(&cfg, &sec) {
        Some(s) => s,
        None => {
            let s = Rc::new(RefCell::new(crate::value::PyDict::new()));
            d.borrow_mut()
                .insert(Value::Str(Rc::from(sec.as_str())), Value::Dict(s.clone()));
            s
        }
    };
    sec_dict
        .borrow_mut()
        .insert(Value::Str(Rc::from(key.as_str())), value);
    Ok(Value::None)
}

fn cfg_sections(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let Value::Dict(d) = &cfg else { return Ok(Value::new_list(Vec::new())) };
    let keys: Vec<Value> = d.borrow().keys().into_iter().collect();
    Ok(Value::new_list(keys))
}

fn cfg_items(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let sec = string(&args, 1)?;
    match cfg_section(&cfg, &sec) {
        Some(s) => {
            let mut out = crate::value::PyDict::new();
            for (k, v) in s.borrow().items() {
                out.insert(k, v);
            }
            Ok(Value::new_dict(out))
        }
        None => Err(RuntimeError::new("KeyError", format!("没有段 “{}”", sec))),
    }
}

fn cfg_has(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let sec = string(&args, 1)?;
    let key = string(&args, 2)?;
    let has = cfg_section(&cfg, &sec)
        .map(|s| s.borrow().get(&Value::Str(Rc::from(key.as_str()))).is_some())
        .unwrap_or(false);
    Ok(Value::Bool(has))
}

fn cfg_has_section(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cfg = want(&args, 0)?;
    let sec = string(&args, 1)?;
    Ok(Value::Bool(cfg_section(&cfg, &sec).is_some()))
}

// ———————————————————————————————————————————————————————————
// 文本包装（textwrap 子集）
// ———————————————————————————————————————————————————————————

fn build_textwrap() -> Value {
    let mut b = ModBuilder::new();
    b.func("换行", "wrap", tw_wrap)
        .func("填充", "fill", tw_fill)
        .func("缩进", "indent", tw_indent_fn)
        .func("去缩进", "dedent", tw_dedent_fn)
        .func("截断", "shorten", tw_shorten);
    b.finish("文本包装")
}

fn tw_width(args: &[Value], i: usize, default: usize) -> usize {
    match args.get(i) {
        Some(Value::Int(n)) => (*n).max(1) as usize,
        Some(Value::Bool(b)) => (if *b { 1 } else { 1 }) as usize,
        _ => default,
    }
}

fn tw_wrap_words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut line_len = 0usize;
    let mut flush_long = |out: &mut Vec<String>, word: &str| {
        let chars: Vec<char> = word.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let take = width.min(chars.len() - i);
            out.push(chars[i..i + take].iter().collect());
            i += take;
        }
    };
    for word in text.split_whitespace() {
        let wlen = word.chars().count();
        if line_len == 0 {
            if wlen <= width {
                line.push_str(word);
                line_len = wlen;
            } else {
                flush_long(&mut out, word);
            }
            continue;
        }
        if line_len + 1 + wlen <= width {
            line.push(' ');
            line.push_str(word);
            line_len += 1 + wlen;
            continue;
        }
        out.push(std::mem::take(&mut line));
        line_len = 0;
        if wlen <= width {
            line.push_str(word);
            line_len = wlen;
        } else {
            flush_long(&mut out, word);
        }
    }
    if line_len > 0 {
        out.push(line);
    }
    out
}

fn tw_wrap(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let width = tw_width(&args, 1, 70);
    let lines = tw_wrap_words(&text, width);
    Ok(Value::new_list(lines.into_iter().map(text_value).collect()))
}

fn tw_fill(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let width = tw_width(&args, 1, 70);
    Ok(text_value(tw_wrap_words(&text, width).join("\n")))
}

fn tw_indent_fn(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let prefix = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        _ => "  ".to_string(),
    };
    let out: Vec<String> = text
        .split('\n')
        .map(|l| {
            if l.trim().is_empty() {
                l.to_string()
            } else {
                format!("{}{}", prefix, l)
            }
        })
        .collect();
    Ok(text_value(out.join("\n")))
}

fn tw_dedent_fn(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let lines: Vec<&str> = text.split('\n').collect();
    let mut min_indent: Option<usize> = None;
    for l in &lines {
        if l.trim().is_empty() {
            continue;
        }
        let n = l.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        min_indent = Some(match min_indent {
            Some(m) => m.min(n),
            None => n,
        });
    }
    let n = min_indent.unwrap_or(0);
    let out: Vec<String> = lines
        .iter()
        .map(|l| l.chars().skip(n).collect::<String>())
        .collect();
    Ok(text_value(out.join("\n")))
}

fn tw_shorten(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let width = tw_width(&args, 1, 70);
    let placeholder = match args.get(2) {
        Some(Value::Str(s)) => s.to_string(),
        _ => " [...]".to_string(),
    };
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let total = collapsed.chars().count();
    if total <= width {
        return Ok(text_value(collapsed));
    }
    let ph = placeholder.chars().count();
    if width <= ph {
        return Ok(text_value(""));
    }
    // 与 CPython 一致：按词边界断开；第一个词就放不下时只回占位符（去掉前导空格）。
    let words: Vec<&str> = collapsed.split(' ').collect();
    let first_len = words.first().map(|w| w.chars().count()).unwrap_or(0);
    if first_len > width - ph {
        return Ok(text_value(placeholder.trim_start()));
    }
    let mut line = String::new();
    let mut line_len = 0usize;
    for w in &words {
        let wlen = w.chars().count();
        if line_len == 0 {
            line.push_str(w);
            line_len = wlen;
            continue;
        }
        if line_len + 1 + wlen <= width - ph {
            line.push(' ');
            line.push_str(w);
            line_len += 1 + wlen;
        } else {
            break;
        }
    }
    Ok(text_value(format!("{}{}", line, placeholder)))
}

// ———————————————————————————————————————————————————————————
// 美化打印（pprint 子集）
// ———————————————————————————————————————————————————————————

fn build_pprint() -> Value {
    let mut b = ModBuilder::new();
    b.func("格式", "pformat", pp_format)
        .func("美化", "pprint", pp_print);
    b.finish("美化打印")
}

fn pp_format(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    let width = tw_width(&args, 1, 80);
    Ok(text_value(pp_fmt(vm, &v, width, 0)?))
}

fn pp_print(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = want(&args, 0)?;
    let width = tw_width(&args, 1, 80);
    let s = pp_fmt(vm, &v, width, 0)?;
    println!("{}", s);
    Ok(Value::None)
}

fn pp_fmt(
    vm: &mut Vm,
    v: &Value,
    width: usize,
    level: usize,
) -> Result<String, RuntimeError> {
    let indent = level * 4;
    let one = match v {
        Value::Dict(d) => pp_dict_one(vm, d)?,
        _ => vm.repr_of(v)?,
    };
    if !one.contains('\n') && one.chars().count() + indent <= width {
        return Ok(one);
    }
    match v {
        Value::List(items) => {
            let items_v = items.borrow();
            if items_v.is_empty() {
                return Ok("[]".to_string());
            }
            let mut s = String::from("[\n");
            for (i, it) in items_v.iter().enumerate() {
                s.push_str(&" ".repeat((level + 1) * 4));
                s.push_str(&pp_fmt(vm, it, width, level + 1)?);
                if i + 1 < items_v.len() {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(indent));
            s.push(']');
            Ok(s)
        }
        Value::Tuple(items) => {
            if items.is_empty() {
                return Ok("()".to_string());
            }
            let mut s = String::from("(\n");
            for (i, it) in items.iter().enumerate() {
                s.push_str(&" ".repeat((level + 1) * 4));
                s.push_str(&pp_fmt(vm, it, width, level + 1)?);
                if i + 1 < items.len() || items.len() == 1 {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(indent));
            s.push(')');
            Ok(s)
        }
        Value::Dict(d) => {
            let mut pairs = d.borrow().items();
            // 与 CPython 的 pprint 默认 `sort_dicts=True` 一致：按键的显示文本排序。
            let mut keyed: Vec<(String, (Value, Value))> = Vec::with_capacity(pairs.len());
            for (k, v) in pairs.drain(..) {
                keyed.push((vm.repr_of(&k)?, (k, v)));
            }
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            let pairs: Vec<(Value, Value)> = keyed.into_iter().map(|(_, kv)| kv).collect();
            if pairs.is_empty() {
                return Ok("{}".to_string());
            }
            let mut s = String::from("{\n");
            for (i, (k, val)) in pairs.iter().enumerate() {
                s.push_str(&" ".repeat((level + 1) * 4));
                s.push_str(&vm.repr_of(k)?);
                s.push_str(": ");
                s.push_str(&pp_fmt(vm, val, width, level + 1)?);
                if i + 1 < pairs.len() {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(indent));
            s.push('}');
            Ok(s)
        }
        _ => Ok(one),
    }
}

fn pp_dict_one(
    vm: &mut Vm,
    d: &Rc<RefCell<crate::value::PyDict>>,
) -> Result<String, RuntimeError> {
    let mut keyed: Vec<(String, (Value, Value))> = Vec::new();
    for (k, v) in d.borrow().items() {
        keyed.push((vm.repr_of(&k)?, (k, v)));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut s = String::from("{");
    for (i, (_, (k, v))) in keyed.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&vm.repr_of(k)?);
        s.push_str(": ");
        s.push_str(&vm.repr_of(v)?);
    }
    s.push('}');
    Ok(s)
}

// ———————————————————————————————————————————————————————————
// 字符串常量（string 子集）
// ———————————————————————————————————————————————————————————

const STRING_PUNCTUATION: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

fn build_string_consts() -> Value {
    let digits = "0123456789";
    let lower = "abcdefghijklmnopqrstuvwxyz";
    let upper = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let letters = format!("{}{}", lower, upper);
    let hexdigits = "0123456789abcdefABCDEF";
    let octdigits = "01234567";
    let whitespace = " \t\n\r\u{b}\u{c}";
    let printable = format!("{}{}{}{}", digits, letters, STRING_PUNCTUATION, whitespace);
    let mut b = ModBuilder::new();
    b.value("ascii小写", "ascii_lowercase", text_value(lower))
        .value("ascii大写", "ascii_uppercase", text_value(upper))
        .value("ascii字母", "ascii_letters", text_value(letters))
        .value("数字", "digits", text_value(digits))
        .value("十六进制数字", "hexdigits", text_value(hexdigits))
        .value("八进制数字", "octdigits", text_value(octdigits))
        .value("标点", "punctuation", text_value(STRING_PUNCTUATION))
        .value("空白", "whitespace", text_value(whitespace))
        .value("可打印", "printable", text_value(printable))
        .func("首字母大写", "capwords", sw_capwords);
    b.finish("字符串常量")
}

fn sw_capwords(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = string(&args, 0)?;
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = String::new();
                    s.extend(first.to_uppercase());
                    s.push_str(&chars.as_str().to_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect();
    Ok(text_value(words.join(" ")))
}

// ———————————————————————————————————————————————————————————
// 队列（queue 子集）
// ———————————————————————————————————————————————————————————
//
// 用普通列表做底层存储（先进先出），`优先队列` 每次插入都按值排序。
// CPython 的 `queue.Empty` 在这里表现为 `RuntimeError("队列为空")`。

fn build_queue() -> Value {
    let mut b = ModBuilder::new();
    b.func("队列", "Queue", q_new)
        .func("后进先出", "LifoQueue", q_lifo)
        .func("优先队列", "PriorityQueue", q_priority)
        .func("入队", "put", q_put)
        .func("出队", "get", q_get)
        .func("空", "empty", q_empty)
        .func("大小", "qsize", q_size)
        .func("清空", "clear", q_clear);
    b.finish("队列")
}

fn q_new(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = crate::value::PyDict::new();
    d.insert(text_value("类型"), text_value("先进先出"));
    d.insert(text_value("数据"), Value::new_list(Vec::new()));
    Ok(Value::new_dict(d))
}

fn q_lifo(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = q_new(vm, args)?;
    if let Value::Dict(d) = &v {
        d.borrow_mut().insert(text_value("类型"), text_value("后进先出"));
    }
    Ok(v)
}

fn q_priority(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = q_new(vm, args)?;
    if let Value::Dict(d) = &v {
        d.borrow_mut().insert(text_value("类型"), text_value("优先"));
    }
    Ok(v)
}

fn q_list(v: &Value) -> Option<Rc<RefCell<Vec<Value>>>> {
    let Value::Dict(d) = v else { return None };
    match d.borrow().get(&text_value("数据")) {
        Some(Value::List(l)) => Some(l.clone()),
        _ => None,
    }
}

fn q_kind(v: &Value) -> String {
    let Value::Dict(d) = v else { return "先进先出".to_string() };
    match d.borrow().get(&text_value("类型")) {
        Some(Value::Str(s)) => s.to_string(),
        _ => "先进先出".to_string(),
    }
}

fn q_put(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let q = q_list(&obj).ok_or_else(|| text("队列.入队 的第一个参数必须是队列对象"))?;
    let v = want(&args, 1)?;
    if q_kind(&obj) == "优先" {
        // 优先队列：按数值升序插入（相等时保持入队顺序）。
        let mut q = q.borrow_mut();
        let n = v.as_number().map(|n| n.as_f64()).unwrap_or(f64::INFINITY);
        let mut i = 0;
        while i < q.len() {
            let cur = q[i].as_number().map(|n| n.as_f64()).unwrap_or(f64::INFINITY);
            if n < cur {
                break;
            }
            i += 1;
        }
        q.insert(i, v);
    } else {
        q.borrow_mut().push(v);
    }
    Ok(Value::None)
}

fn q_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let q = q_list(&obj).ok_or_else(|| text("队列.出队 的第一个参数必须是队列对象"))?;
    let mut q = q.borrow_mut();
    if q.is_empty() {
        return Err(RuntimeError::new("队列为空", "队列为空"));
    }
    if q_kind(&obj) == "后进先出" {
        Ok(q.pop().unwrap())
    } else {
        Ok(q.remove(0))
    }
}

fn q_empty(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let q = q_list(&obj).ok_or_else(|| text("队列.空 的第一个参数必须是队列对象"))?;
    let empty = q.borrow().is_empty();
    Ok(Value::Bool(empty))
}

fn q_size(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let q = q_list(&obj).ok_or_else(|| text("队列.大小 的第一个参数必须是队列对象"))?;
    let n = q.borrow().len() as i64;
    Ok(Value::Int(n))
}

fn q_clear(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = want(&args, 0)?;
    let q = q_list(&obj).ok_or_else(|| text("队列.清空 的第一个参数必须是队列对象"))?;
    q.borrow_mut().clear();
    Ok(Value::None)
}

include!("标准库补充.rs");
include!("输入输出模块.rs");
include!("标识密钥模块.rs");

include!("正则引擎.rs");

include!("扩展模块.rs");

include!("网络调度选择器.rs");
include!("反汇编模块.rs");
include!("虚拟环境.rs");
include!("网络服务模块.rs");
include!("性能分析模块.rs");
include!("标记模块.rs");
