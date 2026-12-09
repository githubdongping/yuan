//! 源语言 TLS 扩展：窄 ABI v1 的 cdylib（等价于 CPython 的 `_ssl.pyd`）。
//!
//! 主程序（源语言.exe / 源包.exe）不依赖 rustls；需要 https 时加载本 dll，
//! 通过 `源语言_扩展入口` 拿到一张函数表，模块名 `TLS`。
//!
//! v1 只提供三个函数（参数与返回值都是**文本**，跨边界零拷贝负担最小）：
//! - `加密请求(主机, 端口, 请求文本)` → 响应文本（UTF-8，解不出来按替换字符处理）
//! - `证书数()` → 内置根证书条数（自检用）
//! - `后端()` → 后端名（`rustls` + 版本号）
//!
//! 二进制下载（`.yb` 包）走 ABI v2 的字节接口，等宿主那边补 `是字节/取字节` 再接。

use std::ffi::{c_char, c_void, CStr};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use rustls::{ClientConnection, RootCertStore, StreamOwned};

/// 与宿主 `源码/接口/窄接口.rs` 的 `扩展运行时` 对齐（只用到分配文本 / 取文本）。
#[repr(C)]
pub struct 扩展运行时 {
    pub 版本: u32,
    pub 分配整数: extern "C" fn(i64) -> *mut c_void,
    pub 分配浮点: extern "C" fn(f64) -> *mut c_void,
    pub 分配文本: extern "C" fn(*const c_char) -> *mut c_void,
    pub 分配字节: extern "C" fn(*const c_void, usize) -> *mut c_void,
    pub 是整数: extern "C" fn(*mut c_void) -> i32,
    pub 取整数: extern "C" fn(*mut c_void) -> i64,
    pub 是浮点: extern "C" fn(*mut c_void) -> i32,
    pub 取浮点: extern "C" fn(*mut c_void) -> f64,
    pub 是文本: extern "C" fn(*mut c_void) -> i32,
    pub 取文本: extern "C" fn(*mut c_void) -> *const c_char,
    pub 调用: extern "C" fn(*mut c_void, i64, *mut *mut c_void) -> *mut c_void,
    pub 取属性: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    pub 取项: extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void,
    pub 抛出: extern "C" fn(*const c_char, *const c_char) -> *mut c_void,
    pub 取错误: extern "C" fn(*mut *mut c_void, *mut *mut c_void),
    pub 有异常: extern "C" fn() -> i32,
    pub 分配: extern "C" fn(usize) -> *mut c_void,
    pub 释放: extern "C" fn(*mut c_void),
    pub 写日志: extern "C" fn(i32, *const c_char),
}

#[repr(C)]
pub struct 表函数 {
    pub 中文名: *const c_char,
    pub 英文名: *const c_char,
    pub 最少: u32,
    pub 最多: u32,
    pub 调用: 调用指针,
}

pub type 调用指针 =
    extern "C" fn(*const 扩展运行时, *mut c_void, u32, *mut *mut c_void) -> *mut c_void;

#[repr(C)]
pub struct 表模块 {
    pub 名称: *const c_char,
    pub 版本: u32,
    pub 个数: u32,
    pub 函数: *const 表函数,
}

struct 同步表<T>(T);
unsafe impl<T> Sync for 同步表<T> {}

// ── 参数读取 ───────────────────────────────────────────────

unsafe fn 取文本参数(运行时: *const 扩展运行时, 实参: *mut *mut c_void, 下标: u32) -> Option<String> {
    if 运行时.is_null() || 实参.is_null() {
        return None;
    }
    let 表 = &*运行时;
    let 值 = *实参.add(下标 as usize);
    if 值.is_null() || (表.是文本)(值) == 0 {
        return None;
    }
    let 指针 = (表.取文本)(值);
    if 指针.is_null() {
        return None;
    }
    Some(CStr::from_ptr(指针).to_string_lossy().into_owned())
}

fn 建结果(运行时: *const 扩展运行时, 文本: &str) -> *mut c_void {
    let 表 = unsafe { &*运行时 };
    let 缓冲 = CString兼容::新建(文本);
    let 值 = (表.分配文本)(缓冲.as_ptr());
    std::mem::forget(缓冲);
    值
}

/// 小包装：保证 C 字符串活到 `分配文本` 拷走之后（宿主会复制一份）。
struct CString兼容 {
    数据: Vec<u8>,
}

impl CString兼容 {
    fn 新建(文本: &str) -> Self {
        let mut 数据 = 文本.as_bytes().to_vec();
        数据.retain(|b| *b != 0);
        数据.push(0);
        Self { 数据 }
    }

    fn as_ptr(&self) -> *const c_char {
        self.数据.as_ptr() as *const c_char
    }
}

fn 出错(运行时: *const 扩展运行时, 类: &str, 消息: &str) -> *mut c_void {
    if 运行时.is_null() {
        return std::ptr::null_mut();
    }
    let 表 = unsafe { &*运行时 };
    let 类 = CString兼容::新建(类);
    let 消息 = CString兼容::新建(消息);
    let 值 = (表.抛出)(类.as_ptr(), 消息.as_ptr());
    std::mem::forget(类);
    std::mem::forget(消息);
    值
}

