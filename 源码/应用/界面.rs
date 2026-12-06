//! 终端界面：颜色、横幅与提示符。
//!
//! 设计目标：零依赖、可降级——重定向到文件/管道、或设置了 `NO_COLOR` 时
//! 自动退回纯文本，不向被管道消费的输出里塞转义序列。

use std::io::{self, IsTerminal};

/// 版本号（与 `Cargo.toml` 同源）。
pub const 版本: &str = env!("CARGO_PKG_VERSION");

fn 禁用颜色() -> bool {
    std::env::var_os("NO_COLOR").is_some()
}

/// 当前输出是否值得上色（终端 + 未禁用；`源语言颜色=1/0` 可强制开关，便于脚本与测试）。
pub fn 颜色可用() -> bool {
    match std::env::var("源语言颜色").ok().as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => !禁用颜色() && io::stdout().is_terminal(),
    }
}

/// 打开 Windows 控制台的 ANSI 转义支持；其它平台无需处理。
pub fn 初始化() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(编号: u32) -> isize;
            fn GetConsoleMode(句柄: isize, 模式: *mut u32) -> i32;
            fn SetConsoleMode(句柄: isize, 模式: u32) -> i32;
        }
        const 标准输出: u32 = -11i32 as u32;
        const 打开虚拟终端: u32 = 0x0004;
        unsafe {
            let 句柄 = GetStdHandle(标准输出);
            let mut 模式 = 0u32;
            if GetConsoleMode(句柄, &mut 模式) != 0 {
                SetConsoleMode(句柄, 模式 | 打开虚拟终端);
            }
        }
    }
}

/// 用 ANSI 样式包一段文本（颜色不可用时原样返回）。
pub fn 样式(代码: &str, 文本: &str) -> String {
    if 颜色可用() {
        format!("\x1b[{}m{}\x1b[0m", 代码, 文本)
    } else {
        文本.to_string()
    }
}

pub fn 标题(文本: &str) -> String {
    样式("1;36", 文本)
}

pub fn 强调(文本: &str) -> String {
    样式("1", 文本)
}

pub fn 提示(文本: &str) -> String {
    样式("36", 文本)
}

pub fn 弱化(文本: &str) -> String {
    样式("90", 文本)
}

pub fn 成功(文本: &str) -> String {
    样式("32", 文本)
}

pub fn 结果(文本: &str) -> String {
    样式("1;33", 文本)
}

pub fn 错误(文本: &str) -> String {
    样式("1;31", 文本)
}

/// 交互式解释器的欢迎横幅。
pub fn 打印横幅() {
    println!();
    println!(
        "  {}  {}",
        标题("源语言"),
        弱化(&format!("v{} · 仿 CPython 架构 · 中文优先", 版本))
    );
    println!("  {}", 弱化("──────────────────────────────────────────"));
    println!(
        "  {}  {}",
        提示("退出()"),
        弱化("结束这次会话；多行语句留空行后执行")
    );
    println!(
        "  {}  {}",
        提示("帮助"),
        弱化("用 源语言 --帮助 查看命令行参数")
    );
    println!();
}

/// 主提示符（`>>>`）与续行提示符（`...`）。
pub fn 提示符(续行: bool) -> String {
    if 续行 {
        弱化("... ")
    } else {
        提示(">>> ")
    }
}

/// 交互式解释器里的结果行。
pub fn 打印结果(文本: &str) {
    println!("{}", 结果(文本));
}
