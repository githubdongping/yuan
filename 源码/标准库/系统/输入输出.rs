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

/// 当前位置（越界归零，不会小于 0）。
fn 当前位(d: &std::rc::Rc<std::cell::RefCell<字典>>) -> usize {
    match 输入输出取(d, "位置") {
        Some(值::整数(x)) => x.max(0) as usize,
        _ => 0,
    }
}

pub(crate) fn 输入输出写(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "write")?;
    输入输出检查(&d)?;
    let v = 实参
        .get(1)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", "write() 缺少内容"))?;
    let n = 写入一个(虚机, &d, &v)?;
    Ok(值::整数(n))
}

/// `write` 的真正实现，`writelines` 也走这里。
fn 写入一个(
    虚机: &mut 虚拟机,
    d: &std::rc::Rc<std::cell::RefCell<字典>>,
    v: &值,
) -> Result<i64, 运行时错误> {
    let 起点 = 当前位(d);
    let n: i64 = if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let s = match &v {
            值::文本(s) => s.to_string(),
            其他 => 虚机.转文本(其他)?,
        };
        let 计数 = s.chars().count() as i64;
        // 按 CPython 的语义：**从当前位置覆盖**，不够长就往后补。
        let mut 缓冲: Vec<char> = 输入输出取文本(d).chars().collect();
        while 缓冲.len() < 起点 {
            缓冲.push('\0');
        }
        for (i, 字符) in s.chars().enumerate() {
            let 位 = 起点 + i;
            if 位 < 缓冲.len() {
                缓冲[位] = 字符;
            } else {
                缓冲.push(字符);
            }
        }
        let 文本: String = 缓冲.into_iter().collect();
        输入输出写入(d, "数据", 文本值(&文本));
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
        let mut 缓冲 = 输入输出取字节(d);
        while 缓冲.len() < 起点 {
            缓冲.push(0);
        }
        for (i, 字节) in b.iter().enumerate() {
            let 位 = 起点 + i;
            if 位 < 缓冲.len() {
                缓冲[位] = *字节;
            } else {
                缓冲.push(*字节);
            }
        }
        输入输出写入(d, "字节数据", 值::字节串(std::rc::Rc::new(缓冲)));
        b.len() as i64
    };
    输入输出写入(d, "位置", 值::整数((起点 as i64) + n));
    Ok(n)
}

/// `readlines()`：从当前位置读到底，按行切开（保留行尾换行）。
pub(crate) fn 输入输出读全部行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "readlines")?;
    输入输出检查(&d)?;
    let 起点 = 当前位(&d);
    let mut 行: Vec<值> = Vec::new();
    if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let 缓冲: Vec<char> = 输入输出取文本(&d).chars().collect();
        let 尾 = 缓冲[起点.min(缓冲.len())..].to_vec();
        let mut 当前 = String::new();
        for 字符 in 尾 {
            当前.push(字符);
            if 字符 == '\n' {
                行.push(文本值(&当前));
                当前.clear();
            }
        }
        if !当前.is_empty() {
            行.push(文本值(&当前));
        }
        let 新位 = 缓冲.len();
        输入输出写入(&d, "位置", 值::整数(新位 as i64));
    } else {
        let 缓冲 = 输入输出取字节(&d);
        let 尾 = 缓冲[起点.min(缓冲.len())..].to_vec();
        let mut 当前: Vec<u8> = Vec::new();
        for 字节 in 尾 {
            当前.push(字节);
            if 字节 == b'\n' {
                行.push(值::字节串(std::rc::Rc::new(当前.clone())));
                当前.clear();
            }
        }
        if !当前.is_empty() {
            行.push(值::字节串(std::rc::Rc::new(当前)));
        }
        let 新位 = 缓冲.len();
        输入输出写入(&d, "位置", 值::整数(新位 as i64));
    }
    Ok(值::新建列表(行))
}

/// `writelines(行列表)`：逐条写，返回空值。
pub(crate) fn 输入输出写多行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "writelines")?;
    输入输出检查(&d)?;
    let 行列表 = match 实参.get(1) {
        Some(值::列表(l)) => l.borrow().clone(),
        Some(值::元组(t)) => t.as_ref().clone(),
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("writelines() 需要列表，收到「{}」", 其他.类型名()),
            ))
        }
        None => return Err(运行时错误::新建("TypeError", "writelines() 缺少内容")),
    };
    for 行 in 行列表 {
        写入一个(虚机, &d, &行)?;
    }
    Ok(值::空)
}

/// `truncate([大小])`：截到指定字节/字符数（缺省 = 当前位置），返回新长度。
pub(crate) fn 输入输出截断(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "truncate")?;
    输入输出检查(&d)?;
    let 目标 = match 实参.get(1) {
        Some(值::整数(n)) => (*n).max(0) as usize,
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("truncate() 的大小得是整数，收到「{}」", 其他.类型名()),
            ))
        }
        None => 当前位(&d),
    };
    if matches!(输入输出取(&d, "文本"), Some(值::布尔(true))) {
        let 缓冲: Vec<char> = 输入输出取文本(&d).chars().collect();
        let 新: String = 缓冲.into_iter().take(目标).collect();
        输入输出写入(&d, "数据", 文本值(&新));
    } else {
        let mut 缓冲 = 输入输出取字节(&d);
        缓冲.truncate(目标);
        输入输出写入(&d, "字节数据", 值::字节串(std::rc::Rc::new(缓冲)));
    }
    输入输出写入(&d, "位置", 值::整数(目标 as i64));
    Ok(值::整数(目标 as i64))
}

/// `flush()`：内存缓冲没有要刷的东西，直接返回空值（对齐 CPython 的接口）。
pub(crate) fn 输入输出刷新(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "flush")?;
    输入输出检查(&d)?;
    Ok(值::空)
}

/// `readable()` / `writable()` / `seekable()`：内存缓冲全都是真。
pub(crate) fn 输入输出总是真(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 输入输出缓冲(&实参, "readable")?;
    输入输出检查(&d)?;
    Ok(值::布尔(true))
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
    b.函数("取全部行", "readlines", 输入输出读全部行)
        .函数("写多行", "writelines", 输入输出写多行)
        .函数("截断", "truncate", 输入输出截断)
        .函数("刷新", "flush", 输入输出刷新)
        .函数("是否可读", "readable", 输入输出总是真)
        .函数("是否可写", "writable", 输入输出总是真)
        .函数("是否可查找", "seekable", 输入输出总是真);
    b.函数("关闭", "close", 输入输出关闭);
    b.函数("是否关闭", "closed", 输入输出已关闭);
    b.完成("输入输出")
}
