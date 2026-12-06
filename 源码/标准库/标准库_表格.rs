// -- CSV ----------------------------------------------------------------

use super::*;
pub(crate) fn 表格_分隔符(实参: &[值]) -> char {
    实参.get(1)
        .and_then(|v| match v {
            值::文本(sm) => sm.chars().next(),
            _ => None,
        })
        .unwrap_or(',')
}

pub(crate) fn 表格_解析(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 分隔符2 = 表格_分隔符(&实参);
    let mut 行集: Vec<值> = Vec::new();
    let mut 行项: Vec<值> = Vec::new();
    let mut 字段 = String::new();
    let mut 带引号 = false;
    let mut 已开始行项 = false;
    let mut chars = 文本错误.chars().peekable();
    while let Some(c) = chars.next() {
        if 带引号 {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    字段.push('"');
                } else {
                    带引号 = false;
                }
            } else {
                字段.push(c);
            }
        } else if c == '"' && 字段.is_empty() {
            带引号 = true;
        } else if c == 分隔符2 {
            行项.push(文本值(字段.clone()));
            字段.clear();
            已开始行项 = true;
        } else if c == '\n' {
            行项.push(文本值(字段.clone()));
            字段.clear();
            行集.push(列表值(行项));
            行项 = Vec::new();
            已开始行项 = false;
        } else if c == '\r' {
            // 忽略 CRLF 里的 CR。
        } else {
            字段.push(c);
            已开始行项 = true;
        }
    }
    if 已开始行项 || !行项.is_empty() || !字段.is_empty() {
        行项.push(文本值(字段));
        行集.push(列表值(行项));
    }
    Ok(列表值(行集))
}

pub(crate) fn 表格_转义字段(字段: &str, 分隔符2: char) -> String {
    if 字段.contains(分隔符2) || 字段.contains('"') || 字段.contains('\n') || 字段.contains('\r') {
        format!("\"{}\"", 字段.replace('"', "\"\""))
    } else {
        字段.to_string()
    }
}

pub(crate) fn 表格_格式化(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符2 = 表格_分隔符(&实参);
    let 外部值 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut 输出 = String::new();
    for r in 外部值 {
        let 字段集 = 虚拟机.迭代为列表(&r)?;
        let mut 片段: Vec<String> = Vec::new();
        for f in 字段集 {
            片段.push(表格_转义字段(match &f { 值::文本(s) => s.as_ref(), 其他 => return Err(文本错误(format!("CSV 生成 的字段必须是文本，却得到 {}", 其他.类型名()))) }, 分隔符2));
        }
        输出.push_str(&片段.join(&分隔符2.to_string()));
        输出.push('\n');
    }
    Ok(文本值(输出))
}

pub(crate) fn 建表格() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析", "解析为", 表格_解析);
    b.函数("生成", "format", 表格_格式化);
    b.完成("表格")
}
