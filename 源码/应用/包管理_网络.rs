// 源包的网络层：最小 HTTP 客户端 + 本机「线上」仓库服务
//
// 零依赖（外网不通，解释器核心不引三方 crate），只用标准库的 TcpStream/TcpListener：
//
// - 客户端：`取内容()` GET 一个 http:// 地址，取回字节（够拉索引与 `.yb` 包）；
// - 服务端：`跑服务()` 把一个装了 `.yb` 的目录发布成一个简易仓库：
//     GET /                  → 给人看的清单页（HTML）
//     GET /simple/索引.json  → 给客户端的索引（JSON）
//     GET /包/<文件>          → 下载 `.yb`
//
// 只支持 http（明文）。局域网里自用够了；https 需要 TLS，暂不做，
// 客户端遇到 https 会直接报「暂不支持 https」。
//
// 借鉴 pip 的做法：索引地址可以是「简单仓库」地址（simple index），
// 客户端只认一份 JSON 索引 + 一堆 `.yb` 下载链接，服务器怎么实现都行。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 一次 HTTP 请求的超时时间。
const 超时: Duration = Duration::from_secs(30);

/// 一个 http 地址（只支持 http）。
#[derive(Debug, Clone)]
pub struct 地址 {
    /// 主机名或 IP。
    pub 主机: String,
    /// 端口。
    pub 端口: u16,
    /// 路径部分（以 `/` 开头，不含查询串）。
    pub 路径: String,
}

impl 地址 {
    /// `http://主机:端口`（拼下载链接用）。
    pub fn 基址(&self) -> String {
        format!("http://{}:{}", self.主机, self.端口)
    }

    /// 服务器根：把末尾的 `/simple` 去掉（索引在 `/simple/索引.json`，包在 `/包/<文件>`）。
    pub fn 服务器根(&self) -> String {
        let 根 = self.基址();
        let 去尾 = |s: &str| -> String {
            let t = s.trim_end_matches('/');
            t.strip_suffix("/simple").unwrap_or(t).to_string()
        };
        去尾(&根)
    }
}

/// 解析 `http://主机[:端口]/路径`。
///
/// - 缺端口按 80；
/// - `https://` 明确拒绝（没做 TLS）；
/// - 裸写 `主机:端口/路径`（不带协议）也当 http 处理，方便手输。
pub fn 解析地址(文本: &str) -> Result<地址, String> {
    let 原文 = 文本.trim();
    if 原文.is_empty() {
        return Err("索引地址是空的".to_string());
    }
    let 余下 = if let Some(去头) = 原文.strip_prefix("https://") {
        return Err(format!(
            "暂不支持 https（{}）：本机仓库服务走 http 明文即可；\
             要用 https 得先把 TLS 接上",
            去头
        ));
    } else if let Some(去头) = 原文.strip_prefix("http://") {
        去头.to_string()
    } else {
        原文.to_string()
    };
    // 路径与主机分开
    let (主机部分, 路径部分) = match 余下.find('/') {
        Some(位置) => (余下[..位置].to_string(), 余下[位置..].to_string()),
        None => (余下.clone(), "/".to_string()),
    };
    if 主机部分.is_empty() {
        return Err(format!("索引地址里没有主机：{}", 文本));
    }
    // 去掉查询串
    let 路径部分 = match 路径部分.find('?') {
        Some(位置) => 路径部分[..位置].to_string(),
        None => 路径部分,
    };
    let (主机, 端口文本) = match 主机部分.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), Some(p.to_string())),
        None => (主机部分, None),
    };
    let 端口 = match 端口文本 {
        Some(p) => p
            .parse::<u16>()
            .map_err(|_| format!("端口不是数字：{}", p))?,
        None => 80,
    };
    Ok(地址 {
        主机,
        端口,
        路径: if 路径部分.is_empty() {
            "/".to_string()
        } else {
            路径部分
        },
    })
}

/// 百分号编码路径里的非 ASCII 与保留字符（中文包名必须编码）。
pub fn 编码路径(路径: &str) -> String {
    let mut 结果 = String::new();
    for 字节 in 路径.bytes() {
        match 字节 {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                结果.push(字节 as char)
            }
            _ => 结果.push_str(&format!("%{:02X}", 字节)),
        }
    }
    结果
}

