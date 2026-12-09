// 源包管理器的「pip 风格」子命令
//
// 借鉴 pip 的命令模型，但**命令和选项全是中文**，不玩 `-i` / `-U` 这种英文短选项：
//
//   pip install          → 源包 安装      pip uninstall  → 源包 卸载
//   pip list             → 源包 列表      pip show       → 源包 详情
//   pip search           → 源包 搜索      pip download   → 源包 下载
//   pip freeze           → 源包 冻结      pip index versions → 源包 版本
//   pip cache            → 源包 缓存      pip config     → 源包 配置
//
// 换包地址（pip 的 `-i`）写成 `索引地址 <地址>`；不写就用默认地址
// `http://127.0.0.1:23543/simple`，那正是本机 `源包库 服务` 的默认端口。
// 服务端那半边（把目录发布成线上仓库、建索引）在独立程序 `源包库` 里，
// `源包` 只负责装、升、卸这一侧。

use std::path::PathBuf;

use super::{依赖, 网络, 配置};

/// 选项表：中文名 → 后面要不要跟一个值。**全部中文，没有 `-i` 这种短选项。**
pub const 选项表: &[(&str, bool)] = &[
    ("索引地址", true),
    ("升级", false),
    ("不装依赖", false),
    ("目录", true),
    ("指定版本", true),
    ("绑定地址", true),
];

/// 命令行选项。
#[derive(Debug, Default)]
pub struct 选项 {
    /// 索引地址（`索引地址 <地址>`），不写就用默认地址。
    pub 索引: Option<String>,
    /// 升级（`升级`）。
    pub 升级: bool,
    /// 不装依赖（`不装依赖`）。
    pub 不装依赖: bool,
    /// 目标目录（`目录 <目录>`）。
    pub 目录: Option<String>,
    /// 服务绑定的地址（`绑定地址 <地址>`）。
    pub 绑定: Option<String>,
    /// 版本约束（`指定版本 <约束>`）。
    pub 约束: Option<String>,
    /// 位置参数（包名、版本约束等）。
    pub 位置: Vec<String>,
}

/// 把 `--索引地址` / `索引地址` / `索引地址=…` 都归一成选项名。
fn 归一选项名(项: &str) -> &str {
    let 名 = 项.trim_start_matches('-');
    match 名.split_once('=') {
        Some((n, _)) => n,
        None => 名,
    }
}

/// 查选项表：`Some(要不要值)` 表示这是认识的选项。
fn 查选项(名: &str) -> Option<bool> {
    选项表.iter().find(|(n, _)| *n == 名).map(|(_, 要值)| *要值)
}

/// 解析命令行选项。
pub fn 解析选项(参数: &[String]) -> Result<选项, String> {
    let mut 选项 = 选项::default();
    let mut 位置 = 0usize;
    let mut 只位置 = false;
    while 位置 < 参数.len() {
        let 项 = 参数[位置].clone();
        if 只位置 {
            选项.位置.push(项);
            位置 += 1;
            continue;
        }
        if 项 == "--" {
            只位置 = true;
            位置 += 1;
            continue;
        }
        let 名 = 归一选项名(&项).to_string();
        let Some(要值) = 查选项(&名) else {
            // 减号开头又不认识 → 报错；否则当位置参数（包名）。
            if 项.starts_with('-') && 项 != "-" {
                return Err(format!(
                    "不认识的选项：{}（选项都是中文：{}）",
                    项,
                    选项表
                        .iter()
                        .map(|(n, _)| *n)
                        .collect::<Vec<_>>()
                        .join("、")
                ));
            }
            选项.位置.push(项);
            位置 += 1;
            continue;
        };
        let 值 = if 要值 {
            match 项.split_once('=') {
                Some((_, 值)) => 值.to_string(),
                None => {
                    位置 += 1;
                    参数
                        .get(位置)
                        .cloned()
                        .ok_or_else(|| format!("选项 {} 后面要跟一个值", 名))?
                }
            }
        } else {
            String::new()
        };
        match 名.as_str() {
            "索引地址" => 选项.索引 = Some(值),
            "升级" => 选项.升级 = true,
            "不装依赖" => 选项.不装依赖 = true,
            "目录" => 选项.目录 = Some(值),
            "绑定地址" => 选项.绑定 = Some(值),
            "指定版本" => 选项.约束 = Some(值),
            _ => unreachable!("选项表与这里的分类必须一致"),
        }
        位置 += 1;
    }
    Ok(选项)
}

/// 索引地址：命令行 `索引地址 …` > 环境变量 `源包索引` > 配置 `索引地址` > 默认地址。
pub fn 取索引地址(选项: &选项) -> String {
    if let Some(地址) = &选项.索引 {
        if !地址.trim().is_empty() {
            return 地址.trim().to_string();
        }
    }
    配置::索引地址()
}

