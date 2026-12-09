// ———————————————————————————————————————————————————————————
// 网络请求 / 调度 / 选择器（P7 补回：urllib / sched / selectors 子集）
// ———————————————————————————————————————————————————————————

use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub(crate) fn 网络字典(对组: Vec<(&str, 值)>) -> 值 {
    let mut d = 字典::新建();
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    值::新建字典(d)
}

pub(crate) fn 网络文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(文本错误(format!("需要文本，得到「{}」", 其他.类型名()))),
    }
}

/// `解析网址("http://example.com:8080/a/b?q=1")` → `{方案, 主机, 端口, 路径, 查询}`。
pub(crate) fn 网络解析网址(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 网址 = 字符串(&实参, 0)?;
    let (scheme, 其余) = match 网址.find("://") {
        Some(i) => (网址[..i].to_string(), 网址[i + 3..].to_string()),
        None => (String::new(), 网址.clone()),
    };
    let (authority, path_part) = match 其余.find('/') {
        Some(i) => (其余[..i].to_string(), 其余[i..].to_string()),
        None => (其余.clone(), "/".to_string()),
    };
    let (host, port) = match authority.rfind(':') {
        Some(i) => (
            authority[..i].to_string(),
            authority[i + 1..].to_string(),
        ),
        None => (authority.clone(), String::new()),
    };
    let (path, query) = match path_part.find('?') {
        Some(i) => (path_part[..i].to_string(), path_part[i + 1..].to_string()),
        None => (path_part.clone(), String::new()),
    };
    let 端口值 = if port.is_empty() {
        值::空
    } else {
        match port.parse::<i64>() {
            Ok(n) => 值::整数(n),
            Err(_) => 值::空,
        }
    };
    Ok(网络字典(vec![
        ("方案", 值::文本(Rc::from(scheme.as_str()))),
        ("主机", 值::文本(Rc::from(host.as_str()))),
        ("端口", 端口值),
        ("路径", 值::文本(Rc::from(path.as_str()))),
        ("查询", 值::文本(Rc::from(query.as_str()))),
    ]))
}

pub(crate) fn 网络打开(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 网址 = 字符串(&实参, 0)?;
    let 超时值毫秒值 = match 实参.get(1) {
        Some(值::整数(n)) => *n,
        _ => 5000,
    };
    if !网址.starts_with("http://") {
        return Err(运行时错误::新建(
            "OSError",
            format!("只支持 http:// 网址：{}", 网址),
        ));
    }
    let 其余 = &网址[7..];
    let (authority, path) = match 其余.find('/') {
        Some(i) => (&其余[..i], &其余[i..]),
        None => (其余, "/"),
    };
    let (host, port) = match authority.rfind(':') {
        Some(i) => (&authority[..i], authority[i + 1..].parse::<u16>().unwrap_or(80)),
        None => (authority, 80),
    };
    let 地址 = format!("{}:{}", host, port);
    let mut 流值 = TcpStream::connect(&地址)
        .map_err(|e| 运行时错误::新建("OSError", format!("连接 {} 失败：{}", 地址, e)))?;
    let _ = 流值.set_read_timeout(Some(Duration::from_millis(超时值毫秒值 as u64)));
    let _ = 流值.set_write_timeout(Some(Duration::from_millis(超时值毫秒值 as u64)));
    let 请求值 = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        path, host
    );
    流值
        .write_all(请求值.as_bytes())
        .map_err(|e| 运行时错误::新建("OSError", format!("发送请求失败：{}", e)))?;
    let mut 缓冲: Vec<u8> = Vec::new();
    流值
        .read_to_end(&mut 缓冲)
        .map_err(|e| 运行时错误::新建("OSError", format!("读取响应失败：{}", e)))?;
    let 文本错误 = String::from_utf8_lossy(&缓冲).to_string();
    let (head, 主体) = match 文本错误.find("\r\n\r\n") {
        Some(i) => (文本错误[..i].to_string(), 文本错误[i + 4..].to_string()),
        None => (文本错误.clone(), String::new()),
    };
    let 状态值: i64 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(网络字典(vec![
        ("状态", 值::整数(状态值)),
        ("头", 值::文本(Rc::from(head.as_str()))),
        ("正文", 值::文本(Rc::from(主体.as_str()))),
    ]))
}

pub(crate) fn 网络获取(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let r = 网络打开(虚机, 实参)?;
    if let 值::字典(d) = &r {
        if let Some(v) = d.borrow().取(&值::文本(Rc::from("正文"))) {
            return Ok(v.clone());
        }
    }
    Ok(值::空)
}

pub(crate) fn 建网络请求() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析网址", "urlparse", 网络解析网址)
        .函数("打开", "urlopen", 网络打开)
        .函数("获取", "get", 网络获取);
    b.完成("网络请求")
}

