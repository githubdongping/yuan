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

/// 解码 `Transfer-Encoding: chunked` 的正文（CPython 的 `http.client` 也会解）。
fn 解分块块(正文: &str) -> String {
    let mut 结果 = String::new();
    let mut 余下 = 正文;
    loop {
        let (行, 后面) = match 余下.find("\r\n") {
            Some(i) => (&余下[..i], &余下[i + 2..]),
            None => break,
        };
        let 长度 = match usize::from_str_radix(行.trim().split(';').next().unwrap_or("").trim(), 16) {
            Ok(n) => n,
            Err(_) => break,
        };
        if 长度 == 0 {
            break;
        }
        if 后面.len() < 长度 {
            结果.push_str(后面);
            break;
        }
        结果.push_str(&后面[..长度]);
        余下 = &后面[长度..];
        if 余下.starts_with("\r\n") {
            余下 = &余下[2..];
        }
    }
    结果
}

/// 把一个完整 HTTP 响应文本拆成 `{状态, 头, 正文}`。
fn 拆响应(文本: &str) -> 值 {
    let (head, 主体) = match 文本.find("\r\n\r\n") {
        Some(i) => (文本[..i].to_string(), 文本[i + 4..].to_string()),
        None => (文本.to_string(), String::new()),
    };
    let 分块 = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let 主体 = if 分块 { 解分块块(&主体) } else { 主体 };
    let 状态值: i64 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    网络字典(vec![
        ("状态", 值::整数(状态值)),
        ("头", 值::文本(Rc::from(head.as_str()))),
        ("正文", 值::文本(Rc::from(主体.as_str()))),
    ])
}

/// 按字节拆 HTTP 响应：先解分块，再按 `Content-Encoding` 解 gzip。
fn 拆响应字节(缓冲: &[u8]) -> 值 {
    let 切点 = 缓冲.windows(4).position(|窗| 窗 == b"\r\n\r\n");
    let (头字节, 体字节) = match 切点 {
        Some(i) => (&缓冲[..i], &缓冲[i + 4..]),
        None => (缓冲, &[][..]),
    };
    let 头 = String::from_utf8_lossy(头字节).to_string();
    let mut 体 = 体字节.to_vec();
    if 头.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        体 = 解分块字节(&体);
    }
    if let Some(编码) = 头里取(&头, "content-encoding") {
        if 编码.to_ascii_lowercase().contains("gzip") {
            if let Ok(解) = crate::压缩编解码::gzip解压(&体) {
                体 = 解;
            }
        }
    }
    let 状态值: i64 = 头
        .lines()
        .next()
        .and_then(|行| 行.split_whitespace().nth(1))
        .and_then(|段| 段.parse().ok())
        .unwrap_or(0);
    let 正文 = String::from_utf8_lossy(&体).to_string();
    网络字典(vec![
        ("状态", 值::整数(状态值)),
        ("头", 值::文本(Rc::from(头.as_str()))),
        ("正文", 值::文本(Rc::from(正文.as_str()))),
    ])
}

/// 在字节上解 `Transfer-Encoding: chunked`（允许 `;扩展参数`，数据不全时尽力而为）。
fn 解分块字节(体: &[u8]) -> Vec<u8> {
    let mut 结果: Vec<u8> = Vec::new();
    let mut 位 = 0usize;
    while 位 < 体.len() {
        let 行尾 = match 体[位..].windows(2).position(|窗| 窗 == b"\r\n") {
            Some(i) => 位 + i,
            None => break,
        };
        let 行 = String::from_utf8_lossy(&体[位..行尾]).to_string();
        let 长度文本 = 行.split(";").next().unwrap_or("").trim().to_string();
        let 长 = match usize::from_str_radix(&长度文本, 16) {
            Ok(值) => 值,
            Err(_) => break,
        };
        let 起点 = 行尾 + 2;
        if 长 == 0 || 起点 >= 体.len() {
            break;
        }
        let 终点 = (起点 + 长).min(体.len());
        结果.extend_from_slice(&体[起点..终点]);
        if 终点 + 2 > 体.len() {
            break;
        }
        位 = 终点 + 2;
    }
    结果
}

