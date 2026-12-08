// 「性能分析」模块（`cProfile` 的最小替代）：按「文件:函数名」统计调用次数与累计耗时。
//
// 与 CPython 的差异：只统计本语言函数调用（不含内建）；累计耗时包含子调用；
// 结果按累计耗时降序排列。

use super::*;
use crate::虚拟机::{性能数据, 性能报告};

/// 生成只读快照。
pub(crate) fn 快照(虚机: &虚拟机) -> Option<性能报告> {
    let p = 虚机.线程.性能.as_ref()?;
    let 合计 = p.开始时刻.map(|s| s.elapsed().as_nanos() as u64).unwrap_or(0);
    let mut entries: Vec<(String, u64, u64)> = p
        .调用记录
        .iter()
        .map(|(k, c)| (k.clone(), *c, *p.累计纳秒.get(k).unwrap_or(&0)))
        .collect();
    entries.sort_by(|a, b| b.2.cmp(&a.2));
    Some(性能报告 { 条目: entries, 总纳秒: 合计 })
}

pub(crate) fn 性能分析开始(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    虚机.线程.性能 = Some(性能数据 {
        开始时刻: Some(std::time::Instant::now()),
        ..Default::default()
    });
    Ok(值::空)
}

pub(crate) fn 性能分析停止(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 报告 = 快照(虚机);
    虚机.线程.性能 = None;
    let Some(报告) = 报告 else {
        return Ok(值::新建列表(Vec::new()));
    };
    let mut 输出 = Vec::new();
    for (名称, 调用记录, ns) in 报告.条目 {
        let mut d = crate::值模块::字典::新建();
        d.插入(文本值("函数"), 文本值(名称));
        d.插入(文本值("调用次数"), 值::整数(调用记录 as i64));
        d.插入(文本值("累计毫秒"), 值::浮点(ns as f64 / 1_000_000.0));
        输出.push(值::新建字典(d));
    }
    Ok(值::新建列表(输出))
}

pub(crate) fn 性能分析报告(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let Some(报告) = 快照(虚机) else {
        return Ok(值::空);
    };
    let mut s = String::new();
    s.push_str(&format!(
        "性能分析：共 {:.1} 毫秒\n",
        报告.总纳秒 as f64 / 1_000_000.0
    ));
    s.push_str("函数\t调用次数\t累计毫秒\n");
    for (名称, 调用记录, ns) in 报告.条目.iter().take(20) {
        s.push_str(&format!("{}\t{}\t{:.2}\n", 名称, 调用记录, *ns as f64 / 1_000_000.0));
    }
    Ok(文本值(s))
}

pub(crate) fn 性能分析是否启用(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(虚机.线程.性能.is_some()))
}

pub(crate) fn 性能分析重置(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(p) = 虚机.线程.性能.as_mut() {
        p.调用记录.clear();
        p.累计纳秒.clear();
        p.开始时刻 = Some(std::time::Instant::now());
    }
    Ok(值::空)
}

/// 报告里指定函数的调用次数（按键名后缀匹配，便于用例做确定性断言）。
pub(crate) fn 性能分析调用次数(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    let Some(报告) = 快照(虚机) else {
        return Ok(值::整数(0));
    };
    let 后缀 = format!(":{}", 名称);
    let n = 报告
        .条目
        .iter()
        .find(|(k, _, _)| k.ends_with(&后缀))
        .map(|(_, c, _)| *c as i64)
        .unwrap_or(0);
    Ok(值::整数(n))
}

pub fn 建性能分析() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("开始", "enable", 性能分析开始)
        .函数("停止", "disable", 性能分析停止)
        .函数("报告", "report", 性能分析报告)
        .函数("调用次数", "调用记录", 性能分析调用次数)
        .函数("是否启用", "enabled", 性能分析是否启用)
        .函数("重置", "reset", 性能分析重置);
    b.完成("性能分析")
}