// ── 真正的 TLS ────────────────────────────────────────────

fn 根证书() -> Arc<RootCertStore> {
    let mut 库 = RootCertStore::empty();
    库.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Arc::new(库)
}

/// TLS 上跑一次「发请求 → 读完响应」。
fn 加密往返(主机: &str, 端口: u16, 请求: &[u8]) -> Result<Vec<u8>, String> {
    let 配置 = rustls::ClientConfig::builder()
        .with_root_certificates(根证书())
        .with_no_client_auth();
    let 名字 = rustls::pki_types::ServerName::try_from(主机.to_string())
        .map_err(|_| format!("主机名不合法：{主机}"))?;
    let 连接 = ClientConnection::new(Arc::new(配置), 名字)
        .map_err(|e| format!("建立 TLS 会话失败：{e}"))?;
    let 流 = TcpStream::connect((主机, 端口))
        .map_err(|e| format!("连不上 {主机}:{端口}：{e}"))?;
    流.set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .map_err(|e| format!("设置超时失败：{e}"))?;
    let mut 套接 = StreamOwned::new(连接, 流);
    套接
        .write_all(请求)
        .map_err(|e| format!("发送失败：{e}"))?;
    套接.flush().map_err(|e| format!("发送失败：{e}"))?;
    let mut 响应 = Vec::new();
    套接
        .read_to_end(&mut 响应)
        .map_err(|e| format!("读取响应失败：{e}"))?;
    Ok(响应)
}

extern "C" fn 加密请求(
    运行时: *const 扩展运行时,
    _保留: *mut c_void,
    个数: u32,
    实参: *mut *mut c_void,
) -> *mut c_void {
    if 运行时.is_null() || 个数 < 3 {
        return 出错(运行时, "TypeError", "加密请求(主机, 端口, 请求文本) 需要 3 个参数");
    }
    let 主机 = match unsafe { 取文本参数(运行时, 实参, 0) } {
        Some(s) => s,
        None => return 出错(运行时, "TypeError", "加密请求 的第 1 个参数必须是文本（主机名）"),
    };
    let 端口文本 = match unsafe { 取文本参数(运行时, 实参, 1) } {
        Some(s) => s,
        None => return 出错(运行时, "TypeError", "加密请求 的第 2 个参数必须是文本（端口）"),
    };
    let 端口: u16 = match 端口文本.trim().parse() {
        Ok(p) => p,
        Err(_) => return 出错(运行时, "ValueError", &format!("端口不合法：{端口文本}")),
    };
    let 请求 = match unsafe { 取文本参数(运行时, 实参, 2) } {
        Some(s) => s,
        None => return 出错(运行时, "TypeError", "加密请求 的第 3 个参数必须是文本（请求文本）"),
    };
    match 加密往返(&主机, 端口, 请求.as_bytes()) {
        Ok(响应) => 建结果(运行时, &String::from_utf8_lossy(&响应)),
        Err(消息) => 出错(运行时, "OSError", &消息),
    }
}

extern "C" fn 证书数(
    运行时: *const 扩展运行时,
    _保留: *mut c_void,
    _个数: u32,
    _实参: *mut *mut c_void,
) -> *mut c_void {
    let n = webpki_roots::TLS_SERVER_ROOTS.len();
    建结果(运行时, &n.to_string())
}

extern "C" fn 后端(
    运行时: *const 扩展运行时,
    _保留: *mut c_void,
    _个数: u32,
    _实参: *mut *mut c_void,
) -> *mut c_void {
    建结果(运行时, "rustls")
}

// ── 模块表 ────────────────────────────────────────────────

static 函数表: 同步表<[表函数; 3]> = 同步表([
    表函数 {
        中文名: c"加密请求".as_ptr(),
        英文名: c"encrypted_request".as_ptr(),
        最少: 3,
        最多: 3,
        调用: 加密请求,
    },
    表函数 {
        中文名: c"证书数".as_ptr(),
        英文名: c"root_count".as_ptr(),
        最少: 0,
        最多: 0,
        调用: 证书数,
    },
    表函数 {
        中文名: c"后端".as_ptr(),
        英文名: c"backend".as_ptr(),
        最少: 0,
        最多: 0,
        调用: 后端,
    },
]);

// 模块表：宿主从第一项开始逐项读，读到 `名称` 为空指针就停 —— **必须带一个全零终止项**，
// 否则宿主会读到静态区之后的垃圾，把它当模块名 `CStr::from_ptr` 就崩（0xC0000005）。
static 模块表: 同步表<[表模块; 2]> = 同步表([
    表模块 {
        名称: c"TLS".as_ptr(),
        版本: 1,
        个数: 函数表.0.len() as u32,
        函数: 函数表.0.as_ptr(),
    },
    表模块 {
        名称: core::ptr::null(),
        版本: 0,
        个数: 0,
        函数: core::ptr::null(),
    },
]);

/// 入口：返回模块表首地址（表是静态的，生命周期与 dll 相同）。
#[export_name = "源语言_扩展入口"]
pub extern "C" fn 扩展入口(_运行时: *const 扩展运行时) -> *const 表模块 {
    模块表.0.as_ptr()
}
