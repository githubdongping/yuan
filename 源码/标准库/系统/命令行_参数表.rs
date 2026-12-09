//! 命令行解析器的「逐参数配置」（argparse 的轻量子集）。
//!
//! `命令行参数.解析器(程序名, …)` 造出的说明字典里，除「程序名 / 位置参数 /
//! 选项」三张表外，还挂一张「参数表」：名字 → 配置字典。配置字典认这些键：
//!
//! | 键 | 含义 | 取值 |
//! |---|---|---|
//! | `类型` | 转换目标 | `"整数"` / `"浮点"` / `"文本"` / `"布尔"` |
//! | `选择` | 允许的取值 | 文本列表，如 `["甲", "乙"]` |
//! | `必需` | 不能缺 | 布尔 |
//! | `缺省` | 缺省值 | 任意 |
//! | `帮助` | 说明文字 | 文本（只存不校验） |
//!
//! 配置在 `解析` 时统一应用：先填缺省、再查必需、再做类型转换、最后查选择。
//! 出错抛 `值错误`（CPython 是打印用法后 `SystemExit(2)`，这里抛异常，见说明书）。

use super::*;

/// 读说明字典里的「参数表」，返回 `[(名字, 配置字典)]`。
pub(crate) fn 参数表(说明: &值) -> Vec<(String, 值)> {
    let 表 = match 说明 {
        值::字典(d) => d
            .borrow()
            .取(&文本值("参数表"))
            .cloned(),
        _ => None,
    };
    match 表 {
        Some(值::字典(d)) => d
            .borrow()
            .项()
            .into_iter()
            .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v)))
            .collect(),
        _ => Vec::new(),
    }
}

/// 把一个参数的名字与配置记进「参数表」。
pub(crate) fn 记参数(说明: &值, 名: &str, 配置: 值) {
    let d = match 说明 {
        值::字典(d) => d,
        _ => return,
    };
    let mut 借用 = d.borrow_mut();
    if !借用.有键(&文本值("参数表")) {
        借用.插入(文本值("参数表"), 值::新建字典(crate::值模块::字典::新建()));
    }
    if let Some(值::字典(表)) = 借用.取(&文本值("参数表")).cloned() {
        表.borrow_mut().插入(文本值(名.to_string()), 配置);
    }
}

/// 把用户写的参数名规范化：`--甲` / `-甲` / `@甲` → (`甲`, 是选项)。
pub(crate) fn 规范化名字(原名: &str) -> (String, bool) {
    if let Some(s) = 原名.strip_prefix("--") {
        return (s.to_string(), true);
    }
    if let Some(s) = 原名.strip_prefix('@') {
        return (s.to_string(), true);
    }
    if 原名.len() > 1 && 原名.starts_with('-') {
        return (原名.trim_start_matches('-').to_string(), true);
    }
    (原名.to_string(), false)
}

/// `添加参数`（`add_argument`）：`(说明, 名字[, 配置字典])`。
pub(crate) fn 命令行解析_添加参数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 说明 = 取实参(&实参, 0)?;
    let 原名 = 字符串(&实参, 1)?;
    let (名, 是选项) = 规范化名字(&原名);
    if 名.is_empty() {
        return Err(运行时错误::新建(
            "值错误",
            format!("参数名不能是空的：{}", 原名),
        ));
    }
    let 配置 = if 实参.len() > 2 {
        let c = 取实参(&实参, 2)?;
        if !matches!(c, 值::字典(_)) {
            return Err(文本错误(format!(
                "参数配置得是字典，却得到 {}",
                c.类型名()
            )));
        }
        c
    } else {
        值::新建字典(crate::值模块::字典::新建())
    };
    if let 值::字典(d) = &说明 {
        let 表键 = if 是选项 { "选项" } else { "位置参数" };
        let mut 已加 = false;
        if let Some(值::列表(l)) = d.borrow().取(&文本值(表键)).cloned() {
            let mut 列表 = l.borrow_mut();
            if 列表.iter().any(|v| v.as_str() == Some(名.as_str())) {
                已加 = true;
            } else {
                列表.push(文本值(名.clone()));
                drop(列表);
                已加 = true;
            }
        }
        if !已加 {
            d.borrow_mut().插入(
                文本值(表键),
                值::新建列表(vec![文本值(名.clone())]),
            );
        }
    }
    记参数(&说明, &名, 配置);
    Ok(说明)
}

