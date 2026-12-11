//! `二进制打包` 包：CPython `struct` 的子集 —— 按格式串把值打包成字节串、再解回来。
//!
//! 支持 `struct` 的常用格式码（大小写区分，同 CPython）：
//!
//! - 整数：`b`/`B`(1 字节，有/无符号)、`h`/`H`(2)、`i`/`I`(4)、`l`/`L`(4)、`q`/`Q`(8)
//! - 浮点：`f`(4 字节单精度)、`d`(8 字节双精度)
//! - 其它：`?`(布尔 1 字节)、`c`(单字节字符)、`s`(定长字节串，要带数字如 `4s`)、`x`(填充 1 字节，不吃值)
//!
//! 字节序前缀：`<` 小端（默认）、`>` 或 `!` 大端、`=` 本机字节序（这里等同小端）。
//! 与 CPython 一样，**`@`（本机对齐）不做对齐填充**，只按顺序紧排。

use std::rc::Rc;

use crate::错误::运行时错误;
use crate::标准库::模块构建器;
use crate::值模块::值;

/// 一个格式项：码 + 重复个数。
struct 项 {
    码: char,
    个数: usize,
}

/// 解析后的格式。
struct 格式 {
    大端: bool,
    项表: Vec<项>,
}

fn 格式错误(说明: &str) -> 运行时错误 {
    运行时错误::新建("ValueError", format!("二进制打包：{}", 说明))
}

impl 格式 {
    /// 解析格式串。`个数` 是 `s`/`x` 前面的数字，其余码默认为 1。
    fn 解析(文本: &str) -> Result<格式, 运行时错误> {
        let mut 大端 = false;
        let mut 项表 = Vec::new();
        let mut 字符 = 文本.chars().peekable();
        let mut 待定个数: Option<usize> = None;
        let mut 已见序号 = false;
        while let Some(c) = 字符.next() {
            match c {
                '<' => {
                    大端 = false;
                    已见序号 = false;
                }
                '>' | '!' => {
                    大端 = true;
                    已见序号 = false;
                }
                '=' => {
                    大端 = false;
                    已见序号 = false;
                }
                '@' => {
                    已见序号 = false;
                }
                '0'..='9' => {
                    待定个数 = Some(待定个数.unwrap_or(0) * 10 + (c as usize - '0' as usize));
                }
                'b' | 'B' | 'h' | 'H' | 'i' | 'I' | 'l' | 'L' | 'q' | 'Q' | 'f' | 'd' | '?'
                | 'c' | 's' | 'x' => {
                    项表.push(项 {
                        码: c,
                        个数: 待定个数.take().unwrap_or(1),
                    });
                    已见序号 = true;
                }
                ' ' | '\t' | '\n' => {
                    待定个数 = None;
                }
                _ => return Err(格式错误(&format!("不认识的格式码 “{}”", c))),
            }
        }
        let _ = 已见序号;
        if 项表.is_empty() {
            return Err(格式错误("格式串是空的"));
        }
        Ok(格式 { 大端, 项表 })
    }

    /// 这个格式占多少字节。
    fn 字节数(&self) -> usize {
        self.项表.iter().map(|项| 码宽度(项.码) * 项.个数).sum()
    }
}

/// 单个格式码占几字节。
fn 码宽度(码: char) -> usize {
    match 码 {
        'b' | 'B' | '?' | 'c' | 'x' | 's' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'l' | 'L' | 'f' => 4,
        'q' | 'Q' | 'd' => 8,
        _ => 1,
    }
}

/// 取第 `下标` 个实参。
fn 取值(实参: &[值], 下标: usize) -> Result<&值, 运行时错误> {
    实参
        .get(下标)
        .ok_or_else(|| 运行时错误::新建("TypeError", "二进制打包：格式要的值比给的多"))
}

/// 取整数（布尔也算 0/1）。
fn 取整数(v: &值) -> Option<i64> {
    match v {
        值::整数(n) => Some(*n),
        值::布尔(b) => Some(*b as i64),
        _ => None,
    }
}