/// 走 TLS 扩展（`扩展\源语言_tls.dll`，等价于 CPython 的 `_ssl.pyd`）。
fn tls往返(
    虚机: &mut 虚拟机,
    主机: &str,
    端口: u16,
    请求: &str,
) -> Result<String, 运行时错误> {
    let 模块 = 虚机.导入模块("TLS").map_err(|e| {
        运行时错误::新建(
            "OSError",
            format!(
                "https 需要 TLS 扩展（把 源语言_tls.dll 放到 扩展\\ 目录）：{}",
                e.消息
            ),
        )
    })?;
    let 函数 = match &模块 {
        值::字典(d) => d
            .borrow()
            .取(&值::文本(Rc::from("加密请求")))
            .cloned(),
        _ => None,
    };
    let 函数 = match 函数 {
        Some(f) => f,
        None => {
            return Err(运行时错误::新建(
                "OSError",
                "TLS 扩展里没有「加密请求」函数".to_string(),
            ))
        }
    };
    let 结果 = 虚机.调用值(
        &函数,
        vec![
            值::文本(Rc::from(主机)),
            值::文本(Rc::from(端口.to_string().as_str())),
            值::文本(Rc::from(请求)),
        ],
        Vec::new(),
    )?;
    match 结果 {
        值::文本(t) => Ok(t.to_string()),
        其他 => Err(运行时错误::新建(
            "OSError",
            format!("TLS 扩展返回了意外的类型：{}", 其他.类型名()),
        )),
    }
}

/// 把字节串、文本或列表拼成字节。
fn 取请求体(v: &值) -> Result<Vec<u8>, 运行时错误> {
    match v {
        值::字节串(b) => Ok(b.as_ref().clone()),
        值::文本(t) => Ok(t.as_bytes().to_vec()),
        值::列表(l) => {
            let 项 = l.borrow().clone();
            项.iter().map(取请求体).collect::<Result<Vec<Vec<u8>>, _>>().map(|r| r.concat())
        }
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("请求体只能是字节串、文本或它们的列表，却得到「{}」", 其他.类型名()),
        )),
    }
}

/// 请求行里的路径只把非 ASCII 字节和空格做百分号编码（保留 `?`/`&`/`=` 这类分隔符，
/// 否则服务端会把查询串当成路径的一部分）。
fn 编码请求路径(路径: &str) -> String {
    let mut 出 = String::new();
    for 字节 in 路径.bytes() {
        if 字节 >= 0x80 || 字节 == b' ' {
            出.push_str(&format!("%{:02X}", 字节));
        } else {
            出.push(字节 as char);
        }
    }
    出
}

/// 请求头的名与值都按文本处理。
fn 取头文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::文本(t) => Ok(t.to_string()),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("请求头的名和值都得是文本，却得到「{}」", 其他.类型名()),
        )),
    }
}

/// 解析 `打开` 的可选第二实参：整数当超时（兼容老写法），字典认 超时/方法/头/数据。
fn 解析请求参数(虚机: &mut 虚拟机, 实参: &[值]) -> Result<(u64, String, Vec<(String, String)>, Option<Vec<u8>>), 运行时错误> {
    let mut 超时 = 5000u64;
    let mut 方法 = String::new();
    let mut 头: Vec<(String, String)> = Vec::new();
    let mut 体: Option<Vec<u8>> = None;
    match 实参.get(1) {
        None | Some(值::空) => {}
        Some(值::整数(n)) => 超时 = (*n).max(0) as u64,
        Some(值::字典(d)) => {
            let 借用 = d.borrow();
            if let Some(值::整数(n)) = 借用.取(&值::文本(Rc::from("超时"))) {
                超时 = (*n).max(0) as u64;
            }
            if let Some(值::文本(t)) = 借用.取(&值::文本(Rc::from("方法"))) {
                方法 = t.to_string();
            }
            if let Some(v) = 借用.取(&值::文本(Rc::from("头"))) {
                let 项 = 虚机.迭代为列表(v)?;
                for 一 in 项 {
                    match &一 {
                        值::元组(t) if t.len() == 2 => {
                            头.push((取头文本(&t[0])?, 取头文本(&t[1])?));
                        }
                        值::列表(l) if l.borrow().len() == 2 => {
                            let 内 = l.borrow();
                            头.push((取头文本(&内[0])?, 取头文本(&内[1])?));
                        }
                        其他 => {
                            return Err(运行时错误::新建(
                                "TypeError",
                                format!("请求头得是 (名, 值) 的列表，碰到「{}」", 其他.类型名()),
                            ))
                        }
                    }
                }
            }
            if let Some(v) = 借用.取(&值::文本(Rc::from("数据"))) {
                体 = Some(取请求体(v)?);
            }
        }
        Some(其他) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("第二个参数得是超时秒数或选项字典，却得到「{}」", 其他.类型名()),
            ))
        }
    }
    Ok((超时, 方法, 头, 体))
}

