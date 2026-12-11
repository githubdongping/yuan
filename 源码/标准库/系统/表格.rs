// -- CSV ----------------------------------------------------------------

use std::collections::HashMap;

use super::*;

/// 取选项字符：位置实参优先，其次关键字（中文名），最后缺省值。
fn 选项字符(实参: &[值], 位置: usize, 关键字: &HashMap<String, 值>, 名: &str, 缺省: char) -> char {
    实参
        .get(位置)
        .and_then(|v| match v {
            值::文本(sm) => sm.chars().next(),
            _ => None,
        })
        .or_else(|| match 关键字.get(名) {
            Some(值::文本(sm)) => sm.chars().next(),
            _ => None,
        })
        .unwrap_or(缺省)
}

/// 解析一段 CSV 文本（内部用，参数都已解析好）。
fn 解析文本(文本: &str, 分隔符: char, 引号: char) -> Vec<Vec<值>> {
    let mut 行集: Vec<Vec<值>> = Vec::new();
    let mut 行项: Vec<值> = Vec::new();
    let mut 字段 = String::new();
    let mut 带引号 = false;
    let mut 已开始行项 = false;
    let mut chars = 文本.chars().peekable();
    while let Some(c) = chars.next() {
        if 带引号 {
            if c == 引号 {
                if chars.peek() == Some(&引号) {
                    chars.next();
                    字段.push(引号);
                } else {
                    带引号 = false;
                }
            } else {
                字段.push(c);
            }
        } else if c == 引号 && 字段.is_empty() {
            带引号 = true;
        } else if c == 分隔符 {
            行项.push(文本值(字段.clone()));
            字段.clear();
            已开始行项 = true;
        } else if c == '\n' {
            行项.push(文本值(字段.clone()));
            字段.clear();
            行集.push(std::mem::take(&mut 行项));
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
        行集.push(行项);
    }
    行集
}

pub(crate) fn 表格_转义字段(字段: &str, 分隔符: char) -> String {
    if 字段.contains(分隔符)
        || 字段.contains('"')
        || 字段.contains('\n')
        || 字段.contains('\r')
        || 字段.starts_with(' ')
        || 字段.ends_with(' ')
    {
        format!("\"{}\"", 字段.replace('"', "\"\""))
    } else {
        字段.to_string()
    }
}

/// `解析(文本[, 分隔符][, 引号])` → 二维列表。
pub(crate) fn 表格_解析(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚拟机);
    let 文本 = 字符串(&实参, 0)?;
    let 分隔符 = 选项字符(&实参, 1, &关键字, "分隔符", ',');
    let 引号 = 选项字符(&实参, 2, &关键字, "引号", '"');
    let 行集 = 解析文本(&文本, 分隔符, 引号);
    Ok(列表值(
        行集.into_iter().map(|行| 列表值(行)).collect::<Vec<值>>(),
    ))
}

/// `生成(行列表[, 分隔符][, 换行])` → 文本。
pub(crate) fn 表格_格式化(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚拟机);
    let 分隔符 = 选项字符(&实参, 1, &关键字, "分隔符", ',');
    let 换行 = match 关键字.get("换行") {
        Some(值::文本(s)) => s.to_string(),
        _ => "\n".to_string(),
    };
    let 外部值 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut 输出 = String::new();
    for r in 外部值 {
        let 字段集 = 虚拟机.迭代为列表(&r)?;
        let mut 片段: Vec<String> = Vec::new();
        for f in 字段集 {
            片段.push(表格_转义字段(
                match &f {
                    值::文本(s) => s.as_ref(),
                    其他 => {
                        return Err(文本错误(format!(
                            "CSV 生成 的字段必须是文本，却得到 {}",
                            其他.类型名()
                        )))
                    }
                },
                分隔符,
            ));
        }
        输出.push_str(&片段.join(&分隔符.to_string()));
        输出.push_str(&换行);
    }
    Ok(文本值(输出))
}