fn 取浮点(v: &值) -> Option<f64> {
    match v {
        值::浮点(f) => Some(*f),
        值::整数(n) => Some(*n as f64),
        值::布尔(b) => Some(*b as i64 as f64),
        _ => None,
    }
}

fn 取字节(v: &值) -> Option<Vec<u8>> {
    match v {
        值::字节串(b) => Some(b.as_ref().clone()),
        值::字节数组(b) => Some(b.borrow().clone()),
        _ => None,
    }
}

fn 写整数(输出: &mut Vec<u8>, 大端: bool, 值: i64, 宽度: usize) {
    let 原始 = (值 as u64).to_be_bytes();
    let 起始 = 8 - 宽度;
    if 大端 {
        输出.extend_from_slice(&原始[起始..]);
    } else {
        输出.extend(原始[起始..].iter().rev());
    }
}

fn 读整数(数据: &[u8], 大端: bool, 宽度: usize) -> i64 {
    let mut 缓冲 = [0u8; 8];
    if 大端 {
        缓冲[8 - 宽度..].copy_from_slice(&数据[..宽度]);
        i64::from_be_bytes(缓冲)
    } else {
        for i in 0..宽度 {
            缓冲[8 - 宽度 + i] = 数据[宽度 - 1 - i];
        }
        i64::from_be_bytes(缓冲)
    }
}

/// `打包(格式, *值)` → 字节串。
pub(crate) fn 打包(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式文本 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("打包 的第一个参数要是格式文本，得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(运行时错误::新建("TypeError", "打包 至少要给一个格式串")),
    };
    let 格式 = 格式::解析(&格式文本)?;
    let 值们 = &实参[1..];
    let mut 输出: Vec<u8> = Vec::with_capacity(格式.字节数());
    let mut 下标 = 0usize;
    for 项 in &格式.项表 {
        match 项.码 {
            'x' => 输出.extend(std::iter::repeat(0u8).take(项.个数)),
            's' => {
                let v = 取值(值们, 下标)?;
                下标 += 1;
                let mut 字节 = 取字节(v).ok_or_else(|| {
                    运行时错误::新建("TypeError", "打包：s 需要字节串（或字节数组）")
                })?;
                if 字节.len() > 项.个数 {
                    字节.truncate(项.个数);
                }
                while 字节.len() < 项.个数 {
                    字节.push(0);
                }
                输出.extend_from_slice(&字节);
            }
            'c' => {
                let v = 取值(值们, 下标)?;
                下标 += 1;
                match v {
                    值::文本(t) => {
                        let 字: Vec<char> = t.chars().collect();
                        if 字.len() != 1 || (字[0] as u32) > 255 {
                            return Err(运行时错误::新建("ValueError", "打包：c 需要一个 ASCII 字符"));
                        }
                        输出.push(字[0] as u8);
                    }
                    _ => match 取字节(v) {
                        Some(b) if b.len() == 1 => 输出.push(b[0]),
                        _ => return Err(运行时错误::新建("ValueError", "打包：c 必须正好 1 个字节")),
                    },
                }
            }
            '?' => {
                let v = 取值(值们, 下标)?;
                下标 += 1;
                let 真 = match v {
                    值::布尔(b) => *b,
                    值::整数(n) => *n != 0,
                    _ => return Err(运行时错误::新建("TypeError", "打包：? 需要布尔或整数")),
                };
                输出.push(if 真 { 1 } else { 0 });
            }
            'f' | 'd' => {
                for _ in 0..项.个数 {
                    let v = 取值(值们, 下标)?;
                    下标 += 1;
                    let f = 取浮点(v)
                        .ok_or_else(|| 运行时错误::新建("TypeError", "打包：f/d 需要数字"))?;
                    if 项.码 == 'f' {
                        let 原始 = (f as f32).to_bits().to_be_bytes();
                        if 格式.大端 {
                            输出.extend_from_slice(&原始);
                        } else {
                            输出.extend(原始.iter().rev());
                        }
                    } else {
                        let 原始 = f.to_bits().to_be_bytes();
                        if 格式.大端 {
                            输出.extend_from_slice(&原始);
                        } else {
                            输出.extend(原始.iter().rev());
                        }
                    }
                }
            }
            _ => {
                let 宽度 = 码宽度(项.码);
                let 有符号 = matches!(项.码, 'b' | 'h' | 'i' | 'l' | 'q');
                for _ in 0..项.个数 {
                    let v = 取值(值们, 下标)?;
                    下标 += 1;
                    let n = 取整数(v)
                        .ok_or_else(|| 运行时错误::新建("TypeError", "打包：整数格式需要整数"))?;
                    if 有符号 && 宽度 < 8 {
                        let 上限 = 1i64 << (宽度 * 8 - 1);
                        if n < -上限 || n >= 上限 {
                            return Err(格式错误(&format!("值 {} 超出 {} 字节有符号整数范围", n, 宽度)));
                        }
                    } else if !有符号 && n < 0 {
                        return Err(格式错误(&format!(
                            "值 {} 是负数，但它对应的格式码 {} 是无符号的",
                            n, 项.码
                        )));
                    }
                    写整数(&mut 输出, 格式.大端, n, 宽度);
                }
            }
        }
    }
    if 下标 < 值们.len() {
        return Err(运行时错误::新建(
            "TypeError",
            format!(
                "打包：格式只要 {} 个值，却给了 {} 个",
                下标,
                值们.len()
            ),
        ));
    }
    Ok(值::字节串(Rc::new(输出)))
}

