// 包管理（包格式 v1 的最小实现：安装 / 列表 / 卸载 / 冻结）
//
// 契约见 `架构/契约/源包格式-v1.md`。安装根默认是 `<exe 目录>\源包\`，可用环境变量
// `源包根` 覆盖（旧名 `源语言包根` 仍然认；测试与多环境安装用）。单文件包后缀是 `.yb`，
// 旧的 `.ypk` 仍可安装。清单解析只做最小可用的字段提取：
// 「名称 / 版本 / 入口」，够本轮的安装/列表/卸载；依赖与版本约束留到下一轮。

use std::path::{Path, PathBuf};

#[path = "包管理_依赖.rs"]
mod 依赖;

#[path = "包管理_网络.rs"]
mod 网络;

#[path = "包管理_配置.rs"]
mod 配置;

#[path = "包管理_命令.rs"]
mod 子命令;

/// 安装根：环境变量 `源包根`（旧名 `源语言包根`）优先，否则 `<exe 目录>\源包`。
pub fn 包根() -> PathBuf {
    for 变量 in ["源包根", "源语言包根"] {
        if let Ok(值) = std::env::var(变量) {
            if !值.trim().is_empty() {
                return PathBuf::from(值.trim());
            }
        }
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("源语言.exe"));
    let 目录 = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    目录.join("源包")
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

/// 从清单文本里取出一个字符串数组字段（如 `"权限": ["文件读", "网络"]`）。
fn 清单数组(文本: &str, 键: &str) -> Vec<String> {
    let 位置值 = match 文本.find(&format!("\"{}\"", 键)) {
        Some(p) => p,
        None => return Vec::new(),
    };
    let 余下 = &文本[位置值..];
    let 起 = match 余下.find('[') {
        Some(p) => p,
        None => return Vec::new(),
    };
    let 止 = match 余下[起..].find(']') {
        Some(p) => 起 + p,
        None => return Vec::new(),
    };
    let 内容 = &余下[起 + 1..止];
    let mut 结果 = Vec::new();
    let mut 当前 = String::new();
    let mut 在串 = false;
    for c in 内容.chars() {
        match c {
            '"' => {
                if 在串 {
                    结果.push(当前.trim().to_string());
                    当前.clear();
                }
                在串 = !在串;
            }
            _ if 在串 => 当前.push(c),
            _ => {}
        }
    }
    结果.retain(|x| !x.is_empty());
    结果
}

/// 源包清单的文件名。
pub const 清单文件名: &str = "源包清单.json";
/// 旧清单文件名：老源包不改也能装。
pub const 旧清单文件名: &str = "包清单.json";

/// 找源包目录下的清单：新名优先，其次旧名。
fn 清单路径(源包目录: &Path) -> Option<PathBuf> {
    for 名 in [清单文件名, 旧清单文件名] {
        let 路径 = 源包目录.join(名);
        if 路径.is_file() {
            return Some(路径);
        }
    }
    None
}

/// 读一个源包的完整清单：`(名称, 版本, 入口, 权限)`。
pub fn 读清单完整(源包目录: &Path) -> Result<(String, String, String, Vec<String>), String> {
    let 路径 = 清单路径(源包目录).ok_or_else(|| {
        format!(
            "{} 里没有 {}（旧名 {} 也认）",
            源包目录.display(),
            清单文件名,
            旧清单文件名
        )
    })?;
    let 原文 = std::fs::read_to_string(&路径)
        .map_err(|e| format!("读不到 {}：{}", 路径.display(), e))?;
    let 名称 = 清单字段(&原文, "名称")
        .ok_or_else(|| format!("{} 缺少「名称」字段", 路径.display()))?;
    let 版本 = 清单字段(&原文, "版本").unwrap_or_else(|| "0.0.0".to_string());
    let 入口 = 清单字段(&原文, "入口").unwrap_or_else(|| "__init__.y".to_string());
    let 权限 = 清单数组(&原文, "权限");
    Ok((名称, 版本, 入口, 权限))
}

/// 安装根下的允许清单：`<根>/允许.txt`，每行一个权限名，`#` 开头为注释。
pub fn 允许清单(根: &Path) -> Vec<String> {
    let 路径 = 根.join("允许.txt");
    let 原文 = match std::fs::read_to_string(&路径) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let mut 结果 = Vec::new();
    for 行 in 原文.lines() {
        let 名 = 行.trim();
        if 名.is_empty() || 名.starts_with('#') {
            continue;
        }
        结果.push(名.to_string());
    }
    结果
}

/// 校验包声明的权限都在允许清单里；返回第一个缺失的权限名。
fn 缺失权限(根: &Path, 权限: &[String]) -> Option<String> {
    if 权限.is_empty() {
        return None;
    }
    let 允许 = 允许清单(根);
    权限.iter().find(|p| !允许.contains(p)).cloned()
}

/// 读一个源包的清单：返回 `(名称, 版本, 入口)`。
pub fn 读清单(源包目录: &Path) -> Result<(String, String, String), String> {
    let 路径 = 清单路径(源包目录).ok_or_else(|| {
        format!(
            "{} 里没有 {}（旧名 {} 也认）",
            源包目录.display(),
            清单文件名,
            旧清单文件名
        )
    })?;
    let 原文 = std::fs::read_to_string(&路径)
        .map_err(|e| format!("读不到 {}：{}", 路径.display(), e))?;
    let 名称 = 清单字段(&原文, "名称")
        .ok_or_else(|| format!("{} 缺少「名称」字段", 路径.display()))?;
    let 版本 = 清单字段(&原文, "版本").unwrap_or_else(|| "0.0.0".to_string());
    let 入口 = 清单字段(&原文, "入口").unwrap_or_else(|| "__init__.y".to_string());
    Ok((名称, 版本, 入口))
}

/// 读一个源包目录声明的依赖：`(名称, 版本约束)` 列表（约束为空表示不限版本）。
pub fn 读依赖(源包目录: &Path) -> Vec<(String, String)> {
    match 清单路径(源包目录).and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(原文) => 依赖::清单依赖(&原文),
        None => Vec::new(),
    }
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
    let (_, _, _, 权限) = 读清单完整(&目标)?;
    if let Some(缺) = 缺失权限(根, &权限) {
        let _ = std::fs::remove_dir_all(&目标);
        return Err(format!(
            "源包 {} 需要权限“{}”，未在允许清单中（{}/允许.txt）",
            名称,
            缺,
            根.display()
        ));
    }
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
        return Err(format!("没有安装源包「{}」", 名称));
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

// ---------------- .yb（ZIP 存储格式，无压缩） ----------------
//
// 设计取舍：`.yb` 用 ZIP 的「存储（stored）」方式，不引入压缩库；体积换简单。
// （旧后缀 `.ypk` 仍可安装；打包只产出 `.yb`。）
// 后续要压缩时只改 `打包` 里的 方法 字段与数据段，读取端已按通用 ZIP 解析。

/// 一个待打包的文件：`(ZIP 内的相对路径, 内容)`。
fn 收集文件(目录: &Path, 前缀: &str, 出: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let 读 = std::fs::read_dir(目录).map_err(|e| format!("读目录失败 {}：{}", 目录.display(), e))?;
    let mut 条目: Vec<_> = 读.flatten().map(|e| e.path()).collect();
    条目.sort();
    for 路径 in 条目 {
        let 名 = 路径
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if 名.is_empty() {
            continue;
        }
        let 相对 = if 前缀.is_empty() {
            名
        } else {
            format!("{}/{}", 前缀, 名)
        };
        if 路径.is_dir() {
            收集文件(&路径, &相对, 出)?;
        } else {
            let 数据 =
                std::fs::read(&路径).map_err(|e| format!("读文件失败 {}：{}", 路径.display(), e))?;
            出.push((相对, 数据));
        }
    }
    Ok(())
}

/// 小端写入辅助。
fn 写短(出: &mut Vec<u8>, 值: u16) {
    出.extend_from_slice(&值.to_le_bytes());
}
fn 写长(出: &mut Vec<u8>, 值: u32) {
    出.extend_from_slice(&值.to_le_bytes());
}

/// 把一个源包目录打成 `<名称>-<版本>.yb`（ZIP 存储格式，UTF-8 文件名）。
pub fn 打包(目录: &Path, 输出: &Path) -> Result<String, String> {
    if !目录.is_dir() {
        return Err(format!("打包来源必须是目录：{}", 目录.display()));
    }
    let (名称, 版本, _入口) = 读清单(目录)?;
    let mut 文件 = Vec::new();
    收集文件(目录, "", &mut 文件)?;
    if 文件.is_empty() {
        return Err(format!("目录里没有文件：{}", 目录.display()));
    }
    let mut 局部 = Vec::new();
    let mut 中央 = Vec::new();
    for (名, 数据) in &文件 {
        let 名b = 名.as_bytes();
        let 校验 = crate::压缩编解码::crc32(数据);
        let 长度 = 数据.len() as u32;
        let 起点 = 局部.len() as u32;
        // 局部文件头
        写长(&mut 局部, 0x0403_4b50);
        写短(&mut 局部, 20); // 解压所需版本
        写短(&mut 局部, 0x0800); // UTF-8 名字
        写短(&mut 局部, 0); // 存储
        写短(&mut 局部, 0); // 修改时间
        写短(&mut 局部, 0); // 修改日期
        写长(&mut 局部, 校验);
        写长(&mut 局部, 长度);
        写长(&mut 局部, 长度);
        写短(&mut 局部, 名b.len() as u16);
        写短(&mut 局部, 0); // 扩展段
        局部.extend_from_slice(名b);
        局部.extend_from_slice(数据);
        // 中央目录项
        写长(&mut 中央, 0x0201_4b50);
        写短(&mut 中央, 20); // 创建版本
        写短(&mut 中央, 20); // 解压版本
        写短(&mut 中央, 0x0800);
        写短(&mut 中央, 0);
        写短(&mut 中央, 0);
        写短(&mut 中央, 0);
        写长(&mut 中央, 校验);
        写长(&mut 中央, 长度);
        写长(&mut 中央, 长度);
        写短(&mut 中央, 名b.len() as u16);
        写短(&mut 中央, 0); // 扩展
        写短(&mut 中央, 0); // 注释
        写短(&mut 中央, 0); // 起始磁盘
        写短(&mut 中央, 0); // 内部属性
        写长(&mut 中央, 0); // 外部属性
        写长(&mut 中央, 起点);
        中央.extend_from_slice(名b);
    }
    let 中央偏移 = 局部.len() as u32;
    let mut 全部 = 局部;
    全部.extend_from_slice(&中央);
    写长(&mut 全部, 0x0605_4b50);
    写短(&mut 全部, 0); // 本磁盘
    写短(&mut 全部, 0); // 中央起始磁盘
    写短(&mut 全部, 文件.len() as u16);
    写短(&mut 全部, 文件.len() as u16);
    写长(&mut 全部, 中央.len() as u32);
    写长(&mut 全部, 中央偏移);
    写短(&mut 全部, 0); // 注释长度
    std::fs::write(输出, &全部).map_err(|e| format!("写压缩包失败 {}：{}", 输出.display(), e))?;
    Ok(format!(
        "已打包 {} {} → {}（{} 个文件，{} 字节）",
        名称,
        版本,
        输出.display(),
        文件.len(),
        全部.len()
    ))
}

/// 从字节里读小端无符号数。
fn 取数(数据: &[u8], 位置: usize, 宽: usize) -> Option<u64> {
    let 段 = 数据.get(位置..位置 + 宽)?;
    let mut 值 = 0u64;
    for (i, b) in 段.iter().enumerate() {
        值 |= (*b as u64) << (8 * i);
    }
    Some(值)
}

/// 解出 `.yb` 里的全部文件：`(相对路径, 内容)`。
fn 解开压缩包(数据: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    // 找中央目录结尾（EOCD，最后 65557 字节内）。
    let 下限 = 数据.len().saturating_sub(65557);
    let mut 结尾 = None;
    for i in (下限..数据.len().saturating_sub(3)).rev() {
        if &数据[i..i + 4] == b"PK\x05\x06" {
            结尾 = Some(i);
            break;
        }
    }
    let 结尾 = 结尾.ok_or("不是有效的 .yb（找不到 ZIP 结尾记录）")?;
    let 项数 = 取数(数据, 结尾 + 10, 2).ok_or("压缩包结尾损坏")? as usize;
    let 中央偏移 = 取数(数据, 结尾 + 16, 4).ok_or("压缩包结尾损坏")? as usize;
    let mut 位置 = 中央偏移;
    let mut 结果 = Vec::new();
    for _ in 0..项数 {
        if 取数(数据, 位置, 4) != Some(0x0201_4b50) {
            return Err("压缩包中央目录损坏".to_string());
        }
        let 方法 = 取数(数据, 位置 + 10, 2).ok_or("中央目录损坏")?;
        let 压缩长度 = 取数(数据, 位置 + 20, 4).ok_or("中央目录损坏")? as usize;
        let 名字长 = 取数(数据, 位置 + 28, 2).ok_or("中央目录损坏")? as usize;
        let 扩展长 = 取数(数据, 位置 + 30, 2).ok_or("中央目录损坏")? as usize;
        let 注释长 = 取数(数据, 位置 + 32, 2).ok_or("中央目录损坏")? as usize;
        let 局部偏移 = 取数(数据, 位置 + 42, 4).ok_or("中央目录损坏")? as usize;
        let 名字 =
            std::str::from_utf8(数据.get(位置 + 46..位置 + 46 + 名字长).ok_or("中央目录损坏")?)
                .map_err(|_| "压缩包里的文件名不是 UTF-8".to_string())?
                .to_string();
        if 方法 != 0 {
            return Err(format!(
                "压缩包条目 {} 用了压缩方法 {}，当前只支持存储格式",
                名字, 方法
            ));
        }
        // 局部头：30 字节 + 名字 + 扩展，之后是数据。
        if 取数(数据, 局部偏移, 4) != Some(0x0403_4b50) {
            return Err("压缩包局部头损坏".to_string());
        }
        let 局部名字长 = 取数(数据, 局部偏移 + 26, 2).ok_or("局部头损坏")? as usize;
        let 局部扩展长 = 取数(数据, 局部偏移 + 28, 2).ok_or("局部头损坏")? as usize;
        let 数据起点 = 局部偏移 + 30 + 局部名字长 + 局部扩展长;
        let 内容 = 数据
            .get(数据起点..数据起点 + 压缩长度)
            .ok_or("压缩包数据段损坏")?
            .to_vec();
        结果.push((名字, 内容));
        位置 += 46 + 名字长 + 扩展长 + 注释长;
    }
    Ok(结果)
}

/// 安装 `.yb`（或旧的 `.ypk`）：先解到临时目录，再走目录安装（复用覆盖/清单校验逻辑）。
/// 解析 `1.2` / `1.2.3` 为三元组（缺位按 0）；带 `-预发布` 后缀也能解析。
fn 解析版本(文本: &str) -> Option<(u64, u64, u64)> {
    let 主体 = 文本.trim().split('-').next().unwrap_or("").trim();
    let 段: Vec<&str> = 主体.split('.').collect();
    if 段.is_empty() || 段.len() > 3 {
        return None;
    }
    let mut 位 = [0u64; 3];
    for (i, s) in 段.iter().enumerate() {
        位[i] = s.parse::<u64>().ok()?;
    }
    Some((位[0], 位[1], 位[2]))
}

/// 同上，但额外给出「写了几位」——`1.2` 是 2 位、`1.2.3` 是 3 位。
/// 比较时只比写出来的那几位（`<=1.2` 应当接受 `1.2.9`）。
fn 解析版本带位(文本: &str) -> Option<(usize, [u64; 3])> {
    let 主体 = 文本.trim().split('-').next().unwrap_or("").trim();
    let 段: Vec<&str> = 主体.split('.').collect();
    if 段.is_empty() || 段.len() > 3 {
        return None;
    }
    let mut 位 = [0u64; 3];
    for (i, s) in 段.iter().enumerate() {
        位[i] = s.parse::<u64>().ok()?;
    }
    Some((段.len(), 位))
}

/// 带通配的版本（`1.x` / `1.2.x`）：返回「已给定的位数」与各位。
fn 解析通配(文本: &str) -> Option<(usize, [u64; 3])> {
    let 主体 = 文本.trim().split('-').next().unwrap_or("").trim();
    let 段: Vec<&str> = 主体.split('.').collect();
    if 段.is_empty() || 段.len() > 3 {
        return None;
    }
    let mut 位 = [0u64; 3];
    let mut 给定 = 0usize;
    for (i, s) in 段.iter().enumerate() {
        let t = s.trim();
        if t == "*" || t.eq_ignore_ascii_case("x") {
            break;
        }
        位[i] = t.parse::<u64>().ok()?;
        给定 = i + 1;
    }
    Some((给定, 位))
}

/// 版本是否满足约束。支持：`^1.2`、`~1.2`、`>=1.2`、`<=1.2`、`=1.2.3`、`1.2`（同主次版本）、
/// `1.x` / `1.2.x`（通配）、`*`（任意版本）。
///
/// 比较只看约束里写出来的位数：`1.2` 指 `1.2.x`，`<=1.2` 接受 `1.2.9`。
pub fn 满足约束(版本: &str, 约束: &str) -> bool {
    let 约束 = 约束.trim();
    if 约束.is_empty() || 约束 == "*" {
        return true;
    }
    let Some(当前) = 解析版本(版本) else {
        return false;
    };
    let 当前位 = [当前.0, 当前.1, 当前.2];
    let (运算符, 主体) = if let Some(rest) = 约束.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = 约束.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = 约束.strip_prefix('^') {
        ("^", rest)
    } else if let Some(rest) = 约束.strip_prefix('~') {
        ("~", rest)
    } else if let Some(rest) = 约束.strip_prefix('=') {
        ("=", rest)
    } else {
        ("=", 约束)
    };
    // 通配写法（`1.x`）：按已给定的位数逐位比较。
    let 有通配 = 主体
        .split('.')
        .any(|s| s.trim() == "*" || s.trim().eq_ignore_ascii_case("x"));
    if 有通配 {
        let Some((给定, 位)) = 解析通配(主体) else {
            return false;
        };
        if 给定 == 0 {
            return true;
        }
        if 运算符 != "=" {
            // 通配与范围运算符（>=、<=、^、~）不混用。
            return false;
        }
        return (0..给定).all(|i| 当前位[i] == 位[i]);
    }
    let Some((给定, 目标位)) = 解析版本带位(主体) else {
        return false;
    };
    match 运算符 {
        ">=" => (0..给定).all(|i| 当前位[i] >= 目标位[i]),
        "<=" => (0..给定).all(|i| 当前位[i] <= 目标位[i]),
        "^" => {
            当前位[0] == 目标位[0] && (0..给定).all(|i| 当前位[i] >= 目标位[i])
        }
        "~" => {
            当前位[0] == 目标位[0]
                && (给定 < 2 || 当前位[1] == 目标位[1])
                && (0..给定).all(|i| 当前位[i] >= 目标位[i])
        }
        _ => (0..给定).all(|i| 当前位[i] == 目标位[i]),
    }
}

pub fn 安装压缩包(根: &Path, 包文件: &Path) -> Result<String, String> {
    let 数据 = std::fs::read(包文件).map_err(|e| format!("读压缩包失败：{}", e))?;
    let 文件 = 解开压缩包(&数据)?;
    let 临时 = crate::临时区::根().join(format!(
        "源语言_解开_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&临时);
    std::fs::create_dir_all(&临时).map_err(|e| format!("建临时目录失败：{}", e))?;
    for (相对, 内容) in &文件 {
        let 目标 = 临时.join(相对);
        if let Some(父) = 目标.parent() {
            std::fs::create_dir_all(父).map_err(|e| format!("建目录失败：{}", e))?;
        }
        std::fs::write(&目标, 内容).map_err(|e| format!("写文件失败 {}：{}", 相对, e))?;
    }
    let 结果 = 安装到(根, &临时);
    let _ = std::fs::remove_dir_all(&临时);
    结果
}

/// 命令行入口：`源包 打包|发布|安装|列表|卸载|冻结|锁定|索引|搜索|依赖 …`（`源语言 包 …` 也走这里）。
pub fn 命令(参数: &[String]) -> Result<(), String> {
    let 根 = 包根();
    let 子命令 = 参数.first().map(|s| s.as_str()).unwrap_or("");
    match 子命令 {
        "打包" | "pack" => {
            let 目录 = 参数.get(1).ok_or("用法：源包 打包 <目录> [输出.yb]")?;
            let (名称, 版本, _) = 读清单(Path::new(目录))?;
            let 输出 = match 参数.get(2) {
                Some(p) => PathBuf::from(p),
                None => PathBuf::from(format!("{}-{}.yb", 名称, 版本)),
            };
            println!("{}", 打包(Path::new(目录), &输出)?);
            Ok(())
        }
        "安装" | "install" => {
            let 选项 = 子命令::解析选项(&参数[1..])?;
            // 「升级」等价 pip install -U，直接走升级流程
            if 选项.升级 {
                return 子命令::升级(&参数[1..]);
            }
            let 名称 = 选项
                .位置
                .first()
                .ok_or("用法：源包 安装 <目录|.yb|包名|地址> [版本约束] [索引地址 <地址>]")?;
            let 约束 = 子命令::取约束(&选项);
            let 仓库 = 依赖::仓库根();
            let 基址 = 子命令::取索引地址(&选项);
            // 来源：地址 → 本地路径 → 本地仓库 → 线上索引（其余都找不到才开网络，
            // 这样没起 源包库 时，装本地目录/本地仓库里的包照样能成）
            let 实际 = if 名称.starts_with("http://") || 名称.starts_with("https://") {
                子命令::下载直链(名称)?
            } else {
                let 路径 = PathBuf::from(名称);
                if 路径.exists() {
                    路径
                } else if let Some(找到) = 依赖::找依赖来源(&仓库, 名称) {
                    找到
                } else {
                    子命令::提醒明文(&基址);
                    let 远 = 依赖::远程仓库::打开(&基址, 配置::准备缓存()).map_err(|e| {
                        format!(
                            "找不到来源：{}（既不是路径，也不在本地仓库 {} 里；\
                             线上索引 {} 也没连上：{}）",
                            名称,
                            仓库.display(),
                            基址,
                            e
                        )
                    })?;
                    远.下载(名称, &约束)?.0
                }
            };
            // 依赖也按「本地仓库 → 线上索引」找：本地有就不必连线上（懒连接）。
            let 来源 = 依赖::仓库源::在线(&基址, 配置::准备缓存(), Some(仓库.clone()));
            let 消息 = if 选项.不装依赖 {
                if 实际
                    .extension()
                    .map(|e| e == "yb" || e == "ypk")
                    .unwrap_or(false)
                {
                    安装压缩包(&根, &实际)?
                } else {
                    安装到(&根, &实际)?
                }
            } else {
                依赖::安装带依赖(&根, &实际, &来源, &mut Vec::new())?
            };
            if !约束.trim().is_empty() {
                // 消息形如「已安装 问候 2.0.0」；不满足约束就回滚。
                let 段: Vec<&str> = 消息.split_whitespace().collect();
                let 装上名 = 段.get(1).copied().unwrap_or("");
                let 装上版本 = 段.get(2).copied().unwrap_or("");
                if !装上名.is_empty() && !满足约束(装上版本, &约束) {
                    let _ = 卸载从(&根, 装上名);
                    return Err(format!(
                        "版本不满足约束：{} {} 不满足 {}",
                        装上名, 装上版本, 约束
                    ));
                }
            }
            println!("{}", 消息);
            println!("安装根：{}", 根.display());
            Ok(())
        }
        "升级" | "upgrade" => 子命令::升级(&参数[1..]),
        "下载" | "download" => 子命令::下载(&参数[1..]),
        "版本" | "versions" => 子命令::版本(&参数[1..]),
        "详情" | "show" => 子命令::详情(&参数[1..]),
        "缓存" | "cache" => 子命令::缓存(&参数[1..]),
        "配置" | "config" => 子命令::配置(&参数[1..]),
        "服务" | "serve" => Err(
            "「源包 服务」已拆到独立程序 源包库：用 `源包库 服务 <仓库目录> [端口]`。\
             （源包 只负责装包、升级、卸载这些客户端的事，不再当服务器）"
                .to_string(),
        ),
        "索引" | "index" => Err(
            "「源包 索引」已拆到独立程序 源包库：用 `源包库 索引 <仓库目录>`。\
             （建索引是仓库那一侧的事）"
                .to_string(),
        ),
        "搜索" | "search" => {
            let 选项 = 子命令::解析选项(&参数[1..])?;
            let 关键词 = 选项
                .位置
                .first()
                .ok_or("用法：源包 搜索 <关键词> [仓库目录]")?;
            let 仓库 = 选项
                .位置
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(依赖::仓库根);
            let mut 命中: Vec<(String, String, String)> = Vec::new();
            // 本地仓库的索引
            for 项 in 依赖::读索引(&仓库.join(依赖::索引文件名)) {
                if 项.名称.contains(关键词) || 项.版本.contains(关键词) {
                    命中.push((项.名称.clone(), 项.版本.clone(), 项.文件.clone()));
                }
            }
            // 线上索引（连不上就只报本地结果，不报错）
            let 基址 = 子命令::取索引地址(&选项);
            子命令::提醒明文(&基址);
            if let Ok(远) = 依赖::远程仓库::打开(&基址, 配置::准备缓存()) {
                for 项 in &远.索引 {
                    if 项.名称.contains(关键词) || 项.版本.contains(关键词) {
                        let 条 = (项.名称.clone(), 项.版本.clone(), 项.文件.clone());
                        if !命中.contains(&条) {
                            命中.push(条);
                        }
                    }
                }
            }
            if 命中.is_empty() {
                println!("没找到含「{}」的源包", 关键词);
            }
            for (名称, 版本, 文件) in 命中 {
                println!("{} {}（{}）", 名称, 版本, 文件);
            }
            Ok(())
        }
        "依赖" | "deps" => {
            let 行 = 依赖::体检(&根);
            if 行.is_empty() {
                println!("（还没有安装任何源包）");
            }
            for 一行 in 行 {
                println!("{}", 一行);
            }
            Ok(())
        }
        "发布" | "publish" => {
            let 目录 = 参数.get(1).ok_or("用法：源包 发布 <目录> [输出目录]")?;
            let (名称, 版本, _) = 读清单(Path::new(目录))?;
            let 输出目录 = PathBuf::from(参数.get(2).map(|s| s.as_str()).unwrap_or("发布"));
            std::fs::create_dir_all(&输出目录).map_err(|e| format!("建目录失败：{}", e))?;
            let 源包文件 = 输出目录.join(format!("{}-{}.yb", 名称, 版本));
            let 消息 = 打包(Path::new(目录), &源包文件)?;
            let 数据 =
                std::fs::read(&源包文件).map_err(|e| format!("读源包失败 {}：{}", 源包文件.display(), e))?;
            let 摘要 = crate::标准库::哈希::哈希摘要(&数据);
            let 十六进制: String = 摘要.iter().map(|b| format!("{:02x}", b)).collect();
            let 清单 = format!(
                "{{ \"名称\": \"{}\", \"版本\": \"{}\", \"文件\": \"{}\", \"sha256\": \"{}\", \"字节\": {} }}\n",
                名称,
                版本,
                源包文件.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                十六进制,
                数据.len()
            );
            std::fs::write(输出目录.join("发布.json"), 清单)
                .map_err(|e| format!("写发布.json 失败：{}", e))?;
            println!("{}", 消息);
            println!("发布：{} sha256={}", 源包文件.display(), 十六进制);
            Ok(())
        }
        "列表" | "list" => {
            println!("安装根：{}", 根.display());
            let 包集 = 列出(&根);
            if 包集.is_empty() {
                println!("（还没有安装任何源包）");
            }
            for (名称, 版本) in 包集 {
                let 目录 = 根.join(&名称);
                let 权限 = 读清单完整(&目录).map(|x| x.3).unwrap_or_default();
                let 依赖列表 = 读依赖(&目录);
                let mut 标签: Vec<String> = Vec::new();
                if !权限.is_empty() {
                    标签.push(format!("权限: {}", 权限.join(",")));
                }
                if !依赖列表.is_empty() {
                    let 依赖文本: Vec<String> = 依赖列表
                        .iter()
                        .map(|(名, 约束)| {
                            if 约束.trim().is_empty() {
                                名.clone()
                            } else {
                                format!("{} {}", 名, 约束)
                            }
                        })
                        .collect();
                    标签.push(format!("依赖: {}", 依赖文本.join(",")));
                }
                if 标签.is_empty() {
                    println!("{} {}", 名称, 版本);
                } else {
                    println!("{} {} [{}]", 名称, 版本, 标签.join("；"));
                }
            }
            Ok(())
        }
        "卸载" | "uninstall" | "删除" => {
            let 名称 = 参数.get(1).ok_or("用法：源包 卸载 <名称>")?;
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
        _ => Err("用法：源包 安装|升级|下载|卸载|列表|详情|版本|搜索|冻结|锁定|\
                   依赖|缓存|配置|打包|发布 …（起服务、建索引在 源包库 里）"
            .to_string()),
    }
}

/// `源包库` 的命令行入口：仓库那一侧的事（把目录发布成线上仓库、建索引）。
///
/// 为什么拆成两个程序：装包的机器和存包的机器不是同一台，客户端不该背着
/// 一个 HTTP 服务器的代码；发布时只带 `源包`，当服务器的那台才带 `源包库`。
pub fn 库命令(参数: &[String]) -> Result<(), String> {
    let 子命令 = 参数.first().map(|s| s.as_str()).unwrap_or("");
    match 子命令 {
        "服务" | "serve" => 子命令::服务(&参数[1..]),
        "索引" | "index" => {
            let 目录 = 参数
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(依赖::仓库根);
            println!("{}", 依赖::建索引(&目录)?);
            Ok(())
        }
        "" => Err("用法：源包库 服务 <仓库目录> [端口] [绑定地址] | 源包库 索引 [仓库目录]"
            .to_string()),
        _ => Err(format!(
            "不认识的子命令：{}（源包库 只有两个：服务、索引；装包请用 源包）",
            子命令
        )),
    }
}

/// 把命令行给的来源解析成实际路径：目录/文件直接用；否则去仓库（索引或同名文件）里找。
fn 解析来源(来源: &str, 仓库: &Path) -> Result<PathBuf, String> {
    let 路径 = PathBuf::from(来源);
    if 路径.exists() {
        return Ok(路径);
    }
    if let Some(找到) = 依赖::找依赖来源(仓库, 来源) {
        return Ok(找到);
    }
    Err(format!(
        "找不到来源：{}（既不是路径，也不在仓库 {} 的索引里）",
        来源,
        仓库.display()
    ))
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 临时根(标记: &str) -> PathBuf {
        let 目录 = crate::临时区::根().join(format!(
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
            目录.join(清单文件名),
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
        std::fs::write(来源.join(清单文件名), "{ \"版本\": \"1.0.0\" }\n").unwrap();
        assert!(安装到(&根, &来源).is_err());
        let _ = std::fs::remove_dir_all(&根);
    }

    #[test]
    fn 版本约束各种写法() {
        // 精确与同主次
        assert!(满足约束("1.2.3", "1.2.3"));
        assert!(满足约束("1.2.5", "1.2"));
        assert!(!满足约束("1.3.0", "1.2"));
        // 范围
        assert!(满足约束("1.3.0", ">=1.2"));
        assert!(满足约束("1.2.9", "<=1.2"));
        assert!(!满足约束("1.1.0", ">=1.2"));
        // 插入符与波浪
        assert!(满足约束("1.9.0", "^1.2"));
        assert!(!满足约束("2.0.0", "^1.2"));
        assert!(满足约束("1.2.9", "~1.2"));
        assert!(!满足约束("1.3.0", "~1.2"));
        // 通配与任意
        assert!(满足约束("1.9.9", "1.x"));
        assert!(!满足约束("2.0.0", "1.x"));
        assert!(满足约束("1.2.9", "1.2.x"));
        assert!(满足约束("9.9.9", "*"));
        assert!(满足约束("9.9.9", ""));
        // 预发布版本也能解析
        assert!(满足约束("1.2.0-预发布", "^1.0"));
        assert!(!满足约束("1.2.0-预发布", ">=2.0"));
    }
}
