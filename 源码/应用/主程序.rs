//! 命令行入口 —— 对应 CPython 的 `Modules/main.c`。
//!
//! 用法：
//! ```文本错误
//! 源语言 文件.y            运行脚本
//! 源语言 -c "打印(1)"       执行一段代码
//! 源语言                   进入交互式解释器
//! 源语言 --反汇编 文件.py    打印字节码
//! ```

use std::io::{self, IsTerminal, Read, Seek, SeekFrom, Write};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use yuanyu::类型检查::模式;
use yuanyu::值模块::值;

/// 打包进可执行文件尾部的魔数。
const 打包魔数: &[u8; 8] = b"YYUEXE01";
/// 尾部结构：魔数(8) + 负载长度(8) + 魔数(8)。
const 打包尾长: u64 = 24;

/// 类型检查模式：0 关闭 / 1 警告 / 2 错误。
///
/// 用原子量而不是层层传参：编译入口有好几个（脚本、`-c`、交互、打包产物），
/// 逐个加参数只会把噪音散到所有调用点。
// ---- 宿主符号表 ----------------------------------------------------------
//
// 生成的 exe 不重新链接，而是**复用宿主 `源语言.exe` 的整个运行时**。
// 它要保持与宿主相同的 ImageBase，于是可以直接 `call` 宿主里的函数 ——
// 前提是打包器能知道「函数名 → 地址」。办法是让宿主自己带一张表：
// 把函数指针塞进一个自定义节区 `.yysym`，打包器读自己的文件就能查到地址。
// 比导出表简单：不需要 `.def`、不需要链接器配合。

#[repr(C)]
pub struct 符号项 {
    /// 定长名字（最长 31 字节 + 结尾 0）。
    pub 名称: [u8; 32],
    /// 函数在映像里的**虚拟地址**（不是 RVA）。
    ///
    /// 这里存**指针**而不是 `usize`：常量求值阶段不允许把指针转成整数
    /// （`pointers cannot be cast to integers during const 求值`），
    /// 而指针本身作为静态初值是允许的，链接器会把它重定位成最终地址。
    pub 地址: *const (),
}

// 裸指针不是 `Sync`，但这张表在运行时只读，打包器也只从文件里读字节。
unsafe impl Sync for 符号项 {}

const fn 符号名(s: &str) -> [u8; 32] {
    let mut 输出 = [0u8; 32];
    let b = s.as_bytes();
    let n = if b.len() < 32 { b.len() } else { 31 };
    let mut i = 0;
    while i < n {
        输出[i] = b[i];
        i += 1;
    }
    输出
}

/// 把一个整数打到标准输出（生成的原生 exe 用它看结果）。
#[no_mangle]
pub extern "C" fn yuanyu_print_i64(v: i64) {
    use std::io::Write;
    let mut 输出 = std::io::stdout();
    let _ = writeln!(输出, "{}", v);
    let _ = 输出.flush();
}

/// 结束进程，返回码来自 `rcx`。
#[no_mangle]
pub extern "C" fn yuanyu_exit(代码值: i32) -> ! {
    std::process::exit(代码值)
}

/// 原生程序的跳板。
///
/// 打包器会把「生成代码的入口地址」写进 `.yyslot` 节的这个槽；
/// 普通 `源语言.exe` 里它恒为 0，于是 `main` 照常干活。
///
/// 为什么不在 PE 入口点上做手脚？因为 `mainCRTStartup` 还要初始化 CRT
/// （堆、TLS、C 初始化函数、安全 cookie），那之后 `std` 才可用。
/// 直接抢入口 = 在 CRT 没初始化时去调 Rust 函数，必然崩。
/// 让 `main` 开头转过去，CRT 与 `std` 都已经就绪。
// 这两个节只对 PE 有意义（`--原生exe` 在宿主 exe 的末尾追加节区、回填跳板）。
// 其它平台没有这个机制，也不能用 `.yyslot` 这种节名：Mach-O 要求「段,节」两段式
// （`__TEXT,__cstring`），ELF 也不认这种名字，所以属性按平台门控。
#[used]
#[no_mangle]
#[cfg_attr(windows, link_section = ".yyslot")]
pub static yuanyu_native_entry: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[used]
#[no_mangle]
#[cfg_attr(windows, link_section = ".yysym")]
pub static yuanyu_symbols: [符号项; 2] = [
    符号项 { 名称: 符号名("源语言_打印整数"), 地址: yuanyu_print_i64 as *const () },
    符号项 { 名称: 符号名("源语言_退出"), 地址: yuanyu_exit as *const () },
];

/// 读宿主自己的 `.yysym`，得到「符号名 → 虚拟地址」。
fn 读取符号(缓冲: &[u8], 可执行头值: &yuanyu::可执行文件::可执行文件布局) -> Result<std::collections::HashMap<String, u64>, String> {
    let (_, 数据) = yuanyu::可执行文件::找节区(缓冲, 可执行头值, ".yysym")
        .ok_or_else(|| "宿主 exe 里没有 .yysym 节（符号表没链进去）".to_string())?;
    let mut 输出 = std::collections::HashMap::new();
    let mut i = 0;
    while i + 40 <= 数据.len() {
        let 原文 = &数据[i..i + 32];
        let 结束 = 原文.iter().position(|&c| c == 0).unwrap_or(32);
        let 名称 = String::from_utf8_lossy(&原文[..结束]).to_string();
        let 地址值 = u64::from_le_bytes(数据[i + 32..i + 40].try_into().unwrap());
        if !名称.is_empty() {
            输出.insert(名称, 地址值);
        }
        i += 40;
    }
    Ok(输出)
}

/// `--原生` 开关：打开后不跑解释器，而是把可原生编译的函数编译成机器码。
static 原生模式开关: AtomicBool = AtomicBool::new(false);

/// `--调试` 开关：打开后 VM 在主循环里挂上调试器钩子。
static 调试模式开关: AtomicBool = AtomicBool::new(false);

/// `--兼容英文` 开关：**默认关**。
///
/// 默认纯中文——库的命名空间里只有中文名，不写英文别名。
/// 打开后允许 `数学.sqrt` 这种英文写法，用于兼容第三方 Python 代码。
static 英文别名开关: AtomicBool = AtomicBool::new(false);

