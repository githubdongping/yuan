use super::*;

use std::process::Command;

pub(crate) fn 建子进程() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("运行", "run", 子进程运行)
        .函数("调用", "call", 子进程调用)
        .函数("启动", "Popen", 子进程启动);
    b.完成("子进程")
}

pub(crate) fn 子进程运行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 命令值 = 字符串(&实参, 0)?;
    let (外壳, 外壳参数) = crate::平台::外壳命令();
    let 输出 = Command::new(外壳)
        .args([外壳参数, &命令值])
        .output()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法运行命令：{}", e)))?;
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("返回码"), 值::整数(输出.status.code().unwrap_or(-1) as i64));
    d.插入(
        文本值("输出"),
        文本值(String::from_utf8_lossy(&输出.stdout).trim_end().to_string()),
    );
    d.插入(
        文本值("错误输出"),
        文本值(String::from_utf8_lossy(&输出.stderr).trim_end().to_string()),
    );
    Ok(值::新建字典(d))
}

pub(crate) fn 子进程调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let r = 子进程运行(虚机, 实参)?;
    if let 值::字典(d) = &r {
        return Ok(d.borrow().取(&文本值("返回码")).cloned().unwrap_or(值::整数(-1)));
    }
    Ok(值::整数(-1))
}

pub(crate) fn 子进程启动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 命令值 = 字符串(&实参, 0)?;
    let (外壳, 外壳参数) = crate::平台::外壳命令();
    let 子项 = Command::new(外壳)
        .args([外壳参数, &命令值])
        .spawn()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法启动命令：{}", e)))?;
    Ok(值::整数(子项.id() as i64))
}