/// 百分号解码（服务端用；解出来按 UTF-8 解释）。
pub fn 解码路径(路径: &str) -> String {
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

/// HTTP GET：返回 `(状态码, 响应体)`。
pub fn 取内容(目标: &地址) -> Result<(u16, Vec<u8>), String> {
    let 地址文本 = format!("{}:{}", 目标.主机, 目标.端口);
    let mut 流 = TcpStream::connect(&地址文本)
        .map_err(|e| format!("连不上 {}：{}", 地址文本, e))?;
    流.set_read_timeout(Some(超时)).ok();
    流.set_write_timeout(Some(超时)).ok();
    // 路径统一成百分号编码（先解码再编码，避免重复编码）：
    // 中文包名在请求行里必须是 %XX，原样发字节有些服务器会挑刺。
    let 路径 = 编码路径(&解码路径(&目标.路径));
    let 请求 = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: 源包/0.1\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        路径, 地址文本
    );
    流.write_all(请求.as_bytes())
        .map_err(|e| format!("发请求失败：{}", e))?;
    流.flush().ok();
    let mut 全部 = Vec::new();
    流.read_to_end(&mut 全部)
        .map_err(|e| format!("收响应失败：{}", e))?;
    解析响应(&全部)
}

/// 解析一份 HTTP 响应（头 + 体）。
pub fn 解析响应(数据: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let 分界 = 找序列(数据, b"\r\n\r\n")
        .ok_or_else(|| "响应不完整（没有头部结束标记）".to_string())?;
    let 头 = String::from_utf8_lossy(&数据[..分界]).to_string();
    let 体 = &数据[分界 + 4..];
    let 首行 = 头.lines().next().unwrap_or("");
    let 状态: u16 = 首行
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("看不懂的响应头：{}", 首行))?;
    let 分块 = 头
        .lines()
        .any(|行| 行.to_ascii_lowercase().starts_with("transfer-encoding: chunked"));
    if 分块 {
        return Ok((状态, 解分块(体)?));
    }
    // 有 Content-Length 就按长度截断
    for 行 in 头.lines() {
        let 小写 = 行.to_ascii_lowercase();
        if let Some(值) = 小写.strip_prefix("content-length:") {
            if let Ok(长度) = 值.trim().parse::<usize>() {
                let 取 = 长度.min(体.len());
                return Ok((状态, 体[..取].to_vec()));
            }
        }
    }
    Ok((状态, 体.to_vec()))
}

/// 解 chunked 传输编码。
fn 解分块(体: &[u8]) -> Result<Vec<u8>, String> {
    let mut 出 = Vec::new();
    let mut 位置 = 0;
    loop {
        let 换行 = 找序列(&体[位置..], b"\r\n")
            .ok_or_else(|| "分块编码不完整".to_string())?;
        let 头行 = String::from_utf8_lossy(&体[位置..位置 + 换行]).to_string();
        let 尺寸文本 = 头行.split(';').next().unwrap_or("").trim();
        let 尺寸 = usize::from_str_radix(尺寸文本, 16)
            .map_err(|_| format!("分块尺寸不是十六进制：{}", 尺寸文本))?;
        位置 += 换行 + 2;
        if 尺寸 == 0 {
            break;
        }
        if 位置 + 尺寸 > 体.len() {
            return Err("分块编码不完整（数据被截断）".to_string());
        }
        出.extend_from_slice(&体[位置..位置 + 尺寸]);
        位置 += 尺寸 + 2;
    }
    Ok(出)
}

/// 在字节里找子序列。
fn 找序列(数据: &[u8], 目标: &[u8]) -> Option<usize> {
    if 目标.is_empty() || 数据.len() < 目标.len() {
        return None;
    }
    (0..=数据.len() - 目标.len()).find(|&i| &数据[i..i + 目标.len()] == 目标)
}

/// 本机可能被别的机器访问到的 IP（局域网）。
///
/// 没有直接查网卡的接口，用一个 UDP 套接字「连」一个外部地址（不发包），
/// 让系统按默认路由挑出出口网卡，再问它本地地址。
pub fn 本机地址() -> Vec<String> {
    let mut 结果 = Vec::new();
    for 探针 in ["8.8.8.8:80", "114.114.114.114:80", "192.168.1.1:80"] {
        if let Ok(套) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if 套.connect(探针).is_ok() {
                if let Ok(地址) = 套.local_addr() {
                    let ip = 地址.ip().to_string();
                    if !ip.starts_with("127.") && !结果.contains(&ip) {
                        结果.push(ip);
                    }
                }
            }
        }
    }
    结果
}

/// 一条 HTTP 请求（服务端用）。
struct 请求 {
    方法: String,
    路径: String,
}

/// 读客户端的一个请求（只支持 GET）。
fn 读请求(流: &mut TcpStream) -> Result<请求, String> {
    let mut 缓冲 = [0u8; 8192];
    let 长度 = 流.read(&mut 缓冲).map_err(|e| format!("读请求失败：{}", e))?;
    let 文本 = String::from_utf8_lossy(&缓冲[..长度]).to_string();
    let 首行 = 文本.lines().next().unwrap_or("").trim().to_string();
    let mut 部分 = 首行.split_whitespace();
    let 方法 = 部分.next().unwrap_or("").to_string();
    let 路径 = 部分.next().unwrap_or("/").to_string();
    if 方法.is_empty() {
        return Err("空请求".to_string());
    }
    Ok(请求 { 方法, 路径 })
}

