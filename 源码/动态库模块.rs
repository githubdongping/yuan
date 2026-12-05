// 动态库（ctypes 式 FFI 子集）
//
// 目标：不引入 libffi、不依赖 C 头文件，直接按名字加载系统动态库并调用其中的
// 函数。窄 ABI v1 只承诺「整数/指针参数 + 整数返回值」，够用即可——
// 调 `kernel32!GetTickCount`、`Sleep`、`msgbox` 一类系统函数是验收标准。
//
// 局限（与 `架构/契约/窄ABI-v1.md` 一致）：
// - 参数最多 4 个，全部按 64 位整数/指针传递（浮点、结构体、回调暂不支持）；
// - 返回值按 64 位整数取，调用方自行截断（如 u32 的 GetTickCount）；
// - 文本参数按 UTF-8 传 `*const u8`（Win32 的 `*W` 双字节函数需自己转）；
// - 目前只有 Windows 实现，其它平台返回「本平台暂不支持动态库」。

#[cfg(windows)]
mod 动态库平台 {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(路径: *const u16) -> isize;
        fn GetProcAddress(库: isize, 名称: *const u8) -> isize;
        fn FreeLibrary(库: isize) -> i32;
    }

    pub fn 加载(路径: &str) -> Result<isize, String> {
        let 宽 = super::宽路径(路径);
        let 句柄 = unsafe { LoadLibraryW(宽.as_ptr()) };
        if 句柄 == 0 {
            Err(format!("LoadLibraryW 失败（错误码 {}）", std::io::Error::last_os_error()))
        } else {
            Ok(句柄)
        }
    }

    pub fn 取地址(库: isize, 名称: &str) -> Result<isize, String> {
        let mut 字节 = 名称.as_bytes().to_vec();
        字节.push(0);
        let 地址 = unsafe { GetProcAddress(库, 字节.as_ptr()) };
        if 地址 == 0 {
            Err("GetProcAddress 返回空（函数不存在或名字拼写不对）".to_string())
        } else {
            Ok(地址)
        }
    }

    pub fn 卸载(库: isize) -> bool {
        unsafe { FreeLibrary(库) != 0 }
    }
}

#[cfg(not(windows))]
mod 动态库平台 {
    pub fn 加载(_路径: &str) -> Result<isize, String> {
        Err("本平台暂不支持动态库（当前只有 Windows 实现）".to_string())
    }
    pub fn 取地址(_库: isize, _名称: &str) -> Result<isize, String> {
        Err("本平台暂不支持动态库（当前只有 Windows 实现）".to_string())
    }
    pub fn 卸载(_库: isize) -> bool {
        false
    }
}

/// 把文本路径转成 UTF-16 宽字符串（Windows 使用 `*W` 族 API）。
fn 宽路径(路径: &str) -> Vec<u16> {
    let mut 结果: Vec<u16> = 路径.encode_utf16().collect();
    结果.push(0);
    结果
}

/// 取字典字段：只接受字典，缺键报类型错误。
fn 字典字段(形参: &值, 键: &str) -> Result<值, 运行时错误> {
    match 形参 {
        值::字典(d) => d
            .borrow()
            .取(&文本值(键))
            .cloned()
            .ok_or_else(|| 运行时错误::新建("TypeError", format!("动态库句柄缺少字段「{}」", 键))),
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("动态库句柄必须是字典，却得到 {}", 其他.类型名()),
        )),
    }
}

/// 打开动态库：返回 `{名称, 句柄}`。
fn 动态库_打开(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 字符串(&实参, 0)?;
    let 句柄 = 动态库平台::加载(&路径)
        .map_err(|e| 运行时错误::新建("OSError", format!("无法打开动态库「{}」：{}", 路径, e)))?;
    let mut 字典值 = 字典::新建();
    字典值.插入(文本值("名称"), 文本值(路径.clone()));
    字典值.插入(文本值("句柄"), 值::整数(句柄 as i64));
    Ok(值::新建字典(字典值))
}

/// 关闭动态库。
fn 动态库_关闭(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 库 = 字典字段(&取实参(&实参, 0)?, "句柄")?;
    if let 值::整数(句柄) = 库 {
        动态库平台::卸载(句柄 as isize);
    }
    Ok(值::空)
}

/// 取函数地址：返回 `{库, 名字, 地址}`。
fn 动态库_取函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 库对象 = 取实参(&实参, 0)?;
    let 名称 = 字符串(&实参, 1)?;
    let 句柄 = match 字典字段(&库对象, "句柄")? {
        值::整数(v) => v as isize,
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "动态库句柄字段必须是整数".to_string(),
            ))
        }
    };
    let 地址 = 动态库平台::取地址(句柄, &名称)
        .map_err(|e| 运行时错误::新建("OSError", format!("找不到函数「{}」：{}", 名称, e)))?;
    let mut 字典值 = 字典::新建();
    字典值.插入(文本值("库"), 值::整数(句柄 as i64));
    字典值.插入(文本值("名字"), 文本值(名称));
    字典值.插入(文本值("地址"), 值::整数(地址 as i64));
    Ok(值::新建字典(字典值))
}

/// 调用动态库函数：实参按 64 位整数/指针传入，返回值取 64 位整数。
fn 动态库_调用(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数对象 = 取实参(&实参, 0)?;
    let 地址 = match 字典字段(&函数对象, "地址")? {
        值::整数(v) => v as usize,
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "动态库函数地址必须是整数".to_string(),
            ))
        }
    };
    if 地址 == 0 {
        return Err(运行时错误::新建(
            "OSError",
            "动态库函数地址为空".to_string(),
        ));
    }
    // 实参先统一转成 64 位；文本参数要额外保活字节缓冲，调用期间不能释放。
    let mut 参数 = [0usize; 4];
    let mut 保活: Vec<Vec<u8>> = Vec::new();
    for (i, v) in 实参.iter().skip(1).take(4).enumerate() {
        let 位 = match v {
            值::整数(n) => *n as usize,
            值::布尔(b) => *b as usize,
            值::空 => 0,
            值::文本(s) => {
                let mut 字节 = s.as_bytes().to_vec();
                字节.push(0);
                let 指针 = 字节.as_ptr() as usize;
                保活.push(字节);
                指针
            }
            other => {
                return Err(运行时错误::新建(
                    "TypeError",
                    format!(
                        "动态库调用的第 {} 个参数不支持类型 {}（只支持整数/布尔/文本/空值）",
                        i + 1,
                        other.类型名()
                    ),
                ))
            }
        };
        参数[i] = 位;
    }
    // SAFETY: 窄 ABI v1 约定——地址来自 GetProcAddress，签名按 Win64 调用约定
    // 以「最多 4 个整数参数、整数返回值」调用；多余参数寄存器被调用方忽略。
    let 函数指针: extern "system" fn(usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(地址) };
    let 结果 = 函数指针(参数[0], 参数[1], 参数[2], 参数[3]);
    drop(保活);
    Ok(值::整数(结果 as i64))
}

fn 建动态库() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("打开", "open", 动态库_打开)
        .函数("关闭", "close", 动态库_关闭)
        .函数("取函数", "get_function", 动态库_取函数)
        .函数("调用", "call", 动态库_调用);
    b.完成("动态库")
}
