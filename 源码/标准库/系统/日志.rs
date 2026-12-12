// -- 日志（logging 的常用子集） --------------------------------------------
//
// 对齐 CPython `logging` 的常用面：
// - 级别常量（10/20/30/40/50，数值与 CPython 一致）与级别名互转；
// - 记录器：父子层次、每个记录器自己的级别、自己的处理器与格式器；
// - 处理器：流（写到标准输出）、文件（追加写）、空（什么都不做）；
// - 格式化器：`%(levelname)s` 这类占位符（也认中文占位符）；
// - 模块级快捷函数：`记调试` / `记信息` / …（对应 CPython 的 `logging.debug` 等）。
//
// 用法与「与 CPython 的差别」见 `文档/库/日志.md`。

use super::*;
use crate::类型对象::{新建类型, 类型对象, 类型种类};

// -- 级别 ------------------------------------------------------------------

/// 级别名（中文或 CPython 英文名）转数字；认不出返回 `None`。
pub(crate) fn 级别数(名: &str) -> Option<i64> {
    match 名.trim() {
        "未设置" | "NOTSET" | "notset" => Some(0),
        "调试" | "DEBUG" | "debug" | "Debug" => Some(10),
        "信息" | "INFO" | "info" | "Info" => Some(20),
        "警告" | "WARNING" | "warning" | "Warning" | "WARN" => Some(30),
        "错误" | "ERROR" | "error" | "Error" => Some(40),
        "严重" | "CRITICAL" | "critical" | "Critical" | "FATAL" | "fatal" => Some(50),
        _ => None,
    }
}

thread_local! {
    /// 记录器登记表：名字 → 记录器实例（同名字只造一次，和 CPython 一致）。
    static 记录器表: RefCell<HashMap<String, 值>> = RefCell::new(HashMap::new());
    /// 根记录器。
    static 根记录器处: RefCell<Option<值>> = RefCell::new(None);
    /// `新增级别名` 加过的级别名（级别值 → 名字）。
    static 级别名表: RefCell<HashMap<i64, String>> = RefCell::new(HashMap::new());
    /// 已经写出去的记录行。
    static 记录列表: RefCell<Vec<值>> = RefCell::new(Vec::new());
    /// `禁用` 的阈值：0 表示不禁用。
    static 禁用阈值: RefCell<i64> = RefCell::new(0);
}

/// 级别值转名字（中文）；`新增级别名` 加过的优先。
pub(crate) fn 级别名文本(级: i64) -> String {
    if let Some(名) = 级别名表.with(|表| 表.borrow().get(&级).cloned()) {
        return 名;
    }
    match 级 {
        0 => "未设置".to_string(),
        10 => "调试".to_string(),
        20 => "信息".to_string(),
        30 => "警告".to_string(),
        40 => "错误".to_string(),
        50 => "严重".to_string(),
        _ => "级别".to_string(),
    }
}

/// 默认的输出格式（与 CPython 的 `logging` 一致）。
const 默认格式: &str = "%(levelname)s:%(name)s:%(message)s";

// -- 实例字段的小工具 ------------------------------------------------------

/// 读实例上的一个字段。
fn 取字段(对象: &值, 名: &str) -> 值 {
    crate::内建函数::属性字段(对象, 名)
}

/// 写实例上的一个字段。
fn 设字段(对象: &值, 名: &str, 新值: 值) {
    if let 值::实例(i) = 对象 {
        i.borrow_mut().字典字段.borrow_mut().insert(名.to_string(), 新值);
    }
}

/// 读实例上的文本字段。
fn 取文本字段(对象: &值, 名: &str) -> String {
    match 取字段(对象, 名) {
        值::文本(s) => s.to_string(),
        _ => String::new(),
    }
}

/// 读实例上的整数字段。
fn 取整数字段(对象: &值, 名: &str) -> i64 {
    match 取字段(对象, 名) {
        值::整数(n) => n,
        值::布尔(b) => b as i64,
        值::浮点(f) => f as i64,
        _ => 0,
    }
}

/// 读实例上的布尔字段。
fn 取布尔字段(对象: &值, 名: &str) -> bool {
    match 取字段(对象, 名) {
        值::布尔(b) => b,
        _ => false,
    }
}

// -- 记录器 ----------------------------------------------------------------

thread_local! {
    static 记录器型缓存: RefCell<Option<Rc<类型对象>>> = RefCell::new(None);
    static 处理器型缓存: RefCell<Option<Rc<类型对象>>> = RefCell::new(None);
    static 格式化器型缓存: RefCell<Option<Rc<类型对象>>> = RefCell::new(None);
}

