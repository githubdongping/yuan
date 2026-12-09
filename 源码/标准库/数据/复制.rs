// —— 复制 ——

use super::*;
use crate::值模块::实例;

pub(crate) fn 复制_深拷贝(v: &值) -> Result<值, 运行时错误> {
    match v {
        值::列表(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.borrow().iter() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
        }
        值::元组(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.iter() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::元组(std::rc::Rc::new(输出)))
        }
        值::字典(d) => {
            let mut 输出 = crate::值模块::字典::新建();
            for (k, 值项2) in d.borrow().项() {
                输出.插入(复制_深拷贝(&k)?, 复制_深拷贝(&值项2)?);
            }
            Ok(值::字典(std::rc::Rc::new(std::cell::RefCell::new(输出))))
        }
        值::集合(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.borrow().迭代() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::新建集合(输出))
        }
        值::实例(i) => {
            let 新字典: std::collections::HashMap<String, 值> = {
                let 持有 = i.borrow();
                let 旧字典 = 持有.字典字段.borrow();
                let mut 输出 = std::collections::HashMap::new();
                for (k, v) in 旧字典.iter() { 输出.insert(k.clone(), 复制_深拷贝(v)?); }
                输出
            };
            let 新载荷 = {
                let 旧载荷 = i.borrow();
                let 载荷借用 = 旧载荷.载荷.borrow();
                match 载荷借用.as_ref() {
                    Some(内) => Some(复制_深拷贝(内)?),
                    None => None,
                }
            };
            let 所属类 = i.borrow().所属类.clone();
            Ok(值::新建实例(实例 {
                所属类,
                字典字段: std::cell::RefCell::new(新字典),
                载荷: std::cell::RefCell::new(新载荷),
            }))
        }
        值::字节数组(b) => Ok(值::字节数组(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        其他 => Ok(其他.clone()),
    }
}

pub(crate) fn 复制_浅拷贝(v: &值) -> Result<值, 运行时错误> {
    match v {
        值::列表(项目) => Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(项目.borrow().clone())))),
        值::字典(d) => { let mut 数值维度 = crate::值模块::字典::新建(); for (k, v) in d.borrow().项() { 数值维度.插入(k, v); } Ok(值::字典(std::rc::Rc::new(std::cell::RefCell::new(数值维度)))) }
        值::集合(项目) => Ok(值::新建集合(项目.borrow().转向量())),
        值::实例(i) => {
            let 旧字典 = i.borrow().字典字段.borrow().clone();
            let 新载荷 = {
                let 旧 = i.borrow();
                let 载荷借用 = 旧.载荷.borrow();
                match 载荷借用.as_ref() {
                    Some(值::列表(项目)) => Some(值::新建列表(项目.borrow().clone())),
                    Some(值::字典(d)) => {
                        let mut 数值维度 = crate::值模块::字典::新建();
                        for (k, v) in d.borrow().项() { 数值维度.插入(k, v); }
                        Some(值::字典(std::rc::Rc::new(std::cell::RefCell::new(数值维度))))
                    }
                    Some(值::集合(项目)) => Some(值::新建集合(项目.borrow().转向量())),
                    Some(其他) => Some(其他.clone()),
                    None => None,
                }
            };
            let 所属类 = i.borrow().所属类.clone();
            Ok(值::新建实例(实例 {
                所属类,
                字典字段: std::cell::RefCell::new(旧字典),
                载荷: std::cell::RefCell::new(新载荷),
            }))
        }
        值::字节数组(b) => Ok(值::字节数组(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        其他 => Ok(其他.clone()),
    }
}

pub(crate) fn 复制_深拷贝执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    复制_深拷贝(&v)
}

pub(crate) fn 复制_浅拷贝执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    复制_浅拷贝(&v)
}

pub(crate) fn 建复制() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("深拷贝", "deepcopy", 复制_深拷贝执行);
    b.函数("浅拷贝", "copy", 复制_浅拷贝执行);
    b.完成("复制")
}
