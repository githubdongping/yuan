use super::*;

pub(crate) struct 套接字状态 {
    名称: String,
    地址: String,
    端口: i64,
    收件箱: Vec<Vec<u8>>,
    对端: Option<String>,
}

thread_local! {
    static 套接字表: std::cell::RefCell<Vec<Rc<std::cell::RefCell<套接字状态>>>> =
        std::cell::RefCell::new(Vec::new());
    static 套接字号: std::cell::Cell<usize> = std::cell::Cell::new(0);
}

pub(crate) fn 解析地址(地址值: &str) -> (String, i64) {
    match 地址值.rsplit_once(':') {
        Some((host, 端口)) => (host.to_string(), 端口.parse::<i64>().unwrap_or(0)),
        None => (地址值.to_string(), 0),
    }
}

pub(crate) fn 套接字名字(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    match 取实参(实参, i)? {
        值::文本(s) => Ok(s.to_string()),
        值::字典(d) => match d.borrow().取(&文本值("名字")) {
            Some(值::文本(s)) => Ok(s.to_string()),
            _ => Err(运行时错误::新建("TypeError", "套接字对象缺少名字")),
        },
        _ => Err(运行时错误::新建("TypeError", "需要一个套接字")),
    }
}

pub(crate) fn 套接字查找(名称: &str) -> Option<Rc<std::cell::RefCell<套接字状态>>> {
    套接字表.with(|c| {
        c.borrow()
            .iter()
            .find(|s| s.borrow().名称 == 名称)
            .cloned()
    })
}

pub(crate) fn 建套接字() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("套接字", "socket", 套接字新建)
        .函数("绑定", "bind", 套接字绑定)
        .函数("连接", "connect", 套接字连接)
        .函数("发送", "send", 套接字发送)
        .函数("接收", "recv", 套接字接收)
        .函数("取地址", "getsockname", 套接字取地址)
        .函数("关闭", "close", 套接字关闭);
    b.完成("网络套接字")
}

pub(crate) fn 套接字新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 种类2 = match 实参.first() {
        Some(值::文本(s)) => s.to_string(),
        _ => "tcp".to_string(),
    };
    let 序列值 = 套接字号.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    });
    let 名称 = format!("套接字{}", 序列值);
    套接字表.with(|c| {
        c.borrow_mut().push(Rc::new(std::cell::RefCell::new(套接字状态 {
            名称: 名称.clone(),
            地址: String::new(),
            端口: 0,
            收件箱: Vec::new(),
            对端: None,
        })))
    });
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("名字"), 文本值(名称));
    d.插入(文本值("种类"), 文本值(种类2));
    Ok(值::新建字典(d))
}

pub(crate) fn 套接字绑定(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let 地址值 = 字符串(&实参, 1)?;
    let (host, 端口) = 解析地址(&地址值);
    if let Some(s) = 套接字查找(&名称) {
        let mut 状态 = s.borrow_mut();
        状态.地址 = host;
        状态.端口 = 端口;
    }
    Ok(文本值(地址值))
}

pub(crate) fn 套接字连接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let 地址值 = 字符串(&实参, 1)?;
    if let Some(s) = 套接字查找(&名称) {
        s.borrow_mut().对端 = Some(地址值.clone());
    }
    Ok(文本值(地址值))
}

pub(crate) fn 套接字发送(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let 数据 = 字节值(&取实参(&实参, 1)?)?;
    let 对端 = 套接字查找(&名称).and_then(|s| s.borrow().对端.clone());
    let n = 数据.len() as i64;
    if let Some(peer_addr) = 对端 {
        let 目标 = 套接字表.with(|c| {
            c.borrow()
                .iter()
                .find(|s| {
                    let 状态 = s.borrow();
                    !状态.地址.is_empty() && format!("{}:{}", 状态.地址, 状态.端口) == peer_addr
                })
                .cloned()
        });
        if let Some(t) = 目标 {
            t.borrow_mut().收件箱.push(数据);
        }
    }
    Ok(值::整数(n))
}

pub(crate) fn 套接字接收(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let s = 套接字查找(&名称).ok_or_else(|| 运行时错误::新建("OSError", "套接字已关闭"))?;
    let 数据 = {
        let mut 状态 = s.borrow_mut();
        if 状态.收件箱.is_empty() {
            return Err(运行时错误::新建("OSError", "套接字没有可接收的数据"));
        }
        状态.收件箱.remove(0)
    };
    Ok(值::字节串(Rc::new(数据)))
}

pub(crate) fn 套接字取地址(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    let s = 套接字查找(&名称).ok_or_else(|| 运行时错误::新建("OSError", "套接字已关闭"))?;
    let (host, 端口) = {
        let 状态 = s.borrow();
        (状态.地址.clone(), 状态.端口)
    };
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("地址"), 文本值(format!("{}:{}", host, 端口)));
    d.插入(文本值("端口"), 值::整数(端口));
    Ok(值::新建字典(d))
}

pub(crate) fn 套接字关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 套接字名字(&实参, 0)?;
    套接字表.with(|c| c.borrow_mut().retain(|s| s.borrow().名称 != 名称));
    Ok(值::空)
}
