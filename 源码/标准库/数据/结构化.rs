//! `结构` 包：CPython 的 `struct`——按格式串在「值」与「紧凑字节」之间互转。
//!
//! 这是二进制协议的地基：`打包("<IHH", 1, 2, 3)` 得到 8 个字节，`解包` 再按同一
//! 格式读回来。与 CPython 的对应关系：
//!
//! - 前缀：`<` 小端、`>` / `!` 大端、`=` 本机字节序但**不填充**、`@`（缺省）本机
//!   字节序且**按本机对齐规则填充**；
//! - 字符：`x` 填充字节、`c` 单字节、`b/B` 1 字节、`h/H` 2 字节、`i/I` 4 字节、
//!   `l/L` 平台长整（Windows 4、其它 8）、`q/Q` 8 字节、`f` 4 字节浮点、`d` 8 字节
//!   浮点、`?` 布尔、`s` 定长字节串、`p` Pascal 串。
//!
//! 与 CPython 的差异：报错一律用 `值错误`（CPython 是 `struct.error`），因为我们
//! 的异常表里没有这个类；`s` 超长时**截断**（与 CPython 一致），`p` 的第一个字节
//! 是内容长度（最长 `个数 - 1`）。

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum 字节序 {
    小端,
    大端,
    本机,
}

struct 格式 {
    字节序: 字节序,
    对齐: bool,
    项: Vec<(char, usize)>,
}

fn 格式错误(消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("ValueError", 消息)
}

fn 本机小端() -> bool {
    cfg!(target_endian = "little")
}

/// 单个元素占多少字节（`s`/`p` 的「每字节」也算 1，实际长度由个数决定）。
fn 码大小(码: char, 本机: bool) -> Option<usize> {
    Some(match 码 {
        'x' | 'c' | 'b' | 'B' | '?' | 's' | 'p' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'f' => 4,
        'l' | 'L' if !本机 => 4,
        'l' | 'L' => {
            if cfg!(windows) {
                4
            } else {
                8
            }
        }
        'q' | 'Q' | 'd' => 8,
        _ => return None,
    })
}

fn 解析格式(文本: &str) -> Result<格式, 运行时错误> {
    let mut 字节序 = 字节序::本机;
    let mut 对齐 = true;
    let mut 余: &str = 文本;
    if let Some(首) = 余.chars().next() {
        match 首 {
            '<' => {
                字节序 = 字节序::小端;
                对齐 = false;
            }
            '>' | '!' => {
                字节序 = 字节序::大端;
                对齐 = false;
            }
            '=' => {
                字节序 = 字节序::本机;
                对齐 = false;
            }
            '@' => {
                字节序 = 字节序::本机;
                对齐 = true;
            }
            _ => {}
        }
        if matches!(首, '<' | '>' | '!' | '=' | '@') {
            余 = &余[首.len_utf8()..];
        }
    }
    let 本机 = 字节序 == 字节序::本机;
    let mut 项: Vec<(char, usize)> = Vec::new();
    let mut 数字 = String::new();
    for 字 in 余.chars() {
        if 字.is_ascii_digit() {
            数字.push(字);
            continue;
        }
        if 字.is_whitespace() {
            continue;
        }
        if 码大小(字, 本机).is_none() {
            return Err(格式错误(format!("不认识的格式字符：{}", 字)));
        }
        let 个数 = if 数字.is_empty() {
            1
        } else {
            数字
                .parse::<usize>()
                .map_err(|_| 格式错误(format!("格式串里的数字太大：{}", 数字)))?
        };
        数字.clear();
        项.push((字, 个数));
    }
    if !数字.is_empty() {
        return Err(格式错误(format!(
            "格式串结尾的数字 {} 后面没跟格式字符",
            数字
        )));
    }
    if 项.is_empty() {
        return Err(格式错误("格式串里一个格式字符都没有"));
    }
    Ok(格式 {
        字节序,
        对齐,
        项,
    })
}