/// 解析重定向目标：绝对地址直接用；`//主机/…` 补当前方案；`/路径` 补当前源；其它按当前目录拼。
fn 解析跳转(当前: &str, 位置: &str) -> Option<String> {
    let 位置 = 位置.trim();
    if 位置.is_empty() {
        return None;
    }
    if 位置.starts_with("http://") || 位置.starts_with("https://") {
        return Some(位置.to_string());
    }
    let 方案 = 当前.split("://").next().unwrap_or("http").to_string();
    let 其余 = 当前.splitn(2, "://").nth(1).unwrap_or("");
    let (authority, path) = match 其余.find('/') {
        Some(i) => (&其余[..i], &其余[i..]),
        None => (其余, "/"),
    };
    if let Some(剩) = 位置.strip_prefix("//") {
        return Some(format!("{}://{}", 方案, 剩));
    }
    if 位置.starts_with('/') {
        return Some(format!("{}://{}{}", 方案, authority, 位置));
    }
    // 相对路径：去掉当前路径最后一段再拼
    let 目录 = match path.rfind('/') {
        Some(i) => &path[..=i],
        None => "/",
    };
    Some(format!("{}://{}{}{}", 方案, authority, 目录, 位置))
}

fn 取响应字段(响应: &值, 键: &str) -> Option<值> {
    match 响应 {
        值::字典(d) => d.borrow().取(&值::文本(Rc::from(键))).cloned(),
        _ => None,
    }
}

/// 按 `Location` 跟着跳（最多 5 跳）：303 一律改 GET；301/302 把 POST 改 GET；307/308 保持原样。
fn 跳转方法(状态: i64, 方法: &str, 体: Option<Vec<u8>>) -> (String, Option<Vec<u8>>) {
    match 状态 {
        303 => ("GET".to_string(), None),
        301 | 302 if 方法 == "POST" => ("GET".to_string(), None),
        _ => (方法.to_string(), 体),
    }
}

fn 头里取(头文本: &str, 名: &str) -> Option<String> {
    for 行 in 头文本.lines() {
        if let Some((键, 值文本)) = 行.split_once(':') {
            if 键.trim().eq_ignore_ascii_case(名) {
                return Some(值文本.trim().to_string());
            }
        }
    }
    None
}