fn 英文别名模式() -> bool {
    // 全面汉化：运行时的英文名回退已退休，这个开关永远返回否。
    let _ = 英文别名开关.load(Ordering::Relaxed);
    false
}

fn 设置英文别名模式(v: bool) {
    英文别名开关.store(v, Ordering::Relaxed);
}

fn 调试模式() -> bool {
    调试模式开关.load(Ordering::Relaxed)
        || std::env::var("源语言调试")
            .map(|v| !v.is_empty() && v != "0")
            .unwrap_or(false)
}

fn 设置调试模式(v: bool) {
    调试模式开关.store(v, Ordering::Relaxed);
}

/// 命令行给的初始断点（`--断点 12` 或 `--断点 文件:12`）。
static 断点表: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn 调试断点表() -> &'static Mutex<Vec<String>> {
    断点表.get_or_init(|| Mutex::new(Vec::new()))
}

/// 把一行断点规格解析成 `(文件, 行)`；没有文件前缀时用主文件补上。
fn 解析断点(说明: &str, main_file: &str) -> Option<(String, u32)> {
    match 说明.rsplit_once(':') {
        Some((f, l)) => l.trim().parse::<u32>().ok().map(|n| (f.trim().to_string(), n)),
        None => 说明.trim().parse::<u32>().ok().map(|n| (main_file.to_string(), n)),
    }
}

fn 原生模式() -> bool {
    原生模式开关.load(Ordering::Relaxed)
}

fn 设置原生模式(v: bool) {
    原生模式开关.store(v, Ordering::Relaxed);
}

static 类型模式开关: AtomicU8 = AtomicU8::new(0);

fn 类型模式() -> 模式 {
    match 类型模式开关.load(Ordering::Relaxed) {
        1 => 模式::警告,
        2 => 模式::错误,
        _ => 模式::关闭,
    }
}

fn 设置类型模式(m: 模式) {
    类型模式开关.store(
        match m {
            模式::关闭 => 0,
            模式::警告 => 1,
            模式::错误 => 2,
        },
        Ordering::Relaxed,
    );
}

/// 处理一个源文件。
fn 运行源码(来源: &str, 文件名值: &str, 导出值: bool) -> Result<(), i32> {
    运行源码参数(来源, 文件名值, 导出值, &[])
}

/// 是否关闭字节码缓存（环境变量 `源语言缓存=0`）。
fn 禁用缓存模式() -> bool {
    std::env::var("源语言缓存")
        .map(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"))
        .unwrap_or(false)
}

fn 缓存路径(文件名值: &str) -> Option<std::path::PathBuf> {
    let f = std::fs::canonicalize(文件名值).ok()?;
    let 目录 = f.parent()?;
    let 词干 = f.file_stem()?.to_str()?.to_string();
    Some(目录.join("__源缓存__").join(format!("{}.yc", 词干)))
}

/// 带脚本参数的版本（参数会放进全局变量 `命令行参数`）。
fn 运行源码参数(
    来源: &str,
    文件名值: &str,
    导出值: bool,
    script_args: &[String],
) -> Result<(), i32> {
    // 字节码缓存：环境变量 `源语言缓存=0` 关闭；类型检查开着时不缓存（警告会重复）。
    let 可缓存 = !禁用缓存模式() && 类型模式() == 模式::关闭;
    let 缓存路径2 = if 可缓存 {
        缓存路径(文件名值)
    } else {
        None
    };
    let 来源字节集 = 来源.as_bytes();
    let 代码值 = match &缓存路径2 {
        Some(path) => match yuanyu::字节码缓存::读缓存(path, 来源字节集) {
            Some(c) => c,
            None => match 编译源码(来源, 文件名值) {
                Ok(c) => {
                    yuanyu::字节码缓存::写缓存(path, 来源字节集, &c);
                    c
                }
                Err(e) => {
                    eprintln!("{}", e);
                    return Err(1);
                }
            },
        },
        None => match 编译源码(来源, 文件名值) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("{}", e);
                return Err(1);
            }
        },
    };
    if 导出值 {
        println!("{}", 代码值.反汇编文本());
        return Ok(());
    }
    if 原生模式() {
        return 运行原生(来源, 文件名值);
    }
    let mut 虚机 = match yuanyu::虚拟机::虚拟机::新建() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    装载扩展(&mut 虚机);
    // 默认纯中文（库里不写英文名）；`--兼容英文` 才允许英文写法。
    虚机.解释器.允许英文别名 = 英文别名模式();
    // 脚本所在目录优先作为模块搜索目录。
    if 调试模式() {
        let 说明集: Vec<String> = 调试断点表()
            .lock()
            .map(|b| b.clone())
            .unwrap_or_default();
        let mut 断点 = Vec::new();
        let mut 函数断点 = Vec::new();
        for s in &说明集 {
            // 不在末尾的「整数或 文件:行」就当成函数名断点。
            let 外观值行值 = s
                .rsplit_once(':')
                .map(|(_, l)| l.parse::<u32>().is_ok())
                .unwrap_or_else(|| s.parse::<u32>().is_ok());
            if 外观值行值 {
                if let Some((f, l)) = 解析断点(s, 文件名值) {
                    断点.push((f, l));
                }
            } else {
                函数断点.push(s.clone());
            }
        }
        虚机.启用调试(断点);
        for 名称 in 函数断点 {
            虚机.加函数断点(名称);
        }
        println!("（调试器已开启：--断点 行号 / 文件:行 / 函数名；程序里可用 调试.断点()）");
    }
    if let Some(目录) = std::path::Path::new(文件名值).parent() {
        if !目录.as_os_str().is_empty() {
            let abs = 目录.to_path_buf();
            if !虚机.解释器.脚本目录.iter().any(|d| d == &abs) {
                虚机.解释器.脚本目录.insert(0, abs);
            }
        }
    }
    // 模块元信息：主程序的 `__名称__` 是 `__主程序__`，
    // 这样 `如果 __名称__ == "__主程序__":` 这种惯用法才成立。
    {
        let mut g = 虚机.解释器.全局变量表.borrow_mut();
        g.insert(
            "__名称__".to_string(),
            值::文本(Rc::from("__主程序__")),
        );
        g.insert(
            "__文件__".to_string(),
            值::文本(Rc::from(文件名值)),
        );
        g.insert("__包名__".to_string(), 值::文本(Rc::from("")));
    }
    // 脚本参数：`命令行参数` 是一个文本列表。
    let 参数集: Vec<值> = script_args
        .iter()
        .map(|s| 值::文本(Rc::from(s.as_str())))
        .collect();
    虚机.解释器.全局变量表.borrow_mut().insert(
        "命令行参数".to_string(),
        值::新建列表(参数集),
    );
    let 结果 = match 虚机.运行代码(代码值) {
        Ok(_) => Ok(()),
        Err(e) => {
            打印运行时错误(&e);
            Err(1)
        }
    };
    // 程序结束（含 `退出()`）时，跑一遍 `退出处理.注册` 登记的清理函数。
    yuanyu::标准库::退出处理::运行全部(&mut 虚机);
    结果
}

