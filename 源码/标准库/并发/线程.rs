use super::*;

#[derive(Clone)]
pub(crate) struct 任务 {
    名称: String,
    函数值: 值,
    实参: Vec<值>,
}

thread_local! {
    static 线程任务: std::cell::RefCell<Vec<任务>> = std::cell::RefCell::new(Vec::new());
    static 线程已完成: std::cell::RefCell<Vec<(String, 值)>> =
        std::cell::RefCell::new(Vec::new());
}

pub(crate) fn 建线程() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("起线程", "Thread", 线程启动)
        .函数("等待全部", "join_all", 线程等待全部)
        .函数("等待线程", "join", 线程等待)
        .函数("待运行", "pending", 线程待运行)
        .函数("已结束", "已完成", 线程已结束)
        .函数("线程数", "active_count", 线程数)
        .函数("睡眠", "sleep", 线程睡眠)
        // 真线程、真共享、真锁：这一组是「真并发」的那一半（见 线程_真线程.rs）。
        .函数("起真线程", "start_thread", super::线程_真线程::起真线程)
        .函数("等待真线程", "join_thread", super::线程_真线程::等待真线程)
        .函数("是否结束", "is_alive", super::线程_真线程::是否结束)
        .函数("并行执行", "run_parallel", super::线程_真线程::并行执行)
        .函数("共享写入", "shared_write", super::线程_真线程::共享写入)
        .函数("共享读取", "shared_read", super::线程_真线程::共享读取)
        .函数("新建锁", "Lock", super::线程_真线程::新建锁)
        .函数("加锁", "acquire", super::线程_真线程::加锁)
        .函数("解锁", "release", super::线程_真线程::解锁)
        .函数("锁是否锁定", "locked", super::线程_真线程::锁是否锁定);
    b.完成("线程")
}

pub(crate) fn 线程启动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数 = 取实参(&实参, 0)?;
    let 名称 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => format!("线程{}", 线程任务.with(|c| c.borrow().len() + 1)),
    };
    let 调用实参集: Vec<值> = 实参.get(2..).map(|s| s.to_vec()).unwrap_or_default();
    线程任务.with(|c| {
        c.borrow_mut().push(任务 {
            名称: 名称.clone(),
            函数值: 函数,
            实参: 调用实参集,
        })
    });
    Ok(文本值(名称))
}

pub(crate) fn 线程运行一个(虚机: &mut 虚拟机, 下标: usize) -> Result<(String, 值), 运行时错误> {
    let 任务值 = 线程任务.with(|c| c.borrow_mut().remove(下标));
    let r = 虚机.调用值(&任务值.函数值, 任务值.实参, vec![])?;
    线程已完成.with(|c| c.borrow_mut().push((任务值.名称.clone(), r.clone())));
    Ok((任务值.名称, r))
}

/// 跑一个排队的绿线程任务；有任务就跑一个并返回真，没有就返回假。
///
/// 真线程那把「真锁」在等锁时靠这个函数**让出**一下：
/// 锁被别的绿线程占着时，让它先跑完，锁就空了。
pub(crate) fn 跑一个待运行任务(虚机: &mut 虚拟机) -> Result<bool, 运行时错误> {
    let 有任务 = 线程任务.with(|c| !c.borrow().is_empty());
    if !有任务 {
        return Ok(false);
    }
    线程运行一个(虚机, 0)?;
    Ok(true)
}

pub(crate) fn 线程等待(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    if let Some(v) = 线程已完成.with(|c| {
        c.borrow()
            .iter()
            .find(|(n, _)| *n == 名称)
            .map(|(_, v)| v.clone())
    }) {
        return Ok(v);
    }
    let 下标 = 线程任务.with(|c| c.borrow().iter().position(|t| t.名称 == 名称));
    let 下标 = 下标.ok_or_else(|| 运行时错误::新建("RuntimeError", format!("没有线程 “{}”", 名称)))?;
    let (_, v) = 线程运行一个(虚机, 下标)?;
    Ok(v)
}

pub(crate) fn 线程等待全部(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    while 线程任务.with(|c| !c.borrow().is_empty()) {
        线程运行一个(虚机, 0)?;
    }
    Ok(值::空)
}

pub(crate) fn 线程待运行(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 名称集: Vec<值> = 线程任务.with(|c| {
        c.borrow()
            .iter()
            .map(|t| 文本值(t.名称.clone()))
            .collect()
    });
    Ok(值::新建列表(名称集))
}

pub(crate) fn 线程已结束(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let 名称集: Vec<值> = 线程已完成.with(|c| {
        c.borrow()
            .iter()
            .map(|(n, _)| 文本值(n.clone()))
            .collect()
    });
    Ok(值::新建列表(名称集))
}

pub(crate) fn 线程数(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let n = 线程任务.with(|c| c.borrow().len()) + 线程已完成.with(|c| c.borrow().len());
    Ok(值::整数(n as i64))
}

pub(crate) fn 线程睡眠(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(值::浮点(secs)) = 实参.first() {
        let 毫秒值 = (*secs * 1000.0) as u64;
        std::thread::sleep(std::time::Duration::from_millis(毫秒值.min(5000)));
    }
    Ok(值::空)
}