/// 造（并缓存）记录器的类型。
fn 记录器类型(虚拟机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 记录器型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    let 方法: [(&str, &str, crate::值模块::原生函数); 17] = [
        ("设级别", "setLevel", 记录器_设级别),
        ("取级别", "getLevel", 记录器_取级别),
        ("取有效级别", "getEffectiveLevel", 记录器_取有效级别),
        ("设格式", "setFormatter", 记录器_设格式),
        ("取格式", "formatter", 记录器_取格式),
        ("加处理器", "addHandler", 记录器_加处理器),
        ("取处理器", "handlers", 记录器_取处理器),
        ("清处理器", "removeHandlers", 记录器_清处理器),
        ("设传播", "propagate", 记录器_设传播),
        ("取传播", "getPropagate", 记录器_取传播),
        ("记录", "log", 记录器_记录),
        ("调试", "debug", 记录器_调试),
        ("信息", "info", 记录器_信息),
        ("警告", "warning", 记录器_警告),
        ("错误", "error", 记录器_错误),
        ("严重", "critical", 记录器_严重),
        ("异常", "exception", 记录器_异常),
    ];
    for (中文, 英文, 函数) in 方法 {
        d.insert(
            中文.to_string(),
            值::内建(内建函数对象::新建(中文, 英文, 函数, "")),
        );
    }
    let 基准 = 虚拟机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("记录器", &[基准], d, 类型种类::对象, false)?;
    记录器型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// 造一个记录器实例。
fn 新建记录器(虚拟机: &mut 虚拟机, 名字: &str, 级别: i64) -> Result<值, 运行时错误> {
    let t = 记录器类型(虚拟机)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("名称".to_string(), 文本值(名字));
    字段集.insert("级别".to_string(), 值::整数(级别));
    字段集.insert("处理器".to_string(), 值::新建列表(Vec::new()));
    字段集.insert("格式器".to_string(), 值::空);
    字段集.insert("传播".to_string(), 值::布尔(true));
    Ok(值::新建实例带字典(&t, 字段集))
}

/// 根记录器（名字是「根」）。
fn 根记录器(虚拟机: &mut 虚拟机) -> Result<值, 运行时错误> {
    if let Some(根) = 根记录器处.with(|r| r.borrow().clone()) {
        return Ok(根);
    }
    let 根 = 新建记录器(虚拟机, "根", 30)?;
    根记录器处.with(|r| *r.borrow_mut() = Some(根.clone()));
    记录器表.with(|表| 表.borrow_mut().insert("根".to_string(), 根.clone()));
    Ok(根)
}

/// `取记录器(名字)` —— 同名字永远拿到同一个记录器。
pub(crate) fn 日志_取记录器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名字 = if 实参.is_empty() {
        "根".to_string()
    } else {
        字符串(&实参, 0)?
    };
    if 名字 == "根" {
        return 根记录器(虚拟机);
    }
    if let Some(记) = 记录器表.with(|表| 表.borrow().get(&名字).cloned()) {
        return Ok(记);
    }
    let 记 = 新建记录器(虚拟机, &名字, 0)?;
    记录器表.with(|表| 表.borrow_mut().insert(名字, 记.clone()));
    Ok(记)
}

/// `根记录器()` —— 拿到根记录器。
pub(crate) fn 日志_根记录器(虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    根记录器(虚拟机)
}

/// 父记录器：名字里最长的、已经登记过的点号前缀；没有就是根。
fn 父记录器(记录器: &值) -> Option<值> {
    let 名字 = 取文本字段(记录器, "名称");
    if 名字.is_empty() || 名字 == "根" {
        return None;
    }
    let mut 位置 = 名字.rfind('.');
    while let Some(p) = 位置 {
        let 前 = 名字[..p].to_string();
        if let Some(父) = 记录器表.with(|表| 表.borrow().get(&前).cloned()) {
            return Some(父);
        }
        位置 = 前.rfind('.');
    }
    根记录器处.with(|r| r.borrow().clone())
}

/// 记录器真正生效的级别：自己设了就用自己的，否则沿父链往上找。
fn 有效级别(记录器: &值) -> i64 {
    let mut 当前 = Some(记录器.clone());
    let mut 步数 = 0;
    while let Some(记) = 当前 {
        步数 += 1;
        if 步数 > 32 {
            break;
        }
        let 级 = 取整数字段(&记, "级别");
        if 级 > 0 {
            return 级;
        }
        当前 = 父记录器(&记);
    }
    30
}