/// `--符号表`：列出宿主 exe 里 `.yysym` 节的内容。
fn 输出符号表() -> Result<(), i32> {
    let 可执行路径 = std::env::current_exe().map_err(|e| {
        eprintln!("取不到自身路径：{}", e);
        1
    })?;
    let 缓冲 = std::fs::read(&可执行路径).map_err(|e| {
        eprintln!("读不到自身：{}", e);
        1
    })?;
    let 可执行头值 = yuanyu::可执行文件::解析为(&缓冲).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    let 符号集值 = 读取符号(&缓冲, &可执行头值).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    println!("宿主：{}", 可执行路径.display());
    println!("ImageBase = {:#x}", 可执行头值.映像基址);
    let mut 名称集: Vec<_> = 符号集值.keys().cloned().collect();
    名称集.sort();
    for n in 名称集 {
        let 可变参数 = 符号集值[&n];
        let 相对虚拟地址 = yuanyu::可执行文件::虚拟地址转相对地址(&可执行头值, 可变参数).unwrap_or(0);
        println!("  {}  VA={:#x}  RVA={:#x}", n, 可变参数, 相对虚拟地址);
    }
    Ok(())
}

/// `--对照表 [筛选]`：列出「源码名（中文）↔ 英文名」对照表。
///
/// 源码里只写中文名；英文名仅作 CPython 参考，由解释器内部按表翻译。
fn 输出名称表(过滤值: Option<&str>) {
    let mut 计数 = 0usize;
    println!("分类\t中文名\t英文名\t说明");
    for (cat, zh, en, note) in yuanyu::对照表::对照表.iter() {
        if let Some(f) = 过滤值 {
            if !cat.contains(f) && !zh.contains(f) && !en.contains(f) {
                continue;
            }
        }
        println!("{}\t{}\t{}\t{}", cat, zh, en, note);
        计数 += 1;
    }
    println!("共 {} 条", 计数);
}

/// `--原生exe`：生成一个**独立**的原生可执行文件。
///
/// 做的事和 JIT 一模一样，只是「基址」从 `VirtualAlloc` 换成了 PE 的
/// `ImageBase`：把宿主 exe 的节区原样复制、追加一节自己的机器码、
/// 把入口点指过去、关掉 ASLR 让它老老实实按 `ImageBase` 加载。
fn 打包原生(src_path: &str, out_path: &str) -> Result<(), i32> {
    use yuanyu::后端::代码生成::{编译模块, 布局};
    use yuanyu::后端::汇编::{汇编, 寄存器};

    let 来源 = match std::fs::read_to_string(src_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("读不到源文件「{}」：{}", src_path, e);
            return Err(1);
        }
    };
    let 模块 = match yuanyu::解析器::解析_源码(&来源, src_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let (native, skipped) = 编译模块(&模块);
    for (名称, why) in &skipped {
        eprintln!("跳过 {}：{}", 名称, why);
    }
    let 条目下标 = match native
        .函数
        .iter()
        .position(|f| f.元数 == 0 && (f.名称 == "主" || f.名称 == "main"))
    {
        Some(i) => i,
        None => {
            eprintln!("错误：没有无参数的 `主` 函数，原生 exe 的入口就是它");
            return Err(1);
        }
    };
    let l = match 布局(&native) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };

    // 宿主：就是自己。
    let 可执行路径 = std::env::current_exe().map_err(|e| {
        eprintln!("取不到自身路径：{}", e);
        1
    })?;
    let 主机 = std::fs::read(&可执行路径).map_err(|e| {
        eprintln!("读不到自身：{}", e);
        1
    })?;
    let mut 可执行头值 = yuanyu::可执行文件::解析为(&主机).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    let 符号集值 = 读取符号(&主机, &可执行头值).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;

    // 入口桩：`主()` → 打印结果 → 退出。
    let mut a = 汇编::新建();
    // 标准 Win64 序言。**必须要有**：进入时 rsp ≡ 8 (mod 16)，
    // 不调整就直接 call，被调函数看到的是 rsp ≡ 0，一旦它用上
    // 对齐的 SSE 指令（Rust 的 std 到处都在用）就是访问冲突。
    // 顺带留出 48 字节：32 字节影子空间 + 16 字节余量。
    a.压入(寄存器::帧指针);
    a.移动寄存器(寄存器::帧指针, 寄存器::栈指针);
    a.减立即(寄存器::栈指针, 48);
    let 调用条目 = a.调用占位();
    a.移动寄存器(寄存器::计数寄存器, 寄存器::累加寄存器);
    let 立即值打印值 = a.当前位置() + 2;
    a.移动立即64(寄存器::寄存器十, 0);
    a.调用寄存器(寄存器::寄存器十);
    a.移动立即32(寄存器::计数寄存器, 0);
    let 立即值退出值 = a.当前位置() + 2;
    a.移动立即64(寄存器::寄存器十, 0);
    a.调用寄存器(寄存器::寄存器十);
    a.空操作();
    let 桩值长度 = a.长度();
    a.补丁到(调用条目, 桩值长度 + l.偏移[条目下标]);
    let 桩值 = a.转入字节();

    let mut 代码值 = 桩值;
    代码值.extend_from_slice(&l.数据块);

    let (mut 输出, 相对虚拟地址) = match yuanyu::可执行文件::追加节区(&主机, &mut 可执行头值, ".yycod", &代码值, yuanyu::可执行文件::代码标志) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("追加节区失败：{}", e);
            return Err(1);
        }
    };
    let 秒 = 可执行头值.区段.last().cloned().expect("刚加的节区不见了");
    let 数据偏移 = 秒.原始偏移 as usize;
    let 基准 = 可执行头值.映像基址 + 相对虚拟地址 as u64;

    // 桩里两次 `call 宿主函数` 的绝对地址。
    for (位置, want) in [(立即值打印值, "源语言_打印整数"), (立即值退出值, "源语言_退出")] {
        let 可变参数 = match 符号集值.get(want) {
            Some(v) => *v,
            None => {
                eprintln!("宿主的 .yysym 里找不到符号 `{}`", want);
                return Err(1);
            }
        };
        输出[数据偏移 + 位置..数据偏移 + 位置 + 8].copy_from_slice(&可变参数.to_le_bytes());
    }
    // 模块内部跨函数调用的绝对地址。
    for &(位置, ti) in &l.修补 {
        // 注意 + stub_len：节区开头是入口桩，模块的机器码从它后面才开始。
        // 漏掉这一项的话，所有跨函数调用都会跳到节区开头（也就是桩自己），
        // 表现为「无限递归 → 栈溢出」。
        let 地址值 = 基准 + 桩值长度 as u64 + l.偏移[ti] as u64;
        let 位置值 = 数据偏移 + 桩值长度 + 位置;
        输出[位置值..位置值 + 8].copy_from_slice(&地址值.to_le_bytes());
    }
    // 把生成代码的入口写进宿主的 `.yyslot`，不改 PE 入口点：
    // CRT 照常初始化，`main` 一进去就跳到生成代码。
    let (slot, _) = match yuanyu::可执行文件::找节区(&输出, &可执行头值, ".yyslot") {
        Some(v) => v,
        None => {
            eprintln!("宿主 exe 里没有 .yyslot 节（跳板槽没链进去）");
            return Err(1);
        }
    };
    let 槽位偏移 = slot.原始偏移 as usize;
    if 槽位偏移 + 8 > 输出.len() {
        eprintln!("跳板槽超出文件范围");
        return Err(1);
    }
    输出[槽位偏移..槽位偏移 + 8].copy_from_slice(&基准.to_le_bytes());
    if let Err(e) = yuanyu::可执行文件::强制固定基址(&mut 输出) {
        eprintln!("{}", e);
        return Err(1);
    }
    if let Err(e) = std::fs::write(out_path, &输出) {
        eprintln!("写不出「{}」：{}", out_path, e);
        return Err(1);
    }

    println!("已生成原生程序：{}", out_path);
    println!("  宿主 ImageBase = {:#x}", 可执行头值.映像基址);
    println!("  新节区 .yycod  RVA = {:#x}  大小 = {} 字节", 相对虚拟地址, 代码值.len());
    println!("  跳板槽 .yyslot = {:#x}（CRT 初始化后从 main 转过去）", 基准);
    println!(
        "  原生函数 {} 个：{}",
        native.函数.len(),
        native.函数.iter().map(|f| f.名称.as_str()).collect::<Vec<_>>().join("、")
    );
    println!("  文件大小 = {} 字节（宿主 {} 字节）", 输出.len(), 主机.len());
    Ok(())
}

