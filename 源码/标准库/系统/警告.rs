//! `警告` 包：CPython `warnings` 的最小子集。
//!
//! 行为：默认「每类消息只提示一次」（对应 CPython 的 `default` 过滤），
//! 可以用 `简单过滤` 改成「忽略」「每次都提示」或「升级成异常」。
//!
//! 与 CPython 的差别：没有 `Warning` 异常类家族（只有 `类型错误` 之类的内建异常），
//! 也不带文件名与行号，输出固定是 `警告: 消息`，写到标准输出。

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum 过滤动作 {
    一次,
    显示,
    忽略,
    错误,
}

thread_local! {
    static 当前动作值: RefCell<过滤动作> = const { RefCell::new(过滤动作::一次) };
    static 已提示: RefCell<Option<std::collections::HashSet<String>>> =
        const { RefCell::new(None) };
}

fn 解析动作(名: &str) -> Result<过滤动作, 运行时错误> {
    match 名.trim() {
        "一次" | "默认" | "default" | "once" => Ok(过滤动作::一次),
        "显示" | "总是" | "always" => Ok(过滤动作::显示),
        "忽略" | "ignore" => Ok(过滤动作::忽略),
        "错误" | "error" => Ok(过滤动作::错误),
        其他 => Err(运行时错误::新建(
            "ValueError",
            format!("不认识的警告过滤动作：{其他}（可用：一次/显示/忽略/错误）"),
        )),
    }
}

pub(crate) fn 警告_发出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 消息 = match 实参.first() {
        Some(值::文本(t)) => t.to_string(),
        Some(其他) => 其他.类型名().to_string(),
        None => return Err(运行时错误::新建("TypeError", "发出() 至少要给一个消息")),
    };
    let 动作 = 当前动作值.with(|a| *a.borrow());
    match 动作 {
        过滤动作::忽略 => Ok(值::空),
        过滤动作::错误 => Err(运行时错误::新建("UserWarning", 消息)),
        过滤动作::显示 => {
            println!("警告: {消息}");
            Ok(值::空)
        }
        过滤动作::一次 => {
            let 新 = 已提示.with(|s| {
                let mut 槽 = s.borrow_mut();
                let 集 = 槽.get_or_insert_with(std::collections::HashSet::new);
                集.insert(消息.clone())
            });
            if 新 {
                println!("警告: {消息}");
            }
            Ok(值::空)
        }
    }
}

pub(crate) fn 警告_简单过滤(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = 字符串(&实参, 0)?;
    let 动作 = 解析动作(&名)?;
    当前动作值.with(|a| *a.borrow_mut() = 动作);
    Ok(值::空)
}

pub(crate) fn 警告_重置过滤(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    当前动作值.with(|a| *a.borrow_mut() = 过滤动作::一次);
    已提示.with(|s| {
        let mut 槽 = s.borrow_mut();
        if let Some(集) = 槽.as_mut() {
            集.clear();
        }
    });
    Ok(值::空)
}

pub(crate) fn 警告_当前动作(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = match 当前动作值.with(|a| *a.borrow()) {
        过滤动作::一次 => "一次",
        过滤动作::显示 => "显示",
        过滤动作::忽略 => "忽略",
        过滤动作::错误 => "错误",
    };
    Ok(文本值(名))
}

pub(crate) fn 建警告() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("发出", "warn", 警告_发出)
        .函数("简单过滤", "simplefilter", 警告_简单过滤)
        .函数("重置过滤", "resetwarnings", 警告_重置过滤)
        .函数("当前动作", "currentaction", 警告_当前动作);
    b.完成("警告")
}
