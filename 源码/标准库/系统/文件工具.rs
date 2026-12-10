// -- 文件操作工具（shutil 轻量） ------------------------------------------

/// 复制一个文件（`copy`）。
use super::*;
pub(crate) fn 文件工具_复制(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 字符串(&实参, 0)?;
    let 目标缓冲 = 字符串(&实参, 1)?;
    std::fs::copy(&来源值, &目标缓冲).map_err(|e| {
        运行时错误::新建("OSError", format!("复制文件 “{}” 失败：{}", 来源值, e.kind()))
    })?;
    Ok(值::空)
}

/// 复制一个文件到目录里（`copy2` 的轻量版，保留文件名）。
pub(crate) fn 文件工具_复制到(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 字符串(&实参, 0)?;
    let 目标缓冲目录 = 字符串(&实参, 1)?;
    let 名称 = std::path::Path::new(&来源值)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    let 目标缓冲 = std::path::Path::new(&目标缓冲目录).join(名称);
    std::fs::copy(&来源值, &目标缓冲).map_err(|e| {
        运行时错误::新建("OSError", format!("复制文件 “{}” 失败：{}", 来源值, e.kind()))
    })?;
    Ok(文本值(目标缓冲.to_string_lossy().into_owned()))
}

/// 递归复制目录（`copytree`）。
pub(crate) fn 文件工具_复制树(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 字符串(&实参, 0)?;
    let 目标缓冲 = 字符串(&实参, 1)?;
    let 来源指针 = std::path::Path::new(&来源值);
    let 目标指针 = std::path::Path::new(&目标缓冲);
    if 目标指针.exists() {
        return Err(运行时错误::新建(
            "OSError",
            format!("目录 “{}” 已经存在", 目标缓冲),
        ));
    }
    if !来源指针.is_dir() {
        return Err(运行时错误::新建(
            "OSError",
            format!("源 “{}” 不是目录", 来源值),
        ));
    }
    文件工具_复制树遍历(来源指针, 目标指针)?;
    Ok(文本值(目标缓冲))
}

/// 递归复制目录的内部实现。
pub(crate) fn 文件工具_复制树遍历(来源值: &std::path::Path, 目标缓冲: &std::path::Path) -> Result<(), 运行时错误> {
    std::fs::create_dir_all(目标缓冲).map_err(|e| {
        运行时错误::新建("OSError", format!("创建目录 “{}” 失败：{}", 目标缓冲.display(), e.kind()))
    })?;
    let entries = std::fs::read_dir(来源值).map_err(|e| {
        运行时错误::新建("OSError", format!("读取目录 “{}” 失败：{}", 来源值.display(), e.kind()))
    })?;
    for 条目 in entries.flatten() {
        let from = 条目.path();
        let 终点 = 目标缓冲.join(条目.file_name());
        if from.is_dir() {
            文件工具_复制树遍历(&from, &终点)?;
        } else {
            std::fs::copy(&from, &终点).map_err(|e| {
                运行时错误::新建("OSError", format!("复制文件 “{}” 失败：{}", from.display(), e.kind()))
            })?;
        }
    }
    Ok(())
}

/// 递归删除目录（`rmtree`）。
pub(crate) fn 文件工具_删树(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 目标 = 字符串(&实参, 0)?;
    let p = std::path::Path::new(&目标);
    if !p.exists() {
        return Err(运行时错误::新建(
            "OSError",
            format!("目录 “{}” 不存在", 目标),
        ));
    }
    文件工具_删树遍历(p)?;
    Ok(值::空)
}

/// 递归删除目录的内部实现。
pub(crate) fn 文件工具_删树遍历(p: &std::path::Path) -> Result<(), 运行时错误> {
    if p.is_dir() {
        let entries = std::fs::read_dir(p).map_err(|e| {
            运行时错误::新建("OSError", format!("读取目录 “{}” 失败：{}", p.display(), e.kind()))
        })?;
        for 条目 in entries.flatten() {
            文件工具_删树遍历(&条目.path())?;
        }
        std::fs::remove_dir_all(p).map_err(|e| {
            运行时错误::新建("OSError", format!("删除目录 “{}” 失败：{}", p.display(), e.kind()))
        })?;
    } else {
        std::fs::remove_file(p).map_err(|e| {
            运行时错误::新建("OSError", format!("删除文件 “{}” 失败：{}", p.display(), e.kind()))
        })?;
    }
    Ok(())
}

/// 移动文件或目录（`move`）。
pub(crate) fn 文件工具_移动(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源值 = 字符串(&实参, 0)?;
    let 目标缓冲 = 字符串(&实参, 1)?;
    let 目标指针 = std::path::Path::new(&目标缓冲);
    let 目标 = if 目标指针.is_dir() {
        let 名称 = std::path::Path::new(&来源值)
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_default();
        目标指针.join(名称)
    } else {
        目标指针.to_path_buf()
    };
    std::fs::rename(&来源值, &目标).map_err(|e| {
        运行时错误::新建("OSError", format!("移动 “{}” 失败：{}", 来源值, e.kind()))
    })?;
    Ok(文本值(目标.to_string_lossy().into_owned()))
}

