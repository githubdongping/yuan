//! 内建函数：打印、输入、退出与协程辅助。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

thread_local! {
    /// 真线程里把 `打印` 的内容**收集**起来，而不是打到屏幕上。
    ///
    /// 真线程（`线程.起真线程`）跑的是另一个解释器实例，它的输出要能收回主线程，
    /// 所以这里放一个线程局部（thread-local）的收集桶：主线程是 `None`，
    /// 行为跟从前完全一样；真线程里是 `Some(文本)`，`打印` 就往桶里追加。
    static 输出收集处: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// 开始收集本线程的 `打印` 输出（真线程用）。
pub(crate) fn 开始收集输出() {
    输出收集处.with(|c| {
        *c.borrow_mut() = Some(String::new());
    });
}

/// 结束收集并取回本线程攒下的 `打印` 输出。
pub(crate) fn 结束收集输出() -> String {
    输出收集处.with(|c| c.borrow_mut().take().unwrap_or_default())
}

/// 现在是不是在收集输出（收集中就别打到屏幕上了）。
fn 正在收集输出() -> bool {
    输出收集处.with(|c| c.borrow().is_some())
}

/// 把一段文本追加到收集桶里（不在收集中就打到屏幕）。
fn 输出文本(全文: &str) {
    if 正在收集输出() {
        输出收集处.with(|c| {
            if let Some(桶) = c.borrow_mut().as_mut() {
                桶.push_str(全文);
            }
        });
        return;
    }
    print!("{}", 全文);
    use std::io::Write;
    let _ = std::io::stdout().flush();
}

/// `垃圾回收()`：强制做一次循环垃圾回收。
///
/// 可选参数是自动回收的阈值（0 = 每次自动触发都关闭自动回收），
/// 返回这次清掉的对象数。
/// `睡眠(秒)` —— 返回一个「到点就完成」的未来。
///
/// 在任务里 `等待 睡眠(0.05)` 会真正挂起，把 CPU 让给别的任务；
/// 不在任务里等待它，循环也会按时把它完成。
pub(crate) fn 睡眠(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = match 实参.first() {
        Some(v) => match v.取数值() {
            Some(n) => n.取浮点(),
            None => {
                return Err(虚机.构造运行时错误(
                    "TypeError",
                    format!("睡眠 需要数字，得到 {}", v.类型名()),
                ))
            }
        },
        None => 0.0,
    };
    if 秒集.is_nan() || 秒集 < 0.0 {
        return Err(虚机.构造运行时错误("ValueError", "睡眠 的秒数不能是负数或 NaN"));
    }
    let 截止时间 = std::time::Instant::now() + std::time::Duration::from_secs_f64(秒集);
    let f = crate::事件循环::未来对象::待定(crate::事件循环::待办操作::睡眠(截止时间));
    // 任务运行期间 `vm.线程.事件循环` 正被借出去跑，先暂存，循环下一步会收走。
    虚机.线程.待定定时器.push((截止时间, f.clone()));
    Ok(值::未来(f))
}

/// `运行(协程)` —— 提交一个任务，跑到底，返回它的返回值。
pub(crate) fn 运行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 协程值 = match 实参.first() {
        Some(值::生成器(g)) if g.borrow().是协程 => g.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("运行 需要一个协程（异步定义的函数），得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "运行 需要一个协程")),
    };
    let 句柄 = 虚机.线程.事件循环.提交(&协程值)?;
    // 循环需要 `&mut 虚拟机`，而它自己也是 `虚拟机` 的字段 —— 先搬出来再还给回去。
    let mut 低位指针 = std::mem::take(&mut 虚机.线程.事件循环);
    let r = 低位指针.运行(虚机);
    虚机.线程.事件循环 = 低位指针;
    r?;
    let 输出 = 句柄.borrow().结果();
    Ok(输出.unwrap_or(值::空))
}

/// `创建任务(协程)` —— 提交一个任务但**不**等它，返回一个代表它的未来。
pub(crate) fn 创建任务(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 协程值 = match 实参.first() {
        Some(值::生成器(g)) if g.borrow().是协程 => g.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("创建任务 需要一个协程，得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "创建任务 需要一个协程")),
    };
    let 句柄 = crate::事件循环::未来对象::待定(crate::事件循环::待办操作::手动);
    虚机.线程.待定提交.push((协程值, 句柄.clone()));
    Ok(值::未来(句柄))
}

/// `新建未来()` —— 一个手工完成的未来（配合 `完成()` 用）。
pub(crate) fn 新建未来(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    Ok(值::未来(crate::事件循环::未来对象::待定(
        crate::事件循环::待办操作::手动,
    )))
}

/// `完成(未来, 值)` —— 把未来置成就绪，并唤醒等它的任务。
pub(crate) fn 完成未来(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = match 实参.first() {
        Some(值::未来(f)) => f.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("完成 需要未来对象，得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "完成 需要一个未来对象")),
    };
    let v = 实参.get(1).cloned().unwrap_or(值::空);
    let 等待集 = f.borrow_mut().完成(v);
    虚机.线程.待定唤醒.extend(等待集);
    Ok(值::空)
}

pub(crate) fn 回收(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(值::整数(t)) = 实参.first() {
        let t = *t;
        crate::回收器::配置(t > 0, if t > 0 { t as usize } else { 0 });
    }
    let n = 虚机.回收垃圾();
    Ok(值::整数(n as i64))
}

/// `打印(值, …)` —— 关键字：`分隔=`（sep）、`结束=`（end）、`文件=`（file）、`刷新=`（flush）。
///
/// 与 CPython 的 `print` 一一对应：`打印(1, 2, 结束="")` 就是 `print(1, 2, end="")`。
pub(crate) fn 打印(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚机);
    let 分隔符 = match 关键字.get("分隔") {
        Some(v) => 虚机.转文本(v)?,
        None => " ".to_string(),
    };
    let 结束 = match 关键字.get("结束") {
        Some(v) => 虚机.转文本(v)?,
        None => "\n".to_string(),
    };
    let mut 片段: Vec<String> = Vec::with_capacity(实参.len());
    for a in &实参 {
        片段.push(虚机.转文本(a)?);
    }
    let 全文 = format!("{}{}", 片段.join(&分隔符), 结束);
    match 关键字.get("文件").cloned() {
        None | Some(值::空) => {
            输出文本(&全文);
        }
        Some(文件对象) => {
            // 写到文件对象：调用它的「写」方法。
            let 写 = 虚机.取属性(&文件对象, "写")?;
            虚机.调用值(&写, vec![文本值(全文)], vec![])?;
            if matches!(关键字.get("刷新"), Some(值::布尔(true))) {
                if let Ok(刷新) = 虚机.取属性(&文件对象, "刷新") {
                    let _ = 虚机.调用值(&刷新, vec![], vec![]);
                }
            }
        }
    }
    Ok(值::空)
}

pub(crate) fn 输入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚机);
    let 提示值 = if let Some(p) = 实参.first() {
        虚机.转文本(p)?
    } else if let Some(v) = 关键字.get("提示") {
        虚机.转文本(v)?
    } else {
        String::new()
    };
    print!("{}", 提示值);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut 行 = String::new();
    match std::io::stdin().read_line(&mut 行) {
        Ok(0) => Err(运行时错误::新建("EOFError", "输入：读到文件末尾")),
        Ok(_) => {
            while 行.ends_with('\n') || 行.ends_with('\r') {
                行.pop();
            }
            Ok(文本值(行))
        }
        Err(e) => Err(运行时错误::新建("OSError", format!("输入失败：{}", e))),
    }
}

