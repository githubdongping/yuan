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
        let mut 父 = 0u32;
        let mut 自身值 = std::mem::zeroed::<进程项>();
        自身值.dw_size = std::mem::size_of::<进程项>() as u32;
        if Process32FirstW(快照, &mut 自身值) != 0 {
            loop {
                if 自身值.th32_process_id == 我的值 {
                    父 = 自身值.th32_parent_process_id;
                    break;
                }
                if Process32NextW(快照, &mut 自身值) == 0 {
                    break;
                }
            }
        }
        let mut 名称 = None;
        if 父 != 0 {
            let mut 条目值2 = std::mem::zeroed::<进程项>();
            条目值2.dw_size = std::mem::size_of::<进程项>() as u32;
            if Process32FirstW(快照, &mut 条目值2) != 0 {
                loop {
                    if 条目值2.th32_process_id == 父 {
                        let 长度 = 条目值2
                            .sz_exe_file
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(260);
                        名称 = Some(String::from_utf16_lossy(&条目值2.sz_exe_file[..长度]));
                        break;
                    }
                    if Process32NextW(快照, &mut 条目值2) == 0 {
                        break;
                    }
                }
            }
        }
        CloseHandle(快照);
        名称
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

/// 是否从「资源管理器 / 开始菜单」双击启动（而非已有 cmd / PowerShell 窗口）。
pub fn 从资源管理器双击() -> bool {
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
