// 源包管理器的配置与缓存（借鉴 pip 的 config / cache）
//
// 配置文件位置：
//   环境变量 `源包配置目录` → 否则 `<用户目录>\.源包\配置.json`
//
// 可配的项：
//   * `索引地址` —— 默认的源包仓库地址（如 `http://192.168.1.5:8080/simple`）；
//   * `缓存目录` —— 下载下来的 `.yb` 放哪；
//   * `信任主机` —— 允许用明文 http 访问的主机（逗号分隔），对应 pip 的 `--trusted-host`。
//
// 优先级：命令行 > 环境变量 > 配置文件。

use std::path::PathBuf;

/// 用户目录（`HOME` 或 `USERPROFILE`）。
fn 用户目录() -> PathBuf {
    for 变量 in ["HOME", "USERPROFILE"] {
        if let Ok(值) = std::env::var(变量) {
            if !值.trim().is_empty() {
                return PathBuf::from(值.trim());
            }
        }
    }
    PathBuf::from(".")
}

/// 配置目录。
pub fn 配置目录() -> PathBuf {
    if let Ok(值) = std::env::var("源包配置目录") {
        if !值.trim().is_empty() {
            return PathBuf::from(值.trim());
        }
    }
    用户目录().join(".源包")
}

/// 配置文件路径。
pub fn 配置路径() -> PathBuf {
    配置目录().join("配置.json")
}

/// 从一段 JSON 文本里取某个字符串字段（最小实现，够配置文件用）。
fn 取字段(文本: &str, 键: &str) -> Option<String> {
    let 位置值 = 文本.find(&format!("\"{}\"", 键))?;
    let 余下 = &文本[位置值 + 键.len() + 2..];
    let 冒号 = 余下.find(':')?;
    let 余下 = 余下[冒号 + 1..].trim_start();
    let 余下 = 余下.strip_prefix('"')?;
    let mut 结果 = String::new();
    let mut 转义 = false;
    for c in 余下.chars() {
        if 转义 {
            结果.push(c);
            转义 = false;
        } else if c == '\\' {
            转义 = true;
        } else if c == '"' {
            return Some(结果);
        } else {
            结果.push(c);
        }
    }
    None
}

/// 读配置：返回若干 `(键, 值)`。
pub fn 读配置() -> Vec<(String, String)> {
    读配置自(&配置路径())
}

/// 从指定文件读配置。
pub fn 读配置自(路径: &std::path::Path) -> Vec<(String, String)> {
    let Ok(原文) = std::fs::read_to_string(路径) else {
        return Vec::new();
    };
    let mut 结果 = Vec::new();
    for 键 in ["索引地址", "缓存目录", "信任主机"] {
        if let Some(值) = 取字段(&原文, 键) {
            if !值.trim().is_empty() {
                结果.push((键.to_string(), 值));
            }
        }
    }
    结果
}

/// 写配置（整体重写）。
pub fn 写配置(项: &[(String, String)]) -> Result<(), String> {
    写配置自(&配置路径(), 项)
}

