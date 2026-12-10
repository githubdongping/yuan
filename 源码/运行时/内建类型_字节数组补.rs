use super::*;

/// 字节数组（`bytearray`）补齐的方法：大小写、对齐、去空白、查、转换表等。
///
/// 能直接复用字节串实现的都转给字节串（同一份逻辑、只转换首尾），
/// 只有填充字符接受整数、`fromhex`、`maketrans` 这几处才单独写。

/// 取出字节数组的内容副本。
fn 字节数组内容(实参: &[值], 英文值: &str) -> Result<Vec<u8>, 运行时错误> {
    Ok(取字节数组(实参, 英文值)?.borrow().clone())
}

/// 用字节数组包装一段字节。
fn 字节数组包装(字节: Vec<u8>) -> 值 {
    值::字节数组(Rc::new(std::cell::RefCell::new(字节)))
}

/// 把「第一个实参是字节数组」转成「第一个实参是字节串」，
/// 调用字节串的同名实现，再把结果包回字节数组。
fn 借字节串(
    虚机: &mut 虚拟机,
    实参: Vec<值>,
    实现函数: 原生函数,
) -> Result<值, 运行时错误> {
    let b = 字节数组内容(&实参, "")?;
    let mut 新实参: Vec<值> = Vec::with_capacity(实参.len());
    新实参.push(值::字节串(Rc::new(b)));
    新实参.extend(实参.into_iter().skip(1));
    match 实现函数(虚机, 新实参)? {
        值::字节串(v) => Ok(字节数组包装(v.as_ref().clone())),
        其他 => Ok(其他),
    }
}

// —— 判定（转给字节串）——

pub(crate) fn 字节数组_是否ASCII(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_是否ASCII)
}

pub(crate) fn 字节数组_小写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_小写)
}

pub(crate) fn 字节数组_大写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_大写)
}

pub(crate) fn 字节数组_只含字母数字(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_只含字母数字)
}

pub(crate) fn 字节数组_只含字母(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_只含字母)
}

pub(crate) fn 字节数组_只含数字(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_只含数字)
}

pub(crate) fn 字节数组_只含空白(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_只含空白)
}

pub(crate) fn 字节数组_词首大写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_词首大写)
}

// —— 大小写变换（转给字节串）——

pub(crate) fn 字节数组_首字母大写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_首字母大写)
}

pub(crate) fn 字节数组_转大写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_转大写)
}

pub(crate) fn 字节数组_转小写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_转小写)
}

pub(crate) fn 字节数组_大小写互换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_大小写互换)
}

pub(crate) fn 字节数组_每词首字母大写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_每词首字母大写)
}

// —— 去头去尾（转给字节串）——

pub(crate) fn 字节数组_移除前缀(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_移除前缀)
}

pub(crate) fn 字节数组_移除后缀(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_移除后缀)
}

pub(crate) fn 字节数组_去左空白(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_去左空白)
}

pub(crate) fn 字节数组_去右空白(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_去右空白)
}

pub(crate) fn 字节数组_展开制表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_展开制表)
}

pub(crate) fn 字节数组_补零(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_补零)
}

pub(crate) fn 字节数组_右索引(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_右索引)
}

// —— 对齐（转给字节串）——

pub(crate) fn 字节数组_居中(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_居中)
}

pub(crate) fn 字节数组_左对齐(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_左对齐)
}

pub(crate) fn 字节数组_右对齐(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    借字节串(虚机, 实参, 字节串_右对齐)
}

// —— 转换表与解码（本类型专属）——

pub(crate) fn 字节数组_转换表(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 实例调用 `b.转换表(源, 目标)` 时实参[0] 是 b；类调用 `字节数组.转换表(源, 目标)` 时实参[0] 就是源。
    let 偏移 = if 实参.len() >= 3 && matches!(实参.get(0), Some(值::字节数组(_))) {
        1usize
    } else {
        0usize
    };
    let 源 = 取字节串(&实参, 偏移, "maketrans")?;
    let 目标 = 取字节串(&实参, 偏移 + 1, "maketrans")?;
    if 源.len() != 目标.len() {
        return Err(运行时错误::新建(
            "ValueError",
            "maketrans：两个参数的长度必须一样",
        ));
    }
    let mut 表: Vec<u8> = (0..=255u8).collect();
    for (i, 原) in 源.iter().enumerate() {
        表[*原 as usize] = 目标[i];
    }
    Ok(值::字节串(Rc::new(表)))
}

pub(crate) fn 字节数组_翻译(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节数组内容(&实参, "translate")?;
    let 表 = 取字节串(&实参, 1, "translate")?;
    if 表.len() != 256 {
        return Err(运行时错误::新建(
            "ValueError",
            "translate：转换表必须是 256 字节",
        ));
    }
    let 结果: Vec<u8> = 数据.iter().map(|b| 表[*b as usize]).collect();
    Ok(字节数组包装(结果))
}

pub(crate) fn 字节数组_从十六进制(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 可以写成 `字节数组.从十六进制("4142")`（类方法用法），也可以写成实例调用。
    let 文本 = match 实参.get(0) {
        Some(值::文本(_)) => crate::标准库::字符串(&实参, 0)?,
        _ => crate::标准库::字符串(&实参, 1)?,
    };
    let 清理: String = 文本.chars().filter(|c| !c.is_whitespace()).collect();
    if 清理.len() % 2 != 0 {
        return Err(运行时错误::新建(
            "ValueError",
            "从十六进制：十六进制字符串长度必须是偶数",
        ));
    }
    let mut 输出 = Vec::with_capacity(清理.len() / 2);
    let 字节 = 清理.as_bytes();
    for i in (0..字节.len()).step_by(2) {
        let 片段 = std::str::from_utf8(&字节[i..i + 2]).unwrap_or("");
        match u8::from_str_radix(片段, 16) {
            Ok(v) => 输出.push(v),
            Err(_) => {
                return Err(运行时错误::新建(
                    "ValueError",
                    "从十六进制：含非十六进制字符",
                ))
            }
        }
    }
    Ok(字节数组包装(输出))
}
