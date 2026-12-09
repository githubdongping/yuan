// -- 子进程 ---------------------------------------------------------------
//
// 对应 CPython 的 `subprocess`：`运行` / `调用` / `启动`。
//   - 命令可以是一条**文本**（走外壳，等价 `shell=True`），
//     也可以是**列表**（第一项是程序，其余是参数，等价 `shell=False`，不经过外壳）；
//   - `运行(命令, 选项?)` 的选项是字典：`捕获`（缺省真，等价 `capture_output`）、`输入`、`检查`；
//   - `启动` 返回进程对象（字典），配 `等待` / `是否运行` / `杀死` 使用。

use super::*;

use std::collections::HashMap;
use std::io::Write;
use std::process::{Child, Command, Stdio};

thread_local! {
    static 进程表: std::cell::RefCell<HashMap<u64, Child>> =
        std::cell::RefCell::new(HashMap::new());
    static 下一个号: std::cell::RefCell<u64> = const { std::cell::RefCell::new(1) };
}

const 字段句柄号: &str = "句柄号";

fn 新号() -> u64 {
    下一个号.with(|号| {
        let mut 借用 = 号.borrow_mut();
        let 当前 = *借用;
        *借用 += 1;
        当前
    })
}

/// 命令参数：文本（走外壳）或列表（直接执行）。
enum 命令形式 {
    外壳(String),
    直行(Vec<String>),
}

fn 取命令(实参: &[值]) -> Result<命令形式, 运行时错误> {
    let v = 取实参(实参, 0)?;
    match &v {
        值::文本(t) => Ok(命令形式::外壳(t.to_string())),
        值::列表(l) => {
            let 借用 = l.borrow();
            if 借用.is_empty() {
                return Err(运行时错误::新建("IndexError", "命令列表不能是空的"));
            }
            let mut 项 = Vec::with_capacity(借用.len());
            for (i, 参数) in 借用.iter().enumerate() {
                match 参数 {
                    值::文本(t) => 项.push(t.to_string()),
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            format!("命令列表的第 {} 项必须是文本，得到 {}", i + 1, 参数.类型名()),
                        ))
                    }
                }
            }
            Ok(命令形式::直行(项))
        }
        _ => Err(运行时错误::新建(
            "TypeError",
            format!(
                "命令必须是文本（走外壳）或文本列表（直接执行），得到 {}",
                v.类型名()
            ),
        )),
    }
}

/// 第二个参数（可选）是选项字典：`捕获` / `输入` / `检查`。
struct 选项 {
    捕获: bool,
    检查: bool,
    输入: Option<值>,
}

fn 读选项(实参: &[值]) -> Result<选项, 运行时错误> {
    let mut 选项 = 选项 {
        捕获: true,
        检查: false,
        输入: None,
    };
    if 实参.len() < 2 {
        return Ok(选项);
    }
    let v = &实参[1];
    let d = match v {
        值::字典(d) => d,
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("第二个参数必须是选项字典，得到 {}", v.类型名()),
            ))
        }
    };
    let 借用 = d.borrow();
    let 取 = |名: &str| -> Option<值> { 借用.取(&文本值(名)).cloned() };
    for 名 in ["捕获", "capture_output"] {
        if let Some(v) = 取(名) {
            选项.捕获 = match v {
                值::布尔(b) => b,
                值::整数(n) => n != 0,
                值::文本(t) => matches!(t.as_ref(), "真" | "True" | "true" | "1"),
                _ => 选项.捕获,
            };
        }
    }
    for 名 in ["检查", "check"] {
        if let Some(v) = 取(名) {
            选项.检查 = match v {
                值::布尔(b) => b,
                值::整数(n) => n != 0,
                值::文本(t) => matches!(t.as_ref(), "真" | "True" | "true" | "1"),
                _ => 选项.检查,
            };
        }
    }
    for 名 in ["输入", "input"] {
        if let Some(v) = 取(名) {
            选项.输入 = Some(v);
        }
    }
    Ok(选项)
}

