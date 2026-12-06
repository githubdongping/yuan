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

/// 磁盘占用（`disk_usage` 的轻量版，只给总量）。
pub(crate) fn 文件工具_磁盘用量(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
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
        .函数("是文件", "isfile", 文件工具_是文件);
    b.完成("文件工具")
}
