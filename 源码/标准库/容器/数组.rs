//! `数组` 包：CPython 的 `array`——**同类型**数值的紧凑序列。
//!
//! `列表` 里能塞任何东西，每个元素都带一层 `值`；`数组` 只放一种宽度固定的数值，
//! 于是能直接 `转字节()` 变成一段紧凑的二进制（写文件、发套接字、喂 `内存视图`），
//! 也能从一段字节 `从字节()` 解回来。
//!
//! 与 CPython `array` 的对应关系：`数组('d', [1.5, 2])` ↔ `数组("d", [1.5, 2])`；
//! 类型码用单引号字符串，含义与 CPython 一致（除 `l`/`L` 固定按 4 字节）。

use super::*;
use crate::类型对象::{新建类型, 类型对象, 类型种类};

thread_local! {
    static 数组型缓存: RefCell<Option<Rc<类型对象>>> = const { RefCell::new(None) };
}

const 字段类型码: &str = "类型码";
const 字段数据: &str = "数据";

/// 类型码 →（宽度字节, 是否有符号整数, 是否浮点）。
fn 类型码信息(码: &str) -> Option<(usize, bool, bool)> {
    match 码 {
        "b" => Some((1, true, false)),
        "B" => Some((1, false, false)),
        "h" => Some((2, true, false)),
        "H" => Some((2, false, false)),
        "i" | "l" => Some((4, true, false)),
        "I" | "L" => Some((4, false, false)),
        "q" => Some((8, true, false)),
        "Q" => Some((8, false, false)),
        "f" => Some((4, false, true)),
        "d" => Some((8, false, true)),
        _ => None,
    }
}

fn 方法值(中文: &str, 英文: &str, 函数: crate::值模块::原生函数, 说明: &str) -> 值 {
    值::内建(内建函数对象::新建(中文, 英文, 函数, 说明))
}

fn 数组类型(虚机: &mut 虚拟机) -> Result<Rc<类型对象>, 运行时错误> {
    if let Some(t) = 数组型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 表: HashMap<String, 值> = HashMap::new();
    let 方法们: [(&str, &str, crate::值模块::原生函数, &str); 17] = [
        ("添加", "append", 数组_添加, "在末尾加一项"),
        ("扩展", "extend", 数组_扩展, "把另一个序列接上来"),
        ("插入", "insert", 数组_插入, "在指定位置插入"),
        ("弹出", "pop", 数组_弹出, "弹出并返回一项"),
        ("删除", "remove", 数组_删除, "删掉第一个相等的项"),
        ("查找", "index", 数组_查找, "找第一处相等项的位置"),
        ("计数", "count", 数组_计数, "数一数有几个相等项"),
        ("反转", "reverse", 数组_反转, "原地反转"),
        ("转列表", "tolist", 数组_转列表, "变成普通列表"),
        ("转字节", "tobytes", 数组_转字节, "按小端打包成字节串"),
        ("从字节", "frombytes", 数组_从字节, "从字节串追加解出来的项"),
        ("字节交换", "byteswap", 数组_字节交换, "按元素的字节序翻转"),
        ("从列表", "fromlist", 数组_从列表, "从列表追加"),
        ("写文件", "tofile", 数组_写文件, "把内容按字节写进文件"),
        ("读文件", "fromfile", 数组_读文件, "从文件读 n 个元素追加"),
        ("__长度__", "__len__", 数组_长度, "元素个数"),
        ("__获取项__", "__getitem__", 数组_取项, "按下标取一项"),
    ];
    for (中文, 英文, 函数, 说明) in 方法们 {
        表.insert(中文.to_string(), 方法值(中文, 英文, 函数, 说明));
    }
    let 基准 = 虚机.解释器.内建类型表.对象类型.clone();
    let t = 新建类型("数组", &[基准], 表, 类型种类::对象, false)?;
    数组型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// 取实例字段。
fn 字段(自身: &值, 名: &str) -> Result<值, 运行时错误> {
    if let 值::实例(实) = 自身 {
        if let Some(v) = 实.borrow().字典字段.borrow().get(名).cloned() {
            return Ok(v);
        }
    }
    Err(运行时错误::新建("TypeError", "这不是数组对象"))
}

fn 类型码(自身: &值) -> Result<String, 运行时错误> {
    match 字段(自身, 字段类型码)? {
        值::文本(t) => Ok(t.to_string()),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("数组的类型码坏了：{}", 其他.类型名()),
        )),
    }
}

