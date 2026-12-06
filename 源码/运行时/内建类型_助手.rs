use super::*;

pub(crate) fn 类型错误(英文值: &str, 消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", format!("{}：{}", 英文值, 消息.into()))
}

/// 取第 `i` 个实参。
pub(crate) fn 取实参<'a>(实参: &'a [值], i: usize, 英文值: &str) -> Result<&'a 值, 运行时错误> {
    实参.get(i)
        .ok_or_else(|| 类型错误(英文值, format!("缺少第 {} 个参数", i + 1)))
}

pub(crate) fn 取文本(实参: &[值], i: usize, 英文值: &str) -> Result<String, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是文本，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取整数(实参: &[值], i: usize, 英文值: &str) -> Result<i64, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::整数(n) => Ok(*n),
        值::布尔(b) => Ok(if *b { 1 } else { 0 }),
        值::浮点(f) => Ok(*f as i64),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取列表(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<Vec<值>>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::列表(l) => Ok(l.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是列表，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

pub(crate) fn 创建(
    名称: &str,
    基准: Option<Rc<类型对象>>,
    字典: HashMap<String, 值>,
    种类: 类型种类,
) -> Result<Rc<类型对象>, 运行时错误> {
    let 基类集: Vec<Rc<类型对象>> = match 基准 {
        Some(b) => vec![b],
        None => Vec::new(),
    };
    新建类型(名称, &基类集, 字典, 种类, false)
}

/// 取出 startswith/endswith 的「前缀参数」：单个文本或文本元组/列表。
pub(crate) fn 取文本群(实参: &[值], i: usize, 英文值: &str) -> Result<Vec<String>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::文本(s) => Ok(vec![s.to_string()]),
        值::元组(t) => t
            .iter()
            .map(|项| match 项 {
                值::文本(s) => Ok(s.to_string()),
                _ => Err(类型错误(
                    英文值,
                    "元组元素应当是文本".to_string(),
                )),
            })
            .collect(),
        值::列表(l) => l
            .borrow()
            .iter()
            .map(|项| match 项 {
                值::文本(s) => Ok(s.to_string()),
                _ => Err(类型错误(
                    英文值,
                    "列表元素应当是文本".to_string(),
                )),
            })
            .collect(),
        _ => Err(类型错误(
            英文值,
            "第 2 个参数应当是文本或文本元组".to_string(),
        )),
    }
}

/// 按码位切出 startswith/endswith 的搜索范围。
pub(crate) fn 文本范围(s: &str, 实参: &[值], 英文值: &str) -> Result<(String, usize, usize), 运行时错误> {
    let 码位: Vec<char> = s.chars().collect();
    let 总 = 码位.len();
    let mut 起 = 0i64;
    let mut 止 = 总 as i64;
    if let Some(值) = 实参.get(2) {
        match 值 {
            值::整数(n) => 起 = *n,
            值::布尔(b) => 起 = if *b { 1 } else { 0 },
            _ => return Err(类型错误(英文值, "起始位置应当是整数".to_string())),
        }
    }
    if let Some(值) = 实参.get(3) {
        match 值 {
            值::整数(n) => 止 = *n,
            值::布尔(b) => 止 = if *b { 1 } else { 0 },
            _ => return Err(类型错误(英文值, "结束位置应当是整数".to_string())),
        }
    }
    if 起 < 0 {
        起 += 总 as i64;
        if 起 < 0 {
            起 = 0;
        }
    }
    if 止 < 0 {
        止 += 总 as i64;
    }
    if 起 > 总 as i64 {
        起 = 总 as i64;
    }
    if 止 > 总 as i64 {
        止 = 总 as i64;
    }
    if 止 < 起 {
        止 = 起;
    }
    let 片: String = 码位[起 as usize..止 as usize].iter().collect();
    Ok((片, 起 as usize, 止 as usize))
}

/// 在 `[起, 止)` 码位区间里查找子串，返回相对于整个字符串的码位下标。
pub(crate) fn 文本区间查找(s: &str, 实参: &[值], 英文值: &str, 从右: bool) -> Result<Option<usize>, 运行时错误> {
    let (片, 起, _) = 文本范围(s, 实参, 英文值)?;
    let p = 取文本(实参, 1, 英文值)?;
    let 字节偏移 = if 从右 {
        片.rfind(p.as_str())
    } else {
        片.find(p.as_str())
    };
    Ok(字节偏移.map(|i| 起 + 片[..i].chars().count()))
}