/// `--原生`：把整数函数编译成机器码，并与解释器对拍。
///
/// 这不是演示用的玩具 —— 它对拍的是同一个源文件：一边走字节码解释器，
/// 一边走我们自己生成的 x86-64 机器码，两边结果不一致就直接报错。
fn 运行原生(来源: &str, 文件名值: &str) -> Result<(), i32> {
    use yuanyu::后端::代码生成::{编译模块, 即时编译模块};

    let 模块 = match yuanyu::解析器::解析_源码(来源, 文件名值) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let (native, skipped) = 编译模块(&模块);
    println!("原生编译：成功 {} 个函数", native.函数.len());
    for f in &native.函数 {
        println!("  {}（{} 个参数，{} 字节机器码）", f.名称, f.元数, f.代码.len());
    }
    if !skipped.is_empty() {
        println!("跳过 {} 个（继续由解释器执行）：", skipped.len());
        for (名称, why) in &skipped {
            println!("  {}：{}", 名称, why);
        }
    }

    let 即时值 = match 即时编译模块::加载(&native) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("原生装载失败：{}", e);
            return Err(1);
        }
    };
    let 条目 = match native.函数.iter().find(|f| f.元数 == 0 && (f.名称 == "主" || f.名称 == "main")) {
        Some(f) => f.名称.clone(),
        None => {
            println!("（没有无参数的 `主` 函数，只编不跑）");
            return Ok(());
        }
    };

    let 新指针 = unsafe {
        match 即时值.取调用(&条目, &[]) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("原生调用失败：{}", e);
                return Err(1);
            }
        }
    };
    println!("原生执行 {}() = {}", 条目, 新指针);
    let 地址端口 = match 运行解释(来源, 文件名值, &条目) {
        Ok(v) => v,
        Err(代码值) => return Err(代码值),
    };
    println!("解释执行 {}() = {}", 条目, 地址端口);
    if 新指针 == 地址端口 {
        println!("一致 ✓");
        Ok(())
    } else {
        eprintln!("不一致 ✗ 原生 {} ≠ 解释 {}", 新指针, 地址端口);
        Err(1)
    }
}

/// 用解释器跑同一个模块并调用 `条目()`，作为对拍基准。
fn 运行解释(来源: &str, 文件名值: &str, 条目: &str) -> Result<i64, i32> {
    let 代码值 = match 编译源码(来源, 文件名值) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let mut 虚机 = match yuanyu::虚拟机::虚拟机::新建() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    if let Err(e) = 虚机.运行代码(代码值) {
        打印运行时错误(&e);
        return Err(1);
    }
    let f = match 虚机.解释器.全局变量表.borrow().get(条目).cloned() {
        Some(f) => f,
        None => {
            eprintln!("全局里没有 `{}`", 条目);
            return Err(1);
        }
    };
    match 虚机.调用值(&f, Vec::new(), Vec::new()) {
        Ok(值::整数(i)) => Ok(i),
        Ok(值::布尔(b)) => Ok(b as i64),
        Ok(其他) => {
            eprintln!("`{}` 返回的不是整数：{:?}", 条目, 其他);
            Err(1)
        }
        Err(e) => {
            打印运行时错误(&e);
            Err(1)
        }
    }
}

