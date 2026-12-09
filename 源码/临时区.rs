//! 临时目录的统一入口。
//!
//! 为什么要收口：系统 Temp（`std::env::temp_dir()`）在本机与 CI 上并不总是可写——
//! 受限终端、容器、某些沙箱会**拒绝创建子目录**（`os error 5：拒绝访问`），
//! 于是「装个包」「跑个单测」这种与权限无关的事会莫名其妙失败。
//!
//! 规矩：
//! 1. 环境变量 `源语言临时根` 优先（测试与打包脚本可以指到别处）；
//! 2. 否则用**工作区内的** `构建/临时`（工作区根从 `CARGO_MANIFEST_DIR` 拿到的
//!    绝对路径，或可执行文件所在目录往上找），并做一次真实写入探测；
//! 3. 都不可用才退回系统 Temp。
//!
//! 返回的路径**一定是绝对的**：`包管理` 的某些单测会 `set_current_dir` 切目录，
//! 相对路径会在切目录之后失效（此前就因此并行跑测试时随机失败）。
//!
//! 这样 CI 与开发机的行为一致，也不会把中间产物散到用户目录。

use std::path::{Path, PathBuf};

/// 取一个可写的临时根目录（会尝试创建；不可写时退回系统 Temp）。
pub fn 根() -> PathBuf {
    if let Ok(自定义) = std::env::var("源语言临时根") {
        if !自定义.trim().is_empty() {
            let 目录 = 绝对(Path::new(自定义.trim()));
            let _ = std::fs::create_dir_all(&目录);
            if 可写(&目录) {
                return 目录;
            }
        }
    }

    for 基 in 候选基目录() {
        let 缺省 = 基.join("构建").join("临时");
        if std::fs::create_dir_all(&缺省).is_ok() && 可写(&缺省) {
            return 缺省;
        }
    }

    std::env::temp_dir()
}

/// 候选基目录：编译期的工作区根（测试与 `cargo run` 都对）、可执行文件目录。
fn 候选基目录() -> Vec<PathBuf> {
    let mut 候选: Vec<PathBuf> = Vec::new();
    候选.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if let Ok(可执行) = std::env::current_exe() {
        if let Some(目录) = 可执行.parent() {
            候选.push(目录.to_path_buf());
        }
    }
    候选.push(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    候选
}

/// 相对路径按当前目录补成绝对路径（绝对路径原样返回）。
fn 绝对(路径: &Path) -> PathBuf {
    if 路径.is_absolute() {
        return 路径.to_path_buf();
    }
    std::env::current_dir()
        .map(|当前| 当前.join(路径))
        .unwrap_or_else(|_| 路径.to_path_buf())
}

/// 在目录里真的写一个文件再删掉——只建目录不够，有些环境能建目录但不能写文件。
fn 可写(目录: &std::path::Path) -> bool {
    let 探针 = 目录.join(".源语言_可写探测");
    match std::fs::write(&探针, b"1") {
        Ok(()) => {
            let _ = std::fs::remove_file(&探针);
            true
        }
        Err(_) => false,
    }
}

/// 取一个「本次运行独占」的子目录（父目录由 [`根`] 给出）。
pub fn 独占(标记: &str) -> PathBuf {
    let 目录 = 根().join(format!("{}_{}", 标记, std::process::id()));
    let _ = std::fs::remove_dir_all(&目录);
    let _ = std::fs::create_dir_all(&目录);
    目录
}
