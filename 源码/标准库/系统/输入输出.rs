// 输入输出（io）模块：内存里的文本/字节缓冲（StringIO / BytesIO 子集）。

use super::*;
pub(crate) fn 输入输出新建(种类2: &str) -> 值 {
    let mut d = 字典::新建();
    d.插入(文本值(种类2), 值::布尔(true));
    d.插入(文本值("数据"), 文本值(""));
    d.插入(文本值("字节数据"), 值::字节串(std::rc::Rc::new(Vec::new())));
    d.插入(文本值("位置"), 值::整数(0));
    d.插入(文本值("关闭"), 值::布尔(false));
    值::新建字典(d)
}

/// 取出字典字段。
pub(crate) fn 输入输出取(d: &std::rc::Rc<std::cell::RefCell<字典>>, 键: &str) -> Option<值> {
    d.borrow().取(&文本值(键)).cloned()
}

/// 写入字典字段。
pub(crate) fn 输入输出写入(d: &std::rc::Rc<std::cell::RefCell<字典>>, 键: &str, v: 值) {
    d.borrow_mut().插入(文本值(键), v);
}

pub(crate) fn 输入输出缓冲(实参: &[值], 英文值: &str) -> Result<std::rc::Rc<std::cell::RefCell<字典>>, 运行时错误> {
    match 实参.first() {
        Some(值::字典(d)) => Ok(d.clone()),
        None => Err(运行时错误::新建("TypeError", format!("{}() 缺少缓冲对象", 英文值))),
        Some(其他) => Err(运行时错误::新建(
            "TypeError",
            format!("{}() 的第一个参数必须是缓冲对象，收到「{}」", 英文值, 其他.类型名()),
        )),
    }
}

pub(crate) fn 输入输出取文本(d: &std::rc::Rc<std::cell::RefCell<字典>>) -> String {
    match 输入输出取(d, "数据") {
        Some(值::文本(s)) => s.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn 输入输出取字节(d: &std::rc::Rc<std::cell::RefCell<字典>>) -> Vec<u8> {
    match 输入输出取(d, "字节数据") {
        Some(值::字节串(b)) => b.as_ref().clone(),
        _ => Vec::new(),
    }
}

pub(crate) fn 输入输出是否关闭(d: &std::rc::Rc<std::cell::RefCell<字典>>) -> bool {
    matches!(输入输出取(d, "关闭"), Some(值::布尔(true)))
}

pub(crate) fn 输入输出检查(d: &std::rc::Rc<std::cell::RefCell<字典>>) -> Result<(), 运行时错误> {
    if 输入输出是否关闭(d) {
        return Err(运行时错误::新建("ValueError", "对已关闭的缓冲进行读写"));
    }
    Ok(())
}

pub(crate) fn 字符串缓冲构造(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(输入输出新建("文本"))
}

pub(crate) fn 字节缓冲构造(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(输入输出新建("字节"))
}

pub(crate) fn 输入输出写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "write")?;
    输入输出检查(&d)?;
    let v = 实参
        .get(1)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "write() 缺少内容"))?;
    let n: i64 = if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let s = match &v {
            值::文本(s) => s.to_string(),
            其他 => 虚机.转文本(其他)?,
        };
        let 计数 = s.chars().count() as i64;
        let mut 缓冲 = 输入输出取文本(&d);
        缓冲.push_str(&s);
        输入输出写入(&d, "数据", 文本值(&缓冲));
        计数
    } else {
        let b = match &v {
            值::字节串(b) => b.as_ref().clone(),
            值::字节数组(b) => b.borrow().clone(),
            其他 => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("字节缓冲只能写字节，收到「{}」", 其他.类型名()),
                ))
            }
        };
        let mut 缓冲 = 输入输出取字节(&d);
        缓冲.extend_from_slice(&b);
        输入输出写入(&d, "字节数据", 值::字节串(std::rc::Rc::new(缓冲)));
        b.len() as i64
    };
    let 当前 = match 输入输出取(&d, "位置") {
        Some(值::整数(x)) => x,
        _ => 0,
    };
    输入输出写入(&d, "位置", 值::整数(当前 + n));
    Ok(值::整数(n))
}