fn 数据(自身: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    match 字段(自身, 字段数据)? {
        值::列表(l) => Ok(l),
        _ => Err(运行时错误::新建("TypeError", "数组的数据坏了")),
    }
}

fn 宽度(自身: &值) -> Result<(usize, bool, bool), 运行时错误> {
    let 码 = 类型码(自身)?;
    类型码信息(&码).ok_or_else(|| {
        运行时错误::新建("ValueError", format!("不认识这种类型码：{}", 码))
    })
}

/// 把一个值转成该数组能存的整数（或浮点），越界报错。
fn 转项(值参: &值, 有符号: bool, 浮点: bool, 位宽: usize) -> Result<值, 运行时错误> {
    if 浮点 {
        return match 值参 {
            值::浮点(f) => Ok(值::浮点(*f)),
            值::整数(n) => Ok(值::浮点(*n as f64)),
            值::布尔(b) => Ok(值::浮点(if *b { 1.0 } else { 0.0 })),
            其他 => Err(运行时错误::新建(
                "TypeError",
                format!("数组要的是数字，收到 {}", 其他.类型名()),
            )),
        };
    }
    let 数 = match 值参 {
        值::整数(n) => *n,
        值::布尔(b) => *b as i64,
        其他 => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("数组要的是整数，收到 {}", 其他.类型名()),
            ))
        }
    };
    let 字节数 = 位宽 as u32;
    let (下限, 上限) = if 有符号 {
        let 上限 = (1i128 << (字节数 * 8 - 1)) - 1;
        let 下限 = -(1i128 << (字节数 * 8 - 1));
        (下限, 上限)
    } else {
        (0i128, (1i128 << (字节数 * 8)) - 1)
    };
    let 大 = 数 as i128;
    if 大 < 下限 || 大 > 上限 {
        return Err(运行时错误::新建(
            "OverflowError",
            format!("{} 超出了这个数组能存的范围", 数),
        ));
    }
    Ok(值::整数(数))
}

// -- 方法 ----------------------------------------------------------------

fn 数组_添加(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    let 项 = 转项(&项, 有符号, 浮点, 位宽)?;
    数据(&自身)?.borrow_mut().push(项);
    Ok(值::空)
}

fn 数组_扩展(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 源 = 取实参(&实参, 1)?;
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    let 项们 = 虚机.迭代为列表(&源)?;
    let 数据 = 数据(&自身)?;
    for 项 in &项们 {
        let 项 = 转项(项, 有符号, 浮点, 位宽)?;
        数据.borrow_mut().push(项);
    }
    Ok(值::空)
}

fn 数组_插入(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 位置 = 整数实参(&实参, 1)?;
    let 项 = 取实参(&实参, 2)?;
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    let 项 = 转项(&项, 有符号, 浮点, 位宽)?;
    let 数据 = 数据(&自身)?;
    let mut 借 = 数据.borrow_mut();
    let 长 = 借.len() as i64;
    let 位 = if 位置 < 0 {
        (长 + 位置).max(0)
    } else {
        位置.min(长)
    };
    借.insert(位 as usize, 项);
    Ok(值::空)
}

fn 数组_弹出(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 数据 = 数据(&自身)?;
    let 长 = 数据.borrow().len() as i64;
    if 长 == 0 {
        return Err(运行时错误::新建("IndexError", "从空数组里弹出"));
    }
    let 位置 = match 实参.get(1) {
        Some(值::整数(n)) => {
            let 位 = if *n < 0 { 长 + *n } else { *n };
            if 位 < 0 || 位 >= 长 {
                return Err(运行时错误::新建("IndexError", format!("下标 {} 超出范围", n)));
            }
            位
        }
        Some(其他) if !matches!(其他, 值::空) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("下标得是整数，收到 {}", 其他.类型名()),
            ))
        }
        _ => 长 - 1,
    };
    let 项 = {
        let mut 借 = 数据.borrow_mut();
        借.remove(位置 as usize)
    };
    Ok(项)
}

fn 同(虚机: &mut 虚拟机, 甲: &值, 乙: &值) -> Result<bool, 运行时错误> {
    let 结果 = 虚机.比较(crate::语法树::比较运算::相等, 甲, 乙)?;
    Ok(结果.为真())
}

