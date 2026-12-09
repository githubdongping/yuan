//! 平台差异集中层。
//!
//! 约定：**业务代码不写 `#[cfg(windows)]`**，只调这里的函数；能力缺失用
//! `Option` / `false` / 明确的中文错误表达，不 panic。
//!
//! 目前收纳四类差异：
//! 1. 控制台编码（Windows 需要切到 UTF-8 代码页）；
//! 2. 父进程与终端识别（判断是否「从资源管理器双击」）；
//! 3. 在图形终端里重新打开自己；
//! 4. 调用系统外壳的命令行（`cmd /C` 还是 `sh -c`）。
//!
//! 原生编译（`VirtualAlloc` / `mmap`）留到跨平台规划的阶段 D，不在这里抽象。

// ───────────────────────── 控制台 ─────────────────────────

/// 把控制台切到 UTF-8。Windows 上旧控制台默认 GBK，中文会乱码；
/// 非 Windows 默认就是 UTF-8，空实现。
#[cfg(windows)]
pub fn 设置控制台() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleOutputCP(代码页: u32) -> i32;
        fn SetConsoleCP(代码页: u32) -> i32;
    }
    const 代码页_UTF8: u32 = 65001;
    // 只对真正的控制台生效；被重定向到文件/管道时这两个调用无害（直接失败返回 0）。
    unsafe {
        SetConsoleOutputCP(代码页_UTF8);
        SetConsoleCP(代码页_UTF8);
    }
}

#[cfg(not(windows))]
pub fn 设置控制台() {}

// ───────────────────────── 父进程 / 终端 ─────────────────────────

/// 查询父进程名。
///
/// Windows 上双击 exe 时父进程是 explorer.exe；在 cmd / PowerShell 窗口里
/// 运行时父进程是 cmd.exe / powershell.exe，值得区分。
#[cfg(windows)]
#[allow(non_snake_case)]
pub fn 父进程名() -> Option<String> {
    #[repr(C)]
    struct 进程项 {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(标志集: u32, 进程号: u32) -> isize;
        fn Process32FirstW(快照: isize, 条目: *mut 进程项) -> i32;
        fn Process32NextW(快照: isize, 条目: *mut 进程项) -> i32;
        fn CloseHandle(句柄: isize) -> i32;
    }
    unsafe {
        // TH32CS_SNAPPROCESS = 0x2
        let 快照 = CreateToolhelp32Snapshot(2, 0);
        if 快照 == -1 || 快照 == 0 {
            return None;
        }
        let 我的值 = std::process::id();
        // 一趟走完：把 (进程号, 父进程号, 名字) 全收下，再查自己、查父亲。
        // 以前扫两趟（先找自己、再找父亲），进程多的机器上白花一倍时间——
        // 这个函数在启动路径上，省下来的就是冷启动的毫秒数。
        let mut 全表: Vec<(u32, u32, String)> = Vec::with_capacity(512);
        let mut 父 = 0u32;
        let mut 自身值 = std::mem::zeroed::<进程项>();
        自身值.dw_size = std::mem::size_of::<进程项>() as u32;
        if Process32FirstW(快照, &mut 自身值) != 0 {
            loop {
                let 长度 = 自身值
                    .sz_exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(260);
                let 名字 = String::from_utf16_lossy(&自身值.sz_exe_file[..长度]);
                if 自身值.th32_process_id == 我的值 {
                    父 = 自身值.th32_parent_process_id;
                }
                全表.push((自身值.th32_process_id, 自身值.th32_parent_process_id, 名字));
                if Process32NextW(快照, &mut 自身值) == 0 {
                    break;
                }
            }
        }
        CloseHandle(快照);
        if 父 == 0 {
            return None;
        }
        全表
            .into_iter()
            .find(|(值, _, _)| *值 == 父)
            .map(|(_, _, 名字)| 名字)
    }
}

