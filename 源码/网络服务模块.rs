// 网络服务：`http.server` 的最小子集 —— 本地静态文件服务器。
//
// 用真正的 `std::net::TcpListener` 起一个后台线程，按 `GET` 请求返回
// 指定目录下的文件内容；`网络请求.打开` 可以直接访问它。

struct 服务器句柄 {
    停止: Arc<AtomicBool>,
    地址: String,
}

thread_local! {
    static 服务表: std::cell::RefCell<Vec<(String, Rc<服务器句柄>)>> =
        std::cell::RefCell::new(Vec::new());
}

use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn hs_dict(pairs: Vec<(&str, Value)>) -> Value {
    let mut d = PyDict::new();
    for (k, v) in pairs {
        d.insert(Value::Str(Rc::from(k)), v);
    }
    Value::new_dict(d)
}

fn 响应(stream: &mut TcpStream, code: u16, reason: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        code,
        reason,
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn 处理连接(stream: &mut TcpStream, 目录: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) => n,
        Err(_) => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let line = req.lines().next().unwrap_or("");
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");
    if method != "GET" {
        return 响应(stream, 405, "Method Not Allowed", b"method not allowed");
    }
    let path_only = path.split('?').next().unwrap_or("/");
    let rel = path_only.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.contains("..") {
        return 响应(stream, 404, "Not Found", b"not found");
    }
    let full = std::path::Path::new(目录).join(rel);
    match std::fs::read(&full) {
        Ok(bytes) => 响应(stream, 200, "OK", &bytes),
        Err(_) => 响应(stream, 404, "Not Found", b"not found"),
    }
}

/// `静态服务器(目录, 端口?)` → `{地址, 端口, 目录}`。
fn hs_start(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = string(&args, 0)?;
    let port = match args.get(1) {
        Some(Value::Int(n)) => *n as u16,
        _ => 0u16,
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            return Err(RuntimeError::new(
                "OSError",
                format!("无法监听 127.0.0.1:{}：{}", port, e),
            ))
        }
    };
    let real_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    let 停止 = Arc::new(AtomicBool::new(false));
    let 停止2 = 停止.clone();
    let dir2 = dir.clone();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        loop {
            if 停止2.load(Ordering::Relaxed) {
                break;
            }
            match listener.accept() {
                Ok((mut s, _)) => {
                    let _ = s.set_nonblocking(false);
                    处理连接(&mut s, &dir2);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    let addr = format!("http://127.0.0.1:{}", real_port);
    let 句柄 = Rc::new(服务器句柄 {
        停止,
        地址: addr.clone(),
    });
    let name = addr.clone();
    服务表.with(|t| t.borrow_mut().push((name, 句柄.clone())));
    Ok(hs_dict(vec![
        ("地址", Value::Str(Rc::from(addr.as_str()))),
        ("端口", Value::Int(real_port as i64)),
        ("目录", Value::Str(Rc::from(dir.as_str()))),
    ]))
}

/// `停止服务器(服务器对象或地址)`。
fn hs_stop(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let addr = match args.first() {
        Some(Value::Dict(d)) => match d.borrow().get(&Value::Str(Rc::from("地址"))) {
            Some(Value::Str(s)) => s.to_string(),
            _ => String::new(),
        },
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let mut stopped = false;
    服务表.with(|t| {
        let mut t = t.borrow_mut();
        for (name, h) in t.iter() {
            if *name == addr {
                h.停止.store(true, Ordering::Relaxed);
                stopped = true;
            }
        }
        t.retain(|(name, _)| *name != addr);
    });
    if !stopped {
        return Err(RuntimeError::new(
            "ValueError",
            format!("没有正在运行的服务器 “{}”", addr),
        ));
    }
    Ok(Value::None)
}

fn build_http_server() -> Value {
    let mut b = ModBuilder::new();
    b.func("静态服务器", "serve_static", hs_start)
        .func("停止服务器", "stop", hs_stop);
    b.finish("网络服务")
}