// -- 处理器与格式化器 ------------------------------------------------------

/// 造（并缓存）处理器的类型。
fn 处理器类型(虚拟机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 处理器型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    let 方法: [(&str, &str, crate::值模块::原生函数); 6] = [
        ("设级别", "setLevel", 处理器_设级别),
        ("取级别", "getLevel", 处理器_取级别),
        ("设格式", "setFormatter", 处理器_设格式),
        ("取格式", "formatter", 处理器_取格式),
        ("处理", "handle", 处理器_处理),
        ("关闭", "close", 处理器_关闭),
    ];
    for (中文, 英文, 函数) in 方法 {
        d.insert(
            中文.to_string(),
            值::内建(内建函数对象::新建(中文, 英文, 函数, "")),
        );
    }
    let 基准 = 虚拟机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("处理器", &[基准], d, 类型种类::对象, false)?;
    处理器型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// 造（并缓存）格式化器的类型。
fn 格式化器类型(虚拟机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 格式化器型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    let 方法: [(&str, &str, crate::值模块::原生函数); 3] = [
        ("设格式", "set_format", 格式化器_设格式),
        ("取格式", "get_format", 格式化器_取格式),
        ("格式化", "format", 格式化器_格式化),
    ];
    for (中文, 英文, 函数) in 方法 {
        d.insert(
            中文.to_string(),
            值::内建(内建函数对象::新建(中文, 英文, 函数, "")),
        );
    }
    let 基准 = 虚拟机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("格式化器", &[基准], d, 类型种类::对象, false)?;
    格式化器型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// 造一个处理器实例。`种类` 是「流」/「文件」/「空」。
fn 新建处理器(
    虚拟机: &mut 虚拟机,
    种类: &str,
    路径: &str,
    级别: i64,
) -> Result<值, 运行时错误> {
    let t = 处理器类型(虚拟机)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("类型".to_string(), 文本值(种类));
    字段集.insert("级别".to_string(), 值::整数(级别));
    字段集.insert("格式器".to_string(), 值::空);
    字段集.insert("路径".to_string(), 文本值(路径));
    Ok(值::新建实例带字典(&t, 字段集))
}

/// 造一个格式化器实例。
fn 新建格式化器(虚拟机: &mut 虚拟机, 格式: &str) -> Result<值, 运行时错误> {
    let t = 格式化器类型(虚拟机)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("格式".to_string(), 文本值(格式));
    Ok(值::新建实例带字典(&t, 字段集))
}

// -- 写记录 ----------------------------------------------------------------

/// 记录器上的处理器列表。
fn 取处理器列表(记录器: &值) -> Vec<值> {
    match 取字段(记录器, "处理器") {
        值::列表(l) => l.borrow().clone(),
        _ => Vec::new(),
    }
}

/// 设置记录器上的处理器列表。
fn 设处理器列表(记录器: &值, 列表: Vec<值>) {
    设字段(记录器, "处理器", 值::新建列表(列表));
}

/// 这一条记录该走哪些处理器：自己的 + （传播时）父的。
fn 处理器链(记录器: &值) -> Vec<值> {
    let mut 链: Vec<值> = Vec::new();
    let mut 当前 = Some(记录器.clone());
    let mut 自己 = true;
    while let Some(记) = 当前 {
        for h in 取处理器列表(&记) {
            链.push(h);
        }
        if 自己 {
            if !取布尔字段(&记, "传播") {
                break;
            }
            自己 = false;
        }
        当前 = 父记录器(&记);
    }
    链
}

/// 处理器用的格式：处理器自己的格式器 → 记录器的格式器 → 默认格式。
fn 处理器格式(处理器: &值, 记录器: &值) -> String {
    let 处理器格式器 = 取字段(处理器, "格式器");
    if !matches!(处理器格式器, 值::空) {
        return 取文本字段(&处理器格式器, "格式");
    }
    let 记录器格式器 = 取字段(记录器, "格式器");
    if !matches!(记录器格式器, 值::空) {
        return 取文本字段(&记录器格式器, "格式");
    }
    默认格式.to_string()
}

/// 把一行写进处理器。
fn 处理器写(虚拟机: &mut 虚拟机, 处理器: &值, 行: &str) -> Result<(), 运行时错误> {
    match 取文本字段(处理器, "类型").as_str() {
        "空" => Ok(()),
        "文件" => {
            let 路径 = 取文本字段(处理器, "路径");
            use std::io::Write as _;
            let 结果 = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&路径);
            match 结果 {
                Ok(mut 文件) => {
                    if 文件.write_all(行.as_bytes()).is_err() || 文件.write_all(b"\n").is_err() {
                        return Err(运行时错误::新建(
                            "OSError",
                            format!("写日志失败：{路径}"),
                        ));
                    }
                    Ok(())
                }
                Err(e) => Err(运行时错误::新建(
                    "OSError",
                    format!("打不开日志文件 {路径}：{e}"),
                )),
            }
        }
        _ => {
            crate::内建函数::打印(虚拟机, vec![文本值(行)])?;
            Ok(())
        }
    }
}

/// 当前时间（本地）。
fn 当前时间文本() -> String {
    let 秒集 = super::时间::当前秒数();
    let 偏移 = super::时间::本地偏移秒() as f64;
    super::时间::格式化纪元(秒集 + 偏移, "%Y-%m-%d %H:%M:%S")
}

/// 当前的毫秒数（时间戳的小数部分）。
fn 当前毫秒() -> i64 {
    let 秒集 = super::时间::当前秒数();
    ((秒集 - 秒集.floor()) * 1000.0) as i64
}

/// 当前进程号。
fn 当前进程号(虚拟机: &mut 虚拟机) -> i64 {
    match super::系统::系统_进程号(虚拟机, Vec::new()) {
        Ok(v) => match v {
            值::整数(n) => n,
            值::浮点(f) => f as i64,
            _ => 0,
        },
        Err(_) => 0,
    }
}

/// 占位符取值：认 CPython 的英文名，也认中文名。
fn 取占位值(
    名: &str,
    级别: i64,
    名字: &str,
    消息: &str,
    毫秒: i64,
    进程号: i64,
) -> Option<(String, Option<f64>)> {
    Some(match 名 {
        "levelname" | "级别名" => (级别名文本(级别), None),
        "levelno" | "级别" => (级别.to_string(), Some(级别 as f64)),
        "name" | "名字" => (名字.to_string(), None),
        "message" | "消息" => (消息.to_string(), None),
        "asctime" | "时间" => (当前时间文本(), None),
        "msecs" | "毫秒" => (毫秒.to_string(), Some(毫秒 as f64)),
        "filename" | "文件名" => (String::new(), None),
        "lineno" | "行号" => ("0".to_string(), Some(0.0)),
        "funcName" | "funcname" | "函数名" => (String::new(), None),
        "module" | "模块" => (String::new(), None),
        "process" | "进程" => (进程号.to_string(), Some(进程号 as f64)),
        "thread" | "线程" => ("0".to_string(), Some(0.0)),
        _ => return None,
    })
}

/// 按格式串渲染一行日志。
///
/// 支持 `%(名字)s` / `%(名字)d` / `%(名字)f`，也支持 `-` 左对齐、`0` 补零、
/// 宽度与精度（例如 `%(levelname)-8s`、`%(levelno)03d`、`%(msecs).3f`）。
/// 不认识的占位符原样留着。
fn 排版(
    格式: &str,
    级别: i64,
    名字: &str,
    消息: &str,
    毫秒: i64,
    进程号: i64,
) -> String {
    let 字符: Vec<char> = 格式.chars().collect();
    let mut 结果 = String::new();
    let mut i = 0usize;
    while i < 字符.len() {
        if 字符[i] == '%' && i + 1 < 字符.len() && 字符[i + 1] == '(' {
            let 闭 = (i + 2..字符.len()).find(|&k| 字符[k] == ')');
            if let Some(闭) = 闭 {
                let 名: String = 字符[i + 2..闭].iter().collect();
                let mut j = 闭 + 1;
                let mut 左对齐 = false;
                let mut 补零 = false;
                if j < 字符.len() && 字符[j] == '-' {
                    左对齐 = true;
                    j += 1;
                }
                if j < 字符.len() && 字符[j] == '0' {
                    补零 = true;
                    j += 1;
                }
                let mut 宽 = 0usize;
                while j < 字符.len() && 字符[j].is_ascii_digit() {
                    宽 = 宽 * 10 + 字符[j].to_digit(10).unwrap_or(0) as usize;
                    j += 1;
                }
                let mut 精度: Option<usize> = None;
                if j < 字符.len() && 字符[j] == '.' {
                    j += 1;
                    let mut 位 = 0usize;
                    while j < 字符.len() && 字符[j].is_ascii_digit() {
                        位 = 位 * 10 + 字符[j].to_digit(10).unwrap_or(0) as usize;
                        j += 1;
                    }
                    精度 = Some(位);
                }
                let 转换 = if j < 字符.len() { 字符[j] } else { 's' };
                match 取占位值(&名, 级别, 名字, 消息, 毫秒, 进程号) {
                    Some((文本, 数字)) => {
                        let 渲染 = match 转换 {
                            'd' => {
                                let 串 = (数字.unwrap_or(0.0) as i64).to_string();
                                let 长 = 串.chars().count();
                                if 宽 <= 长 {
                                    串
                                } else if 左对齐 {
                                    format!("{}{}", 串, " ".repeat(宽 - 长))
                                } else if 补零 {
                                    format!("{}{}", "0".repeat(宽 - 长), 串)
                                } else {
                                    format!("{}{}", " ".repeat(宽 - 长), 串)
                                }
                            }
                            'f' => format!("{:.*}", 精度.unwrap_or(6), 数字.unwrap_or(0.0)),
                            _ => {
                                let mut 串 = 文本;
                                if let Some(位) = 精度 {
                                    串 = 串.chars().take(位).collect();
                                }
                                let 长 = 串.chars().count();
                                if 宽 <= 长 {
                                    串
                                } else if 左对齐 {
                                    format!("{}{}", 串, " ".repeat(宽 - 长))
                                } else {
                                    format!("{}{}", " ".repeat(宽 - 长), 串)
                                }
                            }
                        };
                        结果.push_str(&渲染);
                        i = j + 1;
                        continue;
                    }
                    None => {
                        // 不认识的占位符原样留着。
                        结果.push('%');
                        i += 1;
                        continue;
                    }
                }
            }
        }
        结果.push(字符[i]);
        i += 1;
    }
    结果
}

/// 发一条记录：按级别过滤，再交给处理器链写出去。
fn 发出记录(
    虚拟机: &mut 虚拟机,
    记录器: &值,
    级别: i64,
    消息: &str,
) -> Result<值, 运行时错误> {
    if 级别 < 有效级别(记录器) {
        return Ok(值::空);
    }
    let 禁用 = 禁用阈值.with(|t| *t.borrow());
    if 禁用 > 0 && 级别 <= 禁用 {
        return Ok(值::空);
    }
    let 名字 = 取文本字段(记录器, "名称");
    let 毫秒 = 当前毫秒();
    let 进程号 = 当前进程号(虚拟机);
    let 处理器们 = 处理器链(记录器);
    let 有处理器 = !处理器们.is_empty();
    let mut 行文本 = String::new();
    for 处理器 in 处理器们.iter() {
        let 门槛 = 取整数字段(处理器, "级别");
        if 门槛 > 0 && 级别 < 门槛 {
            continue;
        }
        let 格式 = 处理器格式(处理器, 记录器);
        let 行 = 排版(&格式, 级别, &名字, 消息, 毫秒, 进程号);
        处理器写(虚拟机, 处理器, &行)?;
        if 行文本.is_empty() {
            行文本 = 行;
        }
    }
    if 行文本.is_empty() && !有处理器 && 级别 >= 30 {
        // 一个处理器都没有时按 CPython 的 lastResort 办：警告及以上照样输出，
        // 而且只输出消息本身（CPython 的 lastResort 格式就是 `%(message)s`）。
        行文本 = 消息.to_string();
        crate::内建函数::打印(虚拟机, vec![文本值(行文本.clone())])?;
    }
    if 行文本.is_empty() {
        return Ok(值::空);
    }
    记录列表.with(|表| 表.borrow_mut().push(文本值(行文本.clone())));
    Ok(文本值(行文本))
}

// -- 级别与消息的参数解析 --------------------------------------------------

/// 解析一个级别参数：级别文本或数字都认。
fn 解析级别实参(v: Option<&值>) -> Result<i64, 运行时错误> {
    match v {
        None | Some(值::空) => Ok(0),
        Some(值::整数(n)) => {
            if !(0..=100).contains(n) {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("未知的日志级别：{}", n),
                ));
            }
            Ok(*n)
        }
        Some(值::布尔(b)) => Ok(*b as i64),
        Some(值::浮点(f)) => Ok(*f as i64),
        Some(值::文本(s)) => match 级别数(s) {
            Some(n) => Ok(n),
            None => Err(运行时错误::新建(
                "ValueError",
                format!("未知的日志级别：{}", s),
            )),
        },
        Some(其它) => Err(文本错误(format!(
            "级别得是文本或数字，却得到 {}",
            其它.类型名()
        ))),
    }
}