/// `解包(格式, 数据)` → 元组。
pub(crate) fn 解包(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式文本 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "解包 的第一个参数要是格式文本")),
    };
    let 格式 = 格式::解析(&格式文本)?;
    let 数据 = {
        let v = 实参
            .get(1)
            .ok_or_else(|| 运行时错误::新建("TypeError", "解包 需要数据和格式"))?;
        取字节(v).ok_or_else(|| 运行时错误::新建("TypeError", "解包 的数据要是字节串"))?
    };
    let 需要 = 格式.字节数();
    if 数据.len() != 需要 {
        return Err(运行时错误::新建(
            "ValueError",
            format!("解包：格式要 {} 字节，数据有 {} 字节", 需要, 数据.len()),
        ));
    }
    let mut 游标 = 0usize;
    let mut 结果: Vec<值> = Vec::new();
    for 项 in &格式.项表 {
        match 项.码 {
            'x' => 游标 += 项.个数,
            's' => {
                结果.push(值::字节串(Rc::new(数据[游标..游标 + 项.个数].to_vec())));
                游标 += 项.个数;
            }
            'c' => {
                结果.push(值::字节串(Rc::new(vec![数据[游标]])));
                游标 += 1;
            }
            '?' => {
                结果.push(值::布尔(数据[游标] != 0));
                游标 += 1;
            }
            'f' | 'd' => {
                for _ in 0..项.个数 {
                    let 宽度 = 码宽度(项.码);
                    let 段 = &数据[游标..游标 + 宽度];
                    let f = if 项.码 == 'f' {
                        let mut 缓冲 = [0u8; 4];
                        if 格式.大端 {
                            缓冲.copy_from_slice(段);
                        } else {
                            for i in 0..4 {
                                缓冲[i] = 段[3 - i];
                            }
                        }
                        f32::from_bits(u32::from_be_bytes(缓冲)) as f64
                    } else {
                        let mut 缓冲 = [0u8; 8];
                        if 格式.大端 {
                            缓冲.copy_from_slice(段);
                        } else {
                            for i in 0..8 {
                                缓冲[i] = 段[7 - i];
                            }
                        }
                        f64::from_bits(u64::from_be_bytes(缓冲))
                    };
                    结果.push(值::浮点(f));
                    游标 += 宽度;
                }
            }
            _ => {
                let 宽度 = 码宽度(项.码);
                for _ in 0..项.个数 {
                    let n = 读整数(&数据[游标..游标 + 宽度], 格式.大端, 宽度);
                    let n = if matches!(项.码, 'b' | 'h' | 'i' | 'l' | 'q') && 宽度 < 8 {
                        // 符号扩展
                        let 位 = 宽度 * 8;
                        let 掩码 = (1i64 << 位) - 1;
                        let 原始 = n & 掩码;
                        if 原始 >= 1 << (位 - 1) {
                            原始 - (1i64 << 位)
                        } else {
                            原始
                        }
                    } else {
                        n
                    };
                    结果.push(值::整数(n));
                    游标 += 宽度;
                }
            }
        }
    }
    Ok(值::元组(Rc::new(结果)))
}

