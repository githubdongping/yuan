//! `打包序列化` 包：给本语言自己存临时数据用的二进制格式（对应 CPython `marshal` 的位置）。
//!
//! - `打包(对象)` → 字节串：把基础值写成紧凑二进制；
//! - `解包(字节串)` → 对象：把 `打包` 的结果读回来。
//!
//! 支持空值/布尔/整数/浮点/文本/字节串/列表/元组/字典/集合/冻结集合。
//!
//! 与 CPython 的差别：**格式跟 `marshal` 不通用**（这里用带类型标记的自有格式，
//! 只保证本实现自己能读回来）；没有代码对象、没有递归引用保护、
//! 整数只按 8 字节写（不会自动升级成大整数）。

use super::*;
use crate::值模块::集合值;
use std::cell::RefCell;
use std::rc::Rc;

const 标记空值: u8 = b'N';
const 标记假: u8 = b'F';
const 标记真: u8 = b'T';
const 标记整数: u8 = b'i';
const 标记浮点: u8 = b'f';
const 标记文本: u8 = b's';
const 标记字节串: u8 = b'b';
const 标记列表: u8 = b'l';
const 标记元组: u8 = b't';
const 标记字典: u8 = b'd';
const 标记集合: u8 = b'c';
const 标记冻结集合: u8 = b'q';

fn 写长度(输出: &mut Vec<u8>, 长度: usize) {
    输出.extend_from_slice(&(长度 as u64).to_le_bytes());
}

fn 读长度(数据: &[u8], 位置: &mut usize) -> Result<usize, 运行时错误> {
    if *位置 + 8 > 数据.len() {
        return Err(坏数据());
    }
    let mut 缓冲 = [0u8; 8];
    缓冲.copy_from_slice(&数据[*位置..*位置 + 8]);
    *位置 += 8;
    Ok(u64::from_le_bytes(缓冲) as usize)
}

fn 坏数据() -> 运行时错误 {
    运行时错误::新建("ValueError", "解包：数据不是 打包 产生的，或者已经损坏")
}

fn 收集元素(虚机: &mut 虚拟机, 容器: &值) -> Vec<值> {
    match 容器 {
        值::列表(项) => 项.borrow().clone(),
        值::元组(项) => 项.as_ref().clone(),
        值::集合(项) => 项.borrow().条目.clone(),
        值::冻结集合(项) => 项.as_ref().clone(),
        _ => 虚机.迭代为列表(容器).unwrap_or_default(),
    }
}

fn 打包值(虚机: &mut 虚拟机, 对象: &值, 输出: &mut Vec<u8>) -> Result<(), 运行时错误> {
    match 对象 {
        值::空 => 输出.push(标记空值),
        值::布尔(b) => 输出.push(if *b { 标记真 } else { 标记假 }),
        值::整数(n) => {
            输出.push(标记整数);
            输出.extend_from_slice(&n.to_le_bytes());
        }
        值::浮点(f) => {
            输出.push(标记浮点);
            输出.extend_from_slice(&f.to_le_bytes());
        }
        值::文本(s) => {
            输出.push(标记文本);
            写长度(输出, s.len());
            输出.extend_from_slice(s.as_bytes());
        }
        值::字节串(b) => {
            输出.push(标记字节串);
            写长度(输出, b.len());
            输出.extend_from_slice(b);
        }
        值::列表(_) => {
            输出.push(标记列表);
            let 项 = 收集元素(虚机, 对象);
            写长度(输出, 项.len());
            for 每项 in &项 {
                打包值(虚机, 每项, 输出)?;
            }
        }
        值::元组(_) => {
            输出.push(标记元组);
            let 项 = 收集元素(虚机, 对象);
            写长度(输出, 项.len());
            for 每项 in &项 {
                打包值(虚机, 每项, 输出)?;
            }
        }
        值::集合(_) => {
            输出.push(标记集合);
            let 项 = 收集元素(虚机, 对象);
            写长度(输出, 项.len());
            for 每项 in &项 {
                打包值(虚机, 每项, 输出)?;
            }
        }
        值::冻结集合(_) => {
            输出.push(标记冻结集合);
            let 项 = 收集元素(虚机, 对象);
            写长度(输出, 项.len());
            for 每项 in &项 {
                打包值(虚机, 每项, 输出)?;
            }
        }
        值::字典(d) => {
            输出.push(标记字典);
            let 项: Vec<(值, 值)> = d.borrow().条目.clone();
            写长度(输出, 项.len());
            for (键, 值项) in &项 {
                打包值(虚机, 键, 输出)?;
                打包值(虚机, 值项, 输出)?;
            }
        }
        其它 => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("打包：不支持 {} 类型", 其它.类型名()),
            ));
        }
    }
    Ok(())
}

