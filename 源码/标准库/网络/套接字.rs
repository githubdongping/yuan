// -- 网络套接字 -----------------------------------------------------------
//
// 真 `std::net` 实现（不再是进程内模拟）：
//   - `套接字("tcp")` 拿一个空套接字（字典，里面有 `句柄号`）；
//   - 服务端：`绑定` → `监听` → `接受`；
//   - 客户端：`连接`；
//   - 收发：`发送` / `发送全部` / `接收`（字节串，文本会按 UTF-8 编码）。
//
// 和 CPython 的差别写在 `文档/库/网络套接字.md`：我们返回普通字典而不是 socket 对象，
// `绑定`/`连接` 返回 `空`（与 CPython 返回 None 一致），`取地址` 返回字典而不是二元组。

use super::*;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};

/// 套接字背后真正持有的东西。
enum 端 {
    空,
    流(TcpStream),
    监听(TcpListener),
}

struct 套接字项 {
    种类: String,
    端: 端,
    地址: String,
    /// `选择器.选择` 为了判断「有没有新连接」会先 `accept` 一下，
    /// 接到的连接先存在这里，真正的 `接受()` 直接从这里取。
    待接: Vec<(TcpStream, String)>,
}

thread_local! {
    static 套接字表: std::cell::RefCell<HashMap<u64, 套接字项>> =
        std::cell::RefCell::new(HashMap::new());
    static 下一个号: std::cell::RefCell<u64> = const { std::cell::RefCell::new(1) };
}

const 字段句柄号: &str = "句柄号";

fn 新号() -> u64 {
    下一个号.with(|号| {
        let mut 借用 = 号.borrow_mut();
        let 当前 = *借用;
        *借用 += 1;
        当前
    })
}

fn 句柄号(实参: &[值], 下标: usize) -> Result<u64, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    match &v {
        值::字典(d) => match d.borrow().取(&文本值(字段句柄号)) {
            Some(值::整数(n)) => Ok(*n as u64),
            _ => Err(运行时错误::新建(
                "TypeError",
                format!("第 {} 个参数必须是套接字，却得到 {}", 下标 + 1, v.类型名()),
            )),
        },
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("第 {} 个参数必须是套接字，却得到 {}", 下标 + 1, v.类型名()),
        )),
    }
}

fn 造句柄字典(号: u64, 种类: &str, 地址: &str) -> 值 {
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值(字段句柄号), 值::整数(号 as i64));
    d.插入(文本值("种类"), 文本值(种类));
    d.插入(文本值("地址"), 文本值(地址));
    d.插入(文本值("已关闭"), 值::布尔(false));
    值::新建字典(d)
}

/// 把「地址」参数变成文本：接受 `"host:port"` 文本，也接受 `取地址` 返回的字典。
fn 地址文本(实参: &[值], 下标: usize) -> Result<String, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    match &v {
        值::文本(t) => Ok(t.to_string()),
        值::字典(d) => {
            let b = d.borrow();
            let 主机 = match b.取(&文本值("地址")) {
                Some(值::文本(t)) => t.to_string(),
                _ => "127.0.0.1".to_string(),
            };
            let 端口 = match b.取(&文本值("端口")) {
                Some(值::整数(n)) => *n,
                _ => 0,
            };
            Ok(format!("{}:{}", 主机, 端口))
        }
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("地址必须是 \"主机:端口\" 文本或地址字典，得到 {}", v.类型名()),
        )),
    }
}

fn 解析地址(文本: &str) -> Result<(String, u16), 运行时错误> {
    let 位置 = match 文本.rfind(':') {
        Some(i) => i,
        None => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("地址得写成 \"主机:端口\"，收到的是 {}", 文本),
            ))
        }
    };
    let 主机 = 文本[..位置].trim_matches(|c| c == '[' || c == ']').to_string();
    let 端口 = 文本[位置 + 1..].trim().parse::<u16>().map_err(|_| {
        运行时错误::新建("ValueError", format!("地址里的端口不是整数：{}", 文本))
    })?;
    Ok((主机, 端口))
}

fn 拆地址显示(地址: std::net::SocketAddr) -> 值 {
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("地址"), 文本值(地址.ip().to_string()));
    d.插入(文本值("端口"), 值::整数(地址.port() as i64));
    值::新建字典(d)
}

fn 用条目<T>(
    实参: &[值],
    下标: usize,
    f: impl FnOnce(&mut 套接字项) -> Result<T, 运行时错误>,
) -> Result<T, 运行时错误> {
    let 号 = 句柄号(实参, 下标)?;
    套接字表.with(|表| {
        let mut 借用 = 表.borrow_mut();
        match 借用.get_mut(&号) {
             Some(项) => f(项),
             None => Err(运行时错误::新建(
                "OSError",
                format!("套接字已经关闭（句柄号 {}）", 号),
            )),
        }
    })
}