/// 取从第 `起` 个位置开始的实参尾部（越界时给空片，别 panic）。
fn 消息部分(实参: &[值], 起: usize) -> &[值] {
    if 实参.len() > 起 {
        &实参[起..]
    } else {
        &[]
    }
}

/// 消息参数：文本原样，其它按「表示」转成文本。
fn 消息文本(虚拟机: &mut 虚拟机, 实参: &[值]) -> Result<String, 运行时错误> {
    match 实参.first() {
        None => Ok(String::new()),
        Some(值::文本(s)) => Ok(s.to_string()),
        Some(v) => 虚拟机.表示(v),
    }
}

// -- 记录器的方法 ----------------------------------------------------------

fn 记录器_设级别(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 级 = 解析级别实参(实参.get(1))?;
    设字段(&自身, "级别", 值::整数(级));
    Ok(值::空)
}

fn 记录器_取级别(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(值::整数(取整数字段(&自身, "级别")))
}

fn 记录器_取有效级别(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(值::整数(有效级别(&自身)))
}

fn 记录器_设格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 格式器 = 实参.get(1).cloned().unwrap_or(值::空);
    设字段(&自身, "格式器", 格式器);
    Ok(值::空)
}

fn 记录器_取格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(取字段(&自身, "格式器"))
}

