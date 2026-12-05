// ———————————————————————————————————————————————————————————
// 网络请求 / 调度 / 选择器（P7 补回：urllib / sched / selectors 子集）
// ———————————————————————————————————————————————————————————

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

fn 网络字典(pairs: Vec<(&str, 值)>) -> 值 {
    let mut d = 字典::new();
    for (k, v) in pairs {
        d.insert(值::Str(Rc::from(k)), v);
    }
    值::new_dict(d)
}

fn 网络文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::Str(s) => Ok(s.to_string()),
        other => Err(文本错误(format!("需要文本，得到「{}」", other.type_name()))),
    }
}

/// `解析网址("http://example.com:8080/a/b?q=1")` → `{方案, 主机, 端口, 路径, 查询}`。
fn 网络解析网址(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let url = string(&args, 0)?;
    let (scheme, rest) = match url.find("://") {
        Some(i) => (url[..i].to_string(), url[i + 3..].to_string()),
        None => (String::new(), url.clone()),
    };
    let (authority, path_part) = match rest.find('/') {
        Some(i) => (rest[..i].to_string(), rest[i..].to_string()),
        None => (rest.clone(), "/".to_string()),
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
    let port_val = if port.is_empty() {
        值::None
    } else {
        match port.parse::<i64>() {
            Ok(n) => 值::Int(n),
            Err(_) => 值::None,
        }
    };
    Ok(网络字典(vec![
        ("方案", 值::Str(Rc::from(scheme.as_str()))),
        ("主机", 值::Str(Rc::from(host.as_str()))),
        ("端口", port_val),
        ("路径", 值::Str(Rc::from(path.as_str()))),
        ("查询", 值::Str(Rc::from(query.as_str()))),
    ]))
}

fn 网络打开(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let url = string(&args, 0)?;
    let timeout_ms = match args.get(1) {
        Some(值::Int(n)) => *n,
        _ => 5000,
    };
    if !url.starts_with("http://") {
        return Err(运行时错误::new(
            "OSError",
            format!("只支持 http:// 网址：{}", url),
        ));
    }
    let rest = &url[7..];
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rfind(':') {
        Some(i) => (&authority[..i], authority[i + 1..].parse::<u16>().unwrap_or(80)),
        None => (authority, 80),
    };
    let addr = format!("{}:{}", host, port);
    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| 运行时错误::new("OSError", format!("连接 {} 失败：{}", addr, e)))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms as u64)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms as u64)));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        path, host
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| 运行时错误::new("OSError", format!("发送请求失败：{}", e)))?;
    let mut buf: Vec<u8> = Vec::new();
    stream
        .read_to_end(&mut buf)
        .map_err(|e| 运行时错误::new("OSError", format!("读取响应失败：{}", e)))?;
    let 文本错误 = String::from_utf8_lossy(&buf).to_string();
    let (head, body) = match 文本错误.find("\r\n\r\n") {
        Some(i) => (文本错误[..i].to_string(), 文本错误[i + 4..].to_string()),
        None => (文本错误.clone(), String::new()),
    };
    let status: i64 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(网络字典(vec![
        ("状态", 值::Int(status)),
        ("头", 值::Str(Rc::from(head.as_str()))),
        ("正文", 值::Str(Rc::from(body.as_str()))),
    ]))
}

fn 网络获取(vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let r = 网络打开(vm, args)?;
    if let 值::Dict(d) = &r {
        if let Some(v) = d.borrow().get(&值::Str(Rc::from("正文"))) {
            return Ok(v.clone());
        }
    }
    Ok(值::None)
}

fn 建网络请求() -> 值 {
    let mut b = ModBuilder::new();
    b.func("解析网址", "urlparse", 网络解析网址)
        .func("打开", "urlopen", 网络打开)
        .func("获取", "get", 网络获取);
    b.finish("网络请求")
}

// —— 调度 ——

fn 调度项(v: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    if let 值::Dict(d) = v {
        if let Some(值::List(l)) = d.borrow().get(&值::Str(Rc::from("任务"))) {
            return Ok(l.clone());
        }
    }
    Err(文本错误("调度器对象不合法"))
}