/// 对齐填充：按本机规则，把已写长度补到「本对齐单位」的整数倍。
fn 填充到(输出: &mut Vec<u8>, 对齐: usize) {
    while 输出.len() % 对齐 != 0 {
        输出.push(0);
    }
}

fn 字段字节数(码: char, 个数: usize) -> usize {
    match 码 {
        's' | 'p' => 个数,
        _ => 码大小(码, true).unwrap_or(1).saturating_mul(个数),
    }
}

fn 总字节数(格式: &格式) -> usize {
    let 本机 = 格式.字节序 == 字节序::本机 && 格式.对齐;
    let mut 位 = 0usize;
    let mut 最大 = 1usize;
    for (码, 个数) in &格式.项 {
        let 单位 = 码大小(*码, true).unwrap_or(1);
        if 本机 {
            位 += (单位 - 位 % 单位) % 单位;
            if 单位 > 最大 {
                最大 = 单位;
            }
        }
        位 += 字段字节数(*码, *个数);
    }
    if 本机 {
        位 += (最大 - 位 % 最大) % 最大;
    }
    位
}

fn 取整数(值参: &值, 码: char, 最小: i128, 最大: i128) -> Result<i128, 运行时错误> {
    let n: i128 = match 值参 {
        值::整数(n) => *n as i128,
        值::布尔(b) => {
            if *b {
                1
            } else {
                0
            }
        }
        other => {
            return Err(格式错误(format!(
                "格式 {} 需要整数，却得到 {}",
                码,
                other.类型名()
            )))
        }
    };
    if n < 最小 || n > 最大 {
        return Err(格式错误(format!(
            "值 {} 超出了格式 {} 能表示的范围",
            n, 码
        )));
    }
    Ok(n)
}

fn 写无符号(输出: &mut Vec<u8>, n: u64, 宽度: usize, 大端: bool) {
    let 全 = n.to_le_bytes();
    if 大端 {
        for i in (0..宽度).rev() {
            输出.push(全[i]);
        }
    } else {
        输出.extend_from_slice(&全[..宽度]);
    }
}

fn 读无符号(字节: &[u8], 宽度: usize, 大端: bool) -> u64 {
    let mut 全 = [0u8; 8];
    if 大端 {
        for i in 0..宽度 {
            全[宽度 - 1 - i] = 字节[i];
        }
    } else {
        全[..宽度].copy_from_slice(&字节[..宽度]);
    }
    u64::from_le_bytes(全)
}

