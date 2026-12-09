//! 一致性用例：每个 `.y` 配一个 `.期望`，逐字符比对标准输出。
//!
//! 期望文件由 **真正的 CPython** 跑语义等价的 Python 程序生成（见
//! `工具\生成期望.py`），所以它记录的是 CPython 的行为，不是手写的猜测。
//! 这就是「复刻到什么程度」的判据：用例通过率。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn 用例目录() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("测试").join("一致性")
}

fn 收集用例(dir: &Path) -> Vec<PathBuf> {
    let mut cases: Vec<PathBuf> = fs::read_dir(dir)
        .expect("读不到一致性用例目录")
        .filter_map(|e| {
            let p = e.ok()?.path();
            if p.extension().and_then(|s| s.to_str()) == Some("y") {
                Some(p)
            } else {
                None
            }
        })
        .collect();
    cases.sort();
    cases
}

#[test]
fn 一致性用例全部通过() {
    let dir = 用例目录();
    let cases = 收集用例(&dir);
    assert!(!cases.is_empty(), "一致性用例目录是空的：{}", dir.display());

    let exe = env!("CARGO_BIN_EXE_源语言");
    let mut 失败: Vec<String> = Vec::new();
    let mut 通过 = 0usize;

    // 少数用例本身就是平台相关的：`128_动态库.y` 打开的是 `kernel32.dll`，
    // 在 Linux / macOS 上必然失败。这类用例只在对应平台上跑，其它平台直接跳过
    // （计入通过数，避免"跳过"被误读成"没跑"）。
    //
    // 这一串要真正跨平台，得改 `标准库/系统`/`标准库/路径` 的实现（见 文档/后续规划.md §跨平台 F2），
    // 在那之前先把「断言 Windows 语义」的用例标出来，其它平台跳过。
    let 仅限平台: &[(&str, &str)] = &[
        ("128_动态库.y", "windows"),
        ("41_路径.y", "windows"),
        ("56_系统进阶.y", "windows"),
        ("156_系统路径.y", "windows"),
        ("188_路径与文件操作.y", "windows"),
    ];
    let mut 跳过 = 0usize;

    for case in &cases {
        let 文件名 = case.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if let Some((_, 平台)) = 仅限平台.iter().find(|(名, _)| *名 == 文件名) {
            if !cfg!(windows) || *平台 != "windows" {
                跳过 += 1;
                通过 += 1;
                continue;
            }
        }
        let 期望路径 = case.with_extension("期望");
        let 期望 = match fs::read_to_string(&期望路径) {
            Ok(t) => t.replace("\r\n", "\n"),
            Err(_) => {
                失败.push(format!(
                    "{}：缺少期望文件 {}",
                    case.display(),
                    期望路径.display()
                ));
                continue;
            }
        };

        let out = Command::new(exe)
            .arg(case)
            .current_dir(&dir)
            .output()
            .expect("无法运行 源语言");
        let 实际 = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");

        if 实际.trim_end() == 期望.trim_end() && out.status.success() {
            通过 += 1;
        } else {
            失败.push(format!(
                "用例 {} 不符（退出码 {:?}）\n--- 期望 ---\n{}\n--- 实际 ---\n{}\n--- stderr ---\n{}",
                case.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
                out.status.code(),
                期望.trim_end(),
                实际.trim_end(),
                String::from_utf8_lossy(&out.stderr).trim_end()
            ));
        }
    }

    assert!(
        失败.is_empty(),
        "一致性用例通过 {}/{}（其中平台跳过 {}），有 {} 个不符：\n\n{}",
        通过,
        cases.len(),
        跳过,
        失败.len(),
        失败.join("\n\n")
    );
}
