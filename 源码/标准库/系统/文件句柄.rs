//! 文件句柄 —— `io.open()` 的真实现。
//!
//! CPython 的 `open()` 返回一个带方法、能 `with`、`close()` 之后不能再用的文件对象。
//! 我们这里用「线程局部句柄表 + 实例」实现同一套语义：实例里只放句柄号，真正的
//! `std::fs::File` 放在表里，方法通过句柄号取回它。这样文件对象能像普通对象那样
//! 传参、赋给变量、放进容器，也不会因为 GC 复制而丢句柄。

use super::*;
use crate::内建类型::内建类型_字节::字节_解码按名;
use crate::内建类型::内建类型_文本::文本_编码按名;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};

/// 一个打开着的文件。
struct 句柄 {
    文件: File,
    模式: String,
    可读: bool,
    可写: bool,
    追加: bool,
    文本: bool,
    编码: String,
    路径: String,
    已关闭: bool,
}

thread_local! {
    static 句柄表: RefCell<HashMap<u64, 句柄>> = RefCell::new(HashMap::new());
    static 下一个号: RefCell<u64> = const { RefCell::new(1) };
    static 类型缓存: RefCell<Option<Rc<crate::类型对象::类型对象>>> = const { RefCell::new(None) };
}

/// 句柄号 → 实例字段名。
const 字段句柄号: &str = "句柄号";

/// 取出实例里的句柄号（第一个实参必须是文件对象）。
fn 句柄号(实参: &[值]) -> Result<u64, 运行时错误> {
    let 第一个 = 取实参(实参, 0)?;
    let 值::实例(实例) = 第一个 else {
        return Err(运行时错误::新建(
            "TypeError",
            format!("第一个参数必须是文件对象，却得到 {}", 第一个.类型名()),
        ));
    };
    let 字段 = 实例.borrow().字典字段.borrow().get(字段句柄号).cloned();
    match 字段 {
        Some(值::整数(n)) => Ok(n as u64),
        _ => Err(运行时错误::新建("TypeError", "这不是文件对象")),
    }
}

/// 在句柄上执行一段逻辑，自动处理「已经关了」。
fn 用句柄<T>(
    实参: &[值],
    f: impl FnOnce(&mut 句柄) -> Result<T, 运行时错误>,
) -> Result<T, 运行时错误> {
    let 号 = 句柄号(实参)?;
    句柄表.with(|表| {
        let mut 表 = 表.borrow_mut();
        let 句柄 = 表
            .get_mut(&号)
            .ok_or_else(|| 运行时错误::新建("ValueError", "文件对象已失效（可能已被关闭）"))?;
        if 句柄.已关闭 {
            return Err(运行时错误::新建(
                "ValueError",
                format!("对已关闭的文件进行操作：{}", 句柄.路径),
            ));
        }
        f(句柄)
    })
}

/// 把实例里的「已关闭」字段也置真。
fn 标记关闭(实参: &[值]) {
    if let Some(值::实例(实例)) = 实参.first() {
        let 借用 = 实例.borrow();
        借用
            .字典字段
            .borrow_mut()
            .insert("已关闭".to_string(), 值::布尔(true));
    }
}

/// 模式串 → （文本模式, 可读, 可写, 追加）。
fn 解析模式(模式: &str) -> Result<(bool, bool, bool, bool), 运行时错误> {
    let 文本 = !模式.contains('b');
    let 可读 = 模式.contains('r') || 模式.contains('+');
    let 可写 = 模式.contains('w') || 模式.contains('a') || 模式.contains('x') || 模式.contains('+');
    let 追加 = 模式.contains('a');
    let 合法 = !模式.is_empty()
        && 模式
            .chars()
            .all(|c| matches!(c, 'r' | 'w' | 'a' | 'x' | 'b' | 't' | '+'));
    if !合法 {
        return Err(运行时错误::新建(
            "ValueError",
            format!("无效的模式：{}", 模式),
        ));
    }
    Ok((文本, 可读, 可写, 追加))
}

/// 取一个文本值（关键字实参用）。
fn 文本转字符串(v: &值, 名: &str) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("{} 必须是文本，却得到 {}", 名, 其他.类型名()),
        )),
    }
}