/// 是否是本机地址（明文 http 也不提醒）。
fn 是回环(主机: &str) -> bool {
    let 名 = 主机.trim();
    名 == "127.0.0.1" || 名 == "localhost" || 名 == "::1" || 名 == "[::1]"
}

/// 明文 http 只**提醒**、不拦路（pip 的 `--trusted-host` 就是为这个存在的）。
///
/// 为什么会有这一出：明文 http 下索引和 `.yb` 都能被中间人整包替换，
/// 索引里的 sha256 是「一起被换」的，救不了。内网自建仓库一般不在乎，
/// 所以默认只打一行提示；本机回环地址不提示；写进配置 `信任主机` 就一直不提示。
pub fn 提醒明文(地址文本: &str) {
    let Ok(地址) = 网络::解析地址(地址文本) else {
        return;
    };
    if 是回环(&地址.主机) {
        return;
    }
    if 配置::信任主机().iter().any(|h| h == &地址.主机) {
        return;
    }
    static 已提示: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    if let Ok(mut 名单) = 已提示.lock() {
        if 名单.iter().any(|h| h == &地址.主机) {
            return;
        }
        名单.push(地址.主机.clone());
    }
    eprintln!(
        "提示：索引地址是明文 http（主机 {}），索引和包都可能被中间人替换；\
         内网自建仓库一般不必在意，想彻底安全就用 https 或本机 127.0.0.1。\
         不想再看到这条提示：源包 配置 信任主机 {}",
        地址.主机, 地址.主机
    );
}

/// 把版本约束从选项与位置参数里凑出来。
pub fn 取约束(选项: &选项) -> String {
    if let Some(约束) = &选项.约束 {
        if !约束.trim().is_empty() {
            return 约束.trim().to_string();
        }
    }
    选项.位置.get(1).cloned().unwrap_or_default().trim().to_string()
}

/// 直接下载一个 `.yb` 链接到缓存目录，返回本地路径。
pub fn 下载直链(链接: &str) -> Result<PathBuf, String> {
    let 地址 = 网络::解析地址(链接)?;
    提醒明文(链接);
    let (状态, 体) = 网络::取内容(&地址)?;
    if 状态 != 200 {
        return Err(format!("下载失败（HTTP {}）：{}", 状态, 链接));
    }
    let 缓存 = 配置::准备缓存();
    let 文件名 = 链接
        .split(['?', '#'])
        .next()
        .unwrap_or(链接)
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("下载.yb")
        .to_string();
    let 路径 = 缓存.join(文件名);
    std::fs::write(&路径, &体).map_err(|e| format!("写缓存失败 {}：{}", 路径.display(), e))?;
    Ok(路径)
}

