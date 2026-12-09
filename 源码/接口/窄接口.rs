//! 窄 ABI v1：给 C 扩展用的运行时表。
//!
//! 契约见 `架构/契约/窄ABI-v1.md`。约定：
//! - 值句柄是 `*mut 值`（由 `分配*` 创建，生命周期由运行时/扩展共同持有）；
//! - 扩展函数拿到的第一个参数是**已缓存的运行时表指针**（扩展自己保存）；
//! - 出错时返回空指针，异常内容从 `取错误` 读走。
//!
//! 这里只做「薄封装」，真正的语义都转给现有虚拟机。

use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};

use crate::值模块::值;
use crate::值模块::窄类别;

/// C 侧函数指针（`源语言_函数.调用`）。
pub type 扩展调用指针 = extern "C" fn(
    *const 扩展运行时,
    *mut c_void,
    u32,
    *mut *mut c_void,
) -> *mut c_void;

/// 运行时表（字段顺序与契约 v1 完全一致，只增不改）。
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

thread_local! {
    /// 当前正在执行的虚拟机（只在扩展函数调用期间有效）。
    static 当前虚拟机: RefCell<Option<*mut crate::虚拟机::虚拟机>> = const { RefCell::new(None) };
    /// 当前异常（中文异常名, 消息）。
    static 当前异常: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    /// `取文本` 返回的 C 字符串（下次调用前有效）。
    static 文本缓存: RefCell<Option<CString>> = const { RefCell::new(None) };
}

/// 在本线程保存的虚拟机指针上执行一段逻辑（扩展调用期间用）。
pub fn 设置当前虚拟机(指针: Option<*mut crate::虚拟机::虚拟机>) {
    当前虚拟机.with(|v| *v.borrow_mut() = 指针);
}

/// 取走当前异常（扩展调用结束后由宿主转成 `运行时错误`）。
pub fn 取走异常() -> Option<(String, String)> {
    当前异常.with(|v| v.borrow_mut().take())
}

/// 构造运行时表。
pub fn 构造运行时() -> 扩展运行时 {
    扩展运行时 {
        版本: 1,
        分配整数: 分配整数,
        分配浮点: 分配浮点,
        分配文本: 分配文本,
        分配字节: 分配字节,
        是整数: 是整数,
        取整数: 取整数,
        是浮点: 是浮点,
        取浮点: 取浮点,
        是文本: 是文本,
        取文本: 取文本,
        调用: 调用,
        取属性: 取属性,
        取项: 取项,
        抛出: 抛出,
        取错误: 取错误,
        有异常: 有异常,
        分配: 分配,
        释放: 释放,
        写日志: 写日志,
    }
}

/// 把值装箱成句柄。
pub fn 句柄(值: 值) -> *mut c_void {
    Box::into_raw(Box::new(值)) as *mut c_void
}

/// 从句柄取回值的克隆（不释放句柄）。
pub unsafe fn 从句柄(指针: *mut c_void) -> Option<值> {
    if 指针.is_null() {
        return None;
    }
    let 引用 = &*(指针 as *const 值);
    Some(引用.clone())
}

/// 释放一个由 `句柄` 创建的句柄。
pub fn 释放句柄(指针: *mut c_void) {
    if 指针.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(指针 as *mut 值));
    }
}

/// 全局运行时表（进程级单例，地址稳定）。
pub fn 运行时表() -> &'static 扩展运行时 {
    static 表: std::sync::OnceLock<扩展运行时> = std::sync::OnceLock::new();
    表.get_or_init(构造运行时)
}

unsafe fn 取字符串(指针: *const c_char) -> Option<String> {
    if 指针.is_null() {
        return None;
    }
    Some(CStr::from_ptr(指针).to_string_lossy().into_owned())
}

fn 取当前虚拟机() -> Option<*mut crate::虚拟机::虚拟机> {
    当前虚拟机.with(|v| *v.borrow())
}

fn 转字符串(文本: &str) -> CString {
    CString::new(文本.replace('\0', "")).unwrap_or_else(|_| CString::new("").unwrap())
}