/// 取配置里某个键（配置不是字典就当作没有）。
fn 配置项(配置: &值, 键: &str) -> Option<值> {
    match 配置 {
        值::字典(d) => d.borrow().取(&文本值(键)).cloned(),
        _ => None,
    }
}

/// 把文本换成指定类型；换不了报错。
fn 转类型(名: &str, 当前: 值, 类型名: &str) -> Result<值, 运行时错误> {
    let 文本 = match &当前 {
        值::文本(s) => Some(s.to_string()),
        值::整数(_) | 值::浮点(_) | 值::布尔(_) => None,
        其他 => {
            return Err(运行时错误::新建(
                "值错误",
                format!("错误：参数 {} 的值无法转换，得到 {}", 名, 其他.类型名()),
            ))
        }
    };
    match 类型名 {
        "整数" | "int" | "integer" => match &当前 {
            值::整数(i) => Ok(值::整数(*i)),
            _ => match 文本.as_deref().map(|s| s.trim().parse::<i64>()) {
                Some(Ok(n)) => Ok(值::整数(n)),
                _ => Err(运行时错误::新建(
                    "值错误",
                    format!(
                        "错误：参数 {} 需要整数，却得到 {}",
                        名,
                        文本.unwrap_or_default()
                    ),
                )),
            },
        },
        "浮点" | "float" => match &当前 {
            值::浮点(f) => Ok(值::浮点(*f)),
            值::整数(i) => Ok(值::浮点(*i as f64)),
            _ => match 文本.as_deref().map(|s| s.trim().parse::<f64>()) {
                Some(Ok(n)) => Ok(值::浮点(n)),
                _ => Err(运行时错误::新建(
                    "值错误",
                    format!(
                        "错误：参数 {} 需要浮点数，却得到 {}",
                        名,
                        文本.unwrap_or_default()
                    ),
                )),
            },
        },
        "文本" | "str" | "字符串" => match &当前 {
            值::文本(_) => Ok(当前.clone()),
            _ => Err(运行时错误::新建(
                "值错误",
                format!("错误：参数 {} 需要文本，却得到 {}", 名, 当前.类型名()),
            )),
        },
        "布尔" | "bool" => Ok(值::布尔(当前.为真())),
        _ => Err(运行时错误::新建(
            "值错误",
            format!("不认识的参数类型：{}", 类型名),
        )),
    }
}

/// 应用一个参数的配置：缺省 → 必需 → 类型 → 选择。
pub(crate) fn 应用配置(
    名: &str,
    现有: Option<值>,
    配置: &值,
) -> Result<值, 运行时错误> {
    let 类型名 = 配置项(配置, "类型").and_then(|v| v.as_str().map(|s| s.to_string()));
    let 必需 = 配置项(配置, "必需").map(|v| v.为真()).unwrap_or(false);
    let 缺省 = 配置项(配置, "缺省");
    let 选择集: Vec<值> = match 配置项(配置, "选择") {
        Some(值::列表(l)) => l.borrow().clone(),
        Some(值::元组(t)) => t.as_ref().clone(),
        _ => Vec::new(),
    };
    let mut 当前 = match 现有 {
        Some(v) if !matches!(v, 值::空) => v,
        _ => {
            if let Some(d) = 缺省 {
                d
            } else if 必需 {
                return Err(运行时错误::新建(
                    "值错误",
                    format!("错误：参数 {} 是必需的", 名),
                ));
            } else if matches!(
                类型名.as_deref(),
                Some("布尔") | Some("bool")
            ) {
                值::布尔(false)
            } else {
                值::空
            }
        }
    };
    if matches!(当前, 值::空) {
        return Ok(当前);
    }
    if let Some(t) = 类型名.as_deref() {
        当前 = 转类型(名, 当前, t)?;
    }
    if !选择集.is_empty() && !选择集.contains(&当前) {
        let 候选: Vec<String> = 选择集
            .iter()
            .map(|v| match v {
                值::文本(s) => s.to_string(),
                其他 => format!("<{}>", 其他.类型名()),
            })
            .collect();
        return Err(运行时错误::新建(
            "值错误",
            format!("错误：参数 {} 只能是 {}", 名, 候选.join("、")),
        ));
    }
    Ok(当前)
}