/// 判断一个套接字现在「可读/可写」吗 —— 供 `选择器.选择` 用。
///
/// - 流套接字：用非阻塞的 `peek` 探一下（不消费数据）。对端关闭也算可读（EOF）。
/// - 监听套接字：用非阻塞的 `accept` 试一下，接到的连接先存进 `待接` 队列。
pub(crate) fn 就绪(对象: &值, 事件: &str) -> Result<bool, 运行时错误> {
    let 号 = match 对象 {
        值::字典(d) => match d.borrow().取(&文本值(字段句柄号)) {
            Some(值::整数(n)) => *n as u64,
            _ => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!("选择器只能注册套接字，得到 {}", 对象.类型名()),
                ))
            }
        },
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                format!("选择器只能注册套接字，得到 {}", 对象.类型名()),
            ))
        }
    };
    if 事件.contains('写') {
        // 绝大多数流套接字都能立刻写，先当作就绪（写满的情况很少见）。
        return Ok(true);
    }
    套接字表.with(|表| {
        let mut 借用 = 表.borrow_mut();
        let 项 = match 借用.get_mut(&号) {
            Some(项) => 项,
            None => {
                return Err(运行时错误::新建(
                    "OSError",
                    format!("套接字已经关闭（句柄号 {}）", 号),
                ))
            }
        };
        match &mut 项.端 {
            端::流(流) => {
                let 原状态 = 流.set_nonblocking(true).is_ok();
                let mut 缓冲 = [0u8; 1];
                let 结果 = match 流.peek(&mut 缓冲) {
                    Ok(_) => Ok(true), // 有数据，或者 0 字节（对端关闭，读会返回 EOF）
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
                    Err(_) => Ok(true),
                };
                if 原状态 {
                    let _ = 流.set_nonblocking(false);
                }
                结果
            }
            端::监听(监听器) => {
                let 原状态 = 监听器.set_nonblocking(true).is_ok();
                let 结果 = match 监听器.accept() {
                    Ok((流, 对端)) => {
                        项.待接.push((流, 对端.to_string()));
                        Ok(true)
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
                    Err(_) => Ok(true),
                };
                if 原状态 {
                    let _ = 监听器.set_nonblocking(false);
                }
                结果
            }
            端::空 => Ok(false),
        }
    })
}

pub(crate) fn 套接字_新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 种类 = if 实参.is_empty() {
        "tcp".to_string()
    } else {
        字符串(&实参, 0)?
    };
    if !种类.eq_ignore_ascii_case("tcp") {
        return Err(运行时错误::新建(
            "ValueError",
            format!("只支持 tcp 套接字，不支持 {}", 种类),
        ));
    }
    let 号 = 新号();
    套接字表.with(|表| {
        表.borrow_mut().insert(
            号,
            套接字项 {
                种类: 种类.clone(),
                端: 端::空,
                地址: String::new(),
                待接: Vec::new(),
            },
        )
    });
    Ok(造句柄字典(号, &种类, ""))
}

pub(crate) fn 套接字_绑定(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 地址 = 地址文本(&实参, 1)?;
    let (主机, 端口) = 解析地址(&地址)?;
    let 监听器 = TcpListener::bind((主机.as_str(), 端口)).map_err(|e| {
        运行时错误::新建("OSError", format!("绑定 {} 失败：{}", 地址, e))
    })?;
    let 实际 = 监听器
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or(地址.clone());
    用条目(&实参, 0, |项| {
        项.端 = 端::监听(监听器);
        项.地址 = 实际.clone();
        Ok(值::空)
    })
}

pub(crate) fn 套接字_监听(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // `TcpListener::bind` 出来就已经在监听了，这里只是为了跟 CPython 的接口对齐。
    用条目(&实参, 0, |项| match 项.端 {
        端::监听(_) => Ok(值::空),
        _ => Err(运行时错误::新建(
            "OSError",
            "套接字还没有绑定地址，先调用 绑定(\"主机:端口\")",
        )),
    })
}

