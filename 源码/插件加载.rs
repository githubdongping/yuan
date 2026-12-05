//! 插件 ABI v1（第一方模块外置）加载器。
//!
//! 与 C 扩展（窄 ABI）的区别：
//! - 入口是 `源语言_插件入口(运行时, 模块指针*)`，返回 0 表示成功；
//! - 运行时表在窄 ABI 之后追加「容器/类型/模块/执行源码」字段（v1 只填窄 ABI 部分，
//!   追加字段置空，插件只能使用窄 ABI 子集——见 架构/契约/插件ABI-v1.md §2 注解）；
//! - 搜索目录：`<exe目录>\插件\`、`插件\<名>\<名>.dll`、环境变量 `源语言插件路径`（`;` 分隔）。
//!
//! 失败不 panic：返回 `Err(原因)`，由调用方打印并继续。

use std::ffi::{c_void, CStr};
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::值模块::值;
use crate::值模块::扩展函数对象;
use crate::窄接口::{扩展调用指针, 扩展运行时};

#[repr(C)]
pub struct 插件函数 {
    pub 中文名: *const c_char,
    pub 英文名: *const c_char,
    pub 最少: u32,
    pub 最多: u32,
    pub 调用: 扩展调用指针,
}

#[repr(C)]
pub struct 插件模块 {
    pub 名称: *const c_char,
    pub 版本: u32,
    pub 个数: u32,
    pub 函数: *const 插件函数,
    pub 初始化: Option<unsafe extern "C" fn(*const 扩展运行时) -> i32>,
    pub 退出: Option<unsafe extern "C" fn()>,
}

type 插件入口 = unsafe extern "C" fn(*const 扩展运行时, *mut *const 插件模块) -> i32;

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
    }

    pub fn 打开库(路径: &Path) -> Result<*mut c_void, String> {
        let 宽: Vec<u16> = 路径
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let 库 = unsafe { LoadLibraryW(宽.as_ptr()) };
        if 库.is_null() {
            return Err(format!("加载插件失败：{}", 路径.display()));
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
}

#[cfg(not(windows))]
mod 系统 {
    use super::*;
    pub fn 打开库(_路径: &Path) -> Result<*mut c_void, String> {
        Err("本平台暂不支持插件（v1 只做了 Windows）".to_string())
    }
    pub fn 取符号(_库: *mut c_void, _名字: &[u8]) -> Option<*mut c_void> {
        None
    }
}

/// 插件搜索目录（按优先级）。
pub fn 搜索目录(程序目录: Option<&Path>) -> Vec<PathBuf> {
    let mut 目录集 = Vec::new();
    if let Some(目录) = 程序目录 {
        目录集.push(目录.join("插件"));
    }
    if let Ok(当前) = std::env::current_dir() {
        目录集.push(当前.join("插件"));
    }
    if let Ok(额外) = std::env::var("源语言插件路径") {
        for 部分 in 额外.split(';') {
            let p = 部分.trim();
            if !p.is_empty() {
                目录集.push(PathBuf::from(p));
            }
        }
    }
    目录集
}

/// 加载一个插件 DLL，返回 `(模块名, 模块值)`。
pub fn 加载插件(路径: &Path) -> Result<Vec<(String, 值)>, String> {
    let 库 = 系统::打开库(路径)?;
    let 入口地址 = match 系统::取符号(库, "源语言_插件入口".as_bytes()) {
        Some(p) => p,
        None => return Err(format!("插件 {} 没有导出「源语言_插件入口」", 路径.display())),
    };
    let 入口: 插件入口 = unsafe { std::mem::transmute(入口地址) };
    let mut 模块指针: *const 插件模块 = std::ptr::null();
    let 结果 = unsafe { 入口(crate::窄接口::运行时表(), &mut 模块指针) };
    if 结果 != 0 || 模块指针.is_null() {
        let (名, 文) = crate::窄接口::取走异常()
            .unwrap_or_else(|| ("ImportError".to_string(), "插件入口返回失败".to_string()));
        return Err(format!("插件 {} 初始化失败：{}：{}", 路径.display(), 名, 文));
    }
    let 指针 = 模块指针;
    unsafe {
        if let Some(初始化) = (*指针).初始化 {
            let r = 初始化(crate::窄接口::运行时表());
            if r != 0 {
                return Err(format!("插件 {} 的初始化钩子返回 {}", 路径.display(), r));
            }
        }
    }
    let 名称 = unsafe { 读文本((*指针).名称) };
    let 个数 = unsafe { (*指针).个数 } as usize;
    let 函数指针 = unsafe { (*指针).函数 };
    let mut 字典 = crate::值模块::字典::新建();
    for i in 0..个数 {
        let f = unsafe { &*函数指针.add(i) };
        let 中文名 = unsafe { 读文本(f.中文名) };
        let 英文名 = unsafe { 读文本(f.英文名) };
        let 最多 = if f.最多 == 0 { u32::MAX } else { f.最多 };
        let 对象 = crate::值模块::扩展函数对象 {
            模块: 名称.clone(),
            中文名: 中文名.clone(),
            英文名: 英文名.clone(),
            最少: f.最少,
            最多: 最多,
            调用: f.调用,
        };
        let 函数值 = 值::扩展函数(Rc::new(对象));
        字典.插入(值::文本(Rc::from(中文名.as_str())), 函数值.clone());
        if !英文名.is_empty() {
            字典.插入(值::文本(Rc::from(英文名.as_str())), 函数值);
        }
    }
    Ok(vec![(名称, 值::字典(Rc::new(std::cell::RefCell::new(字典))))])
}

/// 扫描目录下的插件（Windows 取 `*.dll`），逐个加载。
pub fn 加载目录(目录: &Path) -> Vec<(String, 值)> {
    let mut 结果 = Vec::new();
    let 后缀 = if cfg!(windows) { "dll" } else { "so" };
    let Ok(条目集) = std::fs::read_dir(目录) else {
        return 结果;
    };
    let mut 路径集: Vec<PathBuf> = 条目集
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().map(|x| x == 后缀).unwrap_or(false))
        .collect();
    路径集.sort();
    for 路径 in 路径集 {
        match 加载插件(&路径) {
            Ok(集) => 结果.extend(集),
            Err(e) => eprintln!("[插件] {}", e),
        }
    }
    // `插件\<名>\<名>.dll` 子目录形态。
    if let Ok(条目集) = std::fs::read_dir(目录) {
        for e in 条目集.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let Some(名) = p.file_name().and_then(|x| x.to_str()) else {
                continue;
            };
            let 子 = p.join(format!("{}.{}", 名, 后缀));
            if 子.is_file() {
                match 加载插件(&子) {
                    Ok(集) => 结果.extend(集),
                    Err(e) => eprintln!("[插件] {}", e),
                }
            }
        }
    }
    结果
}

/// 递归扫描所有搜索目录。
pub fn 加载全部(程序目录: Option<&Path>) -> Vec<(String, 值)> {
    let mut 结果 = Vec::new();
    for 目录 in 搜索目录(程序目录) {
        结果.extend(加载目录(&目录));
    }
    结果
}