/// 打印运行时错误（含中文回溯）。
///
/// 输出形如：
/// ```text
/// 回溯（最近调用在后）：
///   文件 "示例.y", 第 12 行, 在 甲
///   文件 "示例.y", 第 5 行, 在 乙
/// 除零错误: 除以零
/// ```
fn 打印运行时错误(e: &yuanyu::运行时错误) {
    if e.异常类型.as_ref() == "SystemExit" {
        // `退出()` 不是错误，静默结束。
        return;
    }
    渲染失败(e);
}

/// 递归渲染异常链：先打印更早的异常，再打分隔说明，最后打印本异常。
fn 渲染失败(e: &yuanyu::运行时错误) {
    if let Some(原因) = &e.原因 {
        渲染失败(原因);
        eprintln!("\n以上异常是以下异常的直接原因：\n");
    } else if let Some(ctx) = &e.上下文 {
        if !e.抑制上下文 {
            渲染失败(ctx);
            eprintln!("\n以上异常是处理以下异常时发生的：\n");
        }
    }
    if !e.回溯.is_empty() {
        eprintln!("回溯（最近调用在后）：");
        // 帧栈是从内到外收集的，展示时反过来（最近调用在后）。
        for 条目 in e.回溯.iter().rev() {
            eprintln!("  {}", 条目);
        }
    }
    eprintln!("{}", e);
}

/// 把源码编译成代码对象。
fn 编译源码(
    来源: &str,
    文件名值: &str,
) -> Result<std::rc::Rc<yuanyu::字节码::代码对象>, yuanyu::编译错误> {
    let 模块 = yuanyu::解析器::解析_源码(来源, 文件名值)?;

    // 类型检查在符号表之后、编译之前 —— 它需要的名字归属信息正是符号表算出来的。
    let 模式2 = 类型模式();
    if 模式2 != 模式::关闭 {
        let 诊断集 = yuanyu::类型检查::检查(&模块, 文件名值);
        for d in &诊断集 {
            match 模式2 {
                模式::警告 => eprintln!("{}", d),
                模式::错误 => return Err(d.转编译错误()),
                模式::关闭 => {}
            }
        }
    }

    let 表 = yuanyu::符号表::构建(&模块);
    yuanyu::编译器::编译器对象::新建(表, 文件名值).编译源码(&模块)
}


/// 解释器每层调用都要消耗不少原生栈；在 64MB 栈上跑主程序，避免深递归
/// 时原生栈先于解释器的递归限制溢出（CPython 也曾为此调大线程栈）。
fn main() -> ExitCode {
    match std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(运行)
    {
        Ok(h) => h.join().unwrap_or(ExitCode::FAILURE),
        Err(_) => 运行(),
    }
}