/// `打开(路径, 模式 = "r", 编码 = "utf-8")` —— 对应 CPython 的 `open`。
pub(crate) fn 文件_打开(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 通过「实例方法」调用时会带上自身，这里也接受。
    let 实参: &[值] = if matches!(实参.first(), Some(值::实例(_))) {
        &实参[1..]
    } else {
        &实参[..]
    };
    let 关键字 = crate::内建形参::取走(虚机);
    let 路径 = 字符串(实参, 0)?;
    let 模式 = if 实参.len() > 1 {
        字符串(实参, 1)?
    } else if let Some(v) = 关键字.get("模式") {
        文本转字符串(v, "模式")?
    } else {
        "r".to_string()
    };
    let 编码 = if 实参.len() > 2 {
        字符串(实参, 2)?
    } else if let Some(v) = 关键字.get("编码") {
        文本转字符串(v, "编码")?
    } else {
        "utf-8".to_string()
    };
    let (文本, 可读, 可写, 追加) = 解析模式(&模式)?;

    let mut 选项 = OpenOptions::new();
    选项.read(可读).write(可写 || 追加);
    if 模式.contains('a') {
        选项.append(true);
        选项.create(true);
    }
    if 模式.contains('w') {
        选项.truncate(true);
        选项.create(true);
    }
    if 模式.contains('x') {
        选项.create_new(true);
        选项.write(true);
    }
    let 文件 = 选项.open(&路径).map_err(|e| {
        运行时错误::新建(
            match e.kind() {
                std::io::ErrorKind::NotFound => "FileNotFoundError",
                std::io::ErrorKind::PermissionDenied => "PermissionError",
                std::io::ErrorKind::AlreadyExists => "FileExistsError",
                _ => "OSError",
            },
            format!("无法打开文件 “{}”：{}", 路径, e),
        )
    })?;

    let 号 = 下一个号.with(|n| {
        let mut n = n.borrow_mut();
        let 号 = *n;
        *n += 1;
        号
    });
    句柄表.with(|表| {
        表.borrow_mut().insert(
            号,
            句柄 {
                文件,
                模式: 模式.clone(),
                可读,
                可写: 可写 || 追加,
                追加,
                文本,
                编码: 编码.clone(),
                路径: 路径.clone(),
                已关闭: false,
            },
        );
    });

    let 类型 = 文件类型(虚机)?;
    Ok(值::新建实例带字典(
        &类型,
        [
            (字段句柄号.to_string(), 值::整数(号 as i64)),
            ("名称".to_string(), 文本值(路径.clone())),
            ("模式".to_string(), 文本值(模式)),
            ("编码".to_string(), 文本值(编码)),
            ("已关闭".to_string(), 值::布尔(false)),
        ],
    ))
}

/// 文件对象的类型（带方法），进程内缓存一份。
/// `for 行 in 文件` 的下一行：读到文件尾就抛 StopIteration。
pub(crate) fn 文件_下一个(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 文件_读行(虚拟机, 实参)?;
    let 到末尾 = match &文本 {
        值::文本(t) => t.is_empty(),
        _ => false,
    };
    if 到末尾 {
        return Err(运行时错误::新建("StopIteration", ""));
    }
    Ok(文本)
}