pub extern "C" fn 分配整数(n: i64) -> *mut c_void {
    句柄(值::整数(n))
}

pub extern "C" fn 分配浮点(x: f64) -> *mut c_void {
    句柄(值::浮点(x))
}

pub extern "C" fn 分配文本(指针: *const c_char) -> *mut c_void {
    let 文本 = unsafe { 取字符串(指针) }.unwrap_or_default();
    句柄(值::文本(std::rc::Rc::from(文本)))
}

pub extern "C" fn 分配字节(指针: *const c_void, 长度: usize) -> *mut c_void {
    let mut 缓冲 = Vec::with_capacity(长度);
    if !指针.is_null() {
        unsafe {
            缓冲.extend_from_slice(std::slice::from_raw_parts(指针 as *const u8, 长度));
        }
    }
    句柄(值::字节串(std::rc::Rc::new(缓冲)))
}

pub extern "C" fn 是整数(指针: *mut c_void) -> i32 {
    let 值 = unsafe { 从句柄(指针) };
    matches!(值.as_ref().map(|v| v.窄类别()), Some(窄类别::整数)) as i32
}

pub extern "C" fn 取整数(指针: *mut c_void) -> i64 {
    let 值 = unsafe { 从句柄(指针) };
    值.as_ref().map(|v| v.窄取整数()).unwrap_or(0)
}

pub extern "C" fn 是浮点(指针: *mut c_void) -> i32 {
    let 值 = unsafe { 从句柄(指针) };
    matches!(值.as_ref().map(|v| v.窄类别()), Some(窄类别::浮点)) as i32
}

pub extern "C" fn 取浮点(指针: *mut c_void) -> f64 {
    let 值 = unsafe { 从句柄(指针) };
    值.as_ref().map(|v| v.窄取浮点()).unwrap_or(0.0)
}

pub extern "C" fn 是文本(指针: *mut c_void) -> i32 {
    let 值 = unsafe { 从句柄(指针) };
    matches!(值.as_ref().map(|v| v.窄类别()), Some(窄类别::文本)) as i32
}

pub extern "C" fn 取文本(指针: *mut c_void) -> *const c_char {
    let 文本 = match unsafe { 从句柄(指针) } {
        Some(v) => match v.窄类别() {
            窄类别::文本 => v.as_str().unwrap_or_default().to_string(),
            _ => format!("{:?}", v),
        },
        None => String::new(),
    };
    let c = 转字符串(&文本);
    文本缓存.with(|slot| {
        *slot.borrow_mut() = Some(c);
        slot.borrow().as_ref().map(|s| s.as_ptr()).unwrap_or(std::ptr::null())
    })
}

pub extern "C" fn 调用(可调用: *mut c_void, 个数: i64, 实参: *mut *mut c_void) -> *mut c_void {
    let Some(虚拟机指针) = 取当前虚拟机() else {
        return 抛出_str("运行时错误", "扩展调用：当前没有虚拟机");
    };
    let 函数值 = match unsafe { 从句柄(可调用) } {
        Some(v) => v,
        None => return 抛出_str("类型错误", "扩展调用：可调用对象是空指针"),
    };
    let mut 参数 = Vec::new();
    if 个数 > 0 && !实参.is_null() {
        let 切片 = unsafe { std::slice::from_raw_parts(实参, 个数 as usize) };
        for 项 in 切片 {
            if let Some(v) = unsafe { 从句柄(*项) } {
                参数.push(v);
            }
        }
    }
    let 虚拟机 = unsafe { &mut *虚拟机指针 };
    match 虚拟机.调用值(&函数值, 参数, vec![]) {
        Ok(v) => 句柄(v),
        Err(e) => {
            当前异常.with(|slot| {
                *slot.borrow_mut() = Some((e.异常类型.to_string(), e.消息.clone()));
            });
            std::ptr::null_mut()
        }
    }
}