pub(crate) fn 退出(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let 代码值 = match 实参.first() {
        Some(值::整数(n)) => *n,
        _ => 0,
    };
    Err(运行时错误::新建(
        "SystemExit",
        format!("程序退出（退出码 {}）", 代码值),
    ))
}

/// `帮助(对象)`：打印对象的说明；不给对象就打印总览。
pub(crate) fn 帮助(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 行 = match 实参.first() {
        None => "源语言帮助：用「帮助(对象)」查看某个值的说明；文档在 文档/学习 下。".to_string(),
        Some(对象) => {
            let 类型名 = 对象.类型名();
            match 虚机.取属性(对象, "文档") {
                Ok(值::文本(文本)) if !文本.trim().is_empty() => {
                    format!("{}：{}", 类型名, 文本.trim().lines().next().unwrap_or(""))
                }
                _ => match 对象 {
                    值::文本(文本) => format!("文本：{}", 文本),
                    _ => format!("{}：暂无说明（文档见 文档/学习 与 文档/库参考.md）", 类型名),
                },
            }
        }
    };
    let _ = 虚机;
    println!("{}", 行);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Ok(值::空)
}

/// `断点()`：没有调试器接入时不做事（和 CPython 在无调试器时一致）。
pub(crate) fn 断点(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

/// 与 CPython 的 `copyright` 对齐：返回版权说明。
pub(crate) fn 版权(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值("版权所有 (c) 2026 源语言项目"))
}

/// 与 CPython 的 `credits` 对齐：返回致谢名单。
pub(crate) fn 致谢(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值("源语言项目：全体贡献者"))
}

/// 与 CPython 的 `license` 对齐：返回许可说明。
pub(crate) fn 许可(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值("MIT 许可证"))
}