/// `计算大小(格式)` → 字节数。
pub(crate) fn 计算大小(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式文本 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "计算大小 需要一个格式文本")),
    };
    Ok(值::整数(格式::解析(&格式文本)?.字节数() as i64))
}

pub(crate) fn 建二进制打包() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "pack", 打包)
        .函数("解包", "unpack", 解包)
        .函数("计算大小", "calcsize", 计算大小);
    b.完成("二进制打包")
}

#[cfg(test)]
mod 测试 {
    use super::*;
    use crate::虚拟机::虚拟机;

    fn 跑打包(格式: &str, 值们: Vec<值>) -> Result<值, 运行时错误> {
        let mut vm = 虚拟机::新建().unwrap();
        let mut 实参 = vec![值::文本(Rc::from(格式))];
        实参.extend(值们);
        打包(&mut vm, 实参)
    }

    #[test]
    fn 小端打包一个整数与一个浮点() {
        let r = 跑打包("<if", vec![值::整数(1), 值::浮点(2.0)]).unwrap();
        if let 值::字节串(b) = r {
            assert_eq!(b.as_ref(), &vec![1, 0, 0, 0, 0, 0, 0, 0x40]);
        } else {
            panic!("不是字节串");
        }
    }

    #[test]
    fn 大端打包两个短整数() {
        let r = 跑打包(">2h", vec![值::整数(1), 值::整数(2)]).unwrap();
        if let 值::字节串(b) = r {
            assert_eq!(b.as_ref(), &vec![0, 1, 0, 2]);
        } else {
            panic!("不是字节串");
        }
    }

    #[test]
    fn 计算大小正确() {
        let mut vm = 虚拟机::新建().unwrap();
        let r = 计算大小(&mut vm, vec![值::文本(Rc::from("<ih4sx"))]).unwrap();
        assert_eq!(r.取整数(), Some(11));
    }

    #[test]
    fn 打包再解包能还原() {
        let mut vm = 虚拟机::新建().unwrap();
        let r = 跑打包("<bhd", vec![值::整数(-2), 值::整数(7), 值::浮点(1.5)]).unwrap();
        let 数据 = if let 值::字节串(b) = r {
            b
        } else {
            panic!("不是字节串")
        };
        let 解开 = 解包(
            &mut vm,
            vec![值::文本(Rc::from("<bhd")), 值::字节串(数据)],
        )
        .unwrap();
        let 项 = if let 值::元组(t) = 解开 {
            t
        } else {
            panic!("不是元组")
        };
        assert_eq!(项.len(), 3);
        assert_eq!(项[0].取整数(), Some(-2));
        assert_eq!(项[1].取整数(), Some(7));
        assert_eq!(项[2].取数值().map(|n| n.取浮点()), Some(1.5));
    }

    #[test]
    fn 无符号负数报错() {
        let e = 跑打包("<B", vec![值::整数(-1)]).unwrap_err();
        assert_eq!(e.异常类型.as_ref(), "ValueError");
    }

    #[test]
    fn 解包长度不符报错() {
        let mut vm = 虚拟机::新建().unwrap();
        let e = 解包(
            &mut vm,
            vec![值::文本(Rc::from("<i")), 值::字节串(Rc::new(vec![1, 2]))],
        )
        .unwrap_err();
        assert_eq!(e.异常类型.as_ref(), "ValueError");
    }
}