fn 记录器_加处理器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 处理器 = 实参.get(1).cloned().unwrap_or(值::空);
    let mut 列表 = 取处理器列表(&自身);
    列表.push(处理器);
    设处理器列表(&自身, 列表);
    Ok(值::空)
}

fn 记录器_取处理器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(值::新建列表(取处理器列表(&自身)))
}

fn 记录器_清处理器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    设处理器列表(&自身, Vec::new());
    Ok(值::空)
}

fn 记录器_设传播(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 开 = match 实参.get(1) {
        Some(值::布尔(b)) => *b,
        Some(其它) => {
            return Err(文本错误(format!(
                "传播得是布尔，却得到 {}",
                其它.类型名()
            )))
        }
        None => false,
    };
    设字段(&自身, "传播", 值::布尔(开));
    Ok(值::空)
}

fn 记录器_取传播(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(值::布尔(取布尔字段(&自身, "传播")))
}

/// `记录器.记录(级别, 消息)`。
fn 记录器_记录(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 级 = 解析级别实参(实参.get(1))?;
    let 消息 = 消息文本(虚拟机, 消息部分(&实参, 2))?;
    发出记录(虚拟机, &自身, 级, &消息)
}

/// 记录器按级别写一条（`调试` / `信息` / …）。
fn 记录器_按级别(
    虚拟机: &mut 虚拟机,
    实参: Vec<值>,
    级: i64,
) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 消息 = 消息文本(虚拟机, 消息部分(&实参, 1))?;
    发出记录(虚拟机, &自身, 级, &消息)
}