/// Linux：读 `/proc/self/stat` 的第 4 列拿父进程号，再按进程号找 `comm`。
/// macOS 暂不实现（阶段 C 用 `sysctl`）。
#[cfg(all(not(windows), target_os = "linux"))]
pub fn 父进程名() -> Option<String> {
    let 统计 = std::fs::read_to_string("/proc/self/stat").ok()?;
    // 进程名可能含空格，先跳过第一个 `)`。
    let 右括号 = 统计.rfind(')')?;
    let 其余: Vec<&str> = 统计[右括号 + 1..].split_whitespace().collect();
    // 字段：state(0) ppid(1) …
    let 父 = 其余.get(1)?.parse::<u32>().ok()?;
    let 命令值 = std::fs::read_to_string(format!("/proc/{}/comm", 父)).ok()?;
    Some(命令值.trim().to_string())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
pub fn 父进程名() -> Option<String> {
    None
}

/// 当前进程是否已经在图形终端里（Windows Terminal 会给子进程设 WT_SESSION）。
pub fn 在终端里() -> bool {
    std::env::var_os("WT_SESSION").is_some()
}

/// 当前控制台里挂着的进程数（拿不到控制台时为 0）。
///
/// 一次系统调用的事，比「枚举一整张进程表」便宜得多，用来先做一道筛子：
/// 控制台里已经有别的进程（cmd / PowerShell / 脚本解释器），就肯定不是
/// 从资源管理器双击出来的，没必要再去查父进程名。
#[cfg(windows)]
fn 控制台进程数() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(表: *mut u32, 容量: u32) -> u32;
    }
    let mut 表 = [0u32; 8];
    let 数 = unsafe { GetConsoleProcessList(表.as_mut_ptr(), 表.len() as u32) };
    // 返回 0 表示没有控制台；容量不够时返回需要的条数，对筛选同样有意义。
    数
}

#[cfg(not(windows))]
fn 控制台进程数() -> u32 {
    0
}

/// 是否从「资源管理器 / 开始菜单」双击启动（而非已有 cmd / PowerShell 窗口）。
///
/// 双击时控制台是**新开的、只有自己一个进程**；只要控制台里还有别的进程
/// （命令行、脚本、IDE 的终端），就直接判否 —— 这样常见启动路径上一次
/// 进程表枚举都不用做。以前无条件枚举，331 个进程的机器上白花 20 ms。
pub fn 从资源管理器双击() -> bool {
    if 控制台进程数() > 1 {
        return false;
    }
    match 父进程名() {
        Some(名称) => 名称.eq_ignore_ascii_case("explorer.exe"),
        None => false,
    }
}

/// 用图形终端重新打开当前程序（原样转发参数），失败返回 false。
#[cfg(windows)]
pub fn 重新在终端里打开(实参: &[String]) -> bool {
    let 宽类型 = std::env::var_os("LOCALAPPDATA")
        .map(|p| {
            std::path::PathBuf::from(p)
                .join("Microsoft")
                .join("WindowsApps")
                .join("wt.exe")
        })
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("wt.exe"));
    let 可执行路径 = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return false,
    };
    let 当前目录 = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut 命令值 = std::process::Command::new(&宽类型);
    命令值.arg("-d").arg(&当前目录).arg(&可执行路径);
    for a in 实参 {
        命令值.arg(a);
    }
    命令值.spawn().is_ok()
}

#[cfg(not(windows))]
pub fn 重新在终端里打开(_实参: &[String]) -> bool {
    false
}

// ───────────────────────── 外壳 ─────────────────────────

/// 调用系统外壳时要用的 `(程序, 执行一段命令的参数)`。
///
/// Windows 是 `("cmd", "/C")`，POSIX 是 `("sh", "-c")`。
pub fn 外壳命令() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    }
}

// ───────────────────────── 杂项 ─────────────────────────

/// 可执行文件后缀：Windows `.exe`，其他平台空串。
pub fn 可执行文件后缀() -> &'static str {
    if cfg!(windows) {
        ".exe"
    } else {
        ""
    }
}

/// 目标平台名（与 CPython 的 `sys.platform` 不同，这里是给程序自己看的）。
pub fn 平台名() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