/// 查询磁盘容量的系统调用（Windows）。
#[cfg(windows)]
mod 磁盘信息 {
    #[repr(C)]
    pub struct 可用空间 {
        pub 空闲给用户: u64,
        pub 总容量: u64,
        pub 总空闲: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            目录: *const u16,
            空闲给用户: *mut u64,
            总容量: *mut u64,
            总空闲: *mut u64,
        ) -> i32;
    }

    pub fn 查(路径: &str) -> Option<(u64, u64, u64)> {
        let 宽: Vec<u16> = 路径.encode_utf16().chain(std::iter::once(0)).collect();
        let mut 空闲给用户: u64 = 0;
        let mut 总容量: u64 = 0;
        let mut 总空闲: u64 = 0;
        let 成功 = unsafe {
            GetDiskFreeSpaceExW(宽.as_ptr(), &mut 空闲给用户, &mut 总容量, &mut 总空闲)
        };
        if 成功 == 0 {
            None
        } else {
            Some((总容量, 总容量 - 空闲给用户, 空闲给用户))
        }
    }
}

/// 磁盘占用（`disk_usage`）：返回 `{"总": 字节, "已用": 字节, "空闲": 字节}`。
pub(crate) fn 文件工具_磁盘用量(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = if 实参.is_empty() {
        ".".to_string()
    } else {
        字符串(&实参, 0)?
    };
    #[cfg(windows)]
    {
        // 给目录本身不一定能查到（比如网络路径），退到盘符根。
        let 试 = if std::path::Path::new(&路径).is_dir() {
            路径.clone()
        } else {
            ".".to_string()
        };
        if let Some((总, 已用, 空闲)) = 磁盘信息::查(&试).or_else(|| 磁盘信息::查(".")) {
            let mut d = crate::值模块::字典::新建();
            d.插入(文本值("总"), 值::整数(总 as i64));
            d.插入(文本值("已用"), 值::整数(已用 as i64));
            d.插入(文本值("空闲"), 值::整数(空闲 as i64));
            return Ok(值::新建字典(d));
        }
    }
    Err(运行时错误::新建(
        "OSError",
        format!("查不到 {} 所在磁盘的容量", 路径),
    ))
}

/// 路径是否存在。
pub(crate) fn 文件工具_存在(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).exists()))
}

/// 是不是目录。
pub(crate) fn 文件工具_是目录(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).is_dir()))
}

/// 是不是文件。
pub(crate) fn 文件工具_是文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let p = 字符串(&实参, 0)?;
    Ok(值::布尔(std::path::Path::new(&p).is_file()))
}

/// shutil.which：在 PATH 里找可执行文件；找不到返回空值。
pub(crate) fn 文件工具_哪个(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名 = 字符串(&实参, 0)?;
    let 直接 = std::path::Path::new(&名);
    if 名.contains('/') || 名.contains('\\') {
        return Ok(if 直接.is_file() {
            文本值(名)
        } else {
            值::空
        });
    }
    let 候选: Vec<String> = if cfg!(windows) && 直接.extension().is_none() {
        vec![
            名.clone(),
            format!("{}.exe", 名),
            format!("{}.bat", 名),
            format!("{}.cmd", 名),
        ]
    } else {
        vec![名.clone()]
    };
    if let Some(路径串) = std::env::var_os("PATH") {
        for 目录 in std::env::split_paths(&路径串) {
            for 项 in &候选 {
                let p = 目录.join(项);
                if p.is_file() {
                    return Ok(文本值(p.display().to_string()));
                }
            }
        }
    }
    Ok(值::空)
}

/// os.path.samefile：两个路径是不是同一个文件（不存在时返回假）。
pub(crate) fn 文件工具_同一文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 甲 = 字符串(&实参, 0)?;
    let 乙 = 字符串(&实参, 1)?;
    let (甲, 乙) = (std::path::Path::new(&甲), std::path::Path::new(&乙));
    if !甲.exists() || !乙.exists() {
        return Ok(值::布尔(false));
    }
    match (甲.canonicalize(), 乙.canonicalize()) {
        (Ok(a), Ok(b)) => Ok(值::布尔(a == b)),
        _ => Ok(值::布尔(false)),
    }
}

pub(crate) fn 建文件工具() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("复制", "copy", 文件工具_复制)
        .函数("复制到", "copy2", 文件工具_复制到)
        .函数("复制目录", "copytree", 文件工具_复制树)
        .函数("删除目录", "rmtree", 文件工具_删树)
        .函数("移动", "move", 文件工具_移动)
        .函数("磁盘占用", "disk_usage", 文件工具_磁盘用量)
        .函数("存在", "exists", 文件工具_存在)
        .函数("是目录", "isdir", 文件工具_是目录)
        .函数("是文件", "isfile", 文件工具_是文件)
        .函数("哪个", "which", 文件工具_哪个)
        .函数("同一文件", "samefile", 文件工具_同一文件);
    b.完成("文件工具")
}