pub(crate) fn 文件类型(_虚拟机: &mut 虚拟机) -> Result<Rc<crate::类型对象::类型对象>, 运行时错误> {
    if let Some(t) = 类型缓存.with(|c| c.borrow().clone()) {
        return Ok(t);
    }
    let mut 方法: HashMap<String, 值> = HashMap::new();
    方法.insert(
        "读".to_string(),
        值::内建(内建函数对象::新建("读", "read", 文件_读, "读 n 个字符/字节")),
    );
    方法.insert(
        "读行".to_string(),
        值::内建(内建函数对象::新建("读行", "readline", 文件_读行, "读一行")),
    );
    方法.insert(
        "读全部行".to_string(),
        值::内建(内建函数对象::新建(
            "读全部行",
            "readlines",
            文件_读全部行,
            "读到末尾，按行切",
        )),
    );
    方法.insert(
        "写".to_string(),
        值::内建(内建函数对象::新建("写", "write", 文件_写, "写文本/字节")),
    );
    方法.insert(
        "写多行".to_string(),
        值::内建(内建函数对象::新建("写多行", "writelines", 文件_写多行, "写若干行")),
    );
    方法.insert(
        "定位".to_string(),
        值::内建(内建函数对象::新建("定位", "seek", 文件_定位, "移动读写位置")),
    );
    方法.insert(
        "位置".to_string(),
        值::内建(内建函数对象::新建("位置", "tell", 文件_位置, "当前读写位置")),
    );
    方法.insert(
        "关闭".to_string(),
        值::内建(内建函数对象::新建("关闭", "close", 文件_关闭, "关闭文件")),
    );
    方法.insert(
        "可读".to_string(),
        值::内建(内建函数对象::新建("可读", "readable", 文件_可读, "能不能读")),
    );
    方法.insert(
        "可写".to_string(),
        值::内建(内建函数对象::新建("可写", "writable", 文件_可写, "能不能写")),
    );
    方法.insert(
        "刷新".to_string(),
        值::内建(内建函数对象::新建("刷新", "flush", 文件_刷新, "把缓冲写下去")),
    );
    方法.insert(
        "__进入__".to_string(),
        值::内建(内建函数对象::新建(
            "__进入__",
            "__enter__",
            文件_进入,
            "配合 使用 语句：返回文件自身",
        )),
    );
    方法.insert(
        "__退出__".to_string(),
        值::内建(内建函数对象::新建(
            "__退出__",
            "__exit__",
            文件_退出,
            "配合 使用 语句：离开时关闭文件",
        )),
    );
    方法.insert(
        "__下一个__".to_string(),
        值::内建(内建函数对象::新建(
            "__下一个__",
            "__next__",
            文件_下一个,
            "每次读一行，读到末尾抛 StopIteration",
        )),
    );
    let 基准 = _虚拟机.解释器.内建类型表.对象类型.clone();
    let t = crate::类型对象::新建类型(
        "文件",
        &[基准],
        方法,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    类型缓存.with(|c| *c.borrow_mut() = Some(t.clone()));
    Ok(t)
}

/// 从当前位置读到末尾，返回（起点, 剩余字节）。
fn 读剩余(句柄: &mut 句柄) -> Result<(u64, Vec<u8>), 运行时错误> {
    let 起点 = 句柄
        .文件
        .stream_position()
        .map_err(|e| 运行时错误::新建("OSError", format!("定位失败：{}", e)))?;
    let mut 缓冲 = Vec::new();
    句柄
        .文件
        .read_to_end(&mut 缓冲)
        .map_err(|e| 运行时错误::新建("OSError", format!("读失败：{}", e)))?;
    Ok((起点, 缓冲))
}

fn 移到(句柄: &mut 句柄, 位置: u64) -> Result<(), 运行时错误> {
    句柄
        .文件
        .seek(SeekFrom::Start(位置))
        .map(|_| ())
        .map_err(|e| 运行时错误::新建("OSError", format!("定位失败：{}", e)))
}

/// 文本模式下解码一段字节。
fn 解码(句柄: &句柄, 数据: &[u8]) -> Result<String, 运行时错误> {
    字节_解码按名(数据, &句柄.编码)
}

/// `读(n = -1)`。
pub(crate) fn 文件_读(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n: i64 = if 实参.len() > 1 {
        整数实参(&实参, 1)?
    } else {
        -1
    };
    用句柄(&实参, |句柄| {
        let (起点, 数据) = 读剩余(句柄)?;
        if !句柄.可读 {
            return Err(运行时错误::新建(
                "OSError",
                format!("文件不是以读模式打开的：{}", 句柄.路径),
            ));
        }
        if !句柄.文本 {
            let 取 = if n < 0 {
                数据.len()
            } else {
                (n as usize).min(数据.len())
            };
            移到(句柄, 起点 + 取 as u64)?;
            return Ok(值::字节串(std::rc::Rc::new(数据[..取].to_vec())));
        }
        let 全文 = 解码(句柄, &数据)?;
        let 取数 = if n < 0 {
            全文.chars().count()
        } else {
            (n as usize).min(全文.chars().count())
        };
        let 片段: String = 全文.chars().take(取数).collect();
        let 用字节 = 文本_编码按名(&片段, &句柄.编码)?.len();
        移到(句柄, 起点 + 用字节 as u64)?;
        Ok(文本值(片段))
    })
}

/// `读行()`：读到换行（含换行）为止；到末尾返回空文本。
pub(crate) fn 文件_读行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        let (起点, 数据) = 读剩余(句柄)?;
        let 终点 = match 数据.iter().position(|b| *b == b'\n') {
            Some(i) => i + 1,
            None => 数据.len(),
        };
        移到(句柄, 起点 + 终点 as u64)?;
        let 片段 = &数据[..终点];
        if 句柄.文本 {
            Ok(文本值(解码(句柄, 片段)?))
        } else {
            Ok(值::字节串(std::rc::Rc::new(片段.to_vec())))
        }
    })
}

