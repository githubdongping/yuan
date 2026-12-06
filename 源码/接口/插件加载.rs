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

/// 宽入口：与窄入口并存，加载器优先使用。
type 宽入口 = unsafe extern "C" fn(*const 插件运行时宽, *mut *const 插件模块) -> i32;

unsafe fn 读文本(指针: *const c_char) -> String {
    if 指针.is_null() {
        return String::new();
    }
    CStr::from_ptr(指针).to_string_lossy().into_owned()
}

mod 系统 {
    use super::*;

    pub fn 打开库(路径: &Path) -> Result<*mut c_void, String> {
        crate::平台::加载动态库(&路径.display().to_string()).map(|库| 库 as *mut c_void)
    }

    pub fn 取符号(库: *mut c_void, 名字: &[u8]) -> Option<*mut c_void> {
        let 名 = std::str::from_utf8(名字).ok()?;
        crate::平台::取动态库符号(库 as isize, 名).map(|地址| 地址 as *mut c_void)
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
    let 宽入口地址 = 系统::取符号(库, "源语言_插件入口_宽".as_bytes());
    let 窄入口地址 = 系统::取符号(库, "源语言_插件入口".as_bytes());
    let mut 模块指针: *const 插件模块 = std::ptr::null();
    let 结果 = if let Some(地址) = 宽入口地址 {
        let 入口: 宽入口 = unsafe { std::mem::transmute(地址) };
        unsafe { 入口(宽运行时表(), &mut 模块指针) }
    } else if let Some(地址) = 窄入口地址 {
        let 入口: 插件入口 = unsafe { std::mem::transmute(地址) };
        unsafe { 入口(crate::窄接口::运行时表(), &mut 模块指针) }
    } else {
        return Err(format!(
            "插件 {} 没有导出「源语言_插件入口」或「源语言_插件入口_宽」",
            路径.display()
        ));
    };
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
/// 读取 `插件/允许.txt`（一行一个插件名，`#` 开头是注释）。
/// 文件不存在时返回 `None`（不启用白名单，保持向后兼容）。
fn 读取白名单(目录: &Path) -> Option<Vec<String>> {
    let mut 路径 = 目录.to_path_buf();
    if 路径.file_name().map(|n| n == "构建").unwrap_or(false) {
        if let Some(父) = 路径.parent() {
            路径 = 父.to_path_buf();
        }
    }
    路径 = 路径.join("允许.txt");
    let 文本 = std::fs::read_to_string(&路径).ok()?;
    // 兼容 Windows 记事本/PowerShell 写出的 UTF-8 BOM。
    let 文本 = 文本.trim_start_matches('\u{feff}');
    let 名单: Vec<String> = 文本
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_string())
        .collect();
    Some(名单)
}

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
    let 白名单 = 读取白名单(目录);
    for 路径 in 路径集 {
        if let Some(名单) = &白名单 {
            let 名 = 路径
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if !名单.iter().any(|允许| *允许 == 名) {
                eprintln!("[插件] 跳过 {}（不在 插件/允许.txt 白名单里）", 名);
                continue;
            }
        }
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

// ---------- 插件 ABI v1 宽运行时表（v1 填值/容器/长度/错误/内存段） ----------

/// 宽运行时表。字段顺序与 `架构/契约/插件ABI-v1.md` §2 冻结一致，
/// C 侧同名结构见 `插件/示例/源语言_宽.h`（逐字段同序，勿重排）。
///
/// v1 只填「值/容器/长度/错误/释放」段；`调用/调用方法/执行源码/新建类型/注册模块/
/// 导入模块/有属性/取属性/有异常/取错误/分配/写日志` 为 NULL，插件不得调用。
#[repr(C)]
pub struct 插件运行时宽 {
    pub 版本: u32,
    pub 分配整数: unsafe extern "C" fn(i64) -> *mut c_void,
    pub 分配浮点: unsafe extern "C" fn(f64) -> *mut c_void,
    pub 分配文本: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    pub 分配字节: unsafe extern "C" fn(*const c_void, usize) -> *mut c_void,
    pub 分配列表: unsafe extern "C" fn() -> *mut c_void,
    pub 分配字典: unsafe extern "C" fn() -> *mut c_void,
    pub 是种类: unsafe extern "C" fn(*mut c_void, i32) -> i32,
    pub 取整数: unsafe extern "C" fn(*mut c_void) -> i64,
    pub 取浮点: unsafe extern "C" fn(*mut c_void) -> f64,
    pub 取文本: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    pub 列表追加: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void,
    pub 字典设置: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void,
    pub 字典获取: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void,
    pub 长度: unsafe extern "C" fn(*mut c_void) -> i64,
    pub 调用: *const c_void,
    pub 调用方法: *const c_void,
    pub 执行源码: *const c_void,
    pub 新建类型: *const c_void,
    pub 注册模块: *const c_void,
    pub 导入模块: *const c_void,
    pub 有属性: *const c_void,
    pub 取属性: *const c_void,
    pub 抛出: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void,
    pub 有异常: *const c_void,
    pub 取错误: *const c_void,
    pub 分配: *const c_void,
    pub 释放: unsafe extern "C" fn(*mut c_void),
    pub 写日志: *const c_void,
    /// v1.1 追加：返回一个 `空` 值的句柄（插件函数无返回值时使用，
    /// 返回 NULL 会被加载器视为「没有返回值」而报错）。
    pub 分配空: unsafe extern "C" fn() -> *mut c_void,
    /// v1.2 追加：读取字节串（或字节数组）的只读字节视图；`*长度` 写字节数，
    /// 返回指针由运行时持有（进程内只增不减），插件不要 free。非字节数据返回 NULL。
    pub 取字节: unsafe extern "C" fn(*mut c_void, *mut usize) -> *const c_void,
}

mod 宽 {
    use super::*;
    use crate::窄接口::{从句柄, 句柄, 释放句柄};
    use std::ffi::{CString};
    use std::rc::Rc;

    unsafe fn 实参值(p: *mut c_void) -> 值 {
        从句柄(p).unwrap_or(值::空)
    }

    pub unsafe extern "C" fn 分配整数(v: i64) -> *mut c_void {
        句柄(值::整数(v))
    }

    pub unsafe extern "C" fn 分配浮点(v: f64) -> *mut c_void {
        句柄(值::浮点(v))
    }

    pub unsafe extern "C" fn 分配文本(s: *const c_char) -> *mut c_void {
        let 文本 = if s.is_null() {
            String::new()
        } else {
            CStr::from_ptr(s).to_string_lossy().into_owned()
        };
        句柄(值::文本(Rc::from(文本.as_str())))
    }

    pub unsafe extern "C" fn 分配字节(p: *const c_void, 长度: usize) -> *mut c_void {
        let 片: &[u8] = if p.is_null() || 长度 == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(p as *const u8, 长度)
        };
        句柄(值::字节串(Rc::new(片.to_vec())))
    }

    pub unsafe extern "C" fn 分配列表() -> *mut c_void {
        句柄(值::列表(Rc::new(std::cell::RefCell::new(Vec::new()))))
    }

    pub unsafe extern "C" fn 分配字典() -> *mut c_void {
        句柄(值::字典(Rc::new(std::cell::RefCell::new(
            crate::值模块::字典::新建(),
        ))))
    }

    /// 种类编号：0 空、1 布尔、2 整数、3 浮点、4 文本、5 字节串、6 列表、7 元组、
    /// 8 字典、9 集合、10 实例，其余 99。
    pub unsafe extern "C" fn 是种类(p: *mut c_void, 种类: i32) -> i32 {
        let Some(v) = 从句柄(p) else {
            return (种类 == 0) as i32;
        };
        let 实际 = 种类编号(&v);
        (实际 == 种类) as i32
    }

    fn 种类编号(v: &值) -> i32 {
        match v {
            值::空 => 0,
            值::布尔(_) => 1,
            值::整数(_) => 2,
            值::浮点(_) => 3,
            值::文本(_) => 4,
            值::字节串(_) => 5,
            值::列表(_) => 6,
            值::元组(_) => 7,
            值::字典(_) => 8,
            值::集合(_) => 9,
            值::实例(_) => 10,
            _ => 99,
        }
    }

    pub unsafe extern "C" fn 取整数(p: *mut c_void) -> i64 {
        match 从句柄(p) {
            Some(值::整数(v)) => v,
            Some(值::布尔(b)) => b as i64,
            Some(值::浮点(f)) => f as i64,
            _ => 0,
        }
    }

    pub unsafe extern "C" fn 取浮点(p: *mut c_void) -> f64 {
        match 从句柄(p) {
            Some(值::浮点(v)) => v,
            Some(值::整数(v)) => v as f64,
            Some(值::布尔(b)) => b as i64 as f64,
            _ => 0.0,
        }
    }

    /// 返回的指针由运行时持有（进程内只增不减），插件不要 free。
    pub unsafe extern "C" fn 取文本(p: *mut c_void) -> *const c_char {
        match 从句柄(p) {
            Some(值::文本(s)) => {
                let c = CString::new(s.as_bytes().to_vec()).unwrap_or_default();
                Box::leak(c.into_boxed_c_str()).as_ptr()
            }
            _ => std::ptr::null(),
        }
    }

    pub unsafe extern "C" fn 列表追加(列表: *mut c_void, 元素: *mut c_void) -> *mut c_void {
        if let Some(值::列表(项)) = 从句柄(列表) {
            let 值 = 实参值(元素);
            项.borrow_mut().push(值);
        }
        列表
    }

    pub unsafe extern "C" fn 字典设置(
        字典: *mut c_void,
        键: *mut c_void,
        值指针: *mut c_void,
    ) -> *mut c_void {
        if let Some(值::字典(项)) = 从句柄(字典) {
            项.borrow_mut().插入(实参值(键), 实参值(值指针));
        }
        字典
    }

    pub unsafe extern "C" fn 字典获取(字典: *mut c_void, 键: *mut c_void) -> *mut c_void {
        if let Some(值::字典(项)) = 从句柄(字典) {
            let 键值 = 实参值(键);
            if let Some(找到) = 项.borrow().取(&键值) {
                return 句柄(找到.clone());
            }
        }
        std::ptr::null_mut()
    }

    pub unsafe extern "C" fn 长度(p: *mut c_void) -> i64 {
        match 从句柄(p) {
            Some(值::文本(s)) => s.chars().count() as i64,
            Some(值::字节串(b)) => b.len() as i64,
            Some(值::列表(v)) => v.borrow().len() as i64,
            Some(值::元组(v)) => v.len() as i64,
            Some(值::字典(d)) => d.borrow().长度() as i64,
            _ => -1,
        }
    }

    pub unsafe extern "C" fn 抛出(
        名: *const c_char,
        消息: *const c_char,
    ) -> *mut c_void {
        crate::窄接口::抛出(名, 消息)
    }

    pub unsafe extern "C" fn 分配空() -> *mut c_void {
        句柄(值::空)
    }

    pub unsafe extern "C" fn 取字节(p: *mut c_void, 长度: *mut usize) -> *const c_void {
        if 长度.is_null() {
            return std::ptr::null();
        }
        let 拷贝 = match 从句柄(p) {
            Some(值::字节串(b)) => b.to_vec(),
            Some(值::字节数组(b)) => b.borrow().clone(),
            _ => {
                *长度 = 0;
                return std::ptr::null();
            }
        };
        *长度 = 拷贝.len();
        Box::leak(拷贝.into_boxed_slice()).as_ptr() as *const c_void
    }

    pub unsafe extern "C" fn 释放值(p: *mut c_void) {
        释放句柄(p);
    }
}

/// 进程级单例，地址稳定（C 插件可长期持有）。
struct 宽表包装(插件运行时宽);

// 安全说明：表内全是函数指针与空指针常量，进程级只读，跨线程共享不产生数据竞争。
unsafe impl Sync for 宽表包装 {}
unsafe impl Send for 宽表包装 {}

pub fn 宽运行时表() -> &'static 插件运行时宽 {
    static 表: std::sync::OnceLock<宽表包装> = std::sync::OnceLock::new();
    &表
        .get_or_init(|| 宽表包装(插件运行时宽 {
        版本: 1,
        分配整数: 宽::分配整数,
        分配浮点: 宽::分配浮点,
        分配文本: 宽::分配文本,
        分配字节: 宽::分配字节,
        分配列表: 宽::分配列表,
        分配字典: 宽::分配字典,
        是种类: 宽::是种类,
        取整数: 宽::取整数,
        取浮点: 宽::取浮点,
        取文本: 宽::取文本,
        列表追加: 宽::列表追加,
        字典设置: 宽::字典设置,
        字典获取: 宽::字典获取,
        长度: 宽::长度,
        调用: std::ptr::null(),
        调用方法: std::ptr::null(),
        执行源码: std::ptr::null(),
        新建类型: std::ptr::null(),
        注册模块: std::ptr::null(),
        导入模块: std::ptr::null(),
        有属性: std::ptr::null(),
        取属性: std::ptr::null(),
        抛出: 宽::抛出,
        有异常: std::ptr::null(),
        取错误: std::ptr::null(),
        分配: std::ptr::null(),
        释放: 宽::释放值,
        写日志: std::ptr::null(),
        分配空: 宽::分配空,
        取字节: 宽::取字节,
    }))
    .0
}
