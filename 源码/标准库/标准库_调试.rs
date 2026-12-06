use super::*;
pub(crate) fn 类型变量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => "T".to_string(),
    };
    Ok(文本值(&format!("类型变量({})", 名称)))
}

pub(crate) fn 类型泛型(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => "泛型".to_string(),
    };
    Ok(文本值(&format!("泛型({})", 名称)))
}

// ———————————————————————————————————————————————————————————
// 调试器模块（精简 pdb：程序内断点）
// ———————————————————————————————————————————————————————————

pub(crate) fn 建调试() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("断点", "breakpoint", 调试_断点)
        .函数("启用", "enable", 调试_启用)
        .函数("加断点", "set_breakpoint", 调试_设置断点)
        .函数("加函数断点", "break_on", 调试_断点函数)
        .函数("清除断点", "clear_breakpoints", 调试_清除);
    b.完成("调试")
}