/// `读全部行()`：读剩下的全部内容，按行切开（保留换行）。
pub(crate) fn 文件_读全部行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        let (起点, 数据) = 读剩余(句柄)?;
        移到(句柄, 起点 + 数据.len() as u64)?;
        let 文本 = 解码(句柄, &数据)?;
        let mut 行表 = Vec::new();
        let mut 当前 = String::new();
        for ch in 文本.chars() {
            当前.push(ch);
            if ch == '\n' {
                行表.push(文本值(std::mem::take(&mut 当前)));
            }
        }
        if !当前.is_empty() {
            行表.push(文本值(当前));
        }
        Ok(列表值(行表))
    })
}

/// 实参 → 要写出去的字节。
fn 待写字节(实参: &[值], 句柄: &句柄, i: usize) -> Result<Vec<u8>, 运行时错误> {
    let v = 取实参(实参, i)?;
    match &v {
        值::文本(s) => {
            if !句柄.文本 {
                return Err(运行时错误::新建(
                    "TypeError",
                    "二进制模式只能写字节串，收到的是文本",
                ));
            }
            文本_编码按名(s, &句柄.编码)
        }
        值::字节串(b) => {
            if 句柄.文本 {
                return Err(运行时错误::新建(
                    "TypeError",
                    "文本模式只能写文本，收到的是字节串",
                ));
            }
            Ok(b.as_ref().clone())
        }
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("只能写文本或字节串，却得到 {}", v.类型名()),
        )),
    }
}

/// `写(数据)`：返回写出的字符数/字节数。
pub(crate) fn 文件_写(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        if !句柄.可写 {
            return Err(运行时错误::新建(
                "OSError",
                format!("文件不是以写模式打开的：{}", 句柄.路径),
            ));
        }
        let 数据 = 待写字节(&实参, 句柄, 1)?;
        let 数量 = match 取实参(&实参, 1)? {
            值::文本(s) => s.chars().count(),
            _ => 数据.len(),
        };
        句柄
            .文件
            .write_all(&数据)
            .map_err(|e| 运行时错误::新建("OSError", format!("写失败：{}", e)))?;
        Ok(值::整数(数量 as i64))
    })
}

/// `写多行(行列表)`。
pub(crate) fn 文件_写多行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        let 行表 = match 取实参(&实参, 1)? {
            值::列表(l) => l.borrow().clone(),
            其它 => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("写多行 需要列表，却得到 {}", 其它.类型名()),
                ))
            }
        };
        for 行 in 行表 {
            let 单个 = vec![实参[0].clone(), 行];
            let 数据 = 待写字节(&单个, 句柄, 1)?;
            句柄
                .文件
                .write_all(&数据)
                .map_err(|e| 运行时错误::新建("OSError", format!("写失败：{}", e)))?;
        }
        Ok(值::空)
    })
}

/// `定位(偏移, 起点 = 0)`：0 绝对、1 相对当前、2 相对末尾。
pub(crate) fn 文件_定位(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 偏移 = if 实参.len() > 1 {
        整数实参(&实参, 1)?
    } else {
        0
    };
    let 起点 = if 实参.len() > 2 {
        整数实参(&实参, 2)?
    } else {
        0
    };
    用句柄(&实参, |句柄| {
        let 目标 = match 起点 {
            0 => SeekFrom::Start(偏移.max(0) as u64),
            1 => SeekFrom::Current(偏移),
            2 => SeekFrom::End(偏移),
            _ => {
                return Err(运行时错误::新建(
                    "ValueError",
                    format!("定位 的起点只能是 0/1/2，得到 {}", 起点),
                ))
            }
        };
        let 新位置 = 句柄
            .文件
            .seek(目标)
            .map_err(|e| 运行时错误::新建("OSError", format!("定位失败：{}", e)))?;
        Ok(值::整数(新位置 as i64))
    })
}

/// `位置()`。
pub(crate) fn 文件_位置(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        let 位置 = 句柄
            .文件
            .stream_position()
            .map_err(|e| 运行时错误::新建("OSError", format!("定位失败：{}", e)))?;
        Ok(值::整数(位置 as i64))
    })
}