/// 回一个响应。
fn 回响应(流: &mut TcpStream, 状态: u16, 说明: &str, 类型: &str, 体: &[u8]) {
    let 头 = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        状态,
        说明,
        类型,
        体.len()
    );
    let _ = 流.write_all(头.as_bytes());
    let _ = 流.write_all(体);
    let _ = 流.flush();
}

/// 把一个目录发布成「线上仓库」，一直服务下去。
///
/// - `仓库` 目录里放 `.yb`（或 `<名称>/` 源包目录）；
/// - `绑定` 一般是 `0.0.0.0`（别的机器能连），本机自测可用 `127.0.0.1`；
/// - 端口 0 表示让系统挑一个空闲端口。
pub fn 跑服务(仓库: PathBuf, 绑定: &str, 端口: u16) -> Result<u16, String> {
    if !仓库.is_dir() {
        return Err(format!("仓库目录不存在：{}", 仓库.display()));
    }
    // 启动前先建一次索引，保证远端能搜到。
    let _ = super::依赖::建索引(&仓库);
    let 监听 = TcpListener::bind((绑定, 端口))
        .map_err(|e| format!("在 {}:{} 上开服务失败：{}", 绑定, 端口, e))?;
    let 实际端口 = 监听
        .local_addr()
        .map_err(|e| format!("读监听地址失败：{}", e))?
        .port();
    let 仓库副本 = 仓库.clone();
    std::thread::spawn(move || {
        for 连接 in 监听.incoming() {
            let Ok(mut 流) = 连接 else { continue };
            let 仓库 = 仓库副本.clone();
            std::thread::spawn(move || {
                let _ = 流.set_read_timeout(Some(超时));
                let Ok(请求) = 读请求(&mut 流) else {
                    return;
                };
                if 请求.方法 != "GET" && 请求.方法 != "HEAD" {
                    回响应(
                        &mut 流,
                        405,
                        "Method Not Allowed",
                        "text/plain; charset=utf-8",
                        "只支持 GET\n".as_bytes(),
                    );
                    return;
                }
                let 路径 = 解码路径(请求.路径.split('?').next().unwrap_or("/"));
                处理请求(&mut 流, &仓库, &路径);
            });
        }
    });
    Ok(实际端口)
}

/// 服务端处理一个请求路径。
fn 处理请求(流: &mut TcpStream, 仓库: &Path, 路径: &str) {
    let 路径 = 路径.trim_end_matches('/');
    let 路径 = if 路径.is_empty() { "/" } else { 路径 };
    // 索引
    if 路径 == "/simple/索引.json" || 路径 == "/索引.json" {
        match super::依赖::生成索引文本(仓库) {
            Ok(文本) => 回响应(
                流,
                200,
                "OK",
                "application/json; charset=utf-8",
                文本.as_bytes(),
            ),
            Err(消息) => 回响应(
                流,
                500,
                "Internal Server Error",
                "text/plain; charset=utf-8",
                消息.as_bytes(),
            ),
        }
        return;
    }
    // 下载：/包/<文件> 或 /<文件>
    let 文件名 = if let Some(名) = 路径.strip_prefix("/包/") {
        名.to_string()
    } else if 路径.contains('/') {
        // 其它带目录的路径：只当下载处理
        路径.trim_start_matches('/').to_string()
    } else {
        路径.trim_start_matches('/').to_string()
    };
    if !文件名.is_empty() {
        if let Some(数据) = 读仓库文件(仓库, &文件名) {
            回响应(
                流,
                200,
                "OK",
                "application/octet-stream",
                &数据,
            );
            return;
        }
    }
    // 清单页
    if 路径 == "/" || 路径 == "/simple" {
        let 页面 = 清单页(仓库);
        回响应(
            流,
            200,
            "OK",
            "text/html; charset=utf-8",
            页面.as_bytes(),
        );
        return;
    }
    回响应(
        流,
        404,
        "Not Found",
        "text/plain; charset=utf-8",
        format!("仓库里没有这个地址：{}\n", 路径).as_bytes(),
    );
}

/// 读仓库里的一个文件（只允许仓库内的，防止越界）。
fn 读仓库文件(仓库: &Path, 文件名: &str) -> Option<Vec<u8>> {
    if 文件名.contains("..") || 文件名.contains('\\') {
        return None;
    }
    let 路径 = 仓库.join(文件名);
    let 正规 = 路径.canonicalize().ok()?;
    let 根 = 仓库.canonicalize().ok()?;
    if !正规.starts_with(&根) {
        return None;
    }
    std::fs::read(正规).ok()
}

