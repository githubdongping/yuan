use super::*;

#[derive(Clone)]
pub(crate) struct 数据库表 {
    列数: Vec<String>,
    行数: Vec<Vec<值>>,
}

#[derive(Clone, Default)]
pub(crate) struct 数据库状态 {
    表集: Vec<(String, 数据库表)>,
}

thread_local! {
    static 数据库状态: std::cell::RefCell<Vec<(String, 数据库状态)>> =
        std::cell::RefCell::new(Vec::new());
}

pub(crate) fn 数据库分词(SQL语句: &str) -> Vec<String> {
    let mut 输出: Vec<String> = Vec::new();
    let mut 当前 = String::new();
    for 字符 in SQL语句.chars() {
        if 字符.is_whitespace() || 字符 == ',' || 字符 == '(' || 字符 == ')' {
            if !当前.is_empty() {
                输出.push(当前.clone());
                当前.clear();
            }
        } else {
            当前.push(字符);
        }
    }
    if !当前.is_empty() {
        输出.push(当前);
    }
    输出
}

pub(crate) fn 数据库值(记号值: &str) -> 值 {
    if let Ok(i) = 记号值.parse::<i64>() {
        值::整数(i)
    } else {
        文本值(记号值)
    }
}

pub(crate) fn 数据行相等(行项: &[值], 列数: &[String], cond_col: &str, cond_val: &值) -> bool {
    match 列数.iter().position(|c| c == cond_col) {
        Some(i) => 行项.get(i).map(|v| v == cond_val).unwrap_or(false),
        None => false,
    }
}

/// 数据库里可排序/可比较的严格顺序：整数、浮点、文本、布尔。
pub(crate) fn 数据库比较(a: &值, b: &值) -> Option<std::cmp::Ordering> {
    
    match (a, b) {
        (值::整数(x), 值::整数(y)) => Some(x.cmp(y)),
        (值::文本(x), 值::文本(y)) => Some(x.as_ref().cmp(y.as_ref())),
        (值::浮点(x), 值::浮点(y)) => x.partial_cmp(y),
        (值::布尔(x), 值::布尔(y)) => Some(x.cmp(y)),
        (值::整数(x), 值::浮点(y)) => (*x as f64).partial_cmp(y),
        (值::浮点(x), 值::整数(y)) => x.partial_cmp(&(*y as f64)),
        _ => None,
    }
}

/// 行是否满足 `列 运算符 值`；未知运算符视为不匹配。
pub(crate) fn 数据库满足(行项: &[值], 列数: &[String], 列: &str, 运算符: &str, 值2: &值) -> bool {
    use std::cmp::Ordering;
    let 序 = match 列数.iter().position(|c| c == 列) {
        Some(i) => match 行项.get(i) {
            Some(v) => 数据库比较(v, 值2),
            None => return false,
        },
        None => return false,
    };
    match 运算符 {
        "=" | "==" => 行项
            .get(列数.iter().position(|c| c == 列).unwrap_or(0))
            .map(|v| v == 值2)
            .unwrap_or(false),
        "!=" | "<>" => !行项
            .get(列数.iter().position(|c| c == 列).unwrap_or(0))
            .map(|v| v == 值2)
            .unwrap_or(false),
        ">" => 序 == Some(Ordering::Greater),
        "<" => 序 == Some(Ordering::Less),
        ">=" => matches!(序, Some(Ordering::Greater) | Some(Ordering::Equal)),
        "<=" => matches!(序, Some(Ordering::Less) | Some(Ordering::Equal)),
        _ => false,
    }
}