fn 记录器_调试(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    记录器_按级别(虚拟机, 实参, 10)
}

fn 记录器_信息(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    记录器_按级别(虚拟机, 实参, 20)
}

fn 记录器_警告(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    记录器_按级别(虚拟机, 实参, 30)
}

fn 记录器_错误(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    记录器_按级别(虚拟机, 实参, 40)
}

fn 记录器_严重(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    记录器_按级别(虚拟机, 实参, 50)
}

/// `记录器.异常(消息)` —— 记一条错误，并把当前异常的文本附在后面。
fn 记录器_异常(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 消息 = 消息文本(虚拟机, 消息部分(&实参, 1))?;
    let 全文 = 拼上回溯(虚拟机, 消息);
    发出记录(虚拟机, &自身, 40, &全文)
}

/// 把当前异常的文本接到消息后面。
fn 拼上回溯(虚拟机: &mut 虚拟机, 消息: String) -> String {
    match super::回溯::回溯_格式化异常(虚拟机, Vec::new()) {
        Ok(值::文本(t)) if t.as_ref() != "空" => format!("{}\n{}", 消息, t),
        _ => 消息,
    }
}

// -- 处理器的方法 ----------------------------------------------------------

fn 处理器_设级别(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 级 = 解析级别实参(实参.get(1))?;
    设字段(&自身, "级别", 值::整数(级));
    Ok(值::空)
}

fn 处理器_取级别(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(值::整数(取整数字段(&自身, "级别")))
}

fn 处理器_设格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 格式器 = 实参.get(1).cloned().unwrap_or(值::空);
    设字段(&自身, "格式器", 格式器);
    Ok(值::空)
}

fn 处理器_取格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(取字段(&自身, "格式器"))
}