fn 单次请求(
    虚机: &mut 虚拟机,
    网址: &str,
    超时值毫秒值: u64,
    指定方法: &str,
    额外头: &[(String, String)],
    请求体: Option<Vec<u8>>,
) -> Result<值, 运行时错误> {
    let 加密 = if let Some(剩) = 网址.strip_prefix("https://") {
        let _ = 剩;
        true
    } else if 网址.strip_prefix("http://").is_some() {
        false
    } else {
        return Err(运行时错误::新建(
            "OSError",
            format!("只支持 http:// 或 https:// 网址：{}", 网址),
        ));
    };
    let 其余 = 网址.splitn(2, "://").nth(1).unwrap_or("");
    let (authority, path) = match 其余.find('/') {
        Some(i) => (&其余[..i], &其余[i..]),
        None => (其余, "/"),
    };
    let 缺省端口 = if 加密 { 443 } else { 80 };
    let (host, port) = match authority.rfind(':') {
        Some(i) => (
            &authority[..i],
            authority[i + 1..].parse::<u16>().unwrap_or(缺省端口),
        ),
        None => (authority, 缺省端口),
    };
    let 方法 = if !指定方法.is_empty() {
        指定方法.to_uppercase()
    } else if 请求体.is_some() {
        "POST".to_string()
    } else {
        "GET".to_string()
    };
    let mut 头文本 = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        方法,
        编码请求路径(path),
        host
    );
    let 头有内容类型 = 额外头
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    let 头有长度 = 额外头
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
    if let Some(体) = &请求体 {
        if !头有长度 {
            头文本.push_str(&format!("Content-Length: {}\r\n", 体.len()));
        }
        if !头有内容类型 {
            头文本.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        }
    }
    let 头有cookie = 额外头.iter().any(|(k, _)| k.eq_ignore_ascii_case("cookie"));
    if !头有cookie {
        let 罐cookie = 罐里取(host, path);
        if !罐cookie.is_empty() {
            let 串: Vec<String> = 罐cookie
                .iter()
                .map(|(名, 值文本)| format!("{}={}", 名, 值文本))
                .collect();
            头文本.push_str(&format!("Cookie: {}\r\n", 串.join("; ")));
        }
    }
    for (名, 值文本) in 额外头 {
        头文本.push_str(&format!("{}: {}\r\n", 名, 值文本));
    }
    头文本.push_str("\r\n");
    let 体字节 = 请求体.unwrap_or_default();
    let 请求值 = 头文本;
    let 响应文本 = if 加密 {
        if !体字节.is_empty() && std::str::from_utf8(&体字节).is_err() {
            return Err(运行时错误::新建(
                "OSError",
                "https 的请求体必须是 UTF-8 文本（二进制体请先用 http，或自己编码成 base64）".to_string(),
            ));
        }
        let 完整 = format!("{}{}", 请求值, String::from_utf8_lossy(&体字节));
        tls往返(虚机, host, port, &完整)?
    } else {
        let 地址 = format!("{}:{}", host, port);
        let mut 流值 = TcpStream::connect(&地址)
            .map_err(|e| 运行时错误::新建("OSError", format!("连接 {} 失败：{}", 地址, e)))?;
        let _ = 流值.set_read_timeout(Some(Duration::from_millis(超时值毫秒值)));
        let _ = 流值.set_write_timeout(Some(Duration::from_millis(超时值毫秒值)));
        流值
            .write_all(请求值.as_bytes())
            .and_then(|_| 流值.write_all(&体字节))
            .map_err(|e| 运行时错误::新建("OSError", format!("发送请求失败：{}", e)))?;
        let mut 缓冲: Vec<u8> = Vec::new();
        流值
            .read_to_end(&mut 缓冲)
            .map_err(|e| 运行时错误::新建("OSError", format!("读取响应失败：{}", e)))?;
        return Ok(拆响应字节(&缓冲));
    };
    Ok(拆响应(&响应文本))
}

