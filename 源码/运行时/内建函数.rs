//! 内建命名空间 —— 对应 CPython 的 `Python/bltinmodule.c`。
//!
//! 所有内建函数都以**中文名**为主名注册，同时登记英文别名；
//! 异常类型则同时登记中文名与英文名（两者指向同一个类型对象）。
//! 于是 `长度(x)` 与 `len(x)`、`捕获 值错误:` 与 `捕获 ValueError:`
//! 走的是同一条查找路径。

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use crate::语法树::比较运算;
use crate::内建类型::内建类型表;
use crate::错误::运行时错误;
use crate::类型对象::类型种类;
use crate::值模块::{内建函数对象, 实例, 原生函数, 字典, 值};
use crate::虚拟机::虚拟机;

// ———————————————————————————————————————————————————————————
// 按职责拆分的实现文件
// ———————————————————————————————————————————————————————————

#[path = "内建函数_基础.rs"]
mod 内建函数_基础;
pub(crate) use 内建函数_基础::*;

#[path = "内建函数_注册.rs"]
mod 内建函数_注册;
pub(crate) use 内建函数_注册::*;

#[path = "内建函数_输出.rs"]
mod 内建函数_输出;
pub(crate) use 内建函数_输出::*;

#[path = "内建函数_容器.rs"]
mod 内建函数_容器;
pub(crate) use 内建函数_容器::*;

#[path = "内建函数_类型.rs"]
mod 内建函数_类型;
pub(crate) use 内建函数_类型::*;

#[path = "内建函数_计算.rs"]
mod 内建函数_计算;
pub(crate) use 内建函数_计算::*;

#[path = "内建函数_命名.rs"]
mod 内建函数_命名;
pub(crate) use 内建函数_命名::*;

#[path = "内建函数_反射.rs"]
mod 内建函数_反射;
pub(crate) use 内建函数_反射::*;

#[path = "内建函数_动态.rs"]
mod 内建函数_动态;
pub(crate) use 内建函数_动态::*;

#[path = "内建函数_文件.rs"]
mod 内建函数_文件;

#[path = "内建函数_异步.rs"]
mod 内建函数_异步;
pub(crate) use 内建函数_异步::*;
pub(crate) use 内建函数_文件::*;