/// `源包库 服务`：把本机的仓库目录发布成「线上」仓库（别的机器用本地 IP 装包）。
///
/// 这是**服务端**，住在独立程序 `源包库` 里；`源包` 只管装包，不再起服务。
pub fn 服务(参数: &[String]) -> Result<(), String> {
    let 选项 = 解析选项(参数)?;
    let 仓库 = 选项
        .位置
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(依赖::仓库根);
    let 端口: u16 = match 选项.位置.get(1) {
        Some(文本) => 文本
            .parse()
            .map_err(|_| format!("端口不是数字：{}", 文本))?,
        None => 配置::默认端口,
    };
    let 绑定 = 选项
        .位置
        .get(2)
        .cloned()
        .or_else(|| 选项.绑定.clone())
        .unwrap_or_else(|| "0.0.0.0".to_string());
    let 实际端口 = 网络::跑服务(仓库.clone(), &绑定, 端口)?;
    let 本机 = 网络::本机地址();
    println!("源包库已启动（Ctrl+C 结束）");
    println!("仓库目录：{}", 仓库.display());
    println!("本机访问：http://127.0.0.1:{}/simple", 实际端口);
    for 一项 in &本机 {
        println!("局域网访问：http://{}:{}/simple", 一项, 实际端口);
    }
    println!();
    if 实际端口 == 配置::默认端口 {
        println!("本机装包（默认地址正好指向这里）：源包 安装 <包名>");
    } else {
        println!(
            "本机装包：源包 安装 <包名> 索引地址 http://127.0.0.1:{}/simple",
            实际端口
        );
    }
    for 一项 in &本机 {
        println!(
            "别的机器装包：源包 安装 <包名> 索引地址 http://{}:{}/simple",
            一项, 实际端口
        );
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

/// `源包 下载`：只下载，不安装（对应 pip download）。
pub fn 下载(参数: &[String]) -> Result<(), String> {
    let 选项 = 解析选项(参数)?;
    let 名称 = 选项
        .位置
        .first()
        .ok_or("用法：源包 下载 <包名> [目录 <目录>] [索引地址 <地址>]")?;
    let 约束 = 取约束(&选项);
    let 基址 = 取索引地址(&选项);
    提醒明文(&基址);
    let 远 = 依赖::远程仓库::打开(&基址, 配置::准备缓存())?;
    let (路径, 版本) = 远.下载(名称, &约束)?;
    let 目标目录 = 选项
        .目录
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&目标目录)
        .map_err(|e| format!("建目录失败 {}：{}", 目标目录.display(), e))?;
    let 文件名 = 路径
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{}-{}.yb", 名称, 版本));
    let 目标 = 目标目录.join(文件名);
    if 目标 != 路径 {
        std::fs::copy(&路径, &目标)
            .map_err(|e| format!("复制到 {} 失败：{}", 目标.display(), e))?;
    }
    println!("已下载 {} {} → {}", 名称, 版本, 目标.display());
    Ok(())
}

/// `源包 升级`：装索引里的最新版本（对应 pip install -U）。
pub fn 升级(参数: &[String]) -> Result<(), String> {
    let 选项 = 解析选项(参数)?;
    let 名称 = 选项
        .位置
        .first()
        .ok_or("用法：源包 升级 <包名> [索引地址 <地址>]")?;
    let 基址 = 取索引地址(&选项);
    提醒明文(&基址);
    let 根 = super::包根();
    let 远 = 依赖::远程仓库::打开(&基址, 配置::准备缓存())?;
    let 旧版本 = super::列出(&根)
        .into_iter()
        .find(|(名, _)| 名 == 名称)
        .map(|(_, 版本)| 版本);
    let (路径, 版本) = 远.下载(名称, "")?;
    let 来源 = 依赖::仓库源::已开(远, Some(依赖::仓库根()));
    let 消息 = 依赖::安装带依赖(&根, &路径, &来源, &mut Vec::new())?;
    println!("{}", 消息);
    match 旧版本 {
        Some(旧) if 旧 == 版本 => println!("（已经是最新：{} {}）", 名称, 版本),
        Some(旧) => println!("（从 {} 升到 {}）", 旧, 版本),
        None => println!("（新装的）"),
    }
    println!("安装根：{}", 根.display());
    Ok(())
}

/// `源包 版本`：看索引里某个包有哪些版本（对应 pip index versions）。
///
/// 不带包名时打印本工具的版本号（`源包 版本`）。
pub fn 版本(参数: &[String]) -> Result<(), String> {
    let 选项 = 解析选项(参数)?;
    let Some(名称) = 选项.位置.first() else {
        println!("源包 {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    };
    let 名称 = 名称.clone();
    let 基址 = 取索引地址(&选项);
    提醒明文(&基址);
    let 远 = 依赖::远程仓库::打开(&基址, 配置::准备缓存())?;
    let 列表 = 远.版本列表(&名称);
    if 列表.is_empty() {
        println!("索引 {} 里没有「{}」", 基址, 名称);
        return Ok(());
    }
    println!("{} 的可用版本：", 名称);
    for 一项 in &列表 {
        println!("  {}", 一项);
    }
    Ok(())
}

/// `源包 详情`：看已装包的清单（对应 pip show）。
pub fn 详情(参数: &[String]) -> Result<(), String> {
    let 根 = super::包根();
    let 名称 = 参数
        .first()
        .ok_or("用法：源包 详情 <名称>")?;
    let 目录 = 根.join(名称);
    let (名, 版本, 入口, 权限) = super::读清单完整(&目录)
        .map_err(|_| format!("没装「{}」（安装根：{}）", 名称, 根.display()))?;
    println!("名称：{}", 名);
    println!("版本：{}", 版本);
    println!("入口：{}", 入口);
    println!("位置：{}", 目录.display());
    if !权限.is_empty() {
        println!("权限：{}", 权限.join("、"));
    }
    let 依赖列表 = super::读依赖(&目录);
    if 依赖列表.is_empty() {
        println!("依赖：（无）");
    } else {
        for (依赖名, 约束) in 依赖列表 {
            println!(
                "依赖：{} {}",
                依赖名,
                if 约束.trim().is_empty() {
                    "（任意版本）"
                } else {
                    &约束
                }
            );
        }
    }
    Ok(())
}

/// `源包 缓存`：看/清下载缓存（对应 pip cache）。
pub fn 缓存(参数: &[String]) -> Result<(), String> {
    // 用「真的能用」的目录：配置里那个建不出来时会自动换，这里必须显示换到哪了。
    let 目录 = 配置::准备缓存();
    let 清除 = 参数
        .first()
        .map(|s| s == "清除" || s == "清理" || s == "clean")
        .unwrap_or(false);
    if 清除 {
        let mut 个数 = 0usize;
        let mut 字节 = 0usize;
        if let Ok(条目在) = std::fs::read_dir(&目录) {
            for 项 in 条目在.flatten() {
                let 路径 = 项.path();
                let 大小 = 项.metadata().map(|m| m.len()).unwrap_or(0);
                if 路径.is_file() && std::fs::remove_file(&路径).is_ok() {
                    个数 += 1;
                    字节 += 大小 as usize;
                }
            }
        }
        println!("已清理缓存：{} 个文件，{} 字节", 个数, 字节);
        return Ok(());
    }
    println!("缓存目录：{}", 目录.display());
    let mut 个数 = 0usize;
    let mut 字节 = 0usize;
    if let Ok(条目在) = std::fs::read_dir(&目录) {
        let mut 名单: Vec<(String, u64)> = Vec::new();
        for 项 in 条目在.flatten() {
            if !项.path().is_file() {
                continue;
            }
            let 大小 = 项.metadata().map(|m| m.len()).unwrap_or(0);
            字节 += 大小 as usize;
            个数 += 1;
            名单.push((项.file_name().to_string_lossy().to_string(), 大小));
        }
        名单.sort();
        for (名, 大小) in 名单 {
            println!("  {}（{} 字节）", 名, 大小);
        }
    }
    println!("共 {} 个文件，{} 字节", 个数, 字节);
    Ok(())
}

/// `源包 配置`：看/设配置（对应 pip config）。
pub fn 配置(参数: &[String]) -> Result<(), String> {
    let 可用键 = ["索引地址", "缓存目录", "信任主机"];
    if 参数.is_empty() {
        println!("配置文件：{}", 配置::配置路径().display());
        let 项 = 配置::读配置();
        if 项.is_empty() {
            println!("（还没有配置）");
        }
        for (键, 值) in 项 {
            println!("{} = {}", 键, 值);
        }
        if let Some(地址) = 配置::取配置项("索引地址") {
            println!("索引地址 = {}", 地址);
        }
        println!();
        println!("当前索引地址：{}", 配置::索引地址());
        return Ok(());
    }
    if 参数[0] == "清除" || 参数[0] == "删除" {
        let 键 = 参数.get(1).ok_or("用法：源包 配置 清除 <键>")?;
        if 配置::删配置项(键)? {
            println!("已删除配置：{}", 键);
        } else {
            println!("没有这一项：{}", 键);
        }
        return Ok(());
    }
    let 键 = 参数[0].as_str();
    if !可用键.contains(&键) {
        return Err(format!(
            "不知道这个配置项：{}（可用：{}）",
            键,
            可用键.join("、")
        ));
    }
    let 值 = 参数.get(1).ok_or("用法：源包 配置 <键> <值>")?;
    配置::设配置项(键, 值)?;
    println!("已设置 {} = {}", 键, 值.trim());
    Ok(())
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 选项能解析() {
        let 参数: Vec<String> = ["安装", "汉字数字", "索引地址", "http://1.2.3.4:8080/simple", "升级"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let 选项 = 解析选项(&参数[1..]).unwrap();
        assert_eq!(选项.位置, vec!["汉字数字".to_string()]);
        assert_eq!(选项.索引.as_deref(), Some("http://1.2.3.4:8080/simple"));
        assert!(选项.升级);
        assert!(!选项.不装依赖);
    }

    #[test]
    fn 短选项不再认() {
        // `-i` 这种英文短选项已经去掉了，必须报错并提示改用中文名。
        let 参数: Vec<String> = ["-i", "http://a/simple"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let 错 = 解析选项(&参数).unwrap_err();
        assert!(错.contains("不认识的选项"), "实际：{}", 错);
        assert!(错.contains("索引地址"), "提示里应当有中文名：{}", 错);
    }

    #[test]
    fn 默认索引地址是回环() {
        // 默认地址指向本机 源包库 的默认端口，回环地址不该触发明文提示。
        let 默认 = 配置::默认索引地址();
        assert!(默认.starts_with("http://127.0.0.1:"), "实际：{}", 默认);
        assert!(默认.ends_with("/simple"), "实际：{}", 默认);
        assert!(
            默认.contains(&配置::默认端口.to_string()),
            "实际：{}",
            默认
        );
    }

    #[test]
    fn 长选项能带等号() {
        let 参数: Vec<String> = ["--索引地址=http://a/simple", "不装依赖"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let 选项 = 解析选项(&参数).unwrap();
        assert_eq!(选项.索引.as_deref(), Some("http://a/simple"));
        assert!(选项.不装依赖);
    }

    #[test]
    fn 不认识的选项要报错() {
        let 参数: Vec<String> = vec!["--瞎写".to_string()];
        assert!(解析选项(&参数).is_err());
    }
}
