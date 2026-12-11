//! `归档` 包：`tar` 归档的读写（不压缩，对应 CPython `tarfile` 的子集）。
//!
//! - `打包(目录, 归档路径)`：把一个目录树打成 `tar`；
//! - `解包(归档路径, 目标目录)`：把 `tar` 解到指定目录（会自动建目录）；
//! - `列出(归档路径)`：列出归档里的成员，每项是
//!   `{ "名称": …, "字节": …, "类型": "文件" | "目录" }`。
//!
//! 与 CPython 的差别：只支持 ustar 格式、普通文件与目录；没有符号链接/硬链接、
//! 没有权限位保留、没有 `.tar.gz` 之类的压缩（要压缩可以先用 `压缩` 包再打 tar）。

use super::*;

const 块大小: usize = 512;

fn 八进制字段(值: u64, 宽: usize) -> Vec<u8> {
    // 标准 tar 字段：宽 - 1 位八进制 + 结尾 NUL。
    let 文本 = format!("{:0width$o}", 值, width = 宽 - 1);
    let mut 结果 = 文本.into_bytes();
    结果.truncate(宽 - 1);
    结果.push(0);
    结果
}

fn 读八进制(字段: &[u8]) -> u64 {
    let mut 值 = 0u64;
    for b in 字段 {
        if *b == 0 || *b == b' ' {
            continue;
        }
        if (b'0'..=b'7').contains(b) {
            值 = 值 * 8 + (*b - b'0') as u64;
        }
    }
    值
}

fn 写头部(名称: &str, 字节数: u64, 是目录: bool) -> Vec<u8> {
    let mut 头 = vec![0u8; 块大小];
    let 名 = 名称.as_bytes();
    let 取 = 名.len().min(100);
    头[..取].copy_from_slice(&名[..取]);
    头[100..108].copy_from_slice(&八进制字段(if 是目录 { 0o755 } else { 0o644 }, 8));
    头[108..116].copy_from_slice(&八进制字段(0, 8));
    头[116..124].copy_from_slice(&八进制字段(0, 8));
    头[124..136].copy_from_slice(&八进制字段(if 是目录 { 0 } else { 字节数 }, 12));
    头[136..148].copy_from_slice(&八进制字段(0, 12));
    头[148..156].copy_from_slice(&八进制字段(0, 8));
    头[156] = if 是目录 { b'5' } else { b'0' };
    头[257..263].copy_from_slice(b"ustar\0");
    头[263..265].copy_from_slice(b"00");
    // 校验和：先把位置填成空格，算完再写回。
    for b in 头.iter_mut().take(156).skip(148) {
        *b = b' ';
    }
    let 和: u64 = 头.iter().map(|b| *b as u64).sum();
    头[148..156].copy_from_slice(&八进制字段(和, 8));
    头
}

fn 收集文件(根: &std::path::Path, 当前: &std::path::Path, 前缀: &str, 结果: &mut Vec<(String, std::path::PathBuf, bool)>) {
    let 项 = match std::fs::read_dir(当前) {
        Ok(项) => 项,
        Err(_) => return,
    };
    let mut 列表: Vec<_> = 项.filter_map(|e| e.ok()).collect();
    列表.sort_by_key(|e| e.file_name());
    for 项 in 列表 {
        let 路径 = 项.path();
        let 名 = 项.file_name().to_string_lossy().to_string();
        let 归档名 = if 前缀.is_empty() {
            名.clone()
        } else {
            format!("{前缀}/{名}")
        };
        if 名 == "__源缓存__" {
            continue;
        }
        if 路径.is_dir() {
            结果.push((format!("{归档名}/"), 路径.clone(), true));
            收集文件(根, &路径, &归档名, 结果);
        } else {
            结果.push((归档名, 路径, false));
        }
    }
    let _ = 根;
}

fn 打包(目录: &str, 归档: &str) -> Result<usize, 运行时错误> {
    let 根 = std::path::Path::new(目录);
    if !根.is_dir() {
        return Err(运行时错误::新建(
            "FileNotFoundError",
            format!("归档：目录不存在：{目录}"),
        ));
    }
    let mut 成员 = Vec::new();
    收集文件(根, 根, "", &mut 成员);
    let mut 输出: Vec<u8> = Vec::new();
    for (归档名, 路径, 是目录) in &成员 {
        if *是目录 {
            输出.extend_from_slice(&写头部(归档名, 0, true));
            continue;
        }
        let 数据 = std::fs::read(路径).map_err(|e| {
            运行时错误::新建("OSError", format!("归档：读不了 {}：{}", 路径.display(), e))
        })?;
        输出.extend_from_slice(&写头部(归档名, 数据.len() as u64, false));
        输出.extend_from_slice(&数据);
        let 余 = 数据.len() % 块大小;
        if 余 != 0 {
            输出.extend(std::iter::repeat(0u8).take(块大小 - 余));
        }
    }
    输出.extend(std::iter::repeat(0u8).take(块大小 * 2));
    std::fs::write(归档, &输出).map_err(|e| {
        运行时错误::新建("OSError", format!("归档：写不了 {归档}：{e}"))
    })?;
    Ok(成员.len())
}