pub(crate) fn 编码名归一(名: &str) -> String {
    名.chars()
        .filter(|c| *c != '-' && *c != '_' && *c != ' ')
        .collect::<String>()
        .to_ascii_lowercase()
}

pub(crate) fn 取字典(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<字典>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::字典(d) => Ok(d.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字典，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取集合(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<crate::值模块::集合值>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::集合(s) => Ok(s.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是集合，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取元组(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<Vec<值>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::元组(t) => Ok(t.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是元组，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取字节串(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<Vec<u8>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::字节串(b) => Ok(b.clone()),
        值::字节数组(b) => Ok(Rc::new(b.borrow().clone())),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

/// 可选的第二个字节串参数（缺省或 `空` 都当作「没有」）。
pub(crate) fn 取可选字节串(实参: &[值], i: usize, 英文值: &str) -> Result<Option<Vec<u8>>, 运行时错误> {
    match 实参.get(i) {
        None | Some(值::空) => Ok(None),
        Some(值::字节串(b)) => Ok(Some(b.as_ref().clone())),
        Some(其他) => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

/// 可选的整数参数（缺省或 `空` 都当作「没有」）。
pub(crate) fn 取可选整数(实参: &[值], i: usize) -> Option<i64> {
    match 实参.get(i) {
        Some(值::整数(n)) => Some(*n),
        Some(值::布尔(b)) => Some(*b as i64),
        _ => None,
    }
}

pub(crate) fn 按空白分割(b: &[u8], 最大分割数: i64) -> Vec<Vec<u8>> {
    let mut 输出: Vec<Vec<u8>> = Vec::new();
    let mut i = 0usize;
    if 最大分割数 < 0 {
        while i < b.len() {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let 起点 = i;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            输出.push(b[起点..i].to_vec());
        }
        return 输出;
    }
    while i < b.len() && 输出.len() < 最大分割数 as usize {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            return 输出;
        }
        let 起点 = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        输出.push(b[起点..i].to_vec());
    }
    let 其余 = 去空白边界(&b[i..], &None, true, false);
    let 尾部值 = &b[i + 其余.0..];
    if !尾部值.is_empty() {
        输出.push(尾部值.to_vec());
    }
    输出
}

pub(crate) fn 分割片段(b: &[u8], 分隔符: &Option<Vec<u8>>, 最大分割数: i64) -> Result<Vec<Vec<u8>>, 运行时错误> {
    let 片段集 = match 分隔符 {
        None => 按空白分割(b, 最大分割数),
        Some(分隔符) => {
            if 分隔符.is_empty() {
                return Err(运行时错误::新建("ValueError", "分割：分隔符不能为空"));
            }
            let mut 输出: Vec<Vec<u8>> = Vec::new();
            let mut 当前: Vec<u8> = Vec::new();
            let mut i = 0usize;
            let mut 分割集 = 0i64;
            while i < b.len() {
                if 最大分割数 >= 0
                    && 分割集 >= 最大分割数
                    && i + 分隔符.len() <= b.len()
                    && &b[i..i + 分隔符.len()] == 分隔符.as_slice()
                {
                    当前.extend_from_slice(&b[i..]);
                    break;
                }
                if i + 分隔符.len() <= b.len() && &b[i..i + 分隔符.len()] == 分隔符.as_slice() {
                    输出.push(std::mem::take(&mut 当前));
                    分割集 += 1;
                    i += 分隔符.len();
                } else {
                    当前.push(b[i]);
                    i += 1;
                }
            }
            输出.push(当前);
            输出
        }
    };
    Ok(片段集)
}

pub(crate) fn 合并前段(mut 片段集: Vec<Vec<u8>>, 保留值: usize, 分隔符: &[u8]) -> Vec<Vec<u8>> {
    if 片段集.len() <= 保留值 {
        return 片段集;
    }
    let n = 片段集.len() - 保留值 + 1;
    let mut 头部: Vec<u8> = Vec::new();
    for (i, p) in 片段集.drain(..n).enumerate() {
        if i > 0 {
            头部.extend_from_slice(分隔符);
        }
        头部.extend_from_slice(&p);
    }
    let mut 输出 = vec![头部];
    输出.extend(片段集);
    输出
}

pub(crate) fn 分区(b: &[u8], 分隔符: &[u8], rev: bool) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let 位置 = if rev {
        在范围内查找(b, 分隔符, 0, b.len(), true)
    } else {
        查找字节(b, 分隔符)
    };
    match 位置 {
        Some(i) => (
            b[..i].to_vec(),
            分隔符.to_vec(),
            b[i + 分隔符.len()..].to_vec(),
        ),
        None => {
            if rev {
                (Vec::new(), Vec::new(), b.to_vec())
            } else {
                (b.to_vec(), Vec::new(), Vec::new())
            }
        }
    }
}

pub(crate) fn 填充(实参: &[值], 英文值: &str) -> Result<(usize, u8), 运行时错误> {
    let 宽度 = 取整数(实参, 1, 英文值)?;
    let 填充字符 = match 实参.get(2) {
        None => b' ',
        Some(值::字节串(f)) => {
            if f.len() != 1 {
                return Err(运行时错误::新建("TypeError", "填充字符必须恰好一个字节"));
            }
            f[0]
        }
        Some(其他) => {
            return Err(类型错误(英文值, format!("填充物应当是字节串，而得到「{}」", 其他.类型名())))
        }
    };
    Ok((宽度.max(0) as usize, 填充字符))
}

pub(crate) fn 取字节数组(实参: &[值], 英文值: &str) -> Result<Rc<std::cell::RefCell<Vec<u8>>>, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::字节数组(b) => Ok(b.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第一个参数应当是字节数组，而得到「{}」", 其他.类型名()),
        )),
    }
}

pub(crate) fn 取字节数组字节(实参: &[值], i: usize, 英文值: &str) -> Result<u8, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::整数(n) => {
            if *n < 0 || *n > 255 {
                Err(运行时错误::新建(
                    "ValueError",
                    format!("{}：字节必须在 0..256 之间，得到 {}", 英文值, n),
                ))
            } else {
                Ok(*n as u8)
            }
        }
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 取冻结集合(实参: &[值], 英文值: &str) -> Result<Rc<Vec<值>>, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::冻结集合(s) => Ok(s.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第一个参数应当是冻结集合，而得到「{}」", 其他.类型名()),
        )),
    }
}

pub(crate) fn 取整数参数(实参: &[值], 英文值: &str) -> Result<i64, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::整数(n) => Ok(*n),
        值::布尔(b) => Ok(if *b { 1 } else { 0 }),
        其他 => Err(类型错误(英文值, format!("应当是整数，而得到「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 取浮点数(实参: &[值], 英文值: &str) -> Result<f64, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::浮点(f) => Ok(*f),
        值::整数(n) => Ok(*n as f64),
        其他 => Err(类型错误(英文值, format!("应当是浮点数，而得到「{}」", 其他.类型名()))),
    }
}

/// 取第一个实参里的生成器。
pub(crate) fn 取生成器(实参: &[值], 英文值: &str) -> Result<Rc<std::cell::RefCell<crate::虚拟机::生成器对象>>, 运行时错误> {
    match 实参.first() {
        Some(值::生成器(g)) => Ok(g.clone()),
        _ => Err(类型错误(英文值, "只能对生成器调用")),
    }
}

pub(crate) fn 十进制十的幂(k: u32) -> Option<i128> {
    let mut v: i128 = 1;
    let mut i = k;
    while i > 0 {
        v = v.checked_mul(10)?;
        i -= 1;
    }
    Some(v)
}

/// 解析格式字符串（`B`、`<H`、`>i` 等），返回（归一化格式, 元素大小）。
pub(crate) fn 解析_内存视图格式(fmt: &str) -> Result<(Rc<str>, usize), 运行时错误> {
    let mut 迭代项 = fmt.chars();
    let mut 前缀: Option<char> = None;
    let c = match 迭代项.next() {
        Some(p @ ('<' | '>' | '!' | '=' | '@')) => {
            前缀 = Some(p);
            迭代项.next()
        }
        Some(c) => Some(c),
        None => None,
    };
    let c = match c {
        Some(c) => c,
        None => return Err(运行时错误::新建("ValueError", "内存视图格式不能为空")),
    };
    let 大小 = match c {
        'b' | 'B' | 'c' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'l' | 'L' | 'f' => 4,
        'q' | 'Q' | 'd' => 8,
        _ => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("内存视图不支持格式字符 “{}”", c),
            ))
        }
    };
    let 已规范 = match 前缀 {
        Some(p) if p != '=' && p != '@' => format!("{}{}", p, c),
        _ => c.to_string(),
    };
    Ok((Rc::from(已规范.as_str()), 大小))
}

/// 取出描述符实例字典里保存的「函数」。
pub(crate) fn 描述符函数(v: &值) -> Option<值> {
    match v {
        值::实例(i) => i.borrow().字典字段.borrow().get("函数").cloned(),
        _ => None,
    }
}