/// `关闭()`：重复关闭不报错（与 CPython 一致）。
/// `使用 文件.打开(...) 作为 f:` 进入时返回文件自身。
pub(crate) fn 文件_进入(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(实参.into_iter().next().unwrap_or(值::空))
}

/// `使用` 块结束时关闭文件；不吞异常（返回 `假`）。
pub(crate) fn 文件_退出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned();
    match 自身 {
        Some(v) => {
            文件_关闭(虚拟机, vec![v])?;
            Ok(值::布尔(false))
        }
        None => Ok(值::布尔(false)),
    }
}

pub(crate) fn 文件_关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 号 = 句柄号(&实参)?;
    句柄表.with(|表| {
        if let Some(句柄) = 表.borrow_mut().get_mut(&号) {
            if !句柄.已关闭 {
                let _ = 句柄.文件.flush();
                句柄.已关闭 = true;
            }
        }
    });
    标记关闭(&实参);
    Ok(值::空)
}

/// `可读()`。
pub(crate) fn 文件_可读(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| Ok(值::布尔(句柄.可读)))
}

/// `可写()`。
pub(crate) fn 文件_可写(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| Ok(值::布尔(句柄.可写)))
}

/// `刷新()`。
pub(crate) fn 文件_刷新(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用句柄(&实参, |句柄| {
        句柄
            .文件
            .flush()
            .map_err(|e| 运行时错误::新建("OSError", format!("刷新失败：{}", e)))?;
        Ok(值::空)
    })
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 造句柄(标签: &str, 文本: bool, 可读: bool, 可写: bool) -> (std::path::PathBuf, 句柄) {
        let 目录 = std::path::PathBuf::from("构建/临时");
        let _ = std::fs::create_dir_all(&目录);
        let 路径 = 目录.join(format!("句柄测试_{}_{}.txt", 标签, std::process::id()));
        let 文件 = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&路径)
            .expect("建临时文件");
        let 显示名 = 路径.display().to_string();
        (
            路径,
            句柄 {
                文件,
                模式: "r+".to_string(),
                可读,
                可写,
                追加: false,
                文本,
                编码: "utf-8".to_string(),
                路径: 显示名,
                已关闭: false,
            },
        )
    }

    #[test]
    fn 模式解析认读写追加与二进制() {
        assert_eq!(解析模式("r").unwrap(), (true, true, false, false));
        assert_eq!(解析模式("wb").unwrap(), (false, false, true, false));
        assert_eq!(解析模式("a").unwrap(), (true, false, true, true));
        assert_eq!(解析模式("rb+").unwrap(), (false, true, true, false));
    }

    #[test]
    fn 模式非法要报错() {
        assert!(解析模式("q").is_err());
        assert!(解析模式("").is_err());
    }

    #[test]
    fn 写入与读回一致() {
        let (路径, mut 句柄) = 造句柄("写读", true, true, true);
        句柄.文件.write_all("甲\n乙\n".as_bytes()).unwrap();
        移到(&mut 句柄, 0).unwrap();
        let (起点, 数据) = 读剩余(&mut 句柄).unwrap();
        assert_eq!(起点, 0);
        assert_eq!(解码(&句柄, &数据).unwrap(), "甲\n乙\n");
        let _ = std::fs::remove_file(路径);
    }

    #[test]
    fn 按字节切行不会切坏多字节字符() {
        let (路径, mut 句柄) = 造句柄("切行", true, true, true);
        句柄.文件.write_all("汉字\n第二行".as_bytes()).unwrap();
        移到(&mut 句柄, 0).unwrap();
        let (起点, 数据) = 读剩余(&mut 句柄).unwrap();
        let 终点 = 数据.iter().position(|b| *b == b'\n').unwrap() + 1;
        移到(&mut 句柄, 起点 + 终点 as u64).unwrap();
        assert_eq!(解码(&句柄, &数据[..终点]).unwrap(), "汉字\n");
        let (_, 余下) = 读剩余(&mut 句柄).unwrap();
        assert_eq!(解码(&句柄, &余下).unwrap(), "第二行");
        let _ = std::fs::remove_file(路径);
    }

    #[test]
    fn 编码按名能用() {
        let 字节 = 文本_编码按名("甲乙", "utf-8").unwrap();
        assert_eq!(字节.len(), 6);
        assert_eq!(字节_解码按名(&字节, "utf-8").unwrap(), "甲乙");
    }
}
