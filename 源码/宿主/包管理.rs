// 包管理（包格式 v1 的最小实现：安装 / 列表 / 卸载 / 冻结）
//
// 契约见 `架构/契约/包格式-v1.md`。安装根默认是 `<exe 目录>\包\`，可用环境变量
// `源语言包根` 覆盖（测试与多环境安装用）。清单解析只做最小可用的字段提取：
// 「名称 / 版本 / 入口」，够本轮的安装/列表/卸载；依赖与版本约束留到下一轮。

use std::path::{Path, PathBuf};

/// 安装根：环境变量 `源语言包根` 优先，否则 `<exe 目录>\包`。
pub fn 包根() -> PathBuf {
    if let Ok(值) = std::env::var("源语言包根") {
        if !值.trim().is_empty() {
            return PathBuf::from(值.trim());
        }
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("源语言.exe"));
    let 目录 = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    目录.join("包")
}

/// 从清单文本里取出某个字符串字段（最小 JSON 提取，够用即可）。
fn 清单字段(文本: &str, 键: &str) -> Option<String> {
    let 位置值 = 文本.find(&format!("\"{}\"", 键))?;
    let 余下 = &文本[位置值 + 键.len() + 2..];
    let 冒号 = 余下.find(':')?;
    let 余下 = 余下[冒号 + 1..].trim_start();
    let 余下 = 余下.strip_prefix('"')?;
    let mut 结果 = String::new();
    let mut 转义 = false;
    for c in 余下.chars() {
        if 转义 {
            结果.push(match c {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'u' => ' ',
                其他 => 其他,
            });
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

/// 读一个包的清单：返回 `(名称, 版本, 入口)`。
pub fn 读清单(包目录: &Path) -> Result<(String, String, String), String> {
    let 路径 = 包目录.join("包清单.json");
    let 原文 = std::fs::read_to_string(&路径)
        .map_err(|e| format!("读不到 {}：{}", 路径.display(), e))?;
    let 名称 = 清单字段(&原文, "名称")
        .ok_or_else(|| format!("{} 缺少「名称」字段", 路径.display()))?;
    let 版本 = 清单字段(&原文, "版本").unwrap_or_else(|| "0.0.0".to_string());
    let 入口 = 清单字段(&原文, "入口").unwrap_or_else(|| "__init__.y".to_string());
    Ok((名称, 版本, 入口))
}

/// 递归复制目录（不跟随符号链接；目标不存在时创建）。
fn 递归复制(来源: &Path, 目标: &Path) -> Result<(), String> {
    std::fs::create_dir_all(目标).map_err(|e| format!("建目录失败：{}", e))?;
    let 条目在 = std::fs::read_dir(来源).map_err(|e| format!("读目录失败：{}", e))?;
    for 条目 in 条目在 {
        let 条目 = 条目.map_err(|e| format!("读目录失败：{}", e))?;
        let 名字 = 条目.file_name();
        let 源 = 条目.path();
        let 到 = 目标.join(&名字);
        if 源.is_dir() {
            递归复制(&源, &到)?;
        } else {
            std::fs::copy(&源, &到).map_err(|e| {
                format!("复制 {} 失败：{}", 源.display(), e)
            })?;
        }
    }
    Ok(())
}

/// 安装一个本地包目录到指定安装根。
pub fn 安装到(根: &Path, 来源: &Path) -> Result<String, String> {
    if !来源.is_dir() {
        return Err(format!("安装来源必须是目录：{}", 来源.display()));
    }
    let (名称, 版本, _入口) = 读清单(来源)?;
    let 目标 = 根.join(&名称);
    if 目标.exists() {
        std::fs::remove_dir_all(&目标).map_err(|e| format!("覆盖旧版本失败：{}", e))?;
    }
    std::fs::create_dir_all(根).map_err(|e| format!("建安装根失败：{}", e))?;
    递归复制(来源, &目标)?;
    Ok(format!("已安装 {} {}", 名称, 版本))
}

/// 列出安装根下的全部包：`(名称, 版本)`，按名称排序。
pub fn 列出(根: &Path) -> Vec<(String, String)> {
    let mut 结果 = Vec::new();
    if let Ok(条目在) = std::fs::read_dir(根) {
        for 条目 in 条目在.flatten() {
            if !条目.path().is_dir() {
                continue;
            }
            if let Ok((名称, 版本, _)) = 读清单(&条目.path()) {
                结果.push((名称, 版本));
            }
        }
    }
    结果.sort();
    结果
}

/// 卸载一个包。
pub fn 卸载从(根: &Path, 名称: &str) -> Result<String, String> {
    let 目标 = 根.join(名称);
    if !目标.is_dir() {
        return Err(format!("没有安装包「{}」", 名称));
    }
    std::fs::remove_dir_all(&目标).map_err(|e| format!("删除失败：{}", e))?;
    Ok(format!("已卸载 {}", 名称))
}

/// 锁定：按 `项目锁.json` 复核已安装版本（可重复构建的最小检查）。
///
/// 锁文件格式与 `冻结` 一致：`{"锁版本": 1, "包": {"名": "版本", …}}`。
pub fn 锁定(根: &Path) -> Result<(), String> {
    let 原文 = std::fs::read_to_string("项目锁.json")
        .map_err(|e| format!("读 项目锁.json 失败：{}", e))?;
    let 期望 = 锁内版本表(&原文).ok_or_else(|| "项目锁.json 缺少「包」字段".to_string())?;
    let 已装 = 列出(根);
    let mut 问题 = 0usize;
    for (名称, 要版本) in &期望 {
        match 已装.iter().find(|(名, _)| 名 == 名称) {
            Some((_, 版本)) if 版本 == 要版本 => {}
            Some((_, 版本)) => {
                println!("版本不符：{} 已装 {}，锁为 {}", 名称, 版本, 要版本);
                问题 += 1;
            }
            None => {
                println!("缺少包：{}（应装 {}）", 名称, 要版本);
                问题 += 1;
            }
        }
    }
    if 问题 == 0 {
        Ok(())
    } else {
        Err(format!("锁定不一致：{} 个包", 问题))
    }
}

/// 从锁文件文本里扫出 `名称 -> 版本` 表（只读「包」段内的 `"名": "版本"`）。
fn 锁内版本表(原文: &str) -> Option<Vec<(String, String)>> {
    let 包起 = 原文.find("\"包\"")? + "\"包\"".len();
    let 段起 = 包起 + 原文[包起..].find('{')? + 1;
    let mut 位置 = 段起;
    let mut 表 = Vec::new();
    loop {
        let 甲 = 原文[位置..].find('"')? + 位置;
        let 名止 = 原文[甲 + 1..].find('"')? + 甲 + 1;
        let 名称 = 原文[甲 + 1..名止].to_string();
        let 冒号 = 原文[名止..].find(':')? + 名止;
        let 值起 = 原文[冒号..].find('"')? + 冒号 + 1;
        let 值止 = 原文[值起..].find('"')? + 值起;
        表.push((名称, 原文[值起..值止].to_string()));
        位置 = 值止 + 1;
        // 后面若只有空白和右花括号，就结束。
        let 尾 = &原文[位置..];
        if let Some(花) = 尾.find(['}', ',']) {
            if 尾[..花].trim().is_empty() {
                if 尾.as_bytes()[花] == b'}' {
                    break;
                }
                位置 = 位置 + 花 + 1;
                continue;
            }
        }
        break;
    }
    if 表.is_empty() { None } else { Some(表) }
}

/// 生成/更新 `项目锁.json`（当前全部包的精确版本）。
pub fn 冻结(根: &Path) -> Result<String, String> {
    let 包集 = 列出(根);
    let mut 条目 = Vec::new();
    for (名称, 版本) in &包集 {
        条目.push(format!("\"{}\": \"{}\"", 名称, 版本));
    }
    let 文本 = format!(
        "{{ \"锁版本\": 1, \"包\": {{ {} }} }}\n",
        条目.join(", ")
    );
    std::fs::write("项目锁.json", &文本).map_err(|e| format!("写 项目锁.json 失败：{}", e))?;
    Ok(format!("已写入 项目锁.json（{} 个包）", 包集.len()))
}

/// 命令行入口：`源语言 包 安装|列表|卸载|冻结 …`。返回进程退出码。
pub fn 命令(参数: &[String]) -> Result<(), String> {
    let 根 = 包根();
    let 子命令 = 参数.first().map(|s| s.as_str()).unwrap_or("");
    match 子命令 {
        "安装" | "install" => {
            let 来源 = 参数.get(1).ok_or("用法：源语言 包 安装 <目录>")?;
            let 消息 = 安装到(&根, Path::new(来源))?;
            println!("{}", 消息);
            println!("安装根：{}", 根.display());
            Ok(())
        }
        "列表" | "list" => {
            println!("安装根：{}", 根.display());
            let 包集 = 列出(&根);
            if 包集.is_empty() {
                println!("（还没有安装任何包）");
            }
            for (名称, 版本) in 包集 {
                println!("{} {}", 名称, 版本);
            }
            Ok(())
        }
        "卸载" | "uninstall" | "删除" => {
            let 名称 = 参数.get(1).ok_or("用法：源语言 包 卸载 <名称>")?;
            println!("{}", 卸载从(&根, 名称)?);
            Ok(())
        }
        "冻结" | "freeze" => {
            println!("{}", 冻结(&根)?);
            Ok(())
        }
        "锁定" | "lock" => {
            锁定(&根)?;
            println!("锁定：项目锁.json 与已安装版本一致");
            Ok(())
        }
        _ => Err("用法：源语言 包 安装|列表|卸载|冻结|锁定 …".to_string()),
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 临时根(标记: &str) -> PathBuf {
        let 目录 = std::env::temp_dir().join(format!(
            "源语言_包测试_{}_{}",
            std::process::id(),
            标记
        ));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        目录
    }

    fn 造包(目录: &Path, 名称: &str, 版本: &str) {
        std::fs::create_dir_all(目录).unwrap();
        std::fs::write(
            目录.join("包清单.json"),
            format!(
                "{{ \"名称\": \"{}\", \"版本\": \"{}\", \"入口\": \"__init__.y\" }}\n",
                名称, 版本
            ),
        )
        .unwrap();
        std::fs::write(目录.join("__init__.y"), "值 = 1\n").unwrap();
    }

    #[test]
    fn 安装列表卸载往返() {
        let 根 = 临时根("往返");
        let 来源 = 根.join("来源").join("问候");
        造包(&来源, "问候", "1.2.0");
        let 消息 = 安装到(&根, &来源).unwrap();
        assert!(消息.contains("问候"));
        assert_eq!(列出(&根), vec![("问候".to_string(), "1.2.0".to_string())]);
        assert!(根.join("问候").join("__init__.y").is_file());
        assert!(卸载从(&根, "问候").unwrap().contains("问候"));
        assert!(列出(&根).is_empty());
        let _ = std::fs::remove_dir_all(&根);
    }

    #[test]
    fn 锁定检查版本一致与不一致() {
        let 根 = 临时根("锁定");
        let 来源 = 根.join("来源").join("问候");
        造包(&来源, "问候", "1.0.0");
        let 安装根 = 根.join("包根");
        安装到(&安装根, &来源).unwrap();
        let 旧目录 = std::env::current_dir().unwrap();
        std::env::set_current_dir(&根).unwrap();
        std::fs::write("项目锁.json", 格式锁(&[("问候", "1.0.0")])).unwrap();
        let 一致 = 锁定(&安装根);
        std::fs::write("项目锁.json", 格式锁(&[("问候", "9.9.9")])).unwrap();
        let 不一致 = 锁定(&安装根);
        std::fs::write("项目锁.json", 格式锁(&[("别的包", "1.0.0")])).unwrap();
        let 缺包 = 锁定(&安装根);
        std::env::set_current_dir(旧目录).unwrap();
        let _ = std::fs::remove_dir_all(&根);
        assert!(一致.is_ok(), "一致应通过：{:?}", 一致);
        assert!(不一致.is_err());
        assert!(缺包.is_err());
    }

    fn 格式锁(项: &[(&str, &str)]) -> String {
        let 包: Vec<String> = 项
            .iter()
            .map(|(名, 版本)| format!("\"{}\": \"{}\"", 名, 版本))
            .collect();
        format!("{{ \"锁版本\": 1, \"包\": {{ {} }} }}", 包.join(", "))
    }

    #[test]
    fn 清单缺名称报错() {
        let 根 = 临时根("坏包");
        let 来源 = 根.join("坏包");
        std::fs::create_dir_all(&来源).unwrap();
        std::fs::write(来源.join("包清单.json"), "{ \"版本\": \"1.0.0\" }\n").unwrap();
        assert!(安装到(&根, &来源).is_err());
        let _ = std::fs::remove_dir_all(&根);
    }
}
