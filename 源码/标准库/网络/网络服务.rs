// 网络服务：`http.server` 的最小子集 —— 本地静态文件服务器。
//
// 用真正的 `std::net::TcpListener` 起一个后台线程，按 `GET` 请求返回
// 指定目录下的文件内容；`网络请求.打开` 可以直接访问它。

/// 把请求路径里的 `%XX` 还原成字节（按 UTF-8 解释），`+` 按原样保留（路径里不当空格）。
fn 解码百分号(路径: &str) -> String {
    let 字节 = 路径.as_bytes();
    let mut 出: Vec<u8> = Vec::with_capacity(字节.len());
    let mut i = 0;
    while i < 字节.len() {
        if 字节[i] == b'%' && i + 2 < 字节.len() {
            let 高 = (字节[i + 1] as char).to_digit(16);
            let 低 = (字节[i + 2] as char).to_digit(16);
            if let (Some(高), Some(低)) = (高, 低) {
                出.push((高 * 16 + 低) as u8);
                i += 3;
                continue;
            }
        }
        出.push(字节[i]);
        i += 1;
    }
    String::from_utf8_lossy(&出).to_string()
}

use super::*;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
pub(crate) struct 服务器句柄 {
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

pub(crate) fn 服务字典(对组: Vec<(&str, 值)>) -> 值 {
    let mut d = 字典::新建();
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    值::新建字典(d)
}

pub(crate) fn 响应(流值: &mut TcpStream, 代码: u16, reason: &str, 主体: &[u8]) {
    let 头部 = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        代码,
        reason,
        主体.len()
    );
    let _ = 流值.write_all(头部.as_bytes());
    let _ = 流值.write_all(主体);
    let _ = 流值.flush();
}

pub(crate) fn 处理连接(流值: &mut TcpStream, 目录: &str) {
    let _ = 流值.set_read_timeout(Some(Duration::from_millis(2000)));
    let mut 缓冲 = [0u8; 4096];
    let n = match 流值.read(&mut 缓冲) {
        Ok(n) => n,
        Err(_) => return,
    };
    let 请求值 = String::from_utf8_lossy(&缓冲[..n]).to_string();
    let 行 = 请求值.lines().next().unwrap_or("");
    let mut 片段 = 行.split_whitespace();
    let 方法 = 片段.next().unwrap_or("");
    let path = 片段.next().unwrap_or("/");
    if 方法 != "GET" {
        return 响应(流值, 405, "Method Not Allowed", b"method not allowed");
    }
    let 路径仅值 = 解码百分号(path.split('?').next().unwrap_or("/"));
    let 相对值 = 路径仅值.trim_start_matches('/');
    let 相对值 = if 相对值.is_empty() { "index.html" } else { 相对值 };
    if 相对值.contains("..") {
        return 响应(流值, 404, "Not Found", b"not found");
    }
    let 完整值 = std::path::Path::new(目录).join(相对值);
    match std::fs::read(&完整值) {
        Ok(bytes) => 响应(流值, 200, "OK", &bytes),
        Err(_) => 响应(流值, 404, "Not Found", b"not found"),
    }
}

/// `静态服务器(目录, 端口?)` → `{地址, 端口, 目录}`。
pub(crate) fn 服务启动(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录2 = 字符串(&实参, 0)?;
    let 端口2 = match 实参.get(1) {
        Some(值::整数(n)) => *n as u16,
        _ => 0u16,
    };
    let 监听器 = match TcpListener::bind(("127.0.0.1", 端口2)) {
        Ok(l) => l,
        Err(e) => {
            return Err(运行时错误::新建(
                "OSError",
                format!("无法监听 127.0.0.1:{}：{}", 端口2, e),
            ))
        }
    };
    let 实际值端口 = 监听器.local_addr().map(|a| a.port()).unwrap_or(端口2);
    let 停止 = Arc::new(AtomicBool::new(false));
    let 停止2 = 停止.clone();
    let 目录值 = 目录2.clone();
    std::thread::spawn(move || {
        let _ = 监听器.set_nonblocking(true);
        loop {
            if 停止2.load(Ordering::Relaxed) {
                break;
            }
            match 监听器.accept() {
                Ok((mut s, _)) => {
                    let _ = s.set_nonblocking(false);
                    处理连接(&mut s, &目录值);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    let 地址值 = format!("http://127.0.0.1:{}", 实际值端口);
    let 句柄 = Rc::new(服务器句柄 {
        停止,
        地址: 地址值.clone(),
    });
    let 名称 = 地址值.clone();
    服务表.with(|t| t.borrow_mut().push((名称, 句柄.clone())));
    Ok(服务字典(vec![
        ("地址", 值::文本(Rc::from(地址值.as_str()))),
        ("端口", 值::整数(实际值端口 as i64)),
        ("目录", 值::文本(Rc::from(目录2.as_str()))),
    ]))
}

/// `停止服务器(服务器对象或地址)`。
pub(crate) fn 服务停止(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 地址值 = match 实参.first() {
        Some(值::字典(d)) => match d.borrow().取(&值::文本(Rc::from("地址"))) {
            Some(值::文本(s)) => s.to_string(),
            _ => String::new(),
        },
        Some(值::文本(s)) => s.to_string(),
        _ => String::new(),
    };
    let mut 已停止 = false;
    服务表.with(|t| {
        let mut t = t.borrow_mut();
        for (名称, h) in t.iter() {
            if *名称 == 地址值 {
                h.停止.store(true, Ordering::Relaxed);
                已停止 = true;
            }
        }
        t.retain(|(名称, _)| *名称 != 地址值);
    });
    if !已停止 {
        return Err(运行时错误::新建(
            "ValueError",
            format!("没有正在运行的服务器 “{}”", 地址值),
        ));
    }
    Ok(值::空)
}

pub(crate) fn 建网络服务() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("静态服务器", "serve_static", 服务启动)
        .函数("停止服务器", "stop", 服务停止);
    b.完成("网络服务")
}