/// `读文件(路径[, 分隔符][, 引号])` → 二维列表。
pub(crate) fn 表格_读文件(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚拟机);
    let 路径 = 字符串(&实参, 0)?;
    let 文本 = std::fs::read_to_string(&路径)
        .map_err(|e| 运行时错误::新建("文件未找到错误", format!("读不到 {}：{}", 路径, e)))?;
    let 分隔符 = 选项字符(&实参, 1, &关键字, "分隔符", ',');
    let 引号 = 选项字符(&实参, 2, &关键字, "引号", '"');
    let 行集 = 解析文本(&文本, 分隔符, 引号);
    Ok(列表值(
        行集.into_iter().map(|行| 列表值(行)).collect::<Vec<值>>(),
    ))
}

/// `写文件(路径, 行列表[, 分隔符][, 换行])` → 空。
pub(crate) fn 表格_写文件(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚拟机);
    let 路径 = 字符串(&实参, 0)?;
    let 分隔符 = 选项字符(&实参, 2, &关键字, "分隔符", ',');
    let 换行 = match 关键字.get("换行") {
        Some(值::文本(s)) => s.to_string(),
        _ => "\n".to_string(),
    };
    let 外部值 = 虚拟机.迭代为列表(&取实参(&实参, 1)?)?;
    let mut 输出 = String::new();
    for r in 外部值 {
        let 字段集 = 虚拟机.迭代为列表(&r)?;
        let mut 片段: Vec<String> = Vec::new();
        for f in 字段集 {
            片段.push(表格_转义字段(
                match &f {
                    值::文本(s) => s.as_ref(),
                    其他 => {
                        return Err(文本错误(format!(
                            "CSV 写文件 的字段必须是文本，却得到 {}",
                            其他.类型名()
                        )))
                    }
                },
                分隔符,
            ));
        }
        输出.push_str(&片段.join(&分隔符.to_string()));
        输出.push_str(&换行);
    }
    std::fs::write(&路径, 输出)
        .map_err(|e| 运行时错误::新建("输入输出错误", format!("写不进 {}：{}", 路径, e)))?;
    Ok(值::空)
}

pub(crate) fn 建表格() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析", "解析为", 表格_解析);
    b.函数("生成", "format", 表格_格式化);
    b.函数("读文件", "read_file", 表格_读文件);
    b.函数("写文件", "write_file", 表格_写文件);
    b.完成("表格")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 行文本(行: &[Vec<值>]) -> Vec<Vec<String>> {
        行.iter()
            .map(|r| {
                r.iter()
                    .map(|v| match v {
                        值::文本(s) => s.to_string(),
                        _ => String::new(),
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn 解析基本行() {
        let 行 = 解析文本("甲,乙\n1,2\n", ',', '"');
        assert_eq!(
            行文本(&行),
            vec![
                vec!["甲".to_string(), "乙".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
    }

    #[test]
    fn 解析引号与转义() {
        let 行 = 解析文本("\"甲,乙\",\"带\"\"引号\"\"\"\n", ',', '"');
        assert_eq!(
            行文本(&行)[0],
            vec!["甲,乙".to_string(), "带\"引号\"".to_string()]
        );
    }

    #[test]
    fn 解析引号内换行() {
        let 行 = 解析文本("\"多\n行\",尾\n", ',', '"');
        assert_eq!(行文本(&行)[0][0], "多\n行");
    }

    #[test]
    fn 自定义引号() {
        let 行 = 解析文本("'甲,乙',丙\n", ',', '\'');
        assert_eq!(行文本(&行)[0][0], "甲,乙");
    }

    #[test]
    fn 转义按需加引号() {
        assert_eq!(表格_转义字段("平常", ','), "平常");
        assert_eq!(表格_转义字段("甲,乙", ','), "\"甲,乙\"");
        assert_eq!(表格_转义字段("带\"引号", ','), "\"带\"\"引号\"");
        assert_eq!(表格_转义字段(" 空格 ", ','), "\" 空格 \"");
    }
}