/// `处理器.处理(级别, 名字, 消息)` —— 按这个处理器的格式写一行，返回写出的文本。
fn 处理器_处理(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 级 = 解析级别实参(实参.get(1))?;
    let 名字 = match 实参.get(2) {
        Some(值::文本(s)) => s.to_string(),
        _ => String::new(),
    };
    let 消息 = 消息文本(虚拟机, 消息部分(&实参, 3))?;
    let 格式 = 处理器格式(&自身, &值::空);
    let 行 = 排版(&格式, 级, &名字, &消息, 当前毫秒(), 当前进程号(虚拟机));
    处理器写(虚拟机, &自身, &行)?;
    Ok(文本值(行))
}

/// `处理器.关闭()` —— 文件是每次写都开关的，这里没有要关的东西。
fn 处理器_关闭(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

// -- 格式化器的方法 --------------------------------------------------------

fn 格式化器_设格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 格式 = if 实参.len() > 1 {
        字符串(&实参, 1)?
    } else {
        默认格式.to_string()
    };
    设字段(&自身, "格式", 文本值(格式));
    Ok(值::空)
}

fn 格式化器_取格式(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(文本值(取文本字段(&自身, "格式")))
}

/// `格式化器.格式化(级别, 名字, 消息)` —— 渲染成一行文本。
fn 格式化器_格式化(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 级 = 解析级别实参(实参.get(1))?;
    let 名字 = match 实参.get(2) {
        Some(值::文本(s)) => s.to_string(),
        _ => String::new(),
    };
    let 消息 = 消息文本(虚拟机, 消息部分(&实参, 3))?;
    let 格式 = 取文本字段(&自身, "格式");
    let 格式 = if 格式.is_empty() {
        默认格式.to_string()
    } else {
        格式
    };
    Ok(文本值(排版(
        &格式,
        级,
        &名字,
        &消息,
        当前毫秒(),
        当前进程号(虚拟机),
    )))
}

// -- 模块级函数 ------------------------------------------------------------

/// `级别名(级别值)` —— 级别值转中文名。
pub(crate) fn 日志_级别名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 整数实参(&实参, 0)?;
    Ok(文本值(级别名文本(n)))
}

/// `级别数(级别名)` —— 级别名（中文或英文）转数字。
pub(crate) fn 日志_级别数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = 字符串(&实参, 0)?;
    match 级别数(&名) {
        Some(n) => Ok(值::整数(n)),
        None => Err(运行时错误::新建(
            "ValueError",
            format!("未知的日志级别：{}", 名),
        )),
    }
}

/// `配置(级别, 目标, 格式)` —— 设根记录器的级别与输出。
///
/// - 级别：级别文本或 0–100 的整数，省略就是 30（警告）。
/// - 目标：省略时根记录器还没有处理器就补一个流处理器；给文本就是文件路径
///   （追加写文件）；给处理器实例就用它当根记录器的处理器。
/// - 格式：文本是输出格式；给格式化器实例就用它。
pub(crate) fn 日志_基础配置(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 级别 = match 实参.first() {
        None | Some(值::空) => 30,
        Some(_) => 解析级别实参(实参.first())?,
    };
    let 根 = 根记录器(虚拟机)?;
    设字段(&根, "级别", 值::整数(级别));
    match 实参.get(1) {
        None | Some(值::空) => {
            if 取处理器列表(&根).is_empty() {
                let h = 新建处理器(虚拟机, "流", "", 0)?;
                设处理器列表(&根, vec![h]);
            }
        }
        Some(值::文本(路径)) => {
            let 路径 = 路径.to_string();
            if 路径.is_empty() {
                let h = 新建处理器(虚拟机, "流", "", 0)?;
                设处理器列表(&根, vec![h]);
            } else {
                let h = 新建处理器(虚拟机, "文件", &路径, 0)?;
                设处理器列表(&根, vec![h]);
            }
        }
        Some(其它) => {
            设处理器列表(&根, vec![其它.clone()]);
        }
    }
    match 实参.get(2) {
        None | Some(值::空) => {}
        Some(值::文本(格式)) => {
            let f = 新建格式化器(虚拟机, 格式)?;
            设字段(&根, "格式器", f);
        }
        Some(其它) => {
            设字段(&根, "格式器", 其它.clone());
        }
    }
    Ok(值::空)
}

/// `关闭()` —— CPython 的 `logging.shutdown()`：这里没有要冲刷的缓冲。
pub(crate) fn 日志_关闭(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

/// `新增级别名(级别, 名字)` —— 给一个级别值起个中文名。
pub(crate) fn 日志_新增级别名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 级 = 解析级别实参(实参.get(0))?;
    let 名 = 字符串(&实参, 1)?;
    级别名表.with(|表| 表.borrow_mut().insert(级, 名));
    Ok(值::空)
}