fn 运行() -> ExitCode {
    yuanyu::界面::初始化();
    // 双击打开时 Windows 控制台默认是 GBK 代码页，中文会显示成乱码；
    // 先切到 UTF-8（CPython 3.15 起也是这么做的）。
    yuanyu::平台::设置控制台();
    // 让链接器知道这张符号表「有人在用」。
    // 只写 #[used] 不够：链接器的 /OPT:REF 仍会把没人引用的区块删掉，
    // 而打包器恰恰要**从文件里**把这块读出来 —— 所以这里必须真引用一次。
    std::hint::black_box(&yuanyu_symbols);
    // 这是打包出来的原生程序吗？是的话，控制流立刻交给生成的机器码。
    let 原生值条目 = yuanyu_native_entry.load(std::sync::atomic::Ordering::Acquire);
    if 原生值条目 != 0 {
        let 运行值: extern "C" fn() -> ! = unsafe { std::mem::transmute(原生值条目 as usize) };
        运行值();
    }
    let 实参: Vec<String> = std::env::args().skip(1).collect();
    if 实参.iter().any(|a| a == "--lsp" || a == "--语言服务" || a == "--lsp-server") {
        return yuanyu::语言服务::运行();
    }
    // 包管理：`源语言 包 安装|列表|卸载|冻结 …`（包格式 v1 的最小实现）。
    if let Some(首项) = 实参.first() {
        if 首项 == "包" || 首项 == "包管理" {
            return match yuanyu::包管理::命令(&实参[1..]) {
                Ok(()) => ExitCode::SUCCESS,
                Err(消息) => {
                    eprintln!("错误：{}", 消息);
                    ExitCode::FAILURE
                }
            };
        }
    }

    // 排查用：把「尝试重开终端」的结果写进临时目录的日志，
    // 便于定位「双击没有在 Windows Terminal 里打开」这类问题。
    //
    // **只在真的重开时写**：以前每次启动都先枚举一遍进程表（Toolhelp 快照要扫
    // 几百个进程）再往临时目录追加一行，白花 10~20 ms，是启动耗时的头号开销。
    fn 记启动日志(内容: &str) {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(std::env::temp_dir().join("源语言-启动.log"))
        {
            let _ = f.write_all(内容.as_bytes());
        }
    }

    // 「把快捷方式集成进程序」：双击启动时自动用 Windows Terminal 重新打开，
    // 这样和 Python 一样是终端风格的窗口，而不是旧式 conhost。
    // 已在 WT 里、或从 cmd / PowerShell 窗口启动时不动作；
    // --终端 强制重开，--无终端 关闭该行为。
    if 实参.iter().any(|a| a == "--诊断终端" || a == "--diagnose-terminal") {
        println!(
            "父进程：{}；在终端里：{}；WT_SESSION：{:?}",
            yuanyu::平台::父进程名().unwrap_or_else(|| "<未知>".to_string()),
            yuanyu::平台::在终端里(),
            std::env::var("WT_SESSION").ok()
        );
        return ExitCode::SUCCESS;
    }
    let 禁用终端 = 实参.iter().any(|a| a == "--无终端" || a == "--no-wt");
    let 强制终端 = 实参.iter().any(|a| a == "--终端" || a == "--wt");
    if !禁用终端 && (强制终端 || (!yuanyu::平台::在终端里() && yuanyu::平台::从资源管理器双击())) {
        let 转发: Vec<String> = 实参
            .iter()
            .filter(|a| {
                **a != "--终端" && **a != "--wt" && **a != "--无终端" && **a != "--no-wt"
            })
            .cloned()
            .collect();
        let 重开 = yuanyu::平台::重新在终端里打开(&转发);
        记启动日志(&format!("尝试重开={}\n", 重开));
        if 重开 {
            return ExitCode::SUCCESS;
        }
    }

    // 原生 exe：把整数函数编进一个新节区，产出独立程序。
    if let Some(i) = 实参.iter().position(|a| a == "--原生exe" || a == "--native-exe") {
        if i + 2 >= 实参.len() {
            eprintln!("用法：源语言 --原生exe <源文件> <输出.exe>");
            return ExitCode::FAILURE;
        }
        return match 打包原生(&实参[i + 1], &实参[i + 2]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if 实参.iter().any(|a| a == "--符号表" || a == "--符号表") {
        return match 输出符号表() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if let Some(位置) = 实参.iter().position(|a| a == "--对照表" || a == "--names") {
        let 过滤值 = 实参.get(位置 + 1).filter(|a| !a.starts_with('-'));
        输出名称表(过滤值.map(|s| s.as_str()));
        return ExitCode::SUCCESS;
    }
    // 打包产物：直接执行内嵌源码，其余参数交给脚本。
    if let Some(来源) = 内嵌源码() {
        return match 运行源码参数(&来源, "<打包程序>", false, &实参) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let mut 导出值 = false;
    let mut 下标 = 0;
    while 下标 < 实参.len() {
        match 实参[下标].as_str() {
            "--反汇编" | "--dis" => {
                导出值 = true;
                下标 += 1;
            }
            "--输出字节码" | "--emit-bytecode" => {
                // 两仓解耦的发行口：源码 → .yc，供嵌入式导出器读取。
                // 只写文件、不运行程序；`.yc` 线格式与内部缓存相同。
                // 取值在参数循环之后统一扫描（允许文件写在参数前面）。
                if 下标 + 1 >= 实参.len() {
                    eprintln!("错误：--输出字节码 后面要跟输出路径（如 app.yc）");
                    return ExitCode::FAILURE;
                }
                下标 += 2;
            }
            "--原生" | "--native" => {
                设置原生模式(true);
                下标 += 1;
            }
            "--调试" | "--debug" | "-d" => {
                设置调试模式(true);
                下标 += 1;
            }
            "--兼容英文" | "--english-alias" => {
                // 全面汉化：运行时的英文名回退已退休。
                eprintln!("提示：--兼容英文 已退休（全面汉化路线）。");
                eprintln!("      Python 源码请用 工具\\翻译成源语言.py 翻译成中文源码。");
                设置英文别名模式(true);
                下标 += 1;
            }
            "--断点" | "--break" | "-b" => {
                if 下标 + 1 >= 实参.len() {
                    eprintln!("错误：--断点 后面要跟行号（或 文件:行）");
                    return ExitCode::FAILURE;
                }
                if let Ok(mut b) = 调试断点表().lock() {
                    b.push(实参[下标 + 1].clone());
                }
                设置调试模式(true);
                下标 += 2;
            }
            "--版本" | "--version" | "-V" => {
                println!("源语言 {}（仿 CPython 架构）", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--字节码格式" => {
                // 只打印数字：门禁/脚本要拿它跟 字节码格式版本.txt 对表。
                println!("{}", yuanyu::字节码格式::版本);
                return ExitCode::SUCCESS;
            }
            "--类型" | "--type" => {
                if 下标 + 1 >= 实参.len() {
                    eprintln!("错误：--类型 后面要跟 关闭|警告|错误");
                    return ExitCode::FAILURE;
                }
                match 模式::解析为(&实参[下标 + 1]) {
                    Some(m) => {
                        设置类型模式(m);
                        下标 += 2;
                    }
                    None => {
                        eprintln!("错误：无法识别的类型检查模式「{}」", 实参[下标 + 1]);
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--帮助" | "--help" | "-h" => {
                打印用法();
                return ExitCode::SUCCESS;
            }
            "--打包" | "--打包可执行" => {
                if 下标 + 2 >= 实参.len() {
                    eprintln!("错误：--打包 需要「源文件」和「输出文件」两个参数");
                    return ExitCode::FAILURE;
                }
                let (src_path, out_path) = (实参[下标 + 1].clone(), 实参[下标 + 2].clone());
                return match 打包可执行(&src_path, &out_path) {
                    Ok(()) => {
                        println!("已打包：{} → {}", src_path, out_path);
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("打包失败：{}", e);
                        ExitCode::FAILURE
                    }
                };
            }
            "--扩展" | "--extension" => {
                if 下标 + 1 >= 实参.len() {
                    eprintln!("错误：--扩展 需要动态库路径");
                    return ExitCode::FAILURE;
                }
                扩展路径表()
                    .lock()
                    .map(|mut v| v.push(实参[下标 + 1].clone()))
                    .ok();
                下标 += 2;
            }
            s if s.starts_with("--类型=") || s.starts_with("--type=") => {
                let v = s.splitn(2, '=').nth(1).unwrap_or("");
                match 模式::解析为(v) {
                    Some(m) => {
                        设置类型模式(m);
                        下标 += 1;
                    }
                    None => {
                        eprintln!("错误：无法识别的类型检查模式「{}」", v);
                        return ExitCode::FAILURE;
                    }
                }
            }
            _ => break,
        }
    }
    let 其余 = &实参[下标..];

    // 参数循环遇到文件名就停，所以 `源语言 a.y --输出字节码 a.yc` 这种
    // 文件在前的写法也要认：从头扫一遍取输出路径。
    let 字节码输出 = 实参
        .iter()
        .position(|a| a == "--输出字节码" || a == "--emit-bytecode")
        .and_then(|i| 实参.get(i + 1))
        .cloned();
    if let Some(输出) = &字节码输出 {
        if 输出.starts_with('-') {
            eprintln!("错误：--输出字节码 后面要跟输出路径（如 app.yc）");
            return ExitCode::FAILURE;
        }
    }

    if 其余.is_empty() {
        // 交互式解释器。
        return 交互解释器();
    }

    if 其余[0] == "-c" {
        if 其余.len() < 2 {
            eprintln!("错误：-c 后面缺少代码");
            return ExitCode::FAILURE;
        }
        return match 运行源码(&其余[1], "<命令行>", 导出值) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    // `-m 模块名`：按 CPython 的习惯在当前目录（以及 `源语言路径`）里
    // 找 `模块名.y`、`模块名\__main__.y`、`模块名\__init__.y` 执行。
    if 其余[0] == "-m" {
        if 字节码输出.is_some() {
            eprintln!("错误：-m 暂不支持与 --输出字节码 连用，请直接给源文件路径");
            return ExitCode::FAILURE;
        }
        if 其余.len() < 2 {
            eprintln!("错误：-m 后面缺少模块名");
            return ExitCode::FAILURE;
        }
        let 名称 = &其余[1];
        let 已找到 = 定位模块(名称);
        let path = match 已找到 {
            Some(p) => p,
            None => {
                eprintln!(
                    "错误：找不到模块「{}」（找过当前目录与 源语言路径 下的 {}.y / {}\\__main__.y / {}\\__init__.y）",
                    名称, 名称, 名称, 名称
                );
                return ExitCode::FAILURE;
            }
        };
        let 来源 = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("错误：无法读取模块「{}」：{}", path.display(), e);
                return ExitCode::FAILURE;
            }
        };
        let 已显示 = path.display().to_string();
        return match 运行源码参数(&来源, &已显示, 导出值, &其余[2..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    let path = &其余[0];
    let 来源 = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("错误：无法读取文件「{}」：{}", path, e);
            return ExitCode::FAILURE;
        }
    };
    if let Some(输出) = &字节码输出 {
        if 输出 == path {
            eprintln!("错误：--输出字节码 的输出路径不能和源文件相同");
            return ExitCode::FAILURE;
        }
        return match 导出字节码(&来源, path, 输出) {
            Ok(()) => ExitCode::SUCCESS,
            Err(()) => ExitCode::FAILURE,
        };
    }
    match 运行源码参数(&来源, path, 导出值, &其余[1..]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// `--输出字节码 <路径>`：把源码编译成独立的 `.yc` 字节码文件，不运行程序。
/// 这是两仓解耦后的发行接口（嵌入式导出器只认字节码，不再依赖本仓的 Rust 类型）。
fn 导出字节码(来源: &str, 文件名值: &str, 输出: &str) -> Result<(), ()> {
    let 代码值 = match 编译源码(来源, 文件名值) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return Err(());
        }
    };
    let 路径 = std::path::Path::new(输出);
    if let Err(e) = yuanyu::字节码缓存::写字节码(路径, 来源.as_bytes(), &代码值) {
        eprintln!("错误：{}", e);
        return Err(());
    }
    println!(
        "字节码已写出：{}（格式 v{}，指令 {} 条）",
        输出,
        yuanyu::字节码格式::版本,
        代码值.指令表.len()
    );
    Ok(())
}

/// `-m 模块名` 的模块定位：当前目录优先，其次 `源语言路径` 里的目录。
/// 依次尝试 `名字.y`、`名字\__main__.y`、`名字\__init__.y`。
fn 定位模块(名称: &str) -> Option<std::path::PathBuf> {
    let mut 目录集: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(当前目录) = std::env::current_dir() {
        目录集.push(当前目录);
    }
    if let Ok(extra) = std::env::var("源语言路径") {
        for 部分 in extra.split(';') {
            let p = 部分.trim();
            if !p.is_empty() {
                目录集.push(std::path::PathBuf::from(p));
            }
        }
    }
    for 目录 in 目录集 {
        for 候选 in [
            目录.join(format!("{}.y", 名称)),
            目录.join(名称).join("__main__.y"),
            目录.join(名称).join("__init__.y"),
        ] {
            if 候选.is_file() {
                return Some(候选);
            }
        }
    }
    None
}

/// 取出可执行文件尾部内嵌的源码（若本程序不是打包产物则返回 `None`）。
fn 内嵌源码() -> Option<String> {    let 可执行路径 = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&可执行路径).ok()?;
    let len = f.metadata().ok()?.len();
    if len < 打包尾长 {
        return None;
    }
    f.seek(SeekFrom::End(-(打包尾长 as i64))).ok()?;
    let mut 尾部值 = [0u8; 24];
    f.read_exact(&mut 尾部值).ok()?;
    if &尾部值[0..8] != 打包魔数 || &尾部值[16..24] != 打包魔数 {
        return None;
    }
    let n = u64::from_le_bytes(尾部值[8..16].try_into().ok()?) as usize;
    let 起点 = len.checked_sub(打包尾长 + n as u64)?;
    f.seek(SeekFrom::Start(起点)).ok()?;
    let mut 缓冲 = vec![0u8; n];
    f.read_exact(&mut 缓冲).ok()?;
    String::from_utf8(缓冲).ok()
}

/// 去掉可能已经存在的内嵌负载（避免打包一个「打包过的」解释器时叠加两层）。
fn 剥离载荷(数据: &mut Vec<u8>) {
    let len = 数据.len() as u64;
    if len < 打包尾长 {
        return;
    }
    let 尾部值 = &数据[(len - 打包尾长) as usize..];
    if &尾部值[0..8] != 打包魔数 || &尾部值[16..24] != 打包魔数 {
        return;
    }
    let n = u64::from_le_bytes(尾部值[8..16].try_into().unwrap()) as u64;
    if let Some(keep) = len.checked_sub(打包尾长 + n) {
        数据.truncate(keep as usize);
    }
}

/// 把脚本打包成独立可执行文件。
///
/// 做法：复制当前解释器 → 追加源码字节 → 追加尾部（魔数 + 长度 + 魔数）。
/// 运行打包产物时，解释器启动先找自己的尾部，找到就直接执行内嵌源码。
fn 打包可执行(src_path: &str, out_path: &str) -> Result<(), String> {
    let 可执行路径 = std::env::current_exe().map_err(|e| format!("找不到当前解释器：{}", e))?;
    let mut 数据 = std::fs::read(&可执行路径).map_err(|e| format!("读取解释器失败：{}", e))?;
    剥离载荷(&mut 数据);
    let mut 来源 = std::fs::read(src_path).map_err(|e| format!("读取源码失败：{}", e))?;
    // 去掉 UTF-8 BOM，词法器不接受它。
    if 来源.starts_with(&[0xEF, 0xBB, 0xBF]) {
        来源.drain(0..3);
    }
    let n = 来源.len() as u64;
    数据.extend_from_slice(&来源);
    数据.extend_from_slice(打包魔数);
    数据.extend_from_slice(&n.to_le_bytes());
    数据.extend_from_slice(打包魔数);
    std::fs::write(out_path, &数据).map_err(|e| format!("写入失败：{}", e))?;
    Ok(())
}

/// 加载 C 扩展（窄 ABI v1）：先扫 `<exe目录>\扩展\*.dll`，再看命令行 `--扩展 路径`。
/// 命令行 `--扩展` 指定的动态库路径。
fn 扩展路径表() -> &'static std::sync::Mutex<Vec<String>> {
    static 表: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> = std::sync::OnceLock::new();
    表.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

fn 装载扩展(虚机: &mut yuanyu::虚拟机::虚拟机) {
    let mut 模块集: Vec<(String, yuanyu::值)> = Vec::new();
    if let Ok(自身路径) = std::env::current_exe() {
        if let Some(目录) = 自身路径.parent() {
            模块集.extend(yuanyu::扩展加载::加载目录(&目录.join("扩展")));
        }
    }
    let 命令行: Vec<String> = 扩展路径表()
        .lock()
        .map(|v| v.clone())
        .unwrap_or_default();
    let 环境集: Vec<String> = std::env::var("源语言扩展")
        .map(|s| s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
        .unwrap_or_default();
    for 路径文本 in 命令行.into_iter().chain(环境集) {
        match yuanyu::扩展加载::加载扩展(std::path::Path::new(&路径文本)) {
            Ok(集) => 模块集.extend(集),
            Err(e) => eprintln!("[扩展] {}", e),
        }
    }
    // 插件（第一方模块外置）：<exe目录>\插件、当前目录\插件、源语言插件路径。
    // 插件排在扩展后面：同名时插件覆盖扩展（更贴近用户手边的改动）。
    let 程序目录 = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()));
    模块集.extend(yuanyu::插件加载::加载全部(程序目录.as_deref()));
    // 这些模块已经构建好，做成一个前置查找器交给虚拟机的查找器链：
    // 先于内建模块与磁盘文件被询问，所以插件能覆盖同名标准库模块。
    if !模块集.is_empty() {
        虚机.加前置查找器(Box::new(
            yuanyu::虚拟机::导入器::预置模块查找器::新建(模块集),
        ));
    }
}

fn 打印用法() {
    println!("源语言 —— 一门完全支持中文的、仿 CPython 架构的动态语言");
    println!();
    println!("用法：");
    println!("  源语言 <文件>            运行脚本");
    println!("  源语言 -c <代码>         执行一段代码");
    println!("  源语言                   进入交互式解释器");
    println!("  源语言 --反汇编 <文件>    打印字节码");
    println!("  源语言 --输出字节码 <文件> <输出.yc>  只编译、写成 .yc（两仓发行接口）");
    println!("  源语言 --调试 <文件>      打开调试器（断点/单步/步出/查看栈）");
    println!("  源语言 --断点 12 <文件>   行断点；--断点 函数名 进入函数时停下");
    println!("  源语言 --原生 <文件>      把整数函数编译成机器码并与解释器对拍");
    println!("  源语言 --原生exe <源> <输出.exe>  生成独立的原生可执行文件");
    println!("  源语言 --对照表 [筛选]    列出中文名 ↔ 英文名对照表");
    println!("  源语言 --兼容英文 <文件>   （已退休：英文名回退取消；Python 源码请用翻译器）");
    println!("  源语言 --符号表           列出宿主 .yysym 里的可调用符号");
    println!("  源语言 --打包 <源> <输出.exe>   把脚本打包成独立可执行文件");
    println!("  源语言 --终端             强制在 Windows Terminal 里重新打开");
    println!("  源语言 --无终端           双击时不在 Windows Terminal 里重开");
    println!("  源语言 --诊断终端         查看父进程与终端环境（排查用）");
    println!("  源语言 --版本            显示版本");
    println!();
    println!("脚本内可用全局变量「命令行参数」读取传给脚本的参数。");
}

/// 交互式解释器。

fn 交互解释器() -> ExitCode {
    let 交互式 = io::stdin().is_terminal();
    // `源语言横幅=1` 可在非交互（管道/测试）下也打印横幅，方便截图与回归。
    if 交互式 || std::env::var_os("源语言横幅").is_some() {
        yuanyu::界面::打印横幅();
    }
    let mut 缓冲区 = String::new();
    let mut 虚机 = match yuanyu::虚拟机::虚拟机::新建() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    装载扩展(&mut 虚机);
    loop {
        if 交互式 {
            print!("{}", yuanyu::界面::提示符(!缓冲区.is_empty()));
            let _ = io::stdout().flush();
        }
        let mut 行号 = String::new();
        match io::stdin().read_line(&mut 行号) {
            Ok(0) => {
                // 输入结束：把剩下的内容当最后一段执行。
                if !缓冲区.trim().is_empty() {
                    let 来源 = std::mem::take(&mut 缓冲区);
                    运行交互片段(&mut 虚机, &来源);
                }
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
        let 空行 = 行号.trim().is_empty();
        if 空行 {
            if 缓冲区.trim().is_empty() {
                缓冲区.clear();
                continue;
            }
            // 空行结束一个代码块。
        } else {
            let 已裁剪 = 行号.trim_end();
            let 是否头项 = 已裁剪.ends_with(':') || 已裁剪.ends_with('：');
            let 是否续行 = 行号.starts_with(' ') || 行号.starts_with('\t');
            缓冲区.push_str(&行号);
            if 是否头项 || (是否续行 && !缓冲区.trim().is_empty()) {
                continue;
            }
        }
        let 来源 = std::mem::take(&mut 缓冲区);
        运行交互片段(&mut 虚机, &来源);
    }
    ExitCode::SUCCESS
}

/// 交互式解释器里执行一段源码，并把结果打印出来。
fn 运行交互片段(虚机: &mut yuanyu::虚拟机::虚拟机, 来源: &str) {
    match 编译源码(来源, "<交互>") {
        Ok(代码值) => match 虚机.运行交互代码(代码值) {
            Ok(v) => {
                if !matches!(v, 值::空) {
                    match 虚机.表示(&v) {
                        Ok(s) => yuanyu::界面::打印结果(&s),
                        Err(e) => eprintln!("{}", yuanyu::界面::错误(&e.to_string())),
                    }
                }
            }
            Err(e) => 打印运行时错误(&e),
        },
        Err(e) => eprintln!("{}", yuanyu::界面::错误(&e.to_string())),
    }
}

/// 让 `Read` 被引用（保留标准输入的扩展点）。
#[allow(dead_code)]
fn _读提示() {
    let mut s = String::new();
    let _ = io::stdin().read_to_string(&mut s);
}

