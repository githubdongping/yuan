//! 内建函数：命名空间、标识、注解与码位。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 变量(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.first() {
        None => 局部变量(虚机, 实参),
        Some(值::字典(d)) => Ok(值::字典(d.clone())),
        Some(值::实例(实例)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = 实例
                .borrow()
                .字典字段
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(值::类型(t)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = t.成员快照();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(其他) => Err(类型错误(format!(
            "变量() 不支持「{}」",
            其他.类型名()
        ))),
    }
}

/// 对象的标识：能拿到 `Rc` 指针的就用指针地址，其余用内容哈希（甲④：走 `值::标识指针`）。
pub(crate) fn 标识值(v: &值) -> i64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    if let Some(地址) = v.标识指针() {
        return 地址 as i64;
    }
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish() as i64
}

pub(crate) fn 标识(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参
        .first()
        .ok_or_else(|| 类型错误("标识() 需要一个参数"))?;
    Ok(值::整数(标识值(v)))
}

pub(crate) fn 全局变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = 虚机
        .解释器
        .全局变量表
        .borrow()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

pub(crate) fn 局部变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = match 虚机.线程.帧列表.last() {
        Some(f) if f.代码.名称 != "<模块>" => f
            .代码
            .变量名表
            .iter()
            .cloned()
            .zip(f.局部.iter().cloned())
            .collect(),
        _ => 虚机
            .解释器
            .全局变量表
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

pub(crate) fn 收集类名(类: &Rc<crate::类型对象::类型对象>, 输出: &mut Vec<String>) {
    for t in 类.方法解析顺序.borrow().iter() {
        输出.extend(t.成员快照().into_iter().map(|(k, _)| k));
    }
}

pub(crate) fn 切片(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选项 = |v: Option<&值>| -> Option<Box<值>> {
        match v {
            None | Some(值::空) => None,
            Some(v) => Some(Box::new(v.clone())),
        }
    };
    if 实参.len() > 3 {
        return Err(类型错误("切片() 最多三个参数"));
    }
    Ok(值::新建切片(
        选项(实参.first()),
        选项(实参.get(1)),
        选项(实参.get(2)),
    ))
}

pub(crate) fn 码位(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let 文本 = match 取实参(&实参, 0, "ord")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("码位() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let mut 字符 = 文本.chars();
    match (字符.next(), 字符.next()) {
        (Some(c), None) => Ok(值::整数(c as i64)),
        _ => Err(类型错误(format!("码位() 需要一个字符，而不是 {} 个", 文本.chars().count()))),
    }
}

pub(crate) fn 转进制(mut n: u64, 基准: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let 数字集 = b"0123456789abcdef";
    let mut 缓冲: Vec<u8> = Vec::new();
    while n > 0 {
        缓冲.push(数字集[(n % 基准 as u64) as usize]);
        n /= 基准 as u64;
    }
    缓冲.reverse();
    String::from_utf8(缓冲).unwrap_or_default()
}

pub(crate) fn 整数进制文本(虚机: &mut 虚拟机, 实参: Vec<值>, 前缀: &str, 进制: u32, radix_base: &str) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, radix_base)? {
        值::整数(n) => *n,
        值::布尔(b) => *b as i64,
        其他 => return Err(类型错误(format!("{}()：不支持「{}」", radix_base, 其他.类型名()))),
    };
    let 负向值 = n < 0;
    let abs = if 负向值 { (n as i128).unsigned_abs() as u64 } else { n as u64 };
    let 文本2 = format!("{}{}{}", if 负向值 { "-" } else { "" }, 前缀, 转进制(abs, 进制));
    Ok(值::文本(Rc::from(文本2)))
}

pub(crate) fn 取十六进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0x", 16, "hex")
}

pub(crate) fn 取八进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0o", 8, "oct")
}

pub(crate) fn 取二进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0b", 2, "bin")
}

pub(crate) fn 字符转码点(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    match 取实参(&实参, 0, "ord")? {
        值::文本(s) => {
            let mut 迭代项 = s.chars();
            match (迭代项.next(), 迭代项.next()) {
                (Some(c), None) => Ok(值::整数(c as i64)),
                _ => Err(类型错误("序号()：参数必须是单个字符")),
            }
        }
        其他 => Err(类型错误(format!("序号()：不支持「{}」", 其他.类型名()))),
    }
}

pub(crate) fn 码点转字符(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, "chr")? {
        值::整数(n) => *n,
        其他 => return Err(类型错误(format!("字符()：不支持「{}」", 其他.类型名()))),
    };
    match char::from_u32(n as u32) {
        Some(c) => Ok(文本值(c.to_string())),
        None => Err(运行时错误::新建(
            "ValueError",
            format!("字符()：{} 不是合法的字符编码", n),
        )),
    }
}

pub(crate) fn 注解(虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    // CPython：模块级 `__annotations__` 是字典；这里返回注解表的快照。
    let mut d = 字典::新建();
    for (k, v) in 虚机.解释器.注解表.条目.iter() {
        if let 值::文本(名) = k {
            d.插入(值::文本(Rc::from(名.as_ref())), v.clone());
        }
    }
    Ok(值::新建字典(d))
}

/// 内部用：`注解记录(注解, 名称)`，编译器在 `x: T` 后发一条。
pub(crate) fn 注解记录(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        _ => return Err(类型错误("__记录注解__ 的名字必须是文本")),
    };
    let 注解值 = 实参
        .get(1)
        .cloned()
        .ok_or_else(|| 类型错误("__记录注解__ 需要两个参数"))?;
    虚机
        .解释器
        .注解表
        .插入(值::文本(Rc::from(名称.as_str())), 注解值);
    Ok(值::空)
}