fn 造命令(形式: &命令形式) -> Command {
    match 形式 {
        命令形式::外壳(文本) => {
            let (外壳, 参数) = crate::平台::外壳命令();
            let mut 命令 = Command::new(外壳);
            命令.args([参数, 文本]);
            命令
        }
        命令形式::直行(项) => {
            let mut 命令 = Command::new(&项[0]);
            命令.args(&项[1..]);
            命令
        }
    }
}

fn 输入字节(值: &值) -> Result<Vec<u8>, 运行时错误> {
    match 值 {
        值::文本(t) => Ok(t.as_bytes().to_vec()),
        值::字节串(b) => Ok(b.to_vec()),
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("输入 必须是文本或字节串，得到 {}", 值.类型名()),
        )),
    }
}

pub(crate) fn 子进程运行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 形式 = 取命令(&实参)?;
    let 选项 = 读选项(&实参)?;

    let mut 命令 = 造命令(&形式);
    if 选项.捕获 || 选项.输入.is_some() {
        命令.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if 选项.输入.is_some() {
        命令.stdin(Stdio::piped());
    }
    let mut 子项 = 命令
        .spawn()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法运行命令：{}", e)))?;

    if let Some(输入值) = 选项.输入 {
        let 数据 = 输入字节(&输入值)?;
        if let Some(mut 标准输入) = 子项.stdin.take() {
            let _ = 标准输入.write_all(&数据);
        }
    }

    let 输出 = 子项
        .wait_with_output()
        .map_err(|e| 运行时错误::新建("OSError", format!("等待命令结束失败：{}", e)))?;
    结束结果(输出, 选项.检查)
}

fn 结束结果(输出: std::process::Output, 检查: bool) -> Result<值, 运行时错误> {
    let 码 = 输出.status.code().unwrap_or(-1);
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("返回码"), 值::整数(码 as i64));
    d.插入(
        文本值("输出"),
        文本值(String::from_utf8_lossy(&输出.stdout).trim_end().to_string()),
    );
    d.插入(
        文本值("错误输出"),
        文本值(String::from_utf8_lossy(&输出.stderr).trim_end().to_string()),
    );
    if 检查 && 码 != 0 {
        return Err(运行时错误::新建(
            "CalledProcessError",
            format!("命令返回了退出码 {}", 码),
        ));
    }
    Ok(值::新建字典(d))
}

pub(crate) fn 子进程调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let r = 子进程运行(虚机, 实参)?;
    if let 值::字典(d) = &r {
        return Ok(d.borrow().取(&文本值("返回码")).cloned().unwrap_or(值::整数(-1)));
    }
    Ok(值::整数(-1))
}

pub(crate) fn 子进程启动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 形式 = 取命令(&实参)?;
    let mut 命令 = 造命令(&形式);
    let 子项 = 命令
        .spawn()
        .map_err(|e| 运行时错误::新建("OSError", format!("无法启动命令：{}", e)))?;
    let 进程号 = 子项.id() as i64;
    let 号 = 新号();
    进程表.with(|表| 表.borrow_mut().insert(号, 子项));
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值(字段句柄号), 值::整数(号 as i64));
    d.插入(文本值("进程号"), 值::整数(进程号));
    Ok(值::新建字典(d))
}

fn 取句柄号(实参: &[值], 下标: usize) -> Result<u64, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    match &v {
        值::字典(d) => match d.borrow().取(&文本值(字段句柄号)) {
            Some(值::整数(n)) => Ok(*n as u64),
            _ => Err(运行时错误::新建("TypeError", "第一个参数必须是 子进程.启动() 返回的进程")),
        },
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("第一个参数必须是进程对象，得到 {}", v.类型名()),
        )),
    }
}

pub(crate) fn 子进程等待(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 号 = 取句柄号(&实参, 0)?;
    进程表.with(|表| {
        let mut 借用 = 表.borrow_mut();
        match 借用.get_mut(&号) {
            Some(子项) => {
                let 状态 = 子项
                    .wait()
                    .map_err(|e| 运行时错误::新建("OSError", format!("等待进程失败：{}", e)))?;
                借用.remove(&号);
                Ok(值::整数(状态.code().unwrap_or(-1) as i64))
            }
            None => Err(运行时错误::新建("OSError", "这个进程已经等过了")),
        }
    })
}