/// 写到指定文件。
pub fn 写配置自(路径: &std::path::Path, 项: &[(String, String)]) -> Result<(), String> {
    if let Some(目录) = 路径.parent() {
        std::fs::create_dir_all(目录)
            .map_err(|e| format!("建配置目录失败 {}：{}", 目录.display(), e))?;
    }
    let 内容: Vec<String> = 项
        .iter()
        .map(|(键, 值)| format!("\"{}\": \"{}\"", 键, 值.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    let 全文 = format!("{{\n  {}\n}}\n", 内容.join(",\n  "));
    std::fs::write(路径, 全文).map_err(|e| format!("写配置失败：{}", e))
}

/// 取一项配置（只读文件）。
pub fn 取配置项(键: &str) -> Option<String> {
    读配置()
        .into_iter()
        .find(|(k, _)| k == 键)
        .map(|(_, v)| v)
}

/// 设一项配置（保留其它项）。
pub fn 设配置项(键: &str, 值: &str) -> Result<(), String> {
    let mut 项 = 读配置();
    项.retain(|(k, _)| k != 键);
    if !值.trim().is_empty() {
        项.push((键.to_string(), 值.trim().to_string()));
    }
    项.sort();
    写配置(&项)
}

/// 删一项配置。
pub fn 删配置项(键: &str) -> Result<bool, String> {
    let mut 项 = 读配置();
    let 原来 = 项.len();
    项.retain(|(k, _)| k != 键);
    if 项.len() == 原来 {
        return Ok(false);
    }
    写配置(&项)?;
    Ok(true)
}

/// 缓存目录：环境变量 `源包缓存` → 配置 `缓存目录` → `<配置目录>\缓存`。
pub fn 缓存目录() -> PathBuf {
    if let Ok(值) = std::env::var("源包缓存") {
        if !值.trim().is_empty() {
            return PathBuf::from(值.trim());
        }
    }
    if let Some(值) = 取配置项("缓存目录") {
        if !值.trim().is_empty() {
            return PathBuf::from(值.trim());
        }
    }
    配置目录().join("缓存")
}

/// 「准备一个真的能用的缓存目录」。
///
/// 缓存只是省一次下载，**不该让安装失败**：用户目录不可写（沙盒、只读盘、权限很严的机器）
/// 时依次退到 `<安装根>\.源包缓存`、系统临时目录、当前目录，并打一行提示说明换到哪了。
pub fn 准备缓存() -> PathBuf {
    // 同一次运行里可能被问好几遍（安装要先开索引、再下载），提示只打一次
    static 已提示: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let 首选 = 缓存目录();
    if std::fs::create_dir_all(&首选).is_ok() {
        return 首选;
    }
    let mut 候选: Vec<PathBuf> = vec![
        crate::包管理::包根().join(".源包缓存"),
        std::env::temp_dir().join("源包缓存"),
    ];
    候选.dedup();
    for 目录 in 候选 {
        if std::fs::create_dir_all(&目录).is_ok() {
            if !已提示.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!(
                    "提示：缓存目录 {} 建不了，改用 {}（不影响安装，只是换个地方放下载的包）",
                    首选.display(),
                    目录.display()
                );
            }
            return 目录;
        }
    }
    if !已提示.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("提示：找不到可写的缓存目录，下载的包就放在当前目录");
    }
    PathBuf::from(".")
}

/// `源包库 服务` 的默认端口：客户端默认索引地址就指向它，两边对得上才开箱能装。
pub const 默认端口: u16 = 23543;

/// 编译期可覆盖的默认索引地址（环境变量 `源包默认索引` 优先，方便内网/自建仓库）。
pub fn 默认索引地址() -> String {
    if let Ok(值) = std::env::var("源包默认索引") {
        if !值.trim().is_empty() {
            return 值.trim().to_string();
        }
    }
    format!("http://127.0.0.1:{}/simple", 默认端口)
}

/// 索引地址：环境变量 `源包索引` → 配置 `索引地址` → 默认地址（本机 源包库）。
pub fn 索引地址() -> String {
    if let Ok(值) = std::env::var("源包索引") {
        if !值.trim().is_empty() {
            return 值.trim().to_string();
        }
    }
    取配置项("索引地址").unwrap_or_else(默认索引地址)
}

/// 信任的主机（明文 http 需要）：环境变量 `源包信任主机` → 配置 `信任主机`。
pub fn 信任主机() -> Vec<String> {
    let mut 结果 = Vec::new();
    let mut 加 = |文本: &str| {
        for 一项 in 文本.split([',', '，', ';']) {
            let t = 一项.trim();
            if !t.is_empty() && !结果.contains(&t.to_string()) {
                结果.push(t.to_string());
            }
        }
    };
    if let Ok(值) = std::env::var("源包信任主机") {
        加(&值);
    }
    if let Some(值) = 取配置项("信任主机") {
        加(&值);
    }
    结果
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 配置能读写() {
        let 目录 = crate::临时区::根().join(format!("源语言_配置测试_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        let 路径 = 目录.join("配置.json");
        let mut 项 = 读配置自(&路径);
        assert!(项.is_empty(), "还没有配置文件时应当是空的");
        项.push(("索引地址".to_string(), "http://127.0.0.1:1/simple".to_string()));
        写配置自(&路径, &项).unwrap();
        let 读回 = 读配置自(&路径);
        assert_eq!(读回.len(), 1);
        assert_eq!(读回[0].0, "索引地址");
        assert_eq!(读回[0].1, "http://127.0.0.1:1/simple");
        let _ = std::fs::remove_dir_all(&目录);
    }

    #[test]
    fn 字段能取出来() {
        let 文本 = "{ \"索引地址\": \"http://a:1/simple\", \"缓存目录\": \"D:/c\" }";
        assert_eq!(取字段(文本, "索引地址").as_deref(), Some("http://a:1/simple"));
        assert_eq!(取字段(文本, "缓存目录").as_deref(), Some("D:/c"));
        assert!(取字段(文本, "没有").is_none());
    }
}
