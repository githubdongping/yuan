//! `警告` 包：CPython `warnings` 的最小子集。
//!
//! 行为：默认「每类消息只提示一次」（对应 CPython 的 `default` 过滤），
//! 可以用 `简单过滤` 改成「忽略」「每次都提示」或「升级成异常」。
//!
//! - `过滤警告(动作, 匹配)`：按消息片段定制过滤（后加的优先）；
//! - `开始记录()` / `停止记录()`：把期间发出的警告收集成列表（对应 `catch_warnings(record=True)`）。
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
    /// 按消息片段定制的过滤表，**后加的在前**（与 CPython 一样后加优先）。
    static 过滤表: RefCell<Option<Vec<(过滤动作, String)>>> = const { RefCell::new(None) };
    /// 正在记录的警告列表（`开始记录` 之后非空）。
    static 记录中: RefCell<Option<std::rc::Rc<RefCell<Vec<值>>>>> = const { RefCell::new(None) };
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
    // 记录模式：收进列表，不打印。
    let 记录了 = 记录中.with(|r| {
        if let Some(列表) = r.borrow().as_ref() {
            let mut d = crate::值模块::字典::新建();
            d.插入(值::文本(Rc::from("消息")), 值::文本(Rc::from(消息.as_str())));
            列表.borrow_mut().push(值::新建字典(d));
            true
        } else {
            false
        }
    });
    if 记录了 {
        return Ok(值::空);
    }
    // 定制过滤优先。
    let 定制 = 过滤表.with(|f| {
        f.borrow().as_ref().and_then(|表| {
            表.iter()
                .find(|(_, 匹配)| 匹配.is_empty() || 消息.contains(匹配.as_str()))
                .map(|(动作, _)| *动作)
        })
    });
    let 动作 = match 定制 {
        Some(动作) => 动作,
        None => 当前动作值.with(|a| *a.borrow()),
    };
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

/// `过滤警告(动作, 匹配="")` —— 按消息片段定制过滤。
pub(crate) fn 警告_过滤警告(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 动作名 = 字符串(&实参, 0)?;
    let 动作 = 解析动作(&动作名)?;
    let 匹配 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None => String::new(),
        Some(值::空) => String::new(),
        _ => return Err(运行时错误::新建("TypeError", "过滤警告 的第二个参数应当是文本")),
    };
    过滤表.with(|f| {
        let mut 槽 = f.borrow_mut();
        let 表 = 槽.get_or_insert_with(Vec::new);
        // 后加的放前面：优先匹配。
        表.insert(0, (动作, 匹配));
    });
    Ok(值::空)
}

/// `清空过滤()` —— 清掉所有定制过滤。
pub(crate) fn 警告_清空过滤(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    过滤表.with(|f| *f.borrow_mut() = None);
    Ok(值::空)
}

/// `开始记录()` —— 之后的警告收进列表，不再打印。
pub(crate) fn 警告_开始记录(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = std::rc::Rc::new(RefCell::new(Vec::new()));
    记录中.with(|r| *r.borrow_mut() = Some(列表));
    Ok(值::空)
}

/// `停止记录()` —— 返回期间记录的警告列表（每项是 `{ "消息": … }`）。
pub(crate) fn 警告_停止记录(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 列表 = 记录中.with(|r| r.borrow_mut().take());
    match 列表 {
        Some(列表) => {
            let 内容 = 列表.borrow().clone();
            Ok(值::新建列表(内容))
        }
        None => Ok(值::新建列表(Vec::new())),
    }
}

pub(crate) fn 建警告() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("发出", "warn", 警告_发出)
        .函数("简单过滤", "simplefilter", 警告_简单过滤)
        .函数("重置过滤", "resetwarnings", 警告_重置过滤)
        .函数("当前动作", "currentaction", 警告_当前动作)
        .函数("过滤警告", "filterwarnings", 警告_过滤警告)
        .函数("清空过滤", "clearfilters", 警告_清空过滤)
        .函数("开始记录", "startcapture", 警告_开始记录)
        .函数("停止记录", "stopcapture", 警告_停止记录);
    b.完成("警告")
}