pub(crate) fn 套接字_接受(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (流, 对端) = 用条目(&实参, 0, |项| match &mut 项.端 {
        端::监听(监听器) => {
            // `选择器.选择` 可能已经替我们 accept 过了，先看队列。
            if let Some(接到的) = 项.待接.pop() {
                return Ok(接到的);
            }
            监听器
                .accept()
                .map(|(流, 对端)| (流, 对端.to_string()))
                .map_err(|e| 运行时错误::新建("OSError", format!("接受连接失败：{}", e)))
        }
        _ => Err(运行时错误::新建(
            "OSError",
            "套接字不是监听套接字，不能 接受()",
        )),
    })?;
    let 号 = 新号();
    let 地址 = 对端.to_string();
    套接字表.with(|表| {
        表.borrow_mut().insert(
            号,
            套接字项 {
                种类: "tcp".to_string(),
                端: 端::流(流),
                地址: 地址.clone(),
                待接: Vec::new(),
            },
        )
    });
    Ok(值::新建列表(vec![
        造句柄字典(号, "tcp", &地址),
        文本值(地址),
    ]))
}

pub(crate) fn 套接字_连接(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 地址 = 地址文本(&实参, 1)?;
    let 目标: std::net::SocketAddr = 地址.to_socket_addrs().map_err(|e| {
        运行时错误::新建("OSError", format!("地址 {} 不好解析：{}", 地址, e))
    })?
    .next()
    .ok_or_else(|| 运行时错误::新建("OSError", format!("地址 {} 解析不出结果", 地址)))?;
    let 流 = TcpStream::connect(目标)
        .map_err(|e| 运行时错误::新建("ConnectionRefusedError", format!("连接 {} 失败：{}", 地址, e)))?;
    let 本地 = 流
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_else(|_| 地址.clone());
    用条目(&实参, 0, |项| {
        项.端 = 端::流(流);
        项.地址 = 本地.clone();
        Ok(值::空)
    })
}

fn 待发字节(实参: &[值], 下标: usize) -> Result<Vec<u8>, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    match &v {
        值::文本(t) => Ok(t.as_bytes().to_vec()),
        值::字节串(b) => Ok(b.to_vec()),
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("要发送的数据必须是文本或字节串，得到 {}", v.类型名()),
        )),
    }
}

pub(crate) fn 套接字_发送(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 待发字节(&实参, 1)?;
    用条目(&实参, 0, |项| match &mut 项.端 {
        端::流(流) => {
            let 已写 = 流.write(&数据).map_err(|e| {
                运行时错误::新建("OSError", format!("发送失败：{}", e))
            })?;
            Ok(值::整数(已写 as i64))
        }
        _ => Err(运行时错误::新建("OSError", "套接字还没有连接，不能 发送()")),
    })
}

pub(crate) fn 套接字_发送全部(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 待发字节(&实参, 1)?;
    let 长度 = 数据.len() as i64;
    用条目(&实参, 0, |项| match &mut 项.端 {
        端::流(流) => {
            流.write_all(&数据).map_err(|e| {
                运行时错误::新建("OSError", format!("发送失败：{}", e))
            })?;
            Ok(值::整数(长度))
        }
        _ => Err(运行时错误::新建("OSError", "套接字还没有连接，不能 发送全部()")),
    })
}

pub(crate) fn 套接字_接收(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 最多 = if 实参.len() > 1 {
        整数实参(&实参, 1)? as usize
    } else {
        4096
    };
    let 最多 = 最多.clamp(1, 1 << 20);
    用条目(&实参, 0, |项| match &mut 项.端 {
        端::流(流) => {
            let mut 缓冲 = vec![0u8; 最多];
            let 读了 = 流.read(&mut 缓冲).map_err(|e| {
                运行时错误::新建("OSError", format!("接收失败：{}", e))
            })?;
            缓冲.truncate(读了);
            Ok(值::字节串(std::rc::Rc::new(缓冲)))
        }
        _ => Err(运行时错误::新建("OSError", "套接字还没有连接，不能 接收()")),
    })
}

pub(crate) fn 套接字_取地址(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用条目(&实参, 0, |项| match &项.端 {
        端::流(流) => 流
            .local_addr()
            .map(拆地址显示)
            .map_err(|e| 运行时错误::新建("OSError", format!("取不到本地地址：{}", e))),
        端::监听(监听器) => 监听器
            .local_addr()
            .map(拆地址显示)
            .map_err(|e| 运行时错误::新建("OSError", format!("取不到本地地址：{}", e))),
        _ => Err(运行时错误::新建("OSError", "套接字还没有绑定或连接")),
    })
}

pub(crate) fn 套接字_取对端地址(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    用条目(&实参, 0, |项| match &项.端 {
        端::流(流) => 流
            .peer_addr()
            .map(拆地址显示)
            .map_err(|e| 运行时错误::新建("OSError", format!("取不到对端地址：{}", e))),
        _ => Err(运行时错误::新建("OSError", "套接字还没有连接，没有对端地址")),
    })
}