// —— 调度 ——

pub(crate) fn 调度项(v: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    if let 值::字典(d) = v {
        if let Some(值::列表(l)) = d.borrow().取(&值::文本(Rc::from("任务"))) {
            return Ok(l.clone());
        }
    }
    Err(文本错误("调度器对象不合法"))
}

pub(crate) fn 调度新建(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    d.插入(值::文本(Rc::from("任务")), 值::新建列表(Vec::new()));
    Ok(值::新建字典(d))
}

pub(crate) fn 调度进入(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 调度值 = 取实参(&实参, 0)?;
    let 项目 = 调度项(&调度值)?;
    let 延迟值 = match 取实参(&实参, 1)? {
        值::整数(n) => n,
        值::浮点(f) => f as i64,
        其他 => return Err(文本错误(format!("延迟必须是数字，得到「{}」", 其他.类型名()))),
    };
    let 函数 = 取实参(&实参, 2)?;
    let mut 形参集 = Vec::new();
    for a in 实参.iter().skip(3) {
        形参集.push(a.clone());
    }
    项目.borrow_mut().push(网络字典(vec![
        ("时间", 值::整数(延迟值)),
        ("函数", 函数),
        ("参数", 值::新建列表(形参集)),
    ]));
    Ok(值::空)
}

pub(crate) fn 调度运行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 调度值 = 取实参(&实参, 0)?;
    let 项目 = 调度项(&调度值)?;
    let mut 任务集: Vec<值> = 项目.borrow().clone();
    项目.borrow_mut().clear();
    任务集.sort_by_key(|t| match t {
        值::字典(d) => match d.borrow().取(&值::文本(Rc::from("时间"))) {
            Some(值::整数(n)) => *n,
            _ => 0,
        },
        _ => 0,
    });
    for t in 任务集 {
        if let 值::字典(d) = &t {
            let d = d.borrow();
            let 函数 = d
                .取(&值::文本(Rc::from("函数")))
                .cloned()
                .unwrap_or(值::空);
            let 形参集 = match d.取(&值::文本(Rc::from("参数"))) {
                Some(值::列表(l)) => l.borrow().clone(),
                _ => Vec::new(),
            };
            drop(d);
            虚机.调用值(&函数, 形参集, Vec::new())?;
        }
    }
    Ok(值::空)
}

pub(crate) fn 调度空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 调度值 = 取实参(&实参, 0)?;
    let 项目 = 调度项(&调度值)?;
    let 空值集 = 项目.borrow().is_empty();
    Ok(值::布尔(空值集))
}

pub(crate) fn 建调度() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("调度器", "scheduler", 调度新建)
        .函数("进入", "enter", 调度进入)
        .函数("运行", "run", 调度运行)
        .函数("空", "empty", 调度空);
    b.完成("调度")
}

// —— 选择器 ——

pub(crate) fn 选择器项(v: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    if let 值::字典(d) = v {
        if let Some(值::列表(l)) = d.borrow().取(&值::文本(Rc::from("项"))) {
            return Ok(l.clone());
        }
    }
    Err(文本错误("选择器对象不合法"))
}

pub(crate) fn 选择器新建(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    d.插入(值::文本(Rc::from("项")), 值::新建列表(Vec::new()));
    Ok(值::新建字典(d))
}

pub(crate) fn 选择器注册(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选择器值 = 取实参(&实参, 0)?;
    let 项目 = 选择器项(&选择器值)?;
    let 对象 = 取实参(&实参, 1)?;
    let 求值结果 = 实参.get(2).cloned().unwrap_or(值::文本(Rc::from("读")));
    let 键 = 网络字典(vec![("对象", 对象), ("事件", 求值结果)]);
    项目.borrow_mut().push(键.clone());
    Ok(键)
}

pub(crate) fn 选择器选择(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选择器值 = 取实参(&实参, 0)?;
    let 项目 = 选择器项(&选择器值)?;
    let 输出: Vec<值> = 项目.borrow().clone();
    Ok(值::新建列表(输出))
}

pub(crate) fn 选择器注销(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选择器值 = 取实参(&实参, 0)?;
    let 项目 = 选择器项(&选择器值)?;
    let 对象 = 取实参(&实参, 1)?;
    let mut v = 项目.borrow_mut();
    v.retain(|k| match k {
        值::字典(d) => d.borrow().取(&值::文本(Rc::from("对象"))) != Some(&对象),
        _ => true,
    });
    Ok(值::空)
}

pub(crate) fn 建选择器() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("默认", "DefaultSelector", 选择器新建)
        .函数("注册", "register", 选择器注册)
        .函数("选择", "select", 选择器选择)
        .函数("注销", "unregister", 选择器注销);
    b.完成("选择器")
}
