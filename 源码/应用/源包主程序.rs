//! `源包`：源语言的源包管理器，**独立程序**。
//!
//! 它和 `源语言 包 …` 共用同一份实现（`yuanyu::包管理::命令`），行为一致；
//! 单独出一个可执行文件，是为了让「装包 / 打包 / 发布」不再依附解释器主程序：
//!
//! - 打包流水线里只带 `源包` 就能出 `.yb`；
//! - 用户可以把 `源包` 放进 PATH，像 `pip` 一样用；
//! - 主程序那条 `源语言 包 …` 保留为兼容入口。
//!
//! 用法：
//! ```text
//! 源包 安装 <目录|.yb> [版本约束]
//! 源包 列表
//! 源包 卸载 <名称>
//! 源包 打包 <目录> [输出.yb]
//! 源包 发布 <目录> [输出目录]
//! 源包 冻结
//! 源包 锁定
//! ```

use std::process::ExitCode;

const 用法: &str = "\
源包 —— 源语言的源包管理器

用法：
  源包 安装 <目录|.yb> [版本约束]   安装源包（目录，或单文件包 .yb / 旧后缀 .ypk）
  源包 列表                       列出已安装的源包
  源包 卸载 <名称>                 卸载
  源包 打包 <目录> [输出.yb]        把目录打成单文件包（默认 <名称>-<版本>.yb）
  源包 发布 <目录> [输出目录]       打包并写 发布.json（含 sha256）
  源包 冻结                       按已安装版本写 项目锁.json
  源包 锁定                       用 项目锁.json 复核已安装版本
  源包 --版本                     打印版本
  源包 --帮助                     打印这段帮助

安装根：环境变量 源包根（旧名 源语言包根）优先，否则 <exe 目录>\\源包\\
权限：安装根下的 允许.txt 是允许清单（一行一个权限名，# 开头为注释）
";

fn 主() -> ExitCode {
    let 实参: Vec<String> = std::env::args().skip(1).collect();

    if 实参.is_empty()
        || 实参
            .first()
            .map(|a| a == "--帮助" || a == "--help" || a == "-h" || a == "帮助")
            .unwrap_or(false)
    {
        print!("{}", 用法);
        return ExitCode::SUCCESS;
    }

    if 实参
        .first()
        .map(|a| a == "--版本" || a == "--version" || a == "-V" || a == "版本")
        .unwrap_or(false)
    {
        println!("源包 {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    match yuanyu::包管理::命令(&实参) {
        Ok(()) => ExitCode::SUCCESS,
        Err(消息) => {
            eprintln!("错误：{}", 消息);
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    主()
}