pub(crate) fn 数据库执行语句(状态值: &mut 数据库状态, SQL语句: &str) -> Result<值, 运行时错误> {
    let 记号集 = 数据库分词(SQL语句);
    if 记号集.is_empty() {
        return Ok(值::空);
    }
    match 记号集[0].as_str() {
        "建表" | "CREATE" => {
            if 记号集.len() < 3 {
                return Err(运行时错误::新建("值错误", "建表 语法：建表 表名 (列1, 列2, ...)"));
            }
            let 名称 = 记号集[1].clone();
            let 列数: Vec<String> = 记号集[2..].to_vec();
            状态值.表集.retain(|(n, _)| *n != 名称);
            状态值.表集.push((
                名称,
                数据库表 {
                    列数,
                    行数: Vec::new(),
                },
            ));
            Ok(值::空)
        }
        "插入" | "INSERT" => {
            if 记号集.len() < 4 {
                return Err(运行时错误::新建("值错误", "插入 语法：插入 表名 (列1, 列2) 值 (v1, v2)"));
            }
            let 名称 = 记号集[1].clone();
            let mut 列集: Vec<String> = Vec::new();
            let mut i = 2usize;
            while i < 记号集.len() && 记号集[i] != "值" && 记号集[i] != "VALUES" && 记号集[i] != "values" {
                列集.push(记号集[i].clone());
                i += 1;
            }
            i += 1;
            let 值集: Vec<值> = 记号集[i..].iter().map(|t| 数据库值(t)).collect();
            let 表 = 状态值
                .表集
                .iter_mut()
                .find(|(n, _)| *n == 名称)
                .ok_or_else(|| 运行时错误::新建("值错误", format!("没有表 “{}”", 名称)))?
                .1
                .clone();
            let mut 行项: Vec<值> = vec![值::空; 表.列数.len()];
            for (k, c) in 列集.iter().enumerate() {
                if let Some(下标) = 表.列数.iter().position(|x| x == c) {
                    if let Some(v) = 值集.get(k) {
                        行项[下标] = v.clone();
                    }
                }
            }
            for (n, t) in 状态值.表集.iter_mut() {
                if *n == 名称 {
                    t.行数.push(行项.clone());
                }
            }
            Ok(值::空)
        }
        "查询" | "SELECT" => {
            let mut 列集: Vec<String> = Vec::new();
            let mut i = 1usize;
            while i < 记号集.len() && 记号集[i] != "从" && 记号集[i] != "FROM" && 记号集[i] != "from" {
                列集.push(记号集[i].clone());
                i += 1;
            }
            i += 1;
            if i >= 记号集.len() {
                return Err(运行时错误::新建("值错误", "查询 缺少表名"));
            }
            let 名称 = 记号集[i].clone();
            i += 1;
            let mut 条件: Option<(String, String, 值)> = None;
            let mut 排序: Option<(String, bool)> = None;
            while i < 记号集.len() {
                let 词 = 记号集[i].as_str();
                if matches!(词, "排序" | "顺序" | "ORDER" | "order") {
                    i += 1;
                    if i < 记号集.len() && matches!(记号集[i].as_str(), "BY" | "by") {
                        i += 1;
                    }
                    if i >= 记号集.len() {
                        // `查询 列 从 表 列 运算符 值 排序`：按条件列排序
                        if let Some((c, _, _)) = &条件 {
                            排序 = Some((c.clone(), false));
                            break;
                        }
                        return Err(运行时错误::新建("值错误", "排序 缺少列名"));
                    }
                    let 列 = 记号集[i].clone();
                    i += 1;
                    let mut 降序 = false;
                    if i < 记号集.len() {
                        match 记号集[i].as_str() {
                            "降序" | "DESC" | "desc" => {
                                降序 = true;
                                i += 1;
                            }
                            "升序" | "ASC" | "asc" => {
                                i += 1;
                            }
                            _ => {}
                        }
                    }
                    排序 = Some((列, 降序));
                } else if i + 1 < 记号集.len()
                    && matches!(记号集[i + 1].as_str(), "排序" | "顺序" | "ORDER" | "order")
                {
                    // `查询 列 从 表 列名 排序`（列名在前、排序词在后）
                    排序 = Some((记号集[i].clone(), false));
                    i += 2;
                    if i < 记号集.len() && matches!(记号集[i].as_str(), "降序" | "DESC" | "desc") {
                        排序 = 排序.map(|(c, _)| (c, true));
                        i += 1;
                    }
                } else if i + 2 < 记号集.len()
                    && matches!(
                        记号集[i + 1].as_str(),
                        "=" | "==" | "!=" | "<>" | ">" | "<" | ">=" | "<="
                    )
                {
                    条件 = Some((
                        记号集[i].clone(),
                        记号集[i + 1].clone(),
                        数据库值(&记号集[i + 2]),
                    ));
                    i += 3;
                } else {
                    return Err(运行时错误::新建(
                        "值错误",
                        format!("查询：无法理解的条件 “{}”", 词),
                    ));
                }
            }
            let 表 = 状态值
                .表集
                .iter()
                .find(|(n, _)| *n == 名称)
                .ok_or_else(|| 运行时错误::新建("值错误", format!("没有表 “{}”", 名称)))?
                .1
                .clone();
            let mut 选中: Vec<Vec<值>> = Vec::new();
            for 行项 in &表.行数 {
                let 保留值 = match &条件 {
                    Some((c, 运算符, v)) => 数据库满足(行项, &表.列数, c, 运算符, v),
                    None => true,
                };
                if 保留值 {
                    选中.push(行项.clone());
                }
            }
            if let Some((列, 降序)) = &排序 {
                if let Some(序) = 表.列数.iter().position(|c| c == 列) {
                    选中.sort_by(|a, b| {
                        let o = match (a.get(序), b.get(序)) {
                            (Some(x), Some(y)) => {
                                数据库比较(x, y).unwrap_or(std::cmp::Ordering::Equal)
                            }
                            _ => std::cmp::Ordering::Equal,
                        };
                        if *降序 {
                            o.reverse()
                        } else {
                            o
                        }
                    });
                }
            }
            let mut 行数: Vec<值> = Vec::new();
            for 行项 in &选中 {
                if 列集.len() == 1 && (列集[0] == "*" || 列集[0] == "全部") {
                    行数.push(值::新建列表(行项.clone()));
                } else {
                    let mut 输出值行项: Vec<值> = Vec::new();
                    for c in &列集 {
                        if let Some(下标) = 表.列数.iter().position(|x| x == c) {
                            输出值行项.push(行项.get(下标).cloned().unwrap_or(值::空));
                        }
                    }
                    行数.push(值::新建列表(输出值行项));
                }
            }
            Ok(值::新建列表(行数))
        }
        "更新" | "UPDATE" => {
            if 记号集.len() < 4 {
                return Err(运行时错误::新建("值错误", "更新 语法：更新 表名 设 列 = 值 ..."));
            }
            let 名称 = 记号集[1].clone();
            let mut i = 2usize;
            if 记号集[i] == "设" || 记号集[i] == "SET" || 记号集[i] == "set" {
                i += 1;
            }
            let mut 赋值集: Vec<(String, 值)> = Vec::new();
            let mut 条件: Option<(String, 值)> = None;
            while i < 记号集.len() {
                if i + 2 < 记号集.len() && 记号集[i + 1] == "=" {
                    // 判断这是赋值还是条件：条件出现在「赋值之后」的最后一个三元组。
                    if i + 3 >= 记号集.len() {
                        条件 = Some((记号集[i].clone(), 数据库值(&记号集[i + 2])));
                        break;
                    } else {
                        赋值集.push((记号集[i].clone(), 数据库值(&记号集[i + 2])));
                        i += 3;
                    }
                } else {
                    i += 1;
                }
            }
            for (n, t) in 状态值.表集.iter_mut() {
                if *n == 名称 {
                    for 行项 in t.行数.iter_mut() {
                        let 保留值 = match &条件 {
                            Some((c, v)) => 数据行相等(行项, &t.列数, c, v),
                            None => true,
                        };
                        if 保留值 {
                            for (c, v) in &赋值集 {
                                if let Some(下标) = t.列数.iter().position(|x| x == c) {
                                    行项[下标] = v.clone();
                                }
                            }
                        }
                    }
                }
            }
            Ok(值::空)
        }
        "表名" | "TABLES" | "tables" => {
            let 名称集: Vec<值> = 状态值
                .表集
                .iter()
                .map(|(n, _)| 文本值(n.clone()))
                .collect();
            Ok(值::新建列表(名称集))
        }
        "清空" | "DROP" | "drop" => {
            if 记号集.len() >= 2 {
                let 名称 = 记号集[1].clone();
                状态值.表集.retain(|(n, _)| *n != 名称);
            }
            Ok(值::空)
        }
        "删除" | "DELETE" | "delete" => {
            if 记号集.len() < 2 {
                return Err(运行时错误::新建("值错误", "删除 语法：删除 表名 列 运算符 值"));
            }
            let 名称 = 记号集[1].clone();
            let mut i = 2usize;
            if i < 记号集.len() && matches!(记号集[i].as_str(), "从" | "FROM" | "from") {
                i += 1;
            }
            let mut 条件: Option<(String, String, 值)> = None;
            if i + 2 < 记号集.len()
                && matches!(
                    记号集[i + 1].as_str(),
                    "=" | "==" | "!=" | "<>" | ">" | "<" | ">=" | "<="
                )
            {
                条件 = Some((
                    记号集[i].clone(),
                    记号集[i + 1].clone(),
                    数据库值(&记号集[i + 2]),
                ));
            } else if i < 记号集.len() {
                return Err(运行时错误::新建(
                    "值错误",
                    format!("删除：无法理解的条件 “{}”", 记号集[i]),
                ));
            }
            for (n, t) in 状态值.表集.iter_mut() {
                if *n == 名称 {
                    let 列数 = t.列数.clone();
                    t.行数.retain(|行项| match &条件 {
                        Some((c, 运算符, v)) => !数据库满足(行项, &列数, c, 运算符, v),
                        None => false,
                    });
                }
            }
            Ok(值::空)
        }
        其他 => Err(运行时错误::新建(
            "值错误",
            format!("不支持的 SQL 语句 “{}”", 其他),
        )),
    }
}

