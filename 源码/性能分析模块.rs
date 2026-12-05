// 「性能分析」模块（`cProfile` 的最小替代）：按「文件:函数名」统计调用次数与累计耗时。
//
// 与 CPython 的差异：只统计本语言函数调用（不含内建）；累计耗时包含子调用；
// 结果按累计耗时降序排列。

use crate::vm::{ProfileData, ProfileReport};

/// 生成只读快照。
fn snap(vm: &Vm) -> Option<ProfileReport> {
    let p = vm.profile.as_ref()?;
    let total = p.started.map(|s| s.elapsed().as_nanos() as u64).unwrap_or(0);
    let mut entries: Vec<(String, u64, u64)> = p
        .calls
        .iter()
        .map(|(k, c)| (k.clone(), *c, *p.cumulative_ns.get(k).unwrap_or(&0)))
        .collect();
    entries.sort_by(|a, b| b.2.cmp(&a.2));
    Some(ProfileReport { entries, total_ns: total })
}

fn prof_start(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    vm.profile = Some(ProfileData {
        started: Some(std::time::Instant::now()),
        ..Default::default()
    });
    Ok(Value::None)
}

fn prof_stop(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let report = snap(vm);
    vm.profile = None;
    let Some(report) = report else {
        return Ok(Value::new_list(Vec::new()));
    };
    let mut out = Vec::new();
    for (name, calls, ns) in report.entries {
        let mut d = crate::value::PyDict::new();
        d.insert(text_value("函数"), text_value(name));
        d.insert(text_value("调用次数"), Value::Int(calls as i64));
        d.insert(text_value("累计毫秒"), Value::Float(ns as f64 / 1_000_000.0));
        out.push(Value::new_dict(d));
    }
    Ok(Value::new_list(out))
}

fn prof_report(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Some(report) = snap(vm) else {
        return Ok(Value::None);
    };
    let mut s = String::new();
    s.push_str(&format!(
        "性能分析：共 {:.1} 毫秒\n",
        report.total_ns as f64 / 1_000_000.0
    ));
    s.push_str("函数\t调用次数\t累计毫秒\n");
    for (name, calls, ns) in report.entries.iter().take(20) {
        s.push_str(&format!("{}\t{}\t{:.2}\n", name, calls, *ns as f64 / 1_000_000.0));
    }
    Ok(text_value(s))
}

fn prof_enabled(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(vm.profile.is_some()))
}

fn prof_reset(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    if let Some(p) = vm.profile.as_mut() {
        p.calls.clear();
        p.cumulative_ns.clear();
        p.started = Some(std::time::Instant::now());
    }
    Ok(Value::None)
}

/// 报告里指定函数的调用次数（按键名后缀匹配，便于用例做确定性断言）。
fn prof_calls(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = string(&args, 0)?;
    let Some(report) = snap(vm) else {
        return Ok(Value::Int(0));
    };
    let suffix = format!(":{}", name);
    let n = report
        .entries
        .iter()
        .find(|(k, _, _)| k.ends_with(&suffix))
        .map(|(_, c, _)| *c as i64)
        .unwrap_or(0);
    Ok(Value::Int(n))
}

pub fn build_profile() -> Value {
    let mut b = ModBuilder::new();
    b.func("开始", "enable", prof_start)
        .func("停止", "disable", prof_stop)
        .func("报告", "report", prof_report)
        .func("调用次数", "calls", prof_calls)
        .func("是否启用", "enabled", prof_enabled)
        .func("重置", "reset", prof_reset);
    b.finish("性能分析")
}