pub(crate) fn 套接字_设置超时(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒 = 数值实参(&实参, 1)?;
    if 秒 < 0.0 {
        return Err(运行时错误::新建("ValueError", "超时不能是负数"));
    }
    let 时长 = std::time::Duration::from_secs_f64(秒);
    用条目(&实参, 0, |项| match &mut 项.端 {
        端::流(流) => {
            流.set_read_timeout(Some(时长)).map_err(|e| {
                运行时错误::新建("OSError", format!("设置读超时失败：{}", e))
            })?;
            流.set_write_timeout(Some(时长)).map_err(|e| {
                运行时错误::新建("OSError", format!("设置写超时失败：{}", e))
            })?;
            Ok(值::空)
        }
        _ => Err(运行时错误::新建("OSError", "套接字还没有连接，不能 设置超时()")),
    })
}

pub(crate) fn 套接字_关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 号 = 句柄号(&实参, 0)?;
    套接字表.with(|表| {
        表.borrow_mut().remove(&号);
    });
    Ok(值::空)
}

pub(crate) fn 建套接字() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("套接字", "socket", 套接字_新建)
        .函数("绑定", "bind", 套接字_绑定)
        .函数("监听", "listen", 套接字_监听)
        .函数("接受", "accept", 套接字_接受)
        .函数("连接", "connect", 套接字_连接)
        .函数("发送", "send", 套接字_发送)
        .函数("发送全部", "sendall", 套接字_发送全部)
        .函数("接收", "recv", 套接字_接收)
        .函数("取地址", "getsockname", 套接字_取地址)
        .函数("取对端地址", "getpeername", 套接字_取对端地址)
        .函数("设置超时", "settimeout", 套接字_设置超时)
        .函数("关闭", "close", 套接字_关闭);
    b.完成("网络套接字")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 地址解析() {
        assert_eq!(解析地址("127.0.0.1:8080").unwrap(), ("127.0.0.1".to_string(), 8080));
        assert_eq!(解析地址("[::1]:80").unwrap(), ("::1".to_string(), 80));
        assert!(解析地址("没有端口").is_err());
        assert!(解析地址("127.0.0.1:abc").is_err());
    }

    #[test]
    fn 地址文本认字典() {
        let mut d = crate::值模块::字典::新建();
        d.插入(文本值("地址"), 文本值("127.0.0.1"));
        d.插入(文本值("端口"), 值::整数(9000));
        let 实参 = vec![值::新建字典(d)];
        assert_eq!(地址文本(&实参, 0).unwrap(), "127.0.0.1:9000");
    }

    #[test]
    fn 本地一问一答() {
        let mut 虚机 = crate::虚拟机::虚拟机::新建().expect("虚拟机");
        let 服务 = 套接字_新建(&mut 虚机, Vec::new()).unwrap();
        套接字_绑定(&mut 虚机, vec![服务.clone(), 文本值("127.0.0.1:0")]).unwrap();
        let 地址 = 套接字_取地址(&mut 虚机, vec![服务.clone()]).unwrap();
        let 端口 = match &地址 {
            值::字典(d) => match d.borrow().取(&文本值("端口")) {
                Some(值::整数(n)) => *n,
                _ => panic!("端口必须是整数"),
            },
            _ => panic!("取地址 必须返回字典"),
        };
        // 客户端连接和 accept 必须并发：这里先连接（内核会排进 backlog），再 accept。
        let 客户 = 套接字_新建(&mut 虚机, Vec::new()).unwrap();
        套接字_连接(&mut 虚机, vec![客户.clone(), 文本值(format!("127.0.0.1:{}", 端口))]).unwrap();
        let 结果 = 套接字_接受(&mut 虚机, vec![服务.clone()]).unwrap();
        let 连接 = match &结果 {
            值::列表(l) => l.borrow()[0].clone(),
            _ => panic!("接受 必须返回列表"),
        };
        套接字_发送(&mut 虚机, vec![客户.clone(), 文本值("你好")]).unwrap();
        let 收到 = 套接字_接收(&mut 虚机, vec![连接.clone()]).unwrap();
        match 收到 {
            值::字节串(b) => assert_eq!(&*b, "你好".as_bytes()),
            _ => panic!("接收 必须返回字节串"),
        }
        套接字_关闭(&mut 虚机, vec![服务]).unwrap();
        套接字_关闭(&mut 虚机, vec![客户]).unwrap();
        套接字_关闭(&mut 虚机, vec![连接]).unwrap();
    }
}
