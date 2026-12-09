// 源包的「依赖」与「仓库索引」（源包格式 v1 的第二块）
//
// 目标：让 `.yb` 真正可分发。
//   * 依赖：清单里的「依赖」字段在安装时自动装上（递归、带环检测、校验版本约束）。
//   * 仓库：一个目录放一堆 `.yb`，`源包 索引 <目录>` 生成 `索引.json`；
//     别人拿到这个目录就能 `源包 搜索 名字` 与 `源包 安装 名字`。
//   * 体检：`源包 依赖` 列出已装包的依赖状况，标出缺失与版本不符。
//
// 约定：
//   * 依赖可以写成字符串（不限版本）或对象（带版本约束）：
//       "依赖": ["基础工具"]
//       "依赖": [{ "名称": "基础工具", "版本": "^1.0" }]
//   * 仓库目录：环境变量 `源包仓库`（旧名 `源语言仓库`）优先，
//     否则当前目录下的 `源包仓库`、再 `源包`（发布包里就是 `源包/` 目录）。
//   * 依赖查找顺序：① 安装根里已装且版本满足 → 跳过；
//                   ② 仓库里的 `<名>.yb`；③ 仓库里的 `<名>/` 目录；④ 索引登记的文件。

use std::path::{Path, PathBuf};

use super::{
    满足约束, 安装到, 安装压缩包, 旧清单文件名, 清单字段, 清单文件名, 清单路径, 解开压缩包,
};

/// 索引文件名（放在仓库目录里）。
pub const 索引文件名: &str = "索引.json";

/// 仓库目录：环境变量 `源包仓库`（旧名 `源语言仓库`）优先，
/// 否则当前目录下的 `源包仓库`、再 `源包`（发布包里就是 `源包/` 目录）。
pub fn 仓库根() -> PathBuf {
    for 变量 in ["源包仓库", "源语言仓库"] {
        if let Ok(值) = std::env::var(变量) {
            if !值.trim().is_empty() {
                return PathBuf::from(值.trim());
            }
        }
    }
    for 候选 in ["源包仓库", "源包"] {
        let 目录 = PathBuf::from(候选);
        if 目录.is_dir() && (目录.join(索引文件名).is_file() || 有源包(&目录)) {
            return 目录;
        }
    }
    PathBuf::from("源包仓库")
}

/// 目录里有没有 `.yb` 源包文件。
fn 有源包(目录: &Path) -> bool {
    let Ok(条目) = std::fs::read_dir(目录) else {
        return false;
    };
    for 项 in 条目.flatten() {
        let 路径 = 项.path();
        if 路径.extension().map(|e| e == "yb").unwrap_or(false) {
            return true;
        }
    }
    false
}

/// 数组里的一项：字符串或对象。
enum 数组元素 {
    文本(String),
    对象(String),
}