pub extern "C" fn 取属性(对象: *mut c_void, 名称: *const c_char) -> *mut c_void {
    let Some(虚拟机指针) = 取当前虚拟机() else {
        return 抛出_str("运行时错误", "扩展取属性：当前没有虚拟机");
    };
    let 名称值 = unsafe { 取字符串(名称) }.unwrap_or_default();
    let 对象值 = match unsafe { 从句柄(对象) } {
        Some(v) => v,
        None => return 抛出_str("类型错误", "扩展取属性：对象是空指针"),
    };
    let 虚拟机 = unsafe { &mut *虚拟机指针 };
    match 虚拟机.取属性(&对象值, &名称值) {
        Ok(v) => 句柄(v),
        Err(e) => {
            当前异常.with(|slot| {
                *slot.borrow_mut() = Some((e.异常类型.to_string(), e.消息.clone()));
            });
            std::ptr::null_mut()
        }
    }
}

pub extern "C" fn 取项(对象: *mut c_void, 键: *mut c_void) -> *mut c_void {
    let Some(虚拟机指针) = 取当前虚拟机() else {
        return 抛出_str("运行时错误", "扩展取项：当前没有虚拟机");
    };
    let 对象值 = match unsafe { 从句柄(对象) } {
        Some(v) => v,
        None => return 抛出_str("类型错误", "扩展取项：对象是空指针"),
    };
    let 键值 = match unsafe { 从句柄(键) } {
        Some(v) => v,
        None => return 抛出_str("类型错误", "扩展取项：键是空指针"),
    };
    let 虚拟机 = unsafe { &mut *虚拟机指针 };
    match 虚拟机.取项(&对象值, &键值) {
        Ok(v) => 句柄(v),
        Err(e) => {
            当前异常.with(|slot| {
                *slot.borrow_mut() = Some((e.异常类型.to_string(), e.消息.clone()));
            });
            std::ptr::null_mut()
        }
    }
}

pub extern "C" fn 抛出(异常名: *const c_char, 消息: *const c_char) -> *mut c_void {
    let 名 = unsafe { 取字符串(异常名) }.unwrap_or_else(|| "运行时错误".to_string());
    let 文 = unsafe { 取字符串(消息) }.unwrap_or_default();
    抛出_str(&名, &文)
}

fn 抛出_str(异常名: &str, 消息: &str) -> *mut c_void {
    let 英文值 = crate::语法规范::异常英文名(异常名).unwrap_or(异常名);
    当前异常.with(|slot| {
        *slot.borrow_mut() = Some((英文值.to_string(), 消息.to_string()));
    });
    std::ptr::null_mut()
}

pub extern "C" fn 取错误(异常名: *mut *mut c_void, 消息: *mut *mut c_void) {
    let 取走 = 当前异常.with(|slot| slot.borrow_mut().take());
    if let Some((名, 文)) = 取走 {
        let 名c = 转字符串(&名).into_raw() as *mut c_void;
        let 文c = 转字符串(&文).into_raw() as *mut c_void;
        unsafe {
            if !异常名.is_null() {
                *异常名 = 名c;
            }
            if !消息.is_null() {
                *消息 = 文c;
            }
        }
    }
}

pub extern "C" fn 有异常() -> i32 {
    当前异常.with(|slot| slot.borrow().is_some()) as i32
}

pub extern "C" fn 分配(大小: usize) -> *mut c_void {
    let 布局 = std::alloc::Layout::from_size_align(大小.max(1), 16).expect("布局");
    unsafe { std::alloc::alloc(布局) as *mut c_void }
}

pub extern "C" fn 释放(指针: *mut c_void) {
    if 指针.is_null() {
        return;
    }
    // 没有尺寸信息时按 16 字节对齐释放会不匹配，这里选择不释放（进程级分配），
    // 与「扩展短生命周期」的现实相符；真正的释放留给扩展自己的 allocator。
    let _ = 指针;
}

pub extern "C" fn 写日志(级别: i32, 文本: *const c_char) {
    let 文本 = unsafe { 取字符串(文本) }.unwrap_or_default();
    let 前缀 = match 级别 {
        0 => "调试",
        1 => "信息",
        2 => "警告",
        _ => "错误",
    };
    eprintln!("[扩展/{前缀}] {文本}");
}
