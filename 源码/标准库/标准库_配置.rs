use super::*;
pub(crate) fn 调试_断点(虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    虚拟机.调试断点()?;
    Ok(值::空)
}

pub(crate) fn 调试_启用(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 虚拟机.线程.调试.is_none() {
        虚拟机.启用调试(Vec::new());
    }
    if let Some(值::文本(s)) = 实参.first() {
        if let Some((f, l)) = s.rsplit_once(':') {
            if let Ok(行) = l.parse::<u32>() {
                if let Some(状态) = 虚拟机.线程.调试.as_mut() {
                    状态.断点.push((f.to_string(), 行));
                }
            }
        }
    }
    Ok(值::空)
}

pub(crate) fn 调试_断点函数(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    虚拟机.加函数断点(名称);
    Ok(值::空)
}

pub(crate) fn 调试_清除(虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    虚拟机.清除断点();
    Ok(值::空)
}

pub(crate) fn 调试_设置断点(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 行 = 整数实参(&实参, 0)? as u32;
    let 文件 = 虚拟机
        .线程
        .帧列表
        .last()
        .map(|f| f.代码.文件名.clone())
        .unwrap_or_default();
    if 虚拟机.线程.调试.is_none() {
        虚拟机.启用调试(Vec::new());
    }
    if let Some(状态) = 虚拟机.线程.调试.as_mut() {
        状态.断点.push((文件, 行));
    }
    Ok(值::空)
}

// ———————————————————————————————————————————————————————————
// 配置（configparser 子集）
// ———————————————————————————————————————————————————————————
//
// 一个 INI 配置对象就是一个普通字典：段名 → 段字典（键 → 值，全是文本）。
// 段与键都保留插入顺序（底层 `字典` 是顺序表）。
//
// CPython 的 configparser 会把键名小写化（optionxform），这里保持原样——
// 中文字典键本来就不分大小写，英文键小写的差异在文档里注明。

pub(crate) fn 建配置() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("配置", "ConfigParser", 配置_新建)
        .函数("读", "read", 配置_读)
        .函数("读文本", "read_string", 配置_读)
        .函数("写", "write", 配置_写)
        .函数("取", "get", 配置_取)
        .函数("设", "set", 配置_设)
        .函数("段", "区段", 配置_段名)
        .函数("项", "项目", 配置_项)
        .函数("有", "has_option", 配置_有)
        .函数("有段", "has_section", 配置_有段);
    b.完成("配置")
}