fn 数组_删除(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 数据 = 数据(&自身)?;
    let 快照 = 数据.borrow().clone();
    let 位 = {
        let mut 结果 = None;
        for (i, x) in 快照.iter().enumerate() {
            if 同(虚机, x, &项)? {
                结果 = Some(i);
                break;
            }
        }
        结果
    };
    let mut 借 = 数据.borrow_mut();
    if let Some(位) = 位 {
        借.remove(位);
        Ok(值::空)
    } else {
        Err(运行时错误::新建(
            "ValueError",
            "数组里没有这个值".to_string(),
        ))
    }
}

fn 数组_查找(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 数据 = 数据(&自身)?;
    let 快照 = 数据.borrow().clone();
    let mut 位 = None;
    for (i, x) in 快照.iter().enumerate() {
        if 同(虚机, x, &项)? {
            位 = Some(i);
            break;
        }
    }
    match 位 {
        Some(位) => Ok(值::整数(位 as i64)),
        None => Err(运行时错误::新建(
            "ValueError",
            "数组里没有这个值".to_string(),
        )),
    }
}

fn 数组_计数(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 项 = 取实参(&实参, 1)?;
    let 数据 = 数据(&自身)?;
    let 快照 = 数据.borrow().clone();
    let mut 数 = 0i64;
    for x in 快照.iter() {
        if 同(虚机, x, &项)? {
            数 += 1;
        }
    }
    Ok(值::整数(数))
}

fn 数组_反转(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    数据(&自身)?.borrow_mut().reverse();
    Ok(值::空)
}

fn 数组_转列表(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 项 = 数据(&自身)?.borrow().clone();
    Ok(值::列表(Rc::new(RefCell::new(项))))
}

fn 数组_长度(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    Ok(值::整数(数据(&自身)?.borrow().len() as i64))
}

fn 数组_取项(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 下标 = 整数实参(&实参, 1)?;
    let 数据 = 数据(&自身)?;
    let 借 = 数据.borrow();
    let 长 = 借.len() as i64;
    let 位 = if 下标 < 0 { 长 + 下标 } else { 下标 };
    if 位 < 0 || 位 >= 长 {
        return Err(运行时错误::新建(
            "IndexError",
            format!("数组下标 {} 超出范围", 下标),
        ));
    }
    Ok(借[位 as usize].clone())
}

fn 数组_转字节(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let (位宽, _有符号, 浮点) = 宽度(&自身)?;
    let 数据 = 数据(&自身)?;
    let 借 = 数据.borrow();
    let mut 输出: Vec<u8> = Vec::with_capacity(借.len() * 位宽);
    for 项 in 借.iter() {
        match 项 {
            值::浮点(f) if 位宽 == 4 => 输出.extend_from_slice(&(*f as f32).to_le_bytes()),
            值::浮点(f) => 输出.extend_from_slice(&f.to_le_bytes()),
            值::整数(n) => {
                let 字节 = n.to_le_bytes();
                输出.extend_from_slice(&字节[..位宽]);
            }
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("数组里出现了不可打包的值（浮点={}）", 浮点),
                ))
            }
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

fn 数组_从字节(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 源 = 取实参(&实参, 1)?;
    let 字节: Vec<u8> = match 源 {
        值::字节串(b) => b.as_ref().clone(),
        值::字节数组(b) => b.borrow().clone(),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("从字节 需要字节串，收到 {}", 源.类型名()),
            ))
        }
    };
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    if 字节.len() % 位宽 != 0 {
        return Err(运行时错误::新建(
            "ValueError",
            format!("字节数 {} 不是宽度 {} 的整数倍", 字节.len(), 位宽),
        ));
    }
    let 数据 = 数据(&自身)?;
    for 块 in 字节.chunks(位宽) {
        数据.borrow_mut().push(解一块(块, 位宽, 有符号, 浮点));
    }
    Ok(值::空)
}

fn 解一块(块: &[u8], 位宽: usize, 有符号: bool, 浮点: bool) -> 值 {
    if 浮点 {
        if 位宽 == 4 {
            值::浮点(f32::from_le_bytes([块[0], 块[1], 块[2], 块[3]]) as f64)
        } else {
            let mut 八 = [0u8; 8];
            八.copy_from_slice(块);
            值::浮点(f64::from_le_bytes(八))
        }
    } else {
        let mut 八 = [0u8; 8];
        let 补 = if 有符号 && (块[位宽 - 1] & 0x80) != 0 { 0xFF } else { 0 };
        八[..位宽].copy_from_slice(块);
        八[位宽..].iter_mut().for_each(|x| *x = 补);
        值::整数(i64::from_le_bytes(八))
    }
}

