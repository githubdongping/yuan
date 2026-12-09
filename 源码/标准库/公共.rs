//! 标准库各模块共用的工具与导入。
//!
//! 原先这些定义散落在 `标准库.rs` 里、靠 `include!` 文本拼接让 41 个文件
//! “自动可见”；改成真模块后必须显式提供，因此集中到这里。

pub(crate) use std::cell::{Cell, RefCell};
pub(crate) use std::collections::HashMap;
pub(crate) use std::rc::Rc;

pub(crate) use crate::错误::运行时错误;
pub(crate) use crate::值模块::{内建函数对象, 模块对象, 原生函数, 值};
pub(crate) use crate::值模块::字典;
pub(crate) use crate::虚拟机::虚拟机;
pub(crate) use crate::语法树::二元运算;

// -- 小工具 -------------------------------------------------------------

pub(crate) fn 文本错误(m: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", m)
}

pub(crate) fn 取实参(实参: &[值], i: usize) -> Result<值, 运行时错误> {
    实参.get(i)
        .cloned()
        .ok_or_else(|| 运行时错误::新建("TypeError", format!("缺少第 {} 个参数", i + 1)))
}

pub(crate) fn 数值实参(实参: &[值], i: usize) -> Result<f64, 运行时错误> {
    let v = 取实参(实参, i)?;
    match v.取数值() {
        Some(n) => Ok(n.取浮点()),
        None => Err(运行时错误::新建(
            "TypeError",
            format!("第 {} 个参数必须是数字，却得到 {}", i + 1, v.类型名()),
        )),
    }
}

pub(crate) fn 整数实参(实参: &[值], i: usize) -> Result<i64, 运行时错误> {
    match 取实参(实参, i)? {
        值::整数(v) => Ok(v),
        值::布尔(b) => Ok(b as i64),
        值::浮点(f) => Ok(f as i64),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("第 {} 个参数必须是整数，却得到 {}", i + 1, 其他.类型名()),
        )),
    }
}

pub(crate) fn 字符串(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    match 取实参(实参, i)? {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(文本错误(format!(
            "第 {} 个参数必须是文本，却得到 {}",
            i + 1,
            其他.类型名()
        ))),
    }
}

pub(crate) fn 浮点值(v: f64) -> 值 {
    值::浮点(v)
}

pub(crate) fn 列表值(项目: Vec<值>) -> 值 {
    值::列表(Rc::new(std::cell::RefCell::new(项目)))
}

pub(crate) fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

/// 建一个模块字典并注册中英双名。
///
/// 中文名进命名空间（用户可见），英文名只进 `英文别名表`（兼容用）。
pub(crate) struct 模块构建器 {
    pub(crate) 字典字段: HashMap<String, 值>,
    /// 英文名 → 中文名。
    pub(crate) 英文别名表: HashMap<String, String>,
}

impl 模块构建器 {
    pub(crate) fn 新建() -> Self {
        模块构建器 {
            字典字段: HashMap::new(),
            英文别名表: HashMap::new(),
        }
    }

    /// 记一条「英文名 → 中文名」的别名。
    pub(crate) fn 别名(&mut self, 中文值2: &str, 英文值: &str) {
        if 英文值.is_empty() || 中文值2.is_empty() || 中文值2 == 英文值 {
            return;
        }
        self.英文别名表.insert(英文值.to_string(), 中文值2.to_string());
    }

    pub(crate) fn 函数(&mut self, 中文值2: &str, 英文值: &str, f: 原生函数) -> &mut Self {
        let b = Rc::new(内建函数对象 {
            名称: 中文值2.to_string(),
            英文名: 英文值.to_string(),
            函数值: f,
            文档: None,
        });
        self.字典字段.insert(中文值2.to_string(), 值::内建(b));
        self.别名(中文值2, 英文值);
        self
    }

    pub(crate) fn 值(&mut self, 中文值2: &str, 英文值: &str, v: 值) -> &mut Self {
        self.字典字段.insert(中文值2.to_string(), v);
        self.别名(中文值2, 英文值);
        self
    }

    pub(crate) fn 完成(self, 名称: &str) -> 值 {
        值::模块(Rc::new(std::cell::RefCell::new(模块对象 {
            名称: 名称.to_string(),
            字典字段: std::cell::RefCell::new(crate::快速表::转换(self.字典字段)),
            英文别名: std::cell::RefCell::new(self.英文别名表),
        })))
    }
}
thread_local! {
    /// 默认字典类型的惰性缓存（有序字典与默认字典共用）。
    pub(crate) static 默认字典类型缓存: RefCell<Option<Rc<crate::类型对象::类型对象>>> = RefCell::new(None);
}

// —— 通用小工具（字节串 ↔ 文本）——

pub(crate) fn 取字节值(v: &值) -> Option<Vec<u8>> {
    match v {
        值::字节串(b) => Some((**b).clone()),
        值::字节数组(b) => Some(b.borrow().clone()),
        值::文本(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    }
}

pub(crate) fn 字节值(v: &值) -> Result<Vec<u8>, 运行时错误> {
    取字节值(v).ok_or_else(|| 运行时错误::新建("TypeError", "需要字节串或文本"))
}