/// 给人看的清单页（HTML）。
fn 清单页(仓库: &Path) -> String {
    let mut 段 = String::new();
    段.push_str("<!doctype html><meta charset=\"utf-8\"><title>源包仓库</title>\n");
    段.push_str("<h1>源包仓库</h1>\n<p>这是本机发布的源包仓库（借鉴 pip 的 simple index）。</p>\n");
    段.push_str("<p>客户端用的索引：<a href=\"/simple/索引.json\">/simple/索引.json</a></p>\n<ul>\n");
    if let Ok(条目) = std::fs::read_dir(仓库) {
        let mut 名单: Vec<String> = Vec::new();
        for 项 in 条目.flatten() {
            let 名 = 项.file_name().to_string_lossy().to_string();
            if 名.ends_with(".yb") {
                名单.push(名);
            }
        }
        名单.sort();
        for 名 in 名单 {
            段.push_str(&format!(
                "<li><a href=\"/包/{}\">{}</a></li>\n",
                编码路径(&名),
                名
            ));
        }
    }
    段.push_str("</ul>\n");
    段
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 地址能解析() {
        let 地址 = 解析地址("http://192.168.1.5:8080/simple").unwrap();
        assert_eq!(地址.主机, "192.168.1.5");
        assert_eq!(地址.端口, 8080);
        assert_eq!(地址.路径, "/simple");
        assert_eq!(地址.服务器根(), "http://192.168.1.5:8080");
    }

    #[test]
    fn 地址缺端口按80() {
        let 地址 = 解析地址("http://example.com/simple/索引.json").unwrap();
        assert_eq!(地址.端口, 80);
        assert_eq!(地址.路径, "/simple/索引.json");
    }

    #[test]
    fn https明确拒绝() {
        let 错 = 解析地址("https://pypi.org/simple").unwrap_err();
        assert!(错.contains("https"), "应当说明不支持：{}", 错);
    }

    #[test]
    fn 中文路径能编码解码() {
        let 原 = "/包/汉字数字-1.0.0.yb";
        let 编 = 编码路径(原);
        assert!(编.contains("%E6%B1%89"), "应当是百分号编码：{}", 编);
        assert_eq!(解码路径(&编), 原);
    }

    #[test]
    fn 响应能解析() {
        let 原文 = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        let (状态, 体) = 解析响应(原文).unwrap();
        assert_eq!(状态, 200);
        assert_eq!(体, b"hello");
    }

    #[test]
    fn 分块响应能解析() {
        let 原文 = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        let (状态, 体) = 解析响应(原文).unwrap();
        assert_eq!(状态, 200);
        assert_eq!(体, b"hello");
    }

    #[test]
    fn 服务能应答() {
        let 目录 = crate::临时区::根().join(format!("源语言_网络测试_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        // 真造一个源包（索引要读清单里的名字，假文件读不出来）
        let 源包 = 目录.join("源").join("测试包");
        std::fs::create_dir_all(&源包).unwrap();
        std::fs::write(
            源包.join("源包清单.json"),
            "{ \"名称\": \"测试包\", \"版本\": \"1.0.0\", \"入口\": \"__init__.y\" }\n",
        )
        .unwrap();
        std::fs::write(源包.join("__init__.y"), "值 = 1\n").unwrap();
        let 包文件 = 目录.join("测试包-1.0.0.yb");
        super::super::打包(&源包, &包文件).unwrap();
        let 仓库 = 目录.join("仓库");
        std::fs::create_dir_all(&仓库).unwrap();
        std::fs::copy(&包文件, 仓库.join("测试包-1.0.0.yb")).unwrap();
        let 端口 = 跑服务(仓库.clone(), "127.0.0.1", 0).unwrap();
        assert!(端口 > 0);
        // 索引
        let 索引地址 = 地址 {
            主机: "127.0.0.1".to_string(),
            端口,
            路径: "/simple/索引.json".to_string(),
        };
        let (状态, 体) = 取内容(&索引地址).unwrap();
        assert_eq!(状态, 200);
        let 文本 = String::from_utf8_lossy(&体).to_string();
        assert!(文本.contains("测试包"), "索引里应当有包名：{}", 文本);
        // 下载
        let 下载地址 = 地址 {
            主机: "127.0.0.1".to_string(),
            端口,
            路径: format!("/包/{}", 编码路径("测试包-1.0.0.yb")),
        };
        let (状态, 体) = 取内容(&下载地址).unwrap();
        assert_eq!(状态, 200);
        assert!(!体.is_empty());
        // 404
        let 缺地址 = 地址 {
            主机: "127.0.0.1".to_string(),
            端口,
            路径: "/没有这个".to_string(),
        };
        let (状态, _) = 取内容(&缺地址).unwrap();
        assert_eq!(状态, 404);
        let _ = std::fs::remove_dir_all(&目录);
    }
}