fn 解包值(数据: &[u8], 位置: &mut usize) -> Result<值, 运行时错误> {
    if *位置 >= 数据.len() {
        return Err(坏数据());
    }
    let 标记 = 数据[*位置];
    *位置 += 1;
    Ok(match 标记 {
        标记空值 => 值::空,
        标记真 => 值::布尔(true),
        标记假 => 值::布尔(false),
        标记整数 => {
            if *位置 + 8 > 数据.len() {
                return Err(坏数据());
            }
            let mut 缓冲 = [0u8; 8];
            缓冲.copy_from_slice(&数据[*位置..*位置 + 8]);
            *位置 += 8;
            值::整数(i64::from_le_bytes(缓冲))
        }
        标记浮点 => {
            if *位置 + 8 > 数据.len() {
                return Err(坏数据());
            }
            let mut 缓冲 = [0u8; 8];
            缓冲.copy_from_slice(&数据[*位置..*位置 + 8]);
            *位置 += 8;
            值::浮点(f64::from_le_bytes(缓冲))
        }
        标记文本 => {
            let 长度 = 读长度(数据, 位置)?;
            if *位置 + 长度 > 数据.len() {
                return Err(坏数据());
            }
            let 段 = &数据[*位置..*位置 + 长度];
            *位置 += 长度;
            let 原 = std::str::from_utf8(段)
                .map_err(|_| 运行时错误::新建("ValueError", "解包：文本不是合法的 UTF-8"))?;
            值::文本(Rc::from(原))
        }
        标记字节串 => {
            let 长度 = 读长度(数据, 位置)?;
            if *位置 + 长度 > 数据.len() {
                return Err(坏数据());
            }
            let 段 = 数据[*位置..*位置 + 长度].to_vec();
            *位置 += 长度;
            值::字节串(Rc::new(段))
        }
        标记列表 | 标记元组 | 标记集合 | 标记冻结集合 => {
            let 长度 = 读长度(数据, 位置)?;
            let mut 项 = Vec::new();
            for _ in 0..长度 {
                项.push(解包值(数据, 位置)?);
            }
            match 标记 {
                标记列表 => 值::列表(Rc::new(RefCell::new(项))),
                标记元组 => 值::元组(Rc::new(项)),
                标记集合 => 值::集合(Rc::new(RefCell::new(集合值::从向量(项)))),
                _ => 值::冻结集合(Rc::new(项)),
            }
        }
        标记字典 => {
            let 长度 = 读长度(数据, 位置)?;
            let mut 表 = crate::值模块::字典::新建();
            for _ in 0..长度 {
                let 键 = 解包值(数据, 位置)?;
                let 值项 = 解包值(数据, 位置)?;
                表.插入(键, 值项);
            }
            值::字典(Rc::new(RefCell::new(表)))
        }
        _ => return Err(坏数据()),
    })
}

pub(crate) fn 打包序列化_打包(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let mut 输出 = Vec::new();
    打包值(虚机, &对象, &mut 输出)?;
    Ok(值::字节串(Rc::new(输出)))
}

pub(crate) fn 打包序列化_解包(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = match 实参.first() {
        Some(值::字节串(b)) => b.clone(),
        Some(其它) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("解包：要字节串，得到 {}", 其它.类型名()),
            ))
        }
        None => {
            return Err(运行时错误::新建("TypeError", "解包() 至少要 1 个参数"));
        }
    };
    let 字节 = 数据.as_ref();
    let mut 位置 = 0usize;
    let 结果 = 解包值(字节, &mut 位置)?;
    if 位置 != 字节.len() {
        return Err(运行时错误::新建(
            "ValueError",
            format!("解包：后面还有 {} 字节多余数据", 字节.len() - 位置),
        ));
    }
    Ok(结果)
}

pub(crate) fn 建打包序列化() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "dumps", 打包序列化_打包)
        .函数("解包", "loads", 打包序列化_解包);
    b.完成("打包序列化")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 基础值能往返() {
        let mut 虚机 = 虚拟机::新建().expect("虚机");
        let 原 = 值::列表(Rc::new(RefCell::new(vec![
            值::整数(42),
            值::文本(Rc::from("甲乙")),
            值::布尔(true),
            值::空,
        ])));
        let 包 = 打包序列化_打包(&mut 虚机, vec![原]).expect("打包");
        let 回 = 打包序列化_解包(&mut 虚机, vec![包]).expect("解包");
        match 回 {
            值::列表(项) => {
                let 项 = 项.borrow();
                assert_eq!(项.len(), 4);
                assert!(matches!(项[0], 值::整数(42)));
                assert!(matches!(&项[1], 值::文本(s) if s.as_ref() == "甲乙"));
                assert!(matches!(项[2], 值::布尔(true)));
                assert!(matches!(项[3], 值::空));
            }
            _ => panic!("解包结果不是列表"),
        }
    }

    #[test]
    fn 坏数据报值错误() {
        let mut 虚机 = 虚拟机::新建().expect("虚机");
        let 坏 = 值::字节串(Rc::new(vec![b'z']));
        let 错 = 打包序列化_解包(&mut 虚机, vec![坏]).expect_err("应当报错");
        assert_eq!(错.异常类型.as_ref(), "ValueError");
    }
}