pub(crate) fn 网络打开(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 网址 = 字符串(&实参, 0)?;
    let (超时值毫秒值, 指定方法, 额外头, 请求体) = 解析请求参数(虚机, &实参)?;
    let mut 当前网址 = 网址;
    let mut 当前方法 = 指定方法;
    let mut 当前体 = 请求体;
    for _ in 0..6 {
        let 响应 = 单次请求(
            虚机,
            &当前网址,
            超时值毫秒值,
            &当前方法,
            &额外头,
            当前体.clone(),
        )?;
        记cookie(&当前网址, &响应);
        let 状态 = match 取响应字段(&响应, "状态") {
            Some(值::整数(n)) => n,
            _ => 0,
        };
        let 跳转 = if matches!(状态, 301 | 302 | 303 | 307 | 308) {
            let 头文本 = match 取响应字段(&响应, "头") {
                Some(值::文本(t)) => t.to_string(),
                _ => String::new(),
            };
            头里取(&头文本, "Location").and_then(|位置| 解析跳转(&当前网址, &位置))
        } else {
            None
        };
        match 跳转 {
            Some(新网址) => {
                let (新方法, 新体) = 跳转方法(状态, &当前方法, 当前体.clone());
                当前网址 = 新网址;
                当前方法 = 新方法;
                当前体 = 新体;
                continue;
            }
            None => return Ok(响应),
        }
    }
    Err(运行时错误::新建(
        "OSError",
        format!("重定向次数太多（超过 5 次）：{}", 当前网址),
    ))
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


// —— Cookie（内存罐：同进程内自动收发）——

thread_local! {
    static COOKIE罐: std::cell::RefCell<Vec<(String, String, String, String)>> =
        std::cell::RefCell::new(Vec::new());
}

/// 把网址拆成 (主机, 路径)。
fn 拆网址(网址: &str) -> (String, String) {
    let 其余 = 网址.splitn(2, "://").nth(1).unwrap_or("");
    let (authority, path) = match 其余.find('/') {
        Some(i) => (&其余[..i], &其余[i..]),
        None => (其余, "/"),
    };
    let host = match authority.rfind(':') {
        Some(i) => &authority[..i],
        None => authority,
    };
    (host.to_lowercase(), path.to_string())
}

fn 域名匹配(罐域名: &str, 主机: &str) -> bool {
    if 罐域名.is_empty() {
        return true;
    }
    主机 == 罐域名 || 主机.ends_with(&format!(".{}", 罐域名))
}

fn 罐里取(主机: &str, 路径: &str) -> Vec<(String, String)> {
    COOKIE罐.with(|罐| {
        罐.borrow()
            .iter()
            .filter(|(域名, 路径2, _, _)| 域名匹配(域名, 主机) && 路径.starts_with(路径2.as_str()))
            .map(|(_, _, 名, 值文本)| (名.clone(), 值文本.clone()))
            .collect()
    })
}

fn 记cookie(网址: &str, 响应: &值) {
    let (主机, 默认路径) = 拆网址(网址);
    let 值::字典(d) = 响应 else { return };
    let 头 = {
        let 借 = d.borrow();
        let Some(值::文本(头文本)) = 借.取(&值::文本(Rc::from("头"))) else {
            return;
        };
        头文本.to_string()
    };
    let 目录 = match 默认路径.rfind('/') {
        Some(i) => 默认路径[..=i].to_string(),
        None => "/".to_string(),
    };
    let mut 新项: Vec<(String, String, String, String)> = Vec::new();
    for 行 in 头.lines() {
        let Some((键, 值文本)) = 行.split_once(':') else { continue };
        if !键.trim().eq_ignore_ascii_case("set-cookie") {
            continue;
        }
        let mut 段 = 值文本.split(';').map(|s| s.trim().to_string());
        let Some(第一段) = 段.next() else { continue };
        let Some((名, 值内容)) = 第一段.split_once('=') else { continue };
        let 名 = 名.trim().to_string();
        if 名.is_empty() {
            continue;
        }
        let mut 域名 = 主机.clone();
        let mut 路径 = 目录.clone();
        for 属性 in 段 {
            if let Some((k, v)) = 属性.split_once('=') {
                if k.trim().eq_ignore_ascii_case("domain") {
                    域名 = v.trim().trim_start_matches('.').to_lowercase();
                } else if k.trim().eq_ignore_ascii_case("path") {
                    路径 = v.trim().to_string();
                }
            }
        }
        新项.push((域名, 路径, 名, 值内容.trim().to_string()));
    }
    if 新项.is_empty() {
        return;
    }
    COOKIE罐.with(|罐| {
        let mut 借 = 罐.borrow_mut();
        for (域名, 路径, 名, 值内容) in 新项 {
            借.retain(|(d2, p2, n2, _)| !(*d2 == 域名 && *p2 == 路径 && *n2 == 名));
            if 值内容.is_empty() {
                continue; // 值为空 = 删除这个 cookie
            }
            借.push((域名, 路径, 名, 值内容));
        }
    });
}

pub(crate) fn 网络_清空cookie(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    COOKIE罐.with(|罐| 罐.borrow_mut().clear());
    Ok(值::空)
}

/// 取cookie()：返回 {名: 值}（不带主机过滤，便于调试）。
pub(crate) fn 网络_取cookie(_虚机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项 = COOKIE罐.with(|罐| 罐.borrow().clone());
    let mut d = crate::值模块::字典::新建();
    for (_, _, 名, 值文本) in 项 {
        d.插入(值::文本(Rc::from(名.as_str())), 值::文本(Rc::from(值文本.as_str())));
    }
    Ok(值::新建字典(d))
}

/// urllib.parse.quote 的等价实现（safe 固定为 `/`，空格编码成 `%20`）。
pub(crate) fn 编码片段(文本: &str, 空格给加号: bool) -> String {
    let mut 输出 = String::new();
    for 节 in 文本.as_bytes() {
        let b = *节;
        let 保留 = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/');
        if 保留 {
            输出.push(b as char);
        } else if b == b' ' && 空格给加号 {
            输出.push('+');
        } else {
            输出.push('%');
            输出.push_str(&format!("{:02X}", b));
        }
    }
    输出
}

/// urllib.parse.unquote：把 `%XX` 还原成字节再按 UTF-8 解码（坏字节用替换符）。
pub(crate) fn 解码片段(文本: &str) -> String {
    let 源 = 文本.as_bytes();
    let mut 字节 = Vec::new();
    let mut i = 0usize;
    while i < 源.len() {
        if 源[i] == b'%' && i + 2 < 源.len() + 1 && i + 2 <= 源.len() - 1 {
            let 十六 = std::str::from_utf8(&源[i + 1..i + 3]).ok();
            match 十六.and_then(|x| u8::from_str_radix(x, 16).ok()) {
                Some(v) => {
                    字节.push(v);
                    i += 3;
                    continue;
                }
                None => {}
            }
        }
        if 源[i] == b'+' {
            字节.push(b' ');
            i += 1;
            continue;
        }
        字节.push(源[i]);
        i += 1;
    }
    String::from_utf8_lossy(&字节).to_string()
}

pub(crate) fn 网络_编码网址(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(文本值(编码片段(&文本, false)))
}

pub(crate) fn 网络_解码网址(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本 = 字符串(&实参, 0)?;
    Ok(文本值(解码片段(&文本)))
}

fn 编码表单文本(v: &值) -> Result<String, 运行时错误> {
    match v {
        值::文本(t) => Ok(t.to_string()),
        值::整数(n) => Ok(n.to_string()),
        值::浮点(f) => Ok(f.to_string()),
        值::布尔(b) => Ok(if *b { "True".to_string() } else { "False".to_string() }),
        _ => Err(运行时错误::新建(
            "TypeError",
            "编码表单 的值只能是文本、整数、浮点或布尔",
        )),
    }
}

pub(crate) fn 网络_编码表单(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 表 = 取实参(&实参, 0)?;
    let mut 对: Vec<(String, String)> = Vec::new();
    match &表 {
        值::字典(d) => {
            for (k, v) in d.borrow().项() {
                let 名 = 编码表单文本(&k)?;
                let 值文本 = 编码表单文本(&v)?;
                对.push((名, 值文本));
            }
        }
        值::列表(l) => {
            for 项 in l.borrow().iter() {
                match 项 {
                    值::元组(t) => {
                        if t.len() != 2 {
                            return Err(运行时错误::新建(
                                "ValueError",
                                "编码表单：每个元素得是 (名, 值) 两元组",
                            ));
                        }
                        let 名 = 编码表单文本(&t[0])?;
                        let 值文本 = 编码表单文本(&t[1])?;
                        对.push((名, 值文本));
                    }
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            "编码表单：列表里每项得是 (名, 值) 元组",
                        ))
                    }
                }
            }
            }
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "编码表单 需要字典或 (名, 值) 列表",
            ))
        }
    }
    let 串: Vec<String> = 对
        .iter()
        .map(|(k, v)| format!("{}={}", 编码片段(k, true), 编码片段(v, true)))
        .collect();
    Ok(文本值(串.join("&")))
}