pub(crate) fn 子进程是否运行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 号 = 取句柄号(&实参, 0)?;
    进程表.with(|表| {
        let mut 借用 = 表.borrow_mut();
        match 借用.get_mut(&号) {
            Some(子项) => match 子项.try_wait() {
                Ok(Some(状态)) => {
                    let 码 = 状态.code().unwrap_or(-1);
                    借用.remove(&号);
                    let mut d = crate::值模块::字典::新建();
                    d.插入(文本值("运行中"), 值::布尔(false));
                    d.插入(文本值("返回码"), 值::整数(码 as i64));
                    Ok(值::新建字典(d))
                }
                Ok(None) => {
                    let mut d = crate::值模块::字典::新建();
                    d.插入(文本值("运行中"), 值::布尔(true));
                    d.插入(文本值("返回码"), 值::空);
                    Ok(值::新建字典(d))
                }
                Err(e) => Err(运行时错误::新建("OSError", format!("查询进程状态失败：{}", e))),
            },
            None => Err(运行时错误::新建("OSError", "这个进程已经结束了")),
        }
    })
}

pub(crate) fn 子进程杀死(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 号 = 取句柄号(&实参, 0)?;
    进程表.with(|表| {
        let mut 借用 = 表.borrow_mut();
        match 借用.get_mut(&号) {
            Some(子项) => {
                子项
                    .kill()
                    .map_err(|e| 运行时错误::新建("OSError", format!("结束进程失败：{}", e)))?;
                借用.remove(&号);
                Ok(值::空)
            }
            None => Err(运行时错误::新建("OSError", "这个进程已经结束了")),
        }
    })
}

pub(crate) fn 建子进程() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("运行", "run", 子进程运行)
        .函数("调用", "call", 子进程调用)
        .函数("启动", "Popen", 子进程启动)
        .函数("等待", "wait", 子进程等待)
        .函数("是否运行", "poll", 子进程是否运行)
        .函数("杀死", "kill", 子进程杀死);
    b.完成("子进程")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 列表命令直接执行() {
        let mut 虚机 = crate::虚拟机::虚拟机::新建().expect("虚拟机");
        let 命令 = 值::新建列表(vec![文本值("cmd"), 文本值("/c"), 文本值("echo hi")]);
        let 结果 = 子进程运行(&mut 虚机, vec![命令]).unwrap();
        match 结果 {
            值::字典(d) => {
                let b = d.borrow();
                match b.取(&文本值("返回码")) {
                    Some(值::整数(n)) => assert_eq!(*n, 0),
                    _ => panic!("返回码必须是整数"),
                }
                match b.取(&文本值("输出")) {
                    Some(值::文本(t)) => assert_eq!(&**t, "hi"),
                    _ => panic!("输出必须是文本"),
                }
            }
            _ => panic!("运行 必须返回字典"),
        }
    }

    #[test]
    fn 检查失败要报错() {
        let mut 虚机 = crate::虚拟机::虚拟机::新建().expect("虚拟机");
        let 命令 = 值::新建列表(vec![文本值("cmd"), 文本值("/c"), 文本值("exit 3")]);
        let 选项 = 值::新建字典({
            let mut d = crate::值模块::字典::新建();
            d.插入(文本值("检查"), 值::布尔(true));
            d
        });
        let 出错 = 子进程运行(&mut 虚机, vec![命令, 选项]);
        match 出错 {
            Err(e) => assert_eq!(&*e.异常类型, "CalledProcessError"),
            Ok(v) => panic!("检查 应当报错，实际 {:?}", v.类型名()),
        }
    }

    #[test]
    fn 启动后能等待() {
        let mut 虚机 = crate::虚拟机::虚拟机::新建().expect("虚拟机");
        let 命令 = 值::新建列表(vec![文本值("cmd"), 文本值("/c"), 文本值("exit 0")]);
        let 进程 = 子进程启动(&mut 虚机, vec![命令]).unwrap();
        let 码 = 子进程等待(&mut 虚机, vec![进程]).unwrap();
        match 码 {
            值::整数(n) => assert_eq!(n, 0),
            _ => panic!("等待 必须返回整数"),
        }
    }
}