fn 成员表(数据: &[u8]) -> Vec<(String, u64, bool, usize)> {
    let mut 结果 = Vec::new();
    let mut 位置 = 0usize;
    let mut 覆盖名: Option<String> = None;
    while 位置 + 块大小 <= 数据.len() {
        let 头 = &数据[位置..位置 + 块大小];
        if 头.iter().all(|b| *b == 0) {
            break;
        }
        let 名结束 = 头[..100].iter().position(|b| *b == 0).unwrap_or(100);
        let mut 名称 = String::from_utf8_lossy(&头[..名结束]).to_string();
        let 前缀结束 = 头[345..500].iter().position(|b| *b == 0).unwrap_or(155);
        if 前缀结束 > 0 {
            let 前缀 = String::from_utf8_lossy(&头[345..345 + 前缀结束]).to_string();
            if !前缀.trim().is_empty() {
                名称 = format!("{前缀}/{名称}");
            }
        }
        let 字节数 = 读八进制(&头[124..136]);
        let 类型 = 头[156];
        let 数据起 = 位置 + 块大小;
        let 增 = ((字节数 as usize) + 块大小 - 1) / 块大小 * 块大小;
        // PAX 扩展头（`x` 单个、`g` 全局）与 GNU 长名字段（`L`）：只用来改下一个成员的名字。
        if 类型 == b'x' || 类型 == b'L' {
            let 尾 = (数据起 + 字节数 as usize).min(数据.len());
            let 段 = &数据[数据起..尾];
            if 类型 == b'L' {
                let 结 = 段.iter().position(|b| *b == 0).unwrap_or(段.len());
                覆盖名 = Some(String::from_utf8_lossy(&段[..结]).to_string());
            } else {
                let 文本 = String::from_utf8_lossy(段).to_string();
                for 行 in 文本.split('\n') {
                    if let Some(值部) = 行.split_once(" path=") {
                        覆盖名 = Some(值部.1.to_string());
                    } else if let Some(值部) = 行.split_once("path=") {
                        if 行.starts_with("path=") {
                            覆盖名 = Some(值部.1.to_string());
                        }
                    }
                }
            }
            位置 = 数据起 + 增;
            continue;
        }
        if 类型 == b'g' {
            位置 = 数据起 + 增;
            continue;
        }
        if let Some(名) = 覆盖名.take() {
            名称 = 名;
        }
        let 是目录 = 类型 == b'5' || 名称.ends_with('/');
        结果.push((名称, 字节数, 是目录, 数据起));
        位置 = 数据起 + 增;
    }
    结果
}

fn 解包(归档: &str, 目标: &str) -> Result<usize, 运行时错误> {
    let 数据 = std::fs::read(归档).map_err(|e| {
        运行时错误::新建("OSError", format!("归档：打不开 {归档}：{e}"))
    })?;
    let 成员 = 成员表(&数据);
    let 根 = std::path::Path::new(目标);
    std::fs::create_dir_all(根).map_err(|e| {
        运行时错误::新建("OSError", format!("归档：建不了目录 {目标}：{e}"))
    })?;
    let mut 个数 = 0usize;
    for (名称, 字节数, 是目录, 数据起) in &成员 {
        let 相对 = 名称.trim_end_matches('/');
        if 相对.contains("..") {
            return Err(运行时错误::新建(
                "ValueError",
                format!("归档：成员名里有 “..”，拒绝解包：{名称}"),
            ));
        }
        let 路径 = 根.join(相对.replace('/', std::path::MAIN_SEPARATOR_STR));
        if *是目录 {
            std::fs::create_dir_all(&路径).map_err(|e| {
                运行时错误::新建("OSError", format!("归档：建不了目录 {}：{e}", 路径.display()))
            })?;
            continue;
        }
        if let Some(父) = 路径.parent() {
            let _ = std::fs::create_dir_all(父);
        }
        let 尾 = (*数据起 + *字节数 as usize).min(数据.len());
        std::fs::write(&路径, &数据[*数据起..尾]).map_err(|e| {
            运行时错误::新建("OSError", format!("归档：写不了 {}：{e}", 路径.display()))
        })?;
        个数 += 1;
    }
    Ok(个数)
}

pub(crate) fn 归档_打包(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目录 = 字符串(&实参, 0)?;
    let 归档 = 字符串(&实参, 1)?;
    let 个数 = 打包(&目录, &归档)?;
    Ok(值::整数(个数 as i64))
}

pub(crate) fn 归档_解包(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 归档 = 字符串(&实参, 0)?;
    let 目标 = 字符串(&实参, 1)?;
    let 个数 = 解包(&归档, &目标)?;
    Ok(值::整数(个数 as i64))
}

pub(crate) fn 归档_列出(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 归档 = 字符串(&实参, 0)?;
    let 数据 = std::fs::read(&归档).map_err(|e| {
        运行时错误::新建("OSError", format!("归档：打不开 {归档}：{e}"))
    })?;
    let mut 结果 = Vec::new();
    for (名称, 字节数, 是目录, _) in 成员表(&数据) {
        let mut d = crate::值模块::字典::新建();
        d.插入(值::文本("名称".into()), 文本值(&名称));
        d.插入(值::文本("字节".into()), 值::整数(字节数 as i64));
        d.插入(
            值::文本("类型".into()),
            文本值(if 是目录 { "目录" } else { "文件" }),
        );
        结果.push(值::字典(Rc::new(RefCell::new(d))));
    }
    Ok(值::列表(Rc::new(RefCell::new(结果))))
}

pub(crate) fn 建归档() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打包", "pack", 归档_打包)
        .函数("解包", "unpack", 归档_解包)
        .函数("列出", "list", 归档_列出);
    b.完成("归档")
}