/// `打包(格式, 值…)`：把一串值按格式串写成字节串。
pub(crate) fn 结构化_打包(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式串 = 字符串(&实参, 0)?;
    let 格式 = 解析格式(&格式串)?;
    let 本机 = 格式.字节序 == 字节序::本机 && 格式.对齐;
    let 大端 = match 格式.字节序 {
        字节序::大端 => true,
        字节序::小端 => false,
        字节序::本机 => !本机小端(),
    };
    let mut 输出: Vec<u8> = Vec::new();
    let mut 用到 = 0usize;
    for (码, 个数) in &格式.项 {
        let 码 = *码;
        let 个数 = *个数;
        let 单位 = 码大小(码, true).unwrap_or(1);
        if 本机 {
            while 输出.len() % 单位 != 0 {
                输出.push(0);
            }
        }
        match 码 {
            'x' => {
                输出.resize(输出.len() + 字段字节数(码, 个数), 0);
            }
            's' | 'p' => {
                let v = 取实参(&实参, 用到 + 1)?;
                用到 += 1;
                let 原始 = match &v {
                    值::字节串(b) => b.as_ref().clone(),
                    值::字节数组(b) => b.borrow().clone(),
                    值::文本(t) => t.as_bytes().to_vec(),
                    other => {
                        return Err(格式错误(format!(
                            "格式 {} 需要字节串或文本，却得到 {}",
                            码,
                            other.类型名()
                        )))
                    }
                };
                if 码 == 'p' {
                    let 容量 = 个数.saturating_sub(1);
                    let 长 = 原始.len().min(容量);
                    输出.push(长 as u8);
                    输出.extend_from_slice(&原始[..长]);
                    for _ in 0..(个数 - 1 - 长) {
                        输出.push(0);
                    }
                } else {
                    let 长 = 原始.len().min(个数);
                    输出.extend_from_slice(&原始[..长]);
                    for _ in 0..(个数 - 长) {
                        输出.push(0);
                    }
                }
            }
            'c' => {
                let v = 取实参(&实参, 用到 + 1)?;
                用到 += 1;
                let 一个: Vec<u8> = match &v {
                    值::字节串(b) => b.as_ref().clone(),
                    值::字节数组(b) => b.borrow().clone(),
                    值::文本(t) => t.as_bytes().to_vec(),
                    other => {
                        return Err(格式错误(format!(
                            "格式 c 需要单字节或单字符，却得到 {}",
                            other.类型名()
                        )))
                    }
                };
                if 一个.len() != 1 {
                    return Err(格式错误(format!(
                        "格式 c 需要正好一个字节，实际 {} 个",
                        一个.len()
                    )));
                }
                输出.push(一个[0]);
            }
            '?' => {
                let v = 取实参(&实参, 用到 + 1)?;
                用到 += 1;
                let 真 = match &v {
                    值::布尔(b) => *b,
                    值::整数(n) => *n != 0,
                    other => {
                        return Err(格式错误(format!(
                            "格式 ? 需要布尔或整数，却得到 {}",
                            other.类型名()
                        )))
                    }
                };
                输出.push(if 真 { 1 } else { 0 });
            }
            'f' | 'd' => {
                let v = 取实参(&实参, 用到 + 1)?;
                用到 += 1;
                let f = match &v {
                    值::浮点(f) => *f,
                    值::整数(n) => *n as f64,
                    值::布尔(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    other => {
                        return Err(格式错误(format!(
                            "格式 {} 需要浮点数，却得到 {}",
                            码,
                            other.类型名()
                        )))
                    }
                };
                if 码 == 'f' {
                    let 四 = (f as f32).to_le_bytes();
                    if 大端 {
                        输出.extend(四.iter().rev());
                    } else {
                        输出.extend_from_slice(&四);
                    }
                } else {
                    let 八 = f.to_le_bytes();
                    if 大端 {
                        输出.extend(八.iter().rev());
                    } else {
                        输出.extend_from_slice(&八);
                    }
                }
            }
            _ => {
                let 宽 = 码大小(码, true).unwrap_or(4);
                let 有符号 = matches!(码, 'b' | 'h' | 'i' | 'l' | 'q');
                let 位 = (宽 * 8) as u32;
                let (最小, 最大) = if 有符号 {
                    let 半 = 1i128 << (位 - 1);
                    (-半, 半 - 1)
                } else {
                    (0, (1i128 << 位) - 1)
                };
                for _ in 0..个数 {
                    let v = 取实参(&实参, 用到 + 1)?;
                    用到 += 1;
                    let n = 取整数(&v, 码, 最小, 最大)?;
                    let 无 = if 有符号 && n < 0 {
                        (n as i64 as u64) & (u64::MAX >> (64 - 位))
                    } else {
                        n as u64
                    };
                    写无符号(&mut 输出, 无, 宽, 大端);
                }
            }
        }
    }
    if 本机 {
        let mut 最大 = 1usize;
        for (码, _) in &格式.项 {
            let 单位 = 码大小(*码, true).unwrap_or(1);
            if 单位 > 最大 {
                最大 = 单位;
            }
        }
        填充到(&mut 输出, 最大);
    }
    let 期望个数 = 需要值个数(&格式);
    let 实际 = 实参.len().saturating_sub(1);
    if 实际 != 期望个数 {
        return Err(格式错误(format!(
            "格式串要 {} 个值，实际给了 {} 个",
            期望个数, 实际
        )));
    }
    Ok(值::字节串(Rc::new(输出)))
}

/// 这个格式（不含 `x`）需要几个值。
fn 需要值个数(格式: &格式) -> usize {
    let mut n = 0usize;
    格式.项.iter().for_each(|(码, 个数)| match 码 {
        'x' => {}
        's' | 'p' => n += 1,
        _ => n += *个数,
    });
    n
}

/// `解包(格式, 字节串)`：按格式串把字节串读成一串值（元组）。
pub(crate) fn 结构化_解包(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式串 = 字符串(&实参, 0)?;
    let 格式 = 解析格式(&格式串)?;
    let 原始 = 取实参(&实参, 1)?;
    let 字节 = 字节值(&原始)?;
    let 总长 = 总字节数(&格式);
    if 字节.len() != 总长 {
        return Err(格式错误(format!(
            "解包 需要 {} 字节，实际给了 {} 字节",
            总长,
            字节.len()
        )));
    }
    let 本机 = 格式.字节序 == 字节序::本机 && 格式.对齐;
    let 大端 = match 格式.字节序 {
        字节序::大端 => true,
        字节序::小端 => false,
        字节序::本机 => !本机小端(),
    };
    let mut 位 = 0usize;
    let mut 输出: Vec<值> = Vec::new();
    for (码, 个数) in &格式.项 {
        let 码 = *码;
        let 个数 = *个数;
        let 单位 = 码大小(码, true).unwrap_or(1);
        if 本机 {
            位 += (单位 - 位 % 单位) % 单位;
        }
        match 码 {
            'x' => {
                位 += 字段字节数(码, 个数);
            }
            's' | 'p' => {
                let 段 = &字节[位..位 + 个数];
                if 码 == 'p' {
                    let 长 = (段[0] as usize).min(个数.saturating_sub(1));
                    输出.push(值::字节串(Rc::new(段[1..1 + 长].to_vec())));
                } else {
                    输出.push(值::字节串(Rc::new(段.to_vec())));
                }
                位 += 个数;
            }
            'c' => {
                输出.push(值::字节串(Rc::new(vec![字节[位]])));
                位 += 1;
            }
            '?' => {
                输出.push(值::布尔(字节[位] != 0));
                位 += 1;
            }
            'f' | 'd' => {
                let 宽 = if 码 == 'f' { 4 } else { 8 };
                let 无 = 读无符号(&字节[位..位 + 宽], 宽, 大端);
                let f = if 码 == 'f' {
                    f32::from_bits(无 as u32) as f64
                } else {
                    f64::from_bits(无)
                };
                输出.push(值::浮点(f));
                位 += 宽;
            }
            _ => {
                let 宽 = 码大小(码, true).unwrap_or(4);
                let 有符号 = matches!(码, 'b' | 'h' | 'i' | 'l' | 'q');
                for _ in 0..个数 {
                    let 无 = 读无符号(&字节[位..位 + 宽], 宽, 大端);
                    let 值参 = if 有符号 {
                        let 位宽 = 宽 * 8;
                        let 符号位 = 1u64 << (位宽 - 1);
                        let 补 = if 无 & 符号位 != 0 {
                            (无 | (u64::MAX << 位宽)) as i64
                        } else {
                            无 as i64
                        };
                        值::整数(补)
                    } else {
                        值::整数(无 as i64)
                    };
                    输出.push(值参);
                    位 += 宽;
                }
            }
        }
    }
    Ok(值::元组(Rc::new(输出)))
}

/// `大小(格式)`：这个格式串要多少字节（对应 `struct.calcsize`）。
pub(crate) fn 结构化_大小(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 格式串 = 字符串(&实参, 0)?;
    let 格式 = 解析格式(&格式串)?;
    Ok(值::整数(总字节数(&格式) as i64))
}

pub(crate) fn 建结构化() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "pack", 结构化_打包);
    b.函数("解包", "unpack", 结构化_解包);
    b.函数("大小", "calcsize", 结构化_大小);
    b.完成("结构化")
}