pub(crate) fn 输入输出取值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "getvalue")?;
    let _ = 虚机;
    if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        Ok(文本值(&输入输出取文本(&d)))
    } else {
        Ok(值::字节串(std::rc::Rc::new(输入输出取字节(&d))))
    }
}

pub(crate) fn 输入输出位置(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "tell")?;
    match 输入输出取(&d, "位置") {
        Some(值::整数(n)) => Ok(值::整数(n)),
        _ => Ok(值::整数(0)),
    }
}

pub(crate) fn 输入输出查找(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "seek")?;
    输入输出检查(&d)?;
    let 位置 = match 实参.get(1) {
        Some(值::整数(n)) => *n,
        _ => return Err(运行时错误::新建("TypeError", "seek() 需要整数位置")),
    };
    输入输出写入(&d, "位置", 值::整数(位置));
    Ok(值::整数(位置))
}

pub(crate) fn 输入输出读(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "read")?;
    输入输出检查(&d)?;
    let _ = 虚机;
    let 起点 = match 输入输出取(&d, "位置") {
        Some(值::整数(n)) => n.max(0) as usize,
        _ => 0,
    };
    let 限制 = match 实参.get(1) {
        Some(值::整数(n)) => Some((*n).max(0) as usize),
        _ => None,
    };
    if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let 缓冲: Vec<char> = 输入输出取文本(&d).chars().collect();
        let 结束 = match 限制 {
            Some(n) => (起点 + n).min(缓冲.len()),
            None => 缓冲.len(),
        };
        let 输出: String = 缓冲[起点.min(缓冲.len())..结束].iter().collect();
        输入输出写入(&d, "位置", 值::整数(结束 as i64));
        Ok(文本值(&输出))
    } else {
        let 缓冲 = 输入输出取字节(&d);
        let 结束 = match 限制 {
            Some(n) => (起点 + n).min(缓冲.len()),
            None => 缓冲.len(),
        };
        let 输出 = 缓冲[起点.min(缓冲.len())..结束].to_vec();
        输入输出写入(&d, "位置", 值::整数(结束 as i64));
        Ok(值::字节串(std::rc::Rc::new(输出)))
    }
}

pub(crate) fn 输入输出读行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "readline")?;
    输入输出检查(&d)?;
    let _ = 虚机;
    let 起点 = match 输入输出取(&d, "位置") {
        Some(值::整数(n)) => n.max(0) as usize,
        _ => 0,
    };
    if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let 缓冲: Vec<char> = 输入输出取文本(&d).chars().collect();
        let s = 起点.min(缓冲.len());
        let mut i = s;
        while i < 缓冲.len() && 缓冲[i] != '\n' {
            i += 1;
        }
        if i < 缓冲.len() {
            i += 1;
        }
        let 输出: String = 缓冲[s..i].iter().collect();
        输入输出写入(&d, "位置", 值::整数(i as i64));
        Ok(文本值(&输出))
    } else {
        let 缓冲 = 输入输出取字节(&d);
        let s = 起点.min(缓冲.len());
        let mut i = s;
        while i < 缓冲.len() && 缓冲[i] != b'\n' {
            i += 1;
        }
        if i < 缓冲.len() {
            i += 1;
        }
        let 输出 = 缓冲[s..i].to_vec();
        输入输出写入(&d, "位置", 值::整数(i as i64));
        Ok(值::字节串(std::rc::Rc::new(输出)))
    }
}

pub(crate) fn 输入输出关闭(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "close")?;
    let _ = 虚机;
    输入输出写入(&d, "关闭", 值::布尔(true));
    Ok(值::空)
}

pub(crate) fn 输入输出已关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "closed")?;
    Ok(值::布尔(输入输出是否关闭(&d)))
}

pub(crate) fn 建输入输出() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("字符串缓冲", "StringIO", 字符串缓冲构造);
    b.函数("字节缓冲", "BytesIO", 字节缓冲构造);
    b.函数("写", "write", 输入输出写);
    b.函数("取", "read", 输入输出读);
    b.函数("取行", "readline", 输入输出读行);
    b.函数("取全部", "getvalue", 输入输出取值);
    b.函数("查找", "seek", 输入输出查找);
    b.函数("位置", "tell", 输入输出位置);
    b.函数("关闭", "close", 输入输出关闭);
    b.函数("是否关闭", "closed", 输入输出已关闭);
    b.完成("输入输出")
}