/// 取「键」对应数组里的所有项：字符串项给 `文本`，对象项给 `对象`（对象的原始文本）。
///
/// 只做最小可用的扫描：跳过字符串里的括号与转义，遇到 `{}` 就按配对取出一段。
/// 数组结尾按括号配对找（数组里可能有嵌套的 `[]` 与 `{}`，比如索引项里的「依赖」数组）。
fn 取数组元素(文本: &str, 键: &str) -> Vec<数组元素> {
    let mut 结果 = Vec::new();
    let 位置值 = match 文本.find(&format!("\"{}\"", 键)) {
        Some(p) => p,
        None => return 结果,
    };
    let 余下 = &文本[位置值..];
    let 起 = match 余下.find('[') {
        Some(p) => p,
        None => return 结果,
    };
    // 从 '[' 开始按括号配对找到数组结尾。
    let 外层 = 余下.as_bytes();
    let mut 深度 = 0usize;
    let mut 在串 = false;
    let mut 转义 = false;
    let mut 止 = 外层.len();
    let mut i = 起;
    while i < 外层.len() {
        let c = 外层[i];
        if 在串 {
            if 转义 {
                转义 = false;
                i += 1;
                continue;
            }
            if c == b'\\' {
                转义 = true;
                i += 1;
                continue;
            }
            if c == b'"' {
                在串 = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => 在串 = true,
            b'[' | b'{' => 深度 += 1,
            b']' | b'}' => {
                深度 -= 1;
                if 深度 == 0 {
                    止 = i;
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let 内容 = &余下[起 + 1..止];
    let 字节 = 内容.as_bytes();
    let mut i = 0usize;
    while i < 字节.len() {
        match 字节[i] {
            b'"' => {
                // 字符串项：读到收尾的引号（跳过转义）。
                let 内容起 = i + 1;
                let mut j = 内容起;
                let mut 转义 = false;
                while j < 字节.len() {
                    let c = 字节[j];
                    if 转义 {
                        转义 = false;
                        j += 1;
                        continue;
                    }
                    if c == b'\\' {
                        转义 = true;
                        j += 1;
                        continue;
                    }
                    if c == b'"' {
                        break;
                    }
                    j += 1;
                }
                if j > 内容.len() {
                    break;
                }
                let 项 = 内容[内容起..j].to_string();
                if !项.is_empty() {
                    结果.push(数组元素::文本(项));
                }
                i = j + 1;
            }
            b'{' => {
                // 对象项：按花括号配对取出一段。
                let mut 深度 = 0usize;
                let mut j = i;
                let mut 在串 = false;
                let mut 转义 = false;
                while j < 字节.len() {
                    let c = 字节[j];
                    if 在串 {
                        if 转义 {
                            转义 = false;
                            j += 1;
                            continue;
                        }
                        if c == b'\\' {
                            转义 = true;
                            j += 1;
                            continue;
                        }
                        if c == b'"' {
                            在串 = false;
                        }
                    } else if c == b'"' {
                        在串 = true;
                    } else if c == b'{' {
                        深度 += 1;
                    } else if c == b'}' {
                        深度 -= 1;
                        if 深度 == 0 {
                            break;
                        }
                    }
                    j += 1;
                }
                let 止物 = j.min(内容.len());
                if 止物 > i {
                    结果.push(数组元素::对象(内容[i..止物].to_string()));
                }
                i = 止物 + 1;
            }
            _ => i += 1,
        }
    }
    结果
}

/// 清单里的依赖声明：`(名称, 版本约束)`；约束为空表示不限版本。
///
/// 两种写法都认：
///   * 数组：`"依赖": ["基础工具", { "名称": "算数", "版本": "^1.0" }]`
///   * 对象：`"依赖": { "基础工具": "^1.0", "颜色": "*" }`
pub fn 清单依赖(文本: &str) -> Vec<(String, String)> {
    let mut 结果 = Vec::new();
    if 依赖形态(文本) == Some(b'{') {
        for (名, 约束) in 取对象成员(文本, "依赖") {
            结果.push((名, 约束));
        }
        return 结果;
    }
    for 元素 in 取数组元素(文本, "依赖") {
        match 元素 {
            数组元素::文本(名) => 结果.push((名, String::new())),
            数组元素::对象(物) => {
                let 名 = 清单字段(&物, "名称").unwrap_or_default();
                if 名.is_empty() {
                    continue;
                }
                let 版本 = 清单字段(&物, "版本").unwrap_or_default();
                结果.push((名, 版本));
            }
        }
    }
    结果
}

/// 「依赖」字段的值是数组（`[`）还是对象（`{`）；没有则 `None`。
fn 依赖形态(文本: &str) -> Option<u8> {
    let 键 = "\"依赖\"";
    let 位置值 = 文本.find(键)?;
    let 余下 = &文本[位置值 + 键.len()..];
    let 字节 = 余下.as_bytes();
    let mut i = 0usize;
    while i < 字节.len() && 字节[i].is_ascii_whitespace() {
        i += 1;
    }
    if i < 字节.len() && 字节[i] == b':' {
        i += 1;
    }
    while i < 字节.len() && 字节[i].is_ascii_whitespace() {
        i += 1;
    }
    if i < 字节.len() && (字节[i] == b'[' || 字节[i] == b'{') {
        Some(字节[i])
    } else {
        None
    }
}

/// 取对象写法里的成员：`{ "名": "约束", … }` → `[(名, 约束)]`。
fn 取对象成员(文本: &str, 键: &str) -> Vec<(String, String)> {
    let mut 结果 = Vec::new();
    let 键文 = format!("\"{}\"", 键);
    let Some(位置值) = 文本.find(&键文) else {
        return 结果;
    };
    let 余下 = &文本[位置值 + 键文.len()..];
    let 字节 = 余下.as_bytes();
    let mut i = 0usize;
    while i < 字节.len() && 字节[i].is_ascii_whitespace() {
        i += 1;
    }
    if i < 字节.len() && 字节[i] == b':' {
        i += 1;
    }
    while i < 字节.len() && 字节[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= 字节.len() || 字节[i] != b'{' {
        return 结果;
    }
    // 花括号配对，找对象的结尾。
    let 起 = i;
    let mut 深度 = 0usize;
    let mut 在串 = false;
    let mut 转义 = false;
    let mut 止 = 字节.len();
    while i < 字节.len() {
        let c = 字节[i];
        if 在串 {
            if 转义 {
                转义 = false;
            } else if c == b'\\' {
                转义 = true;
            } else if c == b'"' {
                在串 = false;
            }
        } else if c == b'"' {
            在串 = true;
        } else if c == b'{' {
            深度 += 1;
        } else if c == b'}' {
            深度 -= 1;
            if 深度 == 0 {
                止 = i;
                break;
            }
        }
        i += 1;
    }
    let 内容 = &余下[起 + 1..止.min(余下.len())];
    // 成员之间按「,」分隔，逐个读 `"名": "约束"`。
    let 内容字节 = 内容.as_bytes();
    let mut p = 0usize;
    while p < 内容字节.len() {
        if 内容字节[p] != b'"' {
            p += 1;
            continue;
        }
        let Some((名, 后)) = 读一段字符串(内容字节, p) else {
            break;
        };
        p = 后;
        while p < 内容字节.len() && 内容字节[p].is_ascii_whitespace() {
            p += 1;
        }
        if p < 内容字节.len() && 内容字节[p] == b':' {
            p += 1;
        }
        while p < 内容字节.len() && 内容字节[p].is_ascii_whitespace() {
            p += 1;
        }
        let 约束 = if p < 内容字节.len() && 内容字节[p] == b'"' {
            match 读一段字符串(内容字节, p) {
                Some((值, 后)) => {
                    p = 后;
                    值
                }
                None => String::new(),
            }
        } else {
            String::new()
        };
        结果.push((名, 约束));
    }
    结果
}

/// 从 `b'"'` 处读一段字符串，返回 `(内容, 结束位置)`。
fn 读一段字符串(字节: &[u8], 起: usize) -> Option<(String, usize)> {
    if 起 >= 字节.len() || 字节[起] != b'"' {
        return None;
    }
    let 内容起 = 起 + 1;
    let mut j = 内容起;
    let mut 转义 = false;
    while j < 字节.len() {
        let c = 字节[j];
        if 转义 {
            转义 = false;
        } else if c == b'\\' {
            转义 = true;
        } else if c == b'"' {
            break;
        }
        j += 1;
    }
    if j >= 字节.len() {
        return None;
    }
    let 原文 = std::str::from_utf8(&字节[内容起..j]).ok()?;
    Some((原文.to_string(), j + 1))
}

/// 来源是不是单文件包（`.yb` / 旧 `.ypk`）。
fn 是压缩包(来源: &Path) -> bool {
    let 名 = 来源.to_string_lossy().to_ascii_lowercase();
    名.ends_with(".yb") || 名.ends_with(".ypk")
}

/// 读一个来源（目录或 `.yb`）的清单文本。
pub fn 读来源清单(来源: &Path) -> Result<String, String> {
    if 是压缩包(来源) {
        let 数据 = std::fs::read(来源).map_err(|e| format!("读压缩包失败：{}", e))?;
        let 文件 = 解开压缩包(&数据)?;
        for (名, 内容) in &文件 {
            let 尾 = 名.rsplit('/').next().unwrap_or(名.as_str());
            if 尾 == 清单文件名 || 尾 == 旧清单文件名 {
                return Ok(String::from_utf8_lossy(内容).to_string());
            }
        }
        Err(format!("{} 里没有 {}", 来源.display(), 清单文件名))
    } else {
        let 路径 = 清单路径(来源).ok_or_else(|| {
            format!(
                "{} 里没有 {}（旧名 {} 也认）",
                来源.display(),
                清单文件名,
                旧清单文件名
            )
        })?;
        std::fs::read_to_string(&路径).map_err(|e| format!("读不到 {}：{}", 路径.display(), e))
    }
}

/// 安装根里是否已有这个包，且版本满足约束。
pub fn 已装满足(根: &Path, 名称: &str, 约束: &str) -> bool {
    let 目录 = 根.join(名称);
    if !目录.is_dir() {
        return false;
    }
    let Ok((_, 版本, _)) = super::读清单(&目录) else {
        return false;
    };
    if 约束.trim().is_empty() {
        return true;
    }
    满足约束(&版本, 约束)
}

/// 在仓库里找一个包：`<名>.yb` → `<名>/` 目录 → 索引登记的文件。
pub fn 找依赖来源(仓库: &Path, 名称: &str) -> Option<PathBuf> {
    let 包文件 = 仓库.join(format!("{}.yb", 名称));
    if 包文件.is_file() {
        return Some(包文件);
    }
    let 目录 = 仓库.join(名称);
    if 目录.is_dir() && 清单路径(&目录).is_some() {
        return Some(目录);
    }
    for 项 in 读索引(&仓库.join(索引文件名)) {
        if 项.名称 == 名称 && !项.文件.is_empty() {
            let 路径 = 仓库.join(&项.文件);
            if 路径.is_file() {
                return Some(路径);
            }
        }
    }
    None
}

/// 索引里的一条记录。
#[derive(Debug)]
pub struct 索引项 {
    pub 名称: String,
    pub 版本: String,
    pub 文件: String,
    pub 依赖: Vec<(String, String)>,
}

/// 读索引文件（没有就当空索引）。
pub fn 读索引(路径: &Path) -> Vec<索引项> {
    let mut 结果 = Vec::new();
    let Ok(原文) = std::fs::read_to_string(路径) else {
        return 结果;
    };
    for 元素 in 取数组元素(&原文, "包") {
        let 数组元素::对象(物) = 元素 else {
            continue;
        };
        let 名称 = 清单字段(&物, "名称").unwrap_or_default();
        if 名称.is_empty() {
            continue;
        }
        结果.push(索引项 {
            名称,
            版本: 清单字段(&物, "版本").unwrap_or_default(),
            文件: 清单字段(&物, "文件").unwrap_or_default(),
            依赖: 清单依赖(&物),
        });
    }
    结果
}

/// 扫描仓库目录里的 `.yb`，写 `索引.json`。
pub fn 建索引(仓库: &Path) -> Result<String, String> {
    let 读 = std::fs::read_dir(仓库)
        .map_err(|e| format!("读仓库失败 {}：{}", 仓库.display(), e))?;
    let mut 条目: Vec<(String, String, String, usize, String, Vec<(String, String)>)> = Vec::new();
    for 条目在 in 读.flatten() {
        let 路径 = 条目在.path();
        if !是压缩包(&路径) {
            continue;
        }
        let 数据 = match std::fs::read(&路径) {
            Ok(d) => d,
            Err(e) => {
                println!("跳过 {}：{}", 路径.display(), e);
                continue;
            }
        };
        let 文件 = match 解开压缩包(&数据) {
            Ok(f) => f,
            Err(e) => {
                println!("跳过 {}：{}", 路径.display(), e);
                continue;
            }
        };
        let 清单 = 文件.iter().find(|(名, _)| {
            let 尾 = 名.rsplit('/').next().unwrap_or(名.as_str());
            尾 == 清单文件名 || 尾 == 旧清单文件名
        });
        let Some((_, 内容)) = 清单 else {
            println!("跳过 {}：里面没有 {}", 路径.display(), 清单文件名);
            continue;
        };
        let 原文 = String::from_utf8_lossy(内容).to_string();
        let 名称 = 清单字段(&原文, "名称").unwrap_or_default();
        if 名称.is_empty() {
            println!("跳过 {}：清单没有「名称」字段", 路径.display());
            continue;
        }
        let 版本 = 清单字段(&原文, "版本").unwrap_or_default();
        let 摘要 = crate::标准库::哈希::哈希摘要(&数据);
        let 十六进制: String = 摘要.iter().map(|b| format!("{:02x}", b)).collect();
        let 文件名 = 路径
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        条目.push((
            名称,
            版本,
            文件名,
            数据.len(),
            十六进制,
            清单依赖(&原文),
        ));
    }
    条目.sort_by(|甲, 乙| 甲.0.cmp(&乙.0));
    let mut 文本 = Vec::new();
    for (名称, 版本, 文件名, 字节, 摘要, 依赖) in &条目 {
        let 依赖文本: Vec<String> = 依赖
            .iter()
            .map(|(名, 约束)| {
                if 约束.trim().is_empty() {
                    format!("{{ \"名称\": \"{}\" }}", 名)
                } else {
                    format!("{{ \"名称\": \"{}\", \"版本\": \"{}\" }}", 名, 约束)
                }
            })
            .collect();
        文本.push(format!(
            "{{ \"名称\": \"{}\", \"版本\": \"{}\", \"文件\": \"{}\", \"字节\": {}, \"sha256\": \"{}\", \"依赖\": [{}] }}",
            名称,
            版本,
            文件名,
            字节,
            摘要,
            依赖文本.join(", ")
        ));
    }
    let 全文 = format!("{{ \"索引版本\": 1, \"包\": [{}] }}\n", 文本.join(", "));
    let 索引路径 = 仓库.join(索引文件名);
    std::fs::write(&索引路径, &全文).map_err(|e| format!("写索引失败：{}", e))?;
    Ok(format!(
        "已建索引：{}（{} 个包）",
        索引路径.display(),
        条目.len()
    ))
}

/// 装一个包，并把它的依赖一起装上（递归、带环检测）。
///
/// `来路` 记录正在处理的包名，用来发现循环依赖。
pub fn 安装带依赖(
    根: &Path,
    来源: &Path,
    仓库: &Path,
    来路: &mut Vec<String>,
) -> Result<String, String> {
    let 原文 = 读来源清单(来源)?;
    let 名称 = 清单字段(&原文, "名称").ok_or_else(|| "清单缺少「名称」字段".to_string())?;
    if 来路.contains(&名称) {
        let mut 环 = 来路.clone();
        环.push(名称);
        return Err(format!("依赖成环：{}", 环.join(" → ")));
    }
    let 依赖列表 = 清单依赖(&原文);
    if !依赖列表.is_empty() {
        来路.push(名称.clone());
        for (依赖名, 约束) in &依赖列表 {
            if 已装满足(根, 依赖名, 约束) {
                continue;
            }
            let 依赖来源 = 找依赖来源(仓库, 依赖名).ok_or_else(|| {
                match super::读清单(&根.join(依赖名)) {
                    Ok(x) => format!(
                        "依赖版本不符：{} 已装 {}，需要 {}",
                        依赖名, x.1, 约束
                    ),
                    Err(_) => format!(
                        "缺少依赖：{}（需要 {}）；在 {} 与索引里都没找到",
                        依赖名,
                        if 约束.trim().is_empty() {
                            "任意版本"
                        } else {
                            约束
                        },
                        仓库.display()
                    ),
                }
            })?;
            安装带依赖(根, &依赖来源, 仓库, 来路)?;
            if !已装满足(根, 依赖名, 约束) {
                let 实际 = super::读清单(&根.join(依赖名))
                    .map(|x| x.1)
                    .unwrap_or_default();
                return Err(format!(
                    "依赖版本不符：{} 需要 {}，但装上的是 {}",
                    依赖名, 约束, 实际
                ));
            }
        }
        来路.pop();
    }
    if 是压缩包(来源) {
        安装压缩包(根, 来源)
    } else {
        安装到(根, 来源)
    }
}

/// 依赖体检：返回每行一句（`包 → 依赖：状况`）。
pub fn 体检(根: &Path) -> Vec<String> {
    let mut 行 = Vec::new();
    for (名称, 版本) in super::列出(根) {
        let 依赖列表 = super::读依赖(&根.join(&名称));
        if 依赖列表.is_empty() {
            行.push(format!("{} {}（无依赖）", 名称, 版本));
            continue;
        }
        for (依赖名, 约束) in 依赖列表 {
            let 状况 = if 已装满足(根, &依赖名, &约束) {
                let 版本 = super::读清单(&根.join(&依赖名))
                    .map(|x| x.1)
                    .unwrap_or_default();
                format!("已装 {}", 版本)
            } else {
                match super::读清单(&根.join(&依赖名)) {
                    Ok(x) => format!("版本不符：已装 {}", x.1),
                    Err(_) => "缺失".to_string(),
                }
            };
            行.push(format!(
                "{} {} → {} {}：{}",
                名称,
                版本,
                依赖名,
                if 约束.trim().is_empty() {
                    "任意版本"
                } else {
                    &约束
                },
                状况
            ));
        }
    }
    行
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 临时根(标记: &str) -> PathBuf {
        let 目录 = crate::临时区::根().join(format!(
            "源语言_依赖测试_{}_{}",
            std::process::id(),
            标记
        ));
        let _ = std::fs::remove_dir_all(&目录);
        std::fs::create_dir_all(&目录).unwrap();
        目录
    }

    fn 造包(目录: &Path, 名称: &str, 版本: &str, 依赖: &str) {
        std::fs::create_dir_all(目录).unwrap();
        std::fs::write(
            目录.join(super::super::清单文件名),
            format!(
                "{{ \"名称\": \"{}\", \"版本\": \"{}\", \"入口\": \"__init__.y\", \"依赖\": {} }}\n",
                名称, 版本, 依赖
            ),
        )
        .unwrap();
        std::fs::write(目录.join("__init__.y"), "值 = 1\n").unwrap();
    }

    #[test]
    fn 依赖字段两种写法都认() {
        let 文本 = r#"{ "名称": "甲", "依赖": ["基础工具", { "名称": "算数", "版本": "^1.0" }] }"#;
        let 依赖 = 清单依赖(文本);
        assert_eq!(依赖.len(), 2, "应当两条依赖：{:?}", 依赖);
        assert_eq!(依赖[0].0, "基础工具");
        assert_eq!(依赖[0].1, "");
        assert_eq!(依赖[1].0, "算数");
        assert_eq!(依赖[1].1, "^1.0");
    }

    #[test]
    fn 依赖字段没有就是空() {
        assert!(清单依赖(r#"{ "名称": "甲", "版本": "1.0.0" }"#).is_empty());
    }

    #[test]
    fn 依赖写成对象也认() {
        let 文本 = r#"{ "名称": "甲", "依赖": { "文本工具": ">=1.0.0", "颜色": "*" } }"#;
        let 依赖 = 清单依赖(文本);
        assert_eq!(依赖.len(), 2, "应当两条依赖：{:?}", 依赖);
        assert_eq!(依赖[0], ("文本工具".to_string(), ">=1.0.0".to_string()));
        assert_eq!(依赖[1], ("颜色".to_string(), "*".to_string()));
    }

    #[test]
    fn 装包时把依赖一起装上() {
        let 根 = 临时根("装依赖");
        let 仓库 = 根.join("仓库");
        let 来源 = 根.join("来源");
        std::fs::create_dir_all(&仓库).unwrap();
        // 基础工具：无依赖
        let 基础 = 来源.join("基础工具");
        造包(&基础, "基础工具", "1.0.0", "[]");
        // 算数：依赖基础工具
        let 算数 = 来源.join("算数");
        造包(
            &算数,
            "算数",
            "0.2.0",
            r#"[{ "名称": "基础工具", "版本": "^1.0" }]"#,
        );
        // 把两个包打进仓库，再建索引
        let 基础包 = 仓库.join("基础工具-1.0.0.yb");
        let 算数包 = 仓库.join("算数-0.2.0.yb");
        super::super::打包(&基础, &基础包).unwrap();
        super::super::打包(&算数, &算数包).unwrap();
        建索引(&仓库).unwrap();

        // 按名字装：依赖要自动装上
        let 安装根 = 根.join("包根");
        let 消息 = 安装带依赖(
            &安装根,
            &算数包,
            &仓库,
            &mut Vec::new(),
        )
        .unwrap();
        assert!(消息.contains("算数"), "{}", 消息);
        let 已装 = super::super::列出(&安装根);
        assert_eq!(
            已装,
            vec![
                ("基础工具".to_string(), "1.0.0".to_string()),
                ("算数".to_string(), "0.2.0".to_string())
            ],
            "依赖应一并装上：{:?}",
            已装
        );
        let _ = std::fs::remove_dir_all(&根);
    }

    #[test]
    fn 缺依赖要报错() {
        let 根 = 临时根("缺依赖");
        let 仓库 = 根.join("仓库");
        std::fs::create_dir_all(&仓库).unwrap();
        let 来源 = 根.join("来源").join("缺件");
        造包(&来源, "缺件", "0.1.0", r#"["不存在的包"]"#);
        let 包 = 仓库.join("缺件-0.1.0.yb");
        super::super::打包(&来源, &包).unwrap();
        建索引(&仓库).unwrap();
        let 错 = 安装带依赖(&根.join("包根"), &包, &仓库, &mut Vec::new()).unwrap_err();
        assert!(错.contains("缺少依赖"), "{}", 错);
        let _ = std::fs::remove_dir_all(&根);
    }

    #[test]
    fn 依赖成环要报错() {
        let 根 = 临时根("成环");
        let 仓库 = 根.join("仓库");
        std::fs::create_dir_all(&仓库).unwrap();
        let 甲 = 根.join("来源").join("环甲");
        造包(&甲, "环甲", "1.0.0", r#"["环乙"]"#);
        let 乙 = 根.join("来源").join("环乙");
        造包(&乙, "环乙", "1.0.0", r#"["环甲"]"#);
        let 甲包 = 仓库.join("环甲-1.0.0.yb");
        let 乙包 = 仓库.join("环乙-1.0.0.yb");
        super::super::打包(&甲, &甲包).unwrap();
        super::super::打包(&乙, &乙包).unwrap();
        建索引(&仓库).unwrap();
        let 错 = 安装带依赖(&根.join("包根"), &甲包, &仓库, &mut Vec::new()).unwrap_err();
        assert!(错.contains("依赖成环"), "{}", 错);
        let _ = std::fs::remove_dir_all(&根);
    }

    #[test]
    fn 索引能读回包信息() {
        let 根 = 临时根("索引");
        let 仓库 = 根.join("仓库");
        std::fs::create_dir_all(&仓库).unwrap();
        let 来源 = 根.join("来源").join("算数");
        造包(
            &来源,
            "算数",
            "0.2.0",
            r#"[{ "名称": "基础工具", "版本": "^1.0" }]"#,
        );
        super::super::打包(&来源, &仓库.join("算数-0.2.0.yb")).unwrap();
        建索引(&仓库).unwrap();
        let 索引 = 读索引(&仓库.join(索引文件名));
        assert_eq!(索引.len(), 1, "应当一条：{:?}", 索引);
        assert_eq!(索引[0].名称, "算数");
        assert_eq!(索引[0].版本, "0.2.0");
        assert_eq!(索引[0].文件, "算数-0.2.0.yb");
        assert_eq!(索引[0].依赖.len(), 1);
        assert_eq!(索引[0].依赖[0].0, "基础工具");
        let _ = std::fs::remove_dir_all(&根);
    }
}