pub(crate) fn 建数据库() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("连接", "connect", 数据库连接)
        .函数("执行", "execute", 数据库执行)
        .函数("表名", "tables", 数据库表名);
    b.完成("数据库")
}

pub(crate) fn 数据库连接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => ":内存:".to_string(),
    };
    let 已有值 = 数据库状态.with(|c| c.borrow().iter().any(|(n, _)| *n == 名称));
    if !已有值 {
        数据库状态.with(|c| c.borrow_mut().push((名称.clone(), 数据库状态::default())));
    }
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("名字"), 文本值(名称));
    Ok(值::新建字典(d))
}

pub(crate) fn 数据库名字(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    match 取实参(实参, i)? {
        值::字典(d) => match d.borrow().取(&文本值("名字")) {
            Some(值::文本(s)) => Ok(s.to_string()),
            _ => Err(运行时错误::新建("TypeError", "数据库连接缺少名字")),
        },
        值::文本(s) => Ok(s.to_string()),
        _ => Err(运行时错误::新建("TypeError", "需要一个数据库连接")),
    }
}

pub(crate) fn 数据库执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 数据库名字(&实参, 0)?;
    let SQL语句 = 字符串(&实参, 1)?;
    数据库状态.with(|c| {
        let mut 状态集 = c.borrow_mut();
        let 状态值 = 状态集
            .iter_mut()
            .find(|(n, _)| *n == 名称)
            .ok_or_else(|| 运行时错误::新建("值错误", "连接已经失效"))?;
        数据库执行语句(&mut 状态值.1, &SQL语句)
    })
}

pub(crate) fn 数据库表名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 数据库名字(&实参, 0)?;
    数据库状态.with(|c| {
        let 状态集 = c.borrow();
        let 状态值 = 状态集
            .iter()
            .find(|(n, _)| *n == 名称)
            .ok_or_else(|| 运行时错误::新建("值错误", "连接已经失效"))?;
        let 名称集: Vec<值> = 状态值
            .1
            .表集
            .iter()
            .map(|(n, _)| 文本值(n.clone()))
            .collect();
        Ok(值::新建列表(名称集))
    })
}