// ───────────────────────── 动态库 ─────────────────────────

#[cfg(windows)]
pub fn 加载动态库(路径: &str) -> Result<isize, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(路径: *const u16) -> isize;
    }
    let 宽: Vec<u16> = 路径.encode_utf16().chain(std::iter::once(0)).collect();
    let 库 = unsafe { LoadLibraryW(宽.as_ptr()) };
    if 库 == 0 {
        Err(format!(
            "加载动态库失败（错误码 {}）：{}",
            std::io::Error::last_os_error(),
            路径
        ))
    } else {
        Ok(库)
    }
}

#[cfg(windows)]
pub fn 取动态库符号(库: isize, 名称: &str) -> Option<isize> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetProcAddress(库: isize, 名称: *const u8) -> isize;
    }
    let mut 名 = 名称.as_bytes().to_vec();
    名.push(0);
    let 地址 = unsafe { GetProcAddress(库, 名.as_ptr()) };
    if 地址 == 0 {
        None
    } else {
        Some(地址)
    }
}

#[cfg(windows)]
pub fn 关闭动态库(库: isize) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeLibrary(库: isize) -> i32;
    }
    unsafe { FreeLibrary(库) != 0 }
}

#[cfg(unix)]
pub fn 加载动态库(路径: &str) -> Result<isize, String> {
    use std::os::raw::{c_char, c_int, c_void};
    extern "C" {
        fn dlopen(文件名: *const c_char, 标志: c_int) -> *mut c_void;
        fn dlerror() -> *mut c_char;
    }
    // RTLD_NOW = 2；RTLD_LOCAL 在 Linux 是 0、macOS 是 4。
    #[cfg(target_os = "macos")]
    const 本地标志: c_int = 4;
    #[cfg(not(target_os = "macos"))]
    const 本地标志: c_int = 0;
    let 名 = std::ffi::CString::new(路径).map_err(|_| "路径含空字节".to_string())?;
    let 库 = unsafe { dlopen(名.as_ptr(), 2 | 本地标志) };
    if 库.is_null() {
        let 原因 = unsafe {
            let 错 = dlerror();
            if 错.is_null() {
                "未知原因".to_string()
            } else {
                std::ffi::CStr::from_ptr(错).to_string_lossy().into_owned()
            }
        };
        Err(format!("加载动态库失败：{}（{}）", 路径, 原因))
    } else {
        Ok(库 as isize)
    }
}

#[cfg(unix)]
pub fn 取动态库符号(库: isize, 名称: &str) -> Option<isize> {
    use std::os::raw::{c_char, c_void};
    extern "C" {
        fn dlsym(句柄: *mut c_void, 名称: *const c_char) -> *mut c_void;
    }
    let 名 = std::ffi::CString::new(名称).ok()?;
    let 地址 = unsafe { dlsym(库 as *mut c_void, 名.as_ptr()) };
    if 地址.is_null() {
        None
    } else {
        Some(地址 as isize)
    }
}

#[cfg(unix)]
pub fn 关闭动态库(库: isize) -> bool {
    use std::os::raw::{c_int, c_void};
    extern "C" {
        fn dlclose(句柄: *mut c_void) -> c_int;
    }
    unsafe { dlclose(库 as *mut c_void) == 0 }
}

#[cfg(not(any(windows, unix)))]
pub fn 加载动态库(_路径: &str) -> Result<isize, String> {
    Err("本平台暂不支持动态库".to_string())
}

#[cfg(not(any(windows, unix)))]
pub fn 取动态库符号(_库: isize, _名称: &str) -> Option<isize> {
    None
}

#[cfg(not(any(windows, unix)))]
pub fn 关闭动态库(_库: isize) -> bool {
    false
}

/// 动态库文件后缀：Windows `.dll`、macOS `.dylib`、其它 `.so`。
pub fn 动态库后缀() -> &'static str {
    if cfg!(windows) {
        "dll"
    } else if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    }
}