/// 按字节交换每个元素（等同于对每个元素做 byteswap）。
fn 数组_字节交换(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    if 位宽 == 1 {
        return Ok(值::空);
    }
    let 原 = 数组_转字节(虚机, vec![自身.clone()])?;
    let 字节 = match 原 {
        值::字节串(b) => b.as_ref().clone(),
        _ => return Ok(值::空),
    };
    let 数据 = 数据(&自身)?;
    数据.borrow_mut().clear();
    for 块 in 字节.chunks(位宽) {
        let mut 反: Vec<u8> = 块.to_vec();
        反.reverse();
        数据.borrow_mut().push(解一块(&反, 位宽, 有符号, 浮点));
    }
    Ok(值::空)
}

/// 从普通列表（或任何可迭代对象）追加。
fn 数组_写文件(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 路径 = 取实参(&实参, 1)?;
    let 路径文本 = match 路径 {
        值::文本(t) => t.to_string(),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("写文件 需要路径文本，收到 {}", 路径.类型名()),
            ))
        }
    };
    let 字节 = 数组_转字节(虚机, vec![自身])?;
    let 内容 = match 字节 {
        值::字节串(b) => b.as_ref().clone(),
        _ => Vec::new(),
    };
    match std::fs::write(&路径文本, &内容) {
        Ok(()) => Ok(值::空),
        Err(e) => Err(运行时错误::新建(
            "OSError",
            format!("写文件失败 {}：{}", 路径文本, e),
        )),
    }
}

fn 数组_读文件(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 路径 = 取实参(&实参, 1)?;
    let 路径文本 = match 路径 {
        值::文本(t) => t.to_string(),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("读文件 需要路径文本，收到 {}", 路径.类型名()),
            ))
        }
    };
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    let 个数 = if 实参.len() > 2 {
        match &实参[2] {
            值::整数(n) => *n as usize,
            值::空 => usize::MAX,
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    "读文件 的个数必须是整数",
                ))
            }
        }
    } else {
        usize::MAX
    };
    let 全部 = match std::fs::read(&路径文本) {
        Ok(b) => b,
        Err(e) => {
            return Err(运行时错误::新建(
                "OSError",
                format!("读文件失败 {}：{}", 路径文本, e),
            ))
        }
    };
    if 全部.len() % 位宽 != 0 {
        return Err(运行时错误::新建(
            "ValueError",
            format!("文件长度 {} 不是元素宽度 {} 的整数倍", 全部.len(), 位宽),
        ));
    }
    let 数据 = 数据(&自身)?;
    let mut 已读 = 0usize;
    for 块 in 全部.chunks(位宽) {
        if 已读 >= 个数 {
            break;
        }
        数据.borrow_mut().push(解一块(块, 位宽, 有符号, 浮点));
        已读 += 1;
    }
    Ok(值::空)
}

fn 数组_从列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 取实参(&实参, 0)?;
    let 源 = 取实参(&实参, 1)?;
    let (位宽, 有符号, 浮点) = 宽度(&自身)?;
    let 数据 = 数据(&自身)?;
    let 项们 = match &源 {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        _ => 虚机.迭代为列表(&源)?,
    };
    for 项 in 项们 {
        let 转 = 转项(&项, 有符号, 浮点, 位宽)?;
        数据.borrow_mut().push(转);
    }
    Ok(值::空)
}

/// 建 `数组` 模块。
pub(crate) fn 建数组() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("数组", "array", 数组_构造);
    b.完成("数组")
}

fn 数组_构造(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 码 = match 取实参(&实参, 0)? {
        值::文本(t) => t.to_string(),
        其他 => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("类型码得是文本，收到 {}", 其他.类型名()),
            ))
        }
    };
    let (位宽, 有符号, 浮点) = 类型码信息(&码)
        .ok_or_else(|| 运行时错误::新建("ValueError", format!("不认识这种类型码：{}", 码)))?;
    let mut 初始: Vec<值> = Vec::new();
    if let Some(源) = 实参.get(1) {
        if !matches!(源, 值::空) {
            for 项 in 虚机.迭代为列表(源)? {
                let 项 = 转项(&项, 有符号, 浮点, 位宽)?;
                初始.push(项);
            }
        }
    }
    let 类型 = 数组类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [
            (字段类型码.to_string(), 值::文本(Rc::from(码.as_str()))),
            (
                字段数据.to_string(),
                值::列表(Rc::new(RefCell::new(初始))),
            ),
        ],
    ))
}
