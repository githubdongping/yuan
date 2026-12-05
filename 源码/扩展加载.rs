//! C 扩展加载（窄 ABI v1）。
//!
//! 流程：`LoadLibraryW` → `GetProcAddress("源语言_扩展入口")` → 传运行时表 →
//! 读回 `源语言_模块*` → 把函数包装成 `值::扩展函数`，模块包装成字典。
//! 契约见 `架构/契约/窄ABI-v1.md`。

use std::ffi::{c_void, CStr};
use std::os::raw::c_char;
use std::path::Path;
use std::rc::Rc;

use crate::值模块::值;
use crate::窄接口::{扩展调用指针, 扩展运行时};
use crate::值模块::扩展函数对象;

#[repr(C)]
pub struct 表函数 {
    pub 中文名: *const c_char,
    pub 英文名: *const c_char,
    pub 最少: u32,
    pub 最多: u32,
    pub 调用: 扩展调用指针,
}

#[repr(C)]
pub struct 表模块 {
    pub 名称: *const c_char,
    pub 版本: u32,
    pub 个数: u32,
    pub 函数: *const 表函数,
}

type 入口函数 = extern "C" fn(*const 扩展运行时) -> *const 表模块;

unsafe fn 读文本(指针: *const c_char) -> String {
    if 指针.is_null() {
        return String::new();
    }
    CStr::from_ptr(指针).to_string_lossy().into_owned()
}

#[cfg(windows)]
mod 系统 {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(路径: *const u16) -> *mut c_void;
        fn GetProcAddress(库: *mut c_void, 名字: *const c_char) -> *mut c_void;
        fn FreeLibrary(库: *mut c_void) -> i32;
    }

    pub fn 打开库(路径: &Path) -> Result<*mut c_void, String> {
        let 宽: Vec<u16> = 路径.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let 库 = unsafe { LoadLibraryW(宽.as_ptr()) };
        if 库.is_null() {
            return Err(format!("加载动态库失败：{}", 路径.display()));
        }
        Ok(库)
    }

    pub fn 取符号(库: *mut c_void, 名字: &[u8]) -> Option<*mut c_void> {
        let 名 = std::ffi::CString::new(名字).ok()?;
        let 符号 = unsafe { GetProcAddress(库, 名.as_ptr()) };
        if 符号.is_null() {
            None
        } else {
            Some(符号)
        }
    }

    pub fn 关闭库(库: *mut c_void) {
        unsafe {
            FreeLibrary(库);
        }
    }
}

#[cfg(not(windows))]
mod 系统 {
    use super::*;
    pub fn 打开库(_路径: &Path) -> Result<*mut c_void, String> {
        Err("本平台暂不支持加载 C 扩展（v1 只做了 Windows）".to_string())
    }
    pub fn 取符号(_库: *mut c_void, _名字: &[u8]) -> Option<*mut c_void> {
        None
    }
    pub fn 关闭库(_库: *mut c_void) {}
}

/// 加载一个扩展库，返回 `(模块名, 模块值)` 列表。
///
/// 失败不 panic：返回 `Err(原因)`，由调用方打印并继续。
pub fn 加载扩展(路径: &Path) -> Result<Vec<(String, 值)>, String> {
    let 库 = 系统::打开库(路径)?;
    let 入口地址 = match 系统::取符号(库, "源语言_扩展入口".as_bytes()) {
        Some(p) => p,
        None => {
            系统::关闭库(库);
            return Err(format!(
                "扩展 {} 没有导出「源语言_扩展入口」",
                路径.display()
            ));
        }
    };
    let 入口: 入口函数 = unsafe { std::mem::transmute(入口地址) };
    let 表指针 = 入口(crate::窄接口::运行时表());
    if 表指针.is_null() {
        let (名, 文) = crate::窄接口::取走异常()
            .unwrap_or_else(|| ("ImportError".to_string(), "扩展入口返回空".to_string()));
        系统::关闭库(库);
        return Err(format!("扩展 {} 初始化失败：{}：{}", 路径.display(), 名, 文));
    }
    let mut 结果 = Vec::new();
    let mut 序号 = 0usize;
    loop {
        let 模块指针 = unsafe { 表指针.add(序号) };
        let 名称值 = unsafe { (*模块指针).名称 };
        if 名称值.is_null() {
            break;
        }
        let 名称 = unsafe { 读文本(名称值) };
        let 个数 = unsafe { (*模块指针).个数 } as usize;
        let 函数指针 = unsafe { (*模块指针).函数 };
        let mut 字典 = crate::值模块::字典::新建();
        for i in 0..个数 {
            let f = unsafe { &*函数指针.add(i) };
            let 中文名 = unsafe { 读文本(f.中文名) };
            let 英文名 = unsafe { 读文本(f.英文名) };
            let 对象 = Rc::new(扩展函数对象 {
                模块: 名称.clone(),
                中文名: 中文名.clone(),
                英文名: 英文名.clone(),
                最少: f.最少,
                最多: f.最多,
                调用: f.调用,
            });
            字典.插入(
                值::文本(Rc::from(中文名.as_str())),
                值::扩展函数(对象.clone()),
            );
            if !英文名.is_empty() {
                字典.插入(
                    值::文本(Rc::from(英文名.as_str())),
                    值::扩展函数(对象),
                );
            }
        }
        结果.push((
            名称,
            值::字典(Rc::new(std::cell::RefCell::new(字典))),
        ));
        序号 += 1;
        if 序号 > 64 {
            break; // 防御：扩展不可能有 64 个模块
        }
    }
    // 库句柄故意泄漏：函数指针必须在进程生命周期内有效。
    Ok(结果)
}

/// 扫描目录里的 `*.dll` 并逐个加载（失败只打日志）。
pub fn 加载目录(目录: &Path) -> Vec<(String, 值)> {
    let mut 结果 = Vec::new();
    let Ok(读目录) = std::fs::read_dir(目录) else {
        return 结果;
    };
    for 项 in 读目录.flatten() {
        let 路径 = 项.path();
        if 路径.extension().and_then(|e| e.to_str()) != Some("dll") {
            continue;
        }
        match 加载扩展(&路径) {
            Ok(模块集) => 结果.extend(模块集),
            Err(e) => eprintln!("[扩展] {}", e),
        }
    }
    结果
}