pub(crate) fn 建网络请求() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("解析网址", "urlparse", 网络解析网址)
        .函数("打开", "urlopen", 网络打开)
        .函数("获取", "get", 网络获取)
        .函数("清空Cookie", "clear_cookies", 网络_清空cookie)
        .函数("取Cookie", "get_cookies", 网络_取cookie);    b.函数("编码网址", "quote", 网络_编码网址);
    b.函数("解码网址", "unquote", 网络_解码网址);
    b.函数("编码表单", "urlencode", 网络_编码表单);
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
    // 先探一下：不是套接字的话，注册当场就报错（跟 CPython 一样）。
    super::网络套接字::就绪(&对象, "读")?;
    let 求值结果 = 实参.get(2).cloned().unwrap_or(值::文本(Rc::from("读")));
    let 键 = 网络字典(vec![("对象", 对象), ("事件", 求值结果)]);
    项目.borrow_mut().push(键.clone());
    Ok(键)
}

pub(crate) fn 选择器选择(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选择器值 = 取实参(&实参, 0)?;
    let 项目 = 选择器项(&选择器值)?;
    let 超时: Option<f64> = match 实参.get(1) {
        None | Some(值::空) => None,
        Some(值::整数(n)) => Some(*n as f64),
        Some(值::浮点(f)) => Some(*f),
        Some(v) => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("超时得是秒数或空值，得到 {}", v.类型名()),
            ))
        }
    };
    let 开始 = std::time::Instant::now();
    loop {
        let 项集 = 项目.borrow().clone();
        let mut 就绪项: Vec<值> = Vec::new();
        for 键 in &项集 {
            let (对象, 事件) = match 键 {
                值::字典(d) => {
                    let b = d.borrow();
                    let 对象 = match b.取(&文本值("对象")) {
                        Some(v) => v.clone(),
                        None => continue,
                    };
                    let 事件 = match b.取(&文本值("事件")) {
                        Some(值::文本(t)) => t.to_string(),
                        _ => "读".to_string(),
                    };
                    (对象, 事件)
                }
                _ => continue,
            };
            if super::网络套接字::就绪(&对象, &事件)? {
                就绪项.push(键.clone());
            }
        }
        if !就绪项.is_empty() {
            return Ok(值::新建列表(就绪项));
        }
        if let Some(秒) = 超时 {
            if 秒 <= 0.0 || 开始.elapsed().as_secs_f64() >= 秒 {
                return Ok(值::新建列表(Vec::new()));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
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

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 响应体是gzip时自动解开() {
        let 原文 = "你好".repeat(10);
        let mut 缓冲 = b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\n\r\n".to_vec();
        缓冲.extend_from_slice(&crate::压缩编解码::gzip压缩(原文.as_bytes()));
        let 值::字典(d) = 拆响应字节(&缓冲) else {
            panic!("应返回字典")
        };
        let 借 = d.borrow();
        assert_eq!(借.取(&文本值("状态")), Some(&值::整数(200)));
        assert_eq!(借.取(&文本值("正文")), Some(&文本值(&原文)));
    }

    #[test]
    fn 分块字节能拼回原文() {
        let 原文 = b"abcdef";
        let 体 = b"3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n";
        assert_eq!(解分块字节(体), 原文.to_vec());
        // 分块 + gzip 两层
        let 压 = crate::压缩编解码::gzip压缩(&原文[..]);
        let mut 缓冲 = b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        缓冲.extend_from_slice(format!("{:x}\r\n", 压.len()).as_bytes());
        缓冲.extend_from_slice(&压);
        缓冲.extend_from_slice(b"\r\n0\r\n\r\n");
        let 值::字典(d) = 拆响应字节(&缓冲) else {
            panic!("应返回字典")
        };
        assert_eq!(d.borrow().取(&文本值("正文")), Some(&文本值("abcdef")));
    }

    #[test]
    fn 跳转地址按当前网址拼() {
        let 当前 = "http://例子.测试:8080/甲/乙?x=1";
        assert_eq!(
            解析跳转(当前, "https://别处/丙").as_deref(),
            Some("https://别处/丙")
        );
        assert_eq!(
            解析跳转(当前, "//cdn.别处/d").as_deref(),
            Some("http://cdn.别处/d")
        );
        assert_eq!(
            解析跳转(当前, "/新?来=1").as_deref(),
            Some("http://例子.测试:8080/新?来=1")
        );
        assert_eq!(
            解析跳转(当前, "丙").as_deref(),
            Some("http://例子.测试:8080/甲/丙")
        );
        assert_eq!(解析跳转(当前, "   "), None);
    }

    #[test]
    fn 跳转时按状态改方法() {
        assert_eq!(跳转方法(303, "POST", Some(vec![1])), ("GET".to_string(), None));
        assert_eq!(跳转方法(301, "POST", Some(vec![1])), ("GET".to_string(), None));
        assert_eq!(跳转方法(302, "PUT", Some(vec![1])), ("PUT".to_string(), Some(vec![1])));
        assert_eq!(跳转方法(307, "POST", Some(vec![1])), ("POST".to_string(), Some(vec![1])));
    }

    #[test]
    fn 从响应头里取位置() {
        let 头 = "HTTP/1.1 302 Found\r\nLocation: /新\r\nContent-Length: 0";
        assert_eq!(头里取(头, "location").as_deref(), Some("/新"));
        assert_eq!(头里取(头, "Content-Type"), None);
    }

    #[test]
    fn 请求路径只编码非ASCII与空格() {
        assert_eq!(编码请求路径("/甲?x=1"), "/%E7%94%B2?x=1");
        assert_eq!(编码请求路径("/a b"), "/a%20b");
        assert_eq!(编码请求路径("/纯"), "/%E7%BA%AF");
    }

    #[test]
    fn 请求体能收文本与列表() {
        assert_eq!(取请求体(&文本值("甲乙")).unwrap(), "甲乙".as_bytes().to_vec());
        let 列表 = 列表值(vec![文本值("甲"), 文本值("乙")]);
        assert_eq!(取请求体(&列表).unwrap(), "甲乙".as_bytes().to_vec());
        assert!(取请求体(&值::整数(1)).is_err());
    }

    #[test]
    fn 分块正文能解开() {
        let 正文 = "4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n";
        assert_eq!(解分块块(正文), "Wikipedia");
    }

    #[test]
    fn 分块带扩展参数也能解() {
        let 正文 = "3;foo=bar\r\nabc\r\n0\r\n\r\n";
        assert_eq!(解分块块(正文), "abc");
    }

    #[test]
    fn 分块数据不全会尽力而为() {
        let 正文 = "10\r\nabc";
        assert_eq!(解分块块(正文), "abc");
    }

    fn 造响应头(头: &str) -> 值 {
        let mut d = crate::值模块::字典::新建();
        d.插入(值::文本(Rc::from("状态")), 值::整数(200));
        d.插入(值::文本(Rc::from("头")), 值::文本(Rc::from(头)));
        d.插入(值::文本(Rc::from("正文")), 值::文本(Rc::from("")));
        值::新建字典(d)
    }

    #[test]
    fn cookie按主机与目录记住并按主机回放() {
        COOKIE罐.with(|罐| 罐.borrow_mut().clear());
        let 响应 = 造响应头("HTTP/1.1 200 OK\r\nSet-Cookie: sid=abc123; Path=/\r\n\r\n");
        记cookie("http://example.com/甲/乙", &响应);
        assert_eq!(
            罐里取("example.com", "/任意"),
            vec![("sid".to_string(), "abc123".to_string())]
        );
        // 子域名也算同一站点
        assert_eq!(罐里取("sub.example.com", "/"), vec![("sid".to_string(), "abc123".to_string())]);
        // 别的站点不沾
        assert!(罐里取("other.com", "/").is_empty());
        COOKIE罐.with(|罐| 罐.borrow_mut().clear());
    }

    #[test]
    fn cookie的空值表示删除() {
        COOKIE罐.with(|罐| 罐.borrow_mut().clear());
        记cookie(
            "http://example.com/",
            &造响应头("HTTP/1.1 200 OK\r\nSet-Cookie: k=1; Path=/\r\n\r\n"),
        );
        assert_eq!(罐里取("example.com", "/").len(), 1);
        记cookie(
            "http://example.com/",
            &造响应头("HTTP/1.1 200 OK\r\nSet-Cookie: k=; Path=/\r\n\r\n"),
        );
        assert!(罐里取("example.com", "/").is_empty());
        COOKIE罐.with(|罐| 罐.borrow_mut().clear());
    }
}