fn 调度新建(_vm: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::new();
    d.insert(值::Str(Rc::from("任务")), 值::new_list(Vec::new()));
    Ok(值::new_dict(d))
}

fn 调度进入(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sched = 取实参(&args, 0)?;
    let items = 调度项(&sched)?;
    let delay = match 取实参(&args, 1)? {
        值::Int(n) => n,
        值::Float(f) => f as i64,
        other => return Err(文本错误(format!("延迟必须是数字，得到「{}」", other.type_name()))),
    };
    let func = 取实参(&args, 2)?;
    let mut params = Vec::new();
    for a in args.iter().skip(3) {
        params.push(a.clone());
    }
    items.borrow_mut().push(网络字典(vec![
        ("时间", 值::Int(delay)),
        ("函数", func),
        ("参数", 值::new_list(params)),
    ]));
    Ok(值::None)
}

fn 调度运行(vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sched = 取实参(&args, 0)?;
    let items = 调度项(&sched)?;
    let mut tasks: Vec<值> = items.borrow().clone();
    items.borrow_mut().clear();
    tasks.sort_by_key(|t| match t {
        值::Dict(d) => match d.borrow().get(&值::Str(Rc::from("时间"))) {
            Some(值::Int(n)) => *n,
            _ => 0,
        },
        _ => 0,
    });
    for t in tasks {
        if let 值::Dict(d) = &t {
            let d = d.borrow();
            let func = d
                .get(&值::Str(Rc::from("函数")))
                .cloned()
                .unwrap_or(值::None);
            let params = match d.get(&值::Str(Rc::from("参数"))) {
                Some(值::List(l)) => l.borrow().clone(),
                _ => Vec::new(),
            };
            drop(d);
            vm.call_value(&func, params, Vec::new())?;
        }
    }
    Ok(值::None)
}

fn 调度空(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sched = 取实参(&args, 0)?;
    let items = 调度项(&sched)?;
    let empty = items.borrow().is_empty();
    Ok(值::Bool(empty))
}

fn 建调度() -> 值 {
    let mut b = ModBuilder::new();
    b.func("调度器", "scheduler", 调度新建)
        .func("进入", "enter", 调度进入)
        .func("运行", "run", 调度运行)
        .func("空", "empty", 调度空);
    b.finish("调度")
}

// —— 选择器 ——

fn 选择器项(v: &值) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    if let 值::Dict(d) = v {
        if let Some(值::List(l)) = d.borrow().get(&值::Str(Rc::from("项"))) {
            return Ok(l.clone());
        }
    }
    Err(文本错误("选择器对象不合法"))
}

fn 选择器新建(_vm: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::new();
    d.insert(值::Str(Rc::from("项")), 值::new_list(Vec::new()));
    Ok(值::new_dict(d))
}

fn 选择器注册(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sel = 取实参(&args, 0)?;
    let items = 选择器项(&sel)?;
    let obj = 取实参(&args, 1)?;
    let ev = args.get(2).cloned().unwrap_or(值::Str(Rc::from("读")));
    let key = 网络字典(vec![("对象", obj), ("事件", ev)]);
    items.borrow_mut().push(key.clone());
    Ok(key)
}

fn 选择器选择(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sel = 取实参(&args, 0)?;
    let items = 选择器项(&sel)?;
    let out: Vec<值> = items.borrow().clone();
    Ok(值::new_list(out))
}

fn 选择器注销(_vm: &mut 虚拟机, args: Vec<值>) -> Result<值, 运行时错误> {
    let sel = 取实参(&args, 0)?;
    let items = 选择器项(&sel)?;
    let obj = 取实参(&args, 1)?;
    let mut v = items.borrow_mut();
    v.retain(|k| match k {
        值::Dict(d) => d.borrow().get(&值::Str(Rc::from("对象"))) != Some(&obj),
        _ => true,
    });
    Ok(值::None)
}

fn 建选择器() -> 值 {
    let mut b = ModBuilder::new();
    b.func("默认", "DefaultSelector", 选择器新建)
        .func("注册", "register", 选择器注册)
        .func("选择", "select", 选择器选择)
        .func("注销", "unregister", 选择器注销);
    b.finish("选择器")
}