/// `禁用(级别)` —— 这个级别及以下的记录全部丢掉（0 表示不禁用）。
pub(crate) fn 日志_禁用(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 级 = match 实参.first() {
        None | Some(值::空) => 0,
        Some(_) => 解析级别实参(实参.first())?,
    };
    禁用阈值.with(|t| *t.borrow_mut() = 级);
    Ok(值::空)
}

/// `取记录列表()` —— 已经写出去的记录行。
pub(crate) fn 日志_取记录列表(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 行 = 记录列表.with(|表| 表.borrow().clone());
    Ok(值::新建列表(行))
}

/// 模块级快捷函数：用根记录器写一条。
fn 模块级记录(虚拟机: &mut 虚拟机, 级: i64, 实参: &[值]) -> Result<值, 运行时错误> {
    let 根 = 根记录器(虚拟机)?;
    let 消息 = 消息文本(虚拟机, 实参)?;
    发出记录(虚拟机, &根, 级, &消息)
}

pub(crate) fn 日志_记调试(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    模块级记录(虚拟机, 10, &实参)
}

pub(crate) fn 日志_记信息(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    模块级记录(虚拟机, 20, &实参)
}

pub(crate) fn 日志_记警告(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    模块级记录(虚拟机, 30, &实参)
}

pub(crate) fn 日志_记错误(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    模块级记录(虚拟机, 40, &实参)
}

pub(crate) fn 日志_记严重(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    模块级记录(虚拟机, 50, &实参)
}

/// `记异常(消息)` —— 记一条错误，并把当前异常的文本附在后面。
pub(crate) fn 日志_记异常(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 消息 = 消息文本(虚拟机, &实参)?;
    let 全文 = 拼上回溯(虚拟机, 消息);
    模块级记录(虚拟机, 40, &[文本值(全文)])
}

/// `新建流处理器()` —— 写到标准输出的处理器。
pub(crate) fn 日志_新建流处理器(虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    新建处理器(虚拟机, "流", "", 0)
}

/// `新建文件处理器(路径)` —— 追加写文件的处理器。
pub(crate) fn 日志_新建文件处理器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 字符串(&实参, 0)?;
    新建处理器(虚拟机, "文件", &路径, 0)
}

/// `新建空处理器()` —— 什么都不做的处理器。
pub(crate) fn 日志_新建空处理器(虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    新建处理器(虚拟机, "空", "", 0)
}

/// `新建格式化器(格式)` —— 造一个格式化器。
pub(crate) fn 日志_新建格式化器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式 = if 实参.is_empty() {
        默认格式.to_string()
    } else {
        字符串(&实参, 0)?
    };
    新建格式化器(虚拟机, &格式)
}

/// 日志模块的导出清单。
pub(crate) fn 建日志() -> 值 {
    let mut b = 模块构建器::新建();
    // 级别值与 CPython 一致（10/20/30/40/50）。
    b.值("调试", "DEBUG", 值::整数(10))
        .值("信息", "INFO", 值::整数(20))
        .值("警告", "WARNING", 值::整数(30))
        .值("错误", "ERROR", 值::整数(40))
        .值("严重", "CRITICAL", 值::整数(50))
        .值("未设置", "NOTSET", 值::整数(0))
        .函数("级别名", "getLevelName", 日志_级别名)
        .函数("级别数", "getLevelNumber", 日志_级别数)
        .函数("取记录器", "getLogger", 日志_取记录器)
        .函数("根记录器", "getRootLogger", 日志_根记录器)
        .函数("配置", "basicConfig", 日志_基础配置)
        .函数("关闭", "shutdown", 日志_关闭)
        .函数("新增级别名", "addLevelName", 日志_新增级别名)
        .函数("禁用", "disable", 日志_禁用)
        .函数("取记录列表", "getRecords", 日志_取记录列表)
        .函数("记调试", "debug", 日志_记调试)
        .函数("记信息", "info", 日志_记信息)
        .函数("记警告", "warning", 日志_记警告)
        .函数("记错误", "error", 日志_记错误)
        .函数("记严重", "critical", 日志_记严重)
        .函数("记异常", "exception", 日志_记异常)
        .函数("新建流处理器", "StreamHandler", 日志_新建流处理器)
        .函数("新建文件处理器", "FileHandler", 日志_新建文件处理器)
        .函数("新建空处理器", "NullHandler", 日志_新建空处理器)
        .函数("新建格式化器", "Formatter", 日志_新建格式化器);
    b.完成("日志")
}
