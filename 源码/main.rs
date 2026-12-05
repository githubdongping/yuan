//! 命令行入口 —— 对应 CPython 的 `Modules/main.c`。
//!
//! 用法：
//! ```text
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

use yuanyu::typeck::Mode;
use yuanyu::value::Value;

/// 打包进可执行文件尾部的魔数。
const PACK_MAGIC: &[u8; 8] = b"YYUEXE01";
/// 尾部结构：魔数(8) + 负载长度(8) + 魔数(8)。
const PACK_TAIL: u64 = 24;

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
pub struct SymEntry {
    /// 定长名字（最长 31 字节 + 结尾 0）。
    pub name: [u8; 32],
    /// 函数在映像里的**虚拟地址**（不是 RVA）。
    ///
    /// 这里存**指针**而不是 `usize`：常量求值阶段不允许把指针转成整数
    /// （`pointers cannot be cast to integers during const eval`），
    /// 而指针本身作为静态初值是允许的，链接器会把它重定位成最终地址。
    pub addr: *const (),
}

// 裸指针不是 `Sync`，但这张表在运行时只读，打包器也只从文件里读字节。
unsafe impl Sync for SymEntry {}

const fn sym_name(s: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    let b = s.as_bytes();
    let n = if b.len() < 32 { b.len() } else { 31 };
    let mut i = 0;
    while i < n {
        out[i] = b[i];
        i += 1;
    }
    out
}

/// 把一个整数打到标准输出（生成的原生 exe 用它看结果）。
#[no_mangle]
pub extern "C" fn yuanyu_print_i64(v: i64) {
    use std::io::Write;
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{}", v);
    let _ = out.flush();
}

/// 结束进程，返回码来自 `rcx`。
#[no_mangle]
pub extern "C" fn yuanyu_exit(code: i32) -> ! {
    std::process::exit(code)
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
#[used]
#[no_mangle]
#[link_section = ".yyslot"]
pub static yuanyu_native_entry: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[used]
#[no_mangle]
#[link_section = ".yysym"]
pub static yuanyu_symbols: [SymEntry; 2] = [
    SymEntry { name: sym_name("源语言_打印整数"), addr: yuanyu_print_i64 as *const () },
    SymEntry { name: sym_name("源语言_退出"), addr: yuanyu_exit as *const () },
];

/// 读宿主自己的 `.yysym`，得到「符号名 → 虚拟地址」。
fn read_symbols(buf: &[u8], pel: &yuanyu::pe::PeLayout) -> Result<std::collections::HashMap<String, u64>, String> {
    let (_, data) = yuanyu::pe::find_section(buf, pel, ".yysym")
        .ok_or_else(|| "宿主 exe 里没有 .yysym 节（符号表没链进去）".to_string())?;
    let mut out = std::collections::HashMap::new();
    let mut i = 0;
    while i + 40 <= data.len() {
        let raw = &data[i..i + 32];
        let end = raw.iter().position(|&c| c == 0).unwrap_or(32);
        let name = String::from_utf8_lossy(&raw[..end]).to_string();
        let addr = u64::from_le_bytes(data[i + 32..i + 40].try_into().unwrap());
        if !name.is_empty() {
            out.insert(name, addr);
        }
        i += 40;
    }
    Ok(out)
}

/// `--原生` 开关：打开后不跑解释器，而是把可原生编译的函数编译成机器码。
static NATIVE_MODE: AtomicBool = AtomicBool::new(false);

/// `--调试` 开关：打开后 VM 在主循环里挂上调试器钩子。
static DEBUG_MODE: AtomicBool = AtomicBool::new(false);

fn debug_mode() -> bool {
    DEBUG_MODE.load(Ordering::Relaxed)
        || std::env::var("源语言调试")
            .map(|v| !v.is_empty() && v != "0")
            .unwrap_or(false)
}

fn set_debug_mode(v: bool) {
    DEBUG_MODE.store(v, Ordering::Relaxed);
}

/// 命令行给的初始断点（`--断点 12` 或 `--断点 文件:12`）。
static BREAKPOINTS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn debug_breakpoints() -> &'static Mutex<Vec<String>> {
    BREAKPOINTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// 把一行断点规格解析成 `(文件, 行)`；没有文件前缀时用主文件补上。
fn 解析断点(spec: &str, main_file: &str) -> Option<(String, u32)> {
    match spec.rsplit_once(':') {
        Some((f, l)) => l.trim().parse::<u32>().ok().map(|n| (f.trim().to_string(), n)),
        None => spec.trim().parse::<u32>().ok().map(|n| (main_file.to_string(), n)),
    }
}

fn native_mode() -> bool {
    NATIVE_MODE.load(Ordering::Relaxed)
}

fn set_native_mode(v: bool) {
    NATIVE_MODE.store(v, Ordering::Relaxed);
}

static TYPE_MODE: AtomicU8 = AtomicU8::new(0);

fn type_mode() -> Mode {
    match TYPE_MODE.load(Ordering::Relaxed) {
        1 => Mode::Warn,
        2 => Mode::Error,
        _ => Mode::Off,
    }
}

fn set_type_mode(m: Mode) {
    TYPE_MODE.store(
        match m {
            Mode::Off => 0,
            Mode::Warn => 1,
            Mode::Error => 2,
        },
        Ordering::Relaxed,
    );
}

/// 处理一个源文件。
fn run_source(src: &str, filename: &str, dump: bool) -> Result<(), i32> {
    run_source_args(src, filename, dump, &[])
}

/// 是否关闭字节码缓存（环境变量 `源语言缓存=0`）。
fn no_cache_mode() -> bool {
    std::env::var("源语言缓存")
        .map(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"))
        .unwrap_or(false)
}

fn 缓存路径(filename: &str) -> Option<std::path::PathBuf> {
    let f = std::fs::canonicalize(filename).ok()?;
    let dir = f.parent()?;
    let stem = f.file_stem()?.to_str()?.to_string();
    Some(dir.join("__源缓存__").join(format!("{}.yc", stem)))
}

/// 带脚本参数的版本（参数会放进全局变量 `命令行参数`）。
fn run_source_args(
    src: &str,
    filename: &str,
    dump: bool,
    script_args: &[String],
) -> Result<(), i32> {
    // 字节码缓存：环境变量 `源语言缓存=0` 关闭；类型检查开着时不缓存（警告会重复）。
    let cacheable = !no_cache_mode() && type_mode() == Mode::Off;
    let cache_path = if cacheable {
        缓存路径(filename)
    } else {
        None
    };
    let src_bytes = src.as_bytes();
    let code = match &cache_path {
        Some(path) => match yuanyu::cache::读缓存(path, src_bytes) {
            Some(c) => c,
            None => match compile(src, filename) {
                Ok(c) => {
                    yuanyu::cache::写缓存(path, src_bytes, &c);
                    c
                }
                Err(e) => {
                    eprintln!("{}", e);
                    return Err(1);
                }
            },
        },
        None => match compile(src, filename) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("{}", e);
                return Err(1);
            }
        },
    };
    if dump {
        println!("{}", code.dis());
        return Ok(());
    }
    if native_mode() {
        return run_native(src, filename);
    }
    let mut vm = match yuanyu::vm::Vm::new() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    // 脚本所在目录优先作为模块搜索目录。
    if debug_mode() {
        let specs: Vec<String> = debug_breakpoints()
            .lock()
            .map(|b| b.clone())
            .unwrap_or_default();
        let mut 断点 = Vec::new();
        let mut 函数断点 = Vec::new();
        for s in &specs {
            // 不在末尾的「整数或 文件:行」就当成函数名断点。
            let looks_line = s
                .rsplit_once(':')
                .map(|(_, l)| l.parse::<u32>().is_ok())
                .unwrap_or_else(|| s.parse::<u32>().is_ok());
            if looks_line {
                if let Some((f, l)) = 解析断点(s, filename) {
                    断点.push((f, l));
                }
            } else {
                函数断点.push(s.clone());
            }
        }
        vm.启用调试(断点);
        for name in 函数断点 {
            vm.加函数断点(name);
        }
        println!("（调试器已开启：--断点 行号 / 文件:行 / 函数名；程序里可用 调试.断点()）");
    }
    if let Some(dir) = std::path::Path::new(filename).parent() {
        if !dir.as_os_str().is_empty() {
            let abs = dir.to_path_buf();
            if !vm.script_dirs.iter().any(|d| d == &abs) {
                vm.script_dirs.insert(0, abs);
            }
        }
    }
    // 模块元信息：主程序的 `__名称__` 是 `__主程序__`，
    // 这样 `如果 __名称__ == "__主程序__":` 这种惯用法才成立。
    {
        let mut g = vm.globals.borrow_mut();
        g.insert(
            "__名称__".to_string(),
            Value::Str(Rc::from("__主程序__")),
        );
        g.insert(
            "__文件__".to_string(),
            Value::Str(Rc::from(filename)),
        );
        g.insert("__包名__".to_string(), Value::Str(Rc::from("")));
    }
    // 脚本参数：`命令行参数` 是一个文本列表。
    let argv: Vec<Value> = script_args
        .iter()
        .map(|s| Value::Str(Rc::from(s.as_str())))
        .collect();
    vm.globals.borrow_mut().insert(
        "命令行参数".to_string(),
        Value::new_list(argv),
    );
    match vm.run_code(code) {
        Ok(_) => Ok(()),
        Err(e) => {
            print_runtime_error(&e);
            Err(1)
        }
    }
}

/// `--符号表`：列出宿主 exe 里 `.yysym` 节的内容。
fn dump_symbols() -> Result<(), i32> {
    let exe = std::env::current_exe().map_err(|e| {
        eprintln!("取不到自身路径：{}", e);
        1
    })?;
    let buf = std::fs::read(&exe).map_err(|e| {
        eprintln!("读不到自身：{}", e);
        1
    })?;
    let pel = yuanyu::pe::parse(&buf).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    let syms = read_symbols(&buf, &pel).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    println!("宿主：{}", exe.display());
    println!("ImageBase = {:#x}", pel.image_base);
    let mut names: Vec<_> = syms.keys().cloned().collect();
    names.sort();
    for n in names {
        let va = syms[&n];
        let rva = yuanyu::pe::va_to_rva(&pel, va).unwrap_or(0);
        println!("  {}  VA={:#x}  RVA={:#x}", n, va, rva);
    }
    Ok(())
}

/// `--对照表 [筛选]`：列出「源码名（中文）↔ 英文名」对照表。
///
/// 源码里只写中文名；英文名仅作 CPython 参考，由解释器内部按表翻译。
fn dump_name_table(filter: Option<&str>) {
    let mut count = 0usize;
    println!("分类\t中文名\t英文名\t说明");
    for (cat, zh, en, note) in yuanyu::对照表::对照表.iter() {
        if let Some(f) = filter {
            if !cat.contains(f) && !zh.contains(f) && !en.contains(f) {
                continue;
            }
        }
        println!("{}\t{}\t{}\t{}", cat, zh, en, note);
        count += 1;
    }
    println!("共 {} 条", count);
}

/// `--原生exe`：生成一个**独立**的原生可执行文件。
///
/// 做的事和 JIT 一模一样，只是「基址」从 `VirtualAlloc` 换成了 PE 的
/// `ImageBase`：把宿主 exe 的节区原样复制、追加一节自己的机器码、
/// 把入口点指过去、关掉 ASLR 让它老老实实按 `ImageBase` 加载。
fn run_pack_native(src_path: &str, out_path: &str) -> Result<(), i32> {
    use yuanyu::backend::codegen::{compile_module, layout};
    use yuanyu::backend::x64::{Asm, Reg};

    let src = match std::fs::read_to_string(src_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("读不到源文件「{}」：{}", src_path, e);
            return Err(1);
        }
    };
    let module = match yuanyu::parser::parse_source(&src, src_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let (native, skipped) = compile_module(&module);
    for (name, why) in &skipped {
        eprintln!("跳过 {}：{}", name, why);
    }
    let entry_idx = match native
        .funcs
        .iter()
        .position(|f| f.arity == 0 && (f.name == "主" || f.name == "main"))
    {
        Some(i) => i,
        None => {
            eprintln!("错误：没有无参数的 `主` 函数，原生 exe 的入口就是它");
            return Err(1);
        }
    };
    let l = match layout(&native) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };

    // 宿主：就是自己。
    let exe = std::env::current_exe().map_err(|e| {
        eprintln!("取不到自身路径：{}", e);
        1
    })?;
    let host = std::fs::read(&exe).map_err(|e| {
        eprintln!("读不到自身：{}", e);
        1
    })?;
    let mut pel = yuanyu::pe::parse(&host).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;
    let syms = read_symbols(&host, &pel).map_err(|e| {
        eprintln!("{}", e);
        1
    })?;

    // 入口桩：`主()` → 打印结果 → 退出。
    let mut a = Asm::new();
    // 标准 Win64 序言。**必须要有**：进入时 rsp ≡ 8 (mod 16)，
    // 不调整就直接 call，被调函数看到的是 rsp ≡ 0，一旦它用上
    // 对齐的 SSE 指令（Rust 的 std 到处都在用）就是访问冲突。
    // 顺带留出 48 字节：32 字节影子空间 + 16 字节余量。
    a.push(Reg::Rbp);
    a.mov_reg(Reg::Rbp, Reg::Rsp);
    a.sub_imm(Reg::Rsp, 48);
    let call_entry = a.call_placeholder();
    a.mov_reg(Reg::Rcx, Reg::Rax);
    let imm_print = a.here() + 2;
    a.mov_imm64(Reg::R10, 0);
    a.call_reg(Reg::R10);
    a.mov_imm32(Reg::Rcx, 0);
    let imm_exit = a.here() + 2;
    a.mov_imm64(Reg::R10, 0);
    a.call_reg(Reg::R10);
    a.nop();
    let stub_len = a.len();
    a.patch_to(call_entry, stub_len + l.offsets[entry_idx]);
    let stub = a.into_bytes();

    let mut code = stub;
    code.extend_from_slice(&l.blob);

    let (mut out, rva) = match yuanyu::pe::append_section(&host, &mut pel, ".yycod", &code, yuanyu::pe::CODE_FLAGS) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("追加节区失败：{}", e);
            return Err(1);
        }
    };
    let sec = pel.sections.last().cloned().expect("刚加的节区不见了");
    let data_off = sec.raw_ptr as usize;
    let base = pel.image_base + rva as u64;

    // 桩里两次 `call 宿主函数` 的绝对地址。
    for (pos, want) in [(imm_print, "源语言_打印整数"), (imm_exit, "源语言_退出")] {
        let va = match syms.get(want) {
            Some(v) => *v,
            None => {
                eprintln!("宿主的 .yysym 里找不到符号 `{}`", want);
                return Err(1);
            }
        };
        out[data_off + pos..data_off + pos + 8].copy_from_slice(&va.to_le_bytes());
    }
    // 模块内部跨函数调用的绝对地址。
    for &(pos, ti) in &l.fixups {
        // 注意 + stub_len：节区开头是入口桩，模块的机器码从它后面才开始。
        // 漏掉这一项的话，所有跨函数调用都会跳到节区开头（也就是桩自己），
        // 表现为「无限递归 → 栈溢出」。
        let addr = base + stub_len as u64 + l.offsets[ti] as u64;
        let at = data_off + stub_len + pos;
        out[at..at + 8].copy_from_slice(&addr.to_le_bytes());
    }
    // 把生成代码的入口写进宿主的 `.yyslot`，不改 PE 入口点：
    // CRT 照常初始化，`main` 一进去就跳到生成代码。
    let (slot, _) = match yuanyu::pe::find_section(&out, &pel, ".yyslot") {
        Some(v) => v,
        None => {
            eprintln!("宿主 exe 里没有 .yyslot 节（跳板槽没链进去）");
            return Err(1);
        }
    };
    let slot_off = slot.raw_ptr as usize;
    if slot_off + 8 > out.len() {
        eprintln!("跳板槽超出文件范围");
        return Err(1);
    }
    out[slot_off..slot_off + 8].copy_from_slice(&base.to_le_bytes());
    if let Err(e) = yuanyu::pe::force_fixed_base(&mut out) {
        eprintln!("{}", e);
        return Err(1);
    }
    if let Err(e) = std::fs::write(out_path, &out) {
        eprintln!("写不出「{}」：{}", out_path, e);
        return Err(1);
    }

    println!("已生成原生程序：{}", out_path);
    println!("  宿主 ImageBase = {:#x}", pel.image_base);
    println!("  新节区 .yycod  RVA = {:#x}  大小 = {} 字节", rva, code.len());
    println!("  跳板槽 .yyslot = {:#x}（CRT 初始化后从 main 转过去）", base);
    println!(
        "  原生函数 {} 个：{}",
        native.funcs.len(),
        native.funcs.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join("、")
    );
    println!("  文件大小 = {} 字节（宿主 {} 字节）", out.len(), host.len());
    Ok(())
}

/// `--原生`：把整数函数编译成机器码，并与解释器对拍。
///
/// 这不是演示用的玩具 —— 它对拍的是同一个源文件：一边走字节码解释器，
/// 一边走我们自己生成的 x86-64 机器码，两边结果不一致就直接报错。
fn run_native(src: &str, filename: &str) -> Result<(), i32> {
    use yuanyu::backend::codegen::{compile_module, JitModule};

    let module = match yuanyu::parser::parse_source(src, filename) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let (native, skipped) = compile_module(&module);
    println!("原生编译：成功 {} 个函数", native.funcs.len());
    for f in &native.funcs {
        println!("  {}（{} 个参数，{} 字节机器码）", f.name, f.arity, f.code.len());
    }
    if !skipped.is_empty() {
        println!("跳过 {} 个（继续由解释器执行）：", skipped.len());
        for (name, why) in &skipped {
            println!("  {}：{}", name, why);
        }
    }

    let jit = match JitModule::load(&native) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("原生装载失败：{}", e);
            return Err(1);
        }
    };
    let entry = match native.funcs.iter().find(|f| f.arity == 0 && (f.name == "主" || f.name == "main")) {
        Some(f) => f.name.clone(),
        None => {
            println!("（没有无参数的 `主` 函数，只编不跑）");
            return Ok(());
        }
    };

    let np = unsafe {
        match jit.call(&entry, &[]) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("原生调用失败：{}", e);
                return Err(1);
            }
        }
    };
    println!("原生执行 {}() = {}", entry, np);
    let ip = match run_interpreted(src, filename, &entry) {
        Ok(v) => v,
        Err(code) => return Err(code),
    };
    println!("解释执行 {}() = {}", entry, ip);
    if np == ip {
        println!("一致 ✓");
        Ok(())
    } else {
        eprintln!("不一致 ✗ 原生 {} ≠ 解释 {}", np, ip);
        Err(1)
    }
}

/// 用解释器跑同一个模块并调用 `entry()`，作为对拍基准。
fn run_interpreted(src: &str, filename: &str, entry: &str) -> Result<i64, i32> {
    let code = match compile(src, filename) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    let mut vm = match yuanyu::vm::Vm::new() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return Err(1);
        }
    };
    if let Err(e) = vm.run_code(code) {
        print_runtime_error(&e);
        return Err(1);
    }
    let f = match vm.globals.borrow().get(entry).cloned() {
        Some(f) => f,
        None => {
            eprintln!("全局里没有 `{}`", entry);
            return Err(1);
        }
    };
    match vm.call_value(&f, Vec::new(), Vec::new()) {
        Ok(Value::Int(i)) => Ok(i),
        Ok(Value::Bool(b)) => Ok(b as i64),
        Ok(other) => {
            eprintln!("`{}` 返回的不是整数：{:?}", entry, other);
            Err(1)
        }
        Err(e) => {
            print_runtime_error(&e);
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
fn print_runtime_error(e: &yuanyu::RuntimeError) {
    if e.exc_type.as_ref() == "SystemExit" {
        // `退出()` 不是错误，静默结束。
        return;
    }
    render_failure(e);
}

/// 递归渲染异常链：先打印更早的异常，再打分隔说明，最后打印本异常。
fn render_failure(e: &yuanyu::RuntimeError) {
    if let Some(cause) = &e.cause {
        render_failure(cause);
        eprintln!("\n以上异常是以下异常的直接原因：\n");
    } else if let Some(ctx) = &e.context {
        if !e.suppress_context {
            render_failure(ctx);
            eprintln!("\n以上异常是处理以下异常时发生的：\n");
        }
    }
    if !e.traceback.is_empty() {
        eprintln!("回溯（最近调用在后）：");
        // 帧栈是从内到外收集的，展示时反过来（最近调用在后）。
        for entry in e.traceback.iter().rev() {
            eprintln!("  {}", entry);
        }
    }
    eprintln!("{}", e);
}

/// 把源码编译成代码对象。
fn compile(
    src: &str,
    filename: &str,
) -> Result<std::rc::Rc<yuanyu::code::CodeObject>, yuanyu::CompileError> {
    let module = yuanyu::parser::parse_source(src, filename)?;

    // 类型检查在符号表之后、编译之前 —— 它需要的名字归属信息正是符号表算出来的。
    let mode = type_mode();
    if mode != Mode::Off {
        let diags = yuanyu::typeck::check(&module, filename);
        for d in &diags {
            match mode {
                Mode::Warn => eprintln!("{}", d),
                Mode::Error => return Err(d.to_compile_error()),
                Mode::Off => {}
            }
        }
    }

    let table = yuanyu::symtable::build(&module);
    yuanyu::compiler::Compiler::new(table, filename).compile(&module)
}

/// 查询父进程名（用于判断「是不是从资源管理器双击打开的」）。
///
/// Windows 上双击 exe 时父进程是 explorer.exe；在 cmd / PowerShell 窗口里
/// 运行时父进程是 cmd.exe / powershell.exe，值得区分。
#[cfg(windows)]
#[allow(non_snake_case)]
fn 父进程名() -> Option<String> {
    #[repr(C)]
    struct 进程项 {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(snap: isize, entry: *mut 进程项) -> i32;
        fn Process32NextW(snap: isize, entry: *mut 进程项) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    unsafe {
        // TH32CS_SNAPPROCESS = 0x2
        let snap = CreateToolhelp32Snapshot(2, 0);
        if snap == -1 || snap == 0 {
            return None;
        }
        let my = std::process::id();
        let mut parent = 0u32;
        let mut me = std::mem::zeroed::<进程项>();
        me.dw_size = std::mem::size_of::<进程项>() as u32;
        if Process32FirstW(snap, &mut me) != 0 {
            loop {
                if me.th32_process_id == my {
                    parent = me.th32_parent_process_id;
                    break;
                }
                if Process32NextW(snap, &mut me) == 0 {
                    break;
                }
            }
        }
        let mut name = None;
        if parent != 0 {
            let mut ent = std::mem::zeroed::<进程项>();
            ent.dw_size = std::mem::size_of::<进程项>() as u32;
            if Process32FirstW(snap, &mut ent) != 0 {
                loop {
                    if ent.th32_process_id == parent {
                        let len = ent.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(260);
                        name = Some(String::from_utf16_lossy(&ent.sz_exe_file[..len]));
                        break;
                    }
                    if Process32NextW(snap, &mut ent) == 0 {
                        break;
                    }
                }
            }
        }
        CloseHandle(snap);
        name
    }
}

#[cfg(not(windows))]
fn 父进程名() -> Option<String> {
    None
}

/// 当前进程是否已经在 Windows Terminal 里（WT 会给子进程设 WT_SESSION）。
fn 在终端里() -> bool {
    std::env::var_os("WT_SESSION").is_some()
}

/// 是否从「资源管理器 / 开始菜单」双击启动（而非已有 cmd / PowerShell 窗口）。
fn 从资源管理器双击() -> bool {
    match 父进程名() {
        Some(n) => n.eq_ignore_ascii_case("explorer.exe"),
        None => false,
    }
}

/// 用 Windows Terminal 重新打开当前程序（原样转发参数），失败返回 false。
#[cfg(windows)]
fn 重新在终端里打开(args: &[String]) -> bool {
    let wt = std::env::var_os("LOCALAPPDATA")
        .map(|p| {
            std::path::PathBuf::from(p)
                .join("Microsoft")
                .join("WindowsApps")
                .join("wt.exe")
        })
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("wt.exe"));
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return false,
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut cmd = std::process::Command::new(&wt);
    cmd.arg("-d").arg(&cwd).arg(&exe);
    for a in args {
        cmd.arg(a);
    }
    cmd.spawn().is_ok()
}

#[cfg(not(windows))]
fn 重新在终端里打开(_args: &[String]) -> bool {
    false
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
    // 双击打开时 Windows 控制台默认是 GBK 代码页，中文会显示成乱码；
    // 先切到 UTF-8（CPython 3.15 起也是这么做的）。
    设置控制台为UTF8();
    // 让链接器知道这张符号表「有人在用」。
    // 只写 #[used] 不够：链接器的 /OPT:REF 仍会把没人引用的区块删掉，
    // 而打包器恰恰要**从文件里**把这块读出来 —— 所以这里必须真引用一次。
    std::hint::black_box(&yuanyu_symbols);
    // 这是打包出来的原生程序吗？是的话，控制流立刻交给生成的机器码。
    let native_entry = yuanyu_native_entry.load(std::sync::atomic::Ordering::Acquire);
    if native_entry != 0 {
        let run: extern "C" fn() -> ! = unsafe { std::mem::transmute(native_entry as usize) };
        run();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 排查用：把启动时看到的「父进程 / 是否在终端里 / 参数」写进临时目录的日志，
    // 便于定位「双击没有在 Windows Terminal 里打开」这类问题。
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
    {
        let 父 = 父进程名().unwrap_or_else(|| "<未知>".to_string());
        let 行 = format!(
            "父进程={} 在终端里={} WT_SESSION={:?} 参数={:?}\n",
            父,
            在终端里(),
            std::env::var("WT_SESSION").ok(),
            args
        );
        记启动日志(&行);
    }

    // 「把快捷方式集成进程序」：双击启动时自动用 Windows Terminal 重新打开，
    // 这样和 Python 一样是终端风格的窗口，而不是旧式 conhost。
    // 已在 WT 里、或从 cmd / PowerShell 窗口启动时不动作；
    // --终端 强制重开，--无终端 关闭该行为。
    if args.iter().any(|a| a == "--诊断终端" || a == "--diagnose-terminal") {
        println!(
            "父进程：{}；在终端里：{}；WT_SESSION：{:?}",
            父进程名().unwrap_or_else(|| "<未知>".to_string()),
            在终端里(),
            std::env::var("WT_SESSION").ok()
        );
        return ExitCode::SUCCESS;
    }
    let 禁用终端 = args.iter().any(|a| a == "--无终端" || a == "--no-wt");
    let 强制终端 = args.iter().any(|a| a == "--终端" || a == "--wt");
    if !禁用终端 && (强制终端 || (!在终端里() && 从资源管理器双击())) {
        let 转发: Vec<String> = args
            .iter()
            .filter(|a| {
                **a != "--终端" && **a != "--wt" && **a != "--无终端" && **a != "--no-wt"
            })
            .cloned()
            .collect();
        let 重开 = 重新在终端里打开(&转发);
        记启动日志(&format!("尝试重开={}\n", 重开));
        if 重开 {
            return ExitCode::SUCCESS;
        }
    }

    // 原生 exe：把整数函数编进一个新节区，产出独立程序。
    if let Some(i) = args.iter().position(|a| a == "--原生exe" || a == "--native-exe") {
        if i + 2 >= args.len() {
            eprintln!("用法：源语言 --原生exe <源文件> <输出.exe>");
            return ExitCode::FAILURE;
        }
        return match run_pack_native(&args[i + 1], &args[i + 2]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if args.iter().any(|a| a == "--符号表" || a == "--symbols") {
        return match dump_symbols() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if let Some(pos) = args.iter().position(|a| a == "--对照表" || a == "--names") {
        let filter = args.get(pos + 1).filter(|a| !a.starts_with('-'));
        dump_name_table(filter.map(|s| s.as_str()));
        return ExitCode::SUCCESS;
    }
    // 打包产物：直接执行内嵌源码，其余参数交给脚本。
    if let Some(src) = embedded_source() {
        return match run_source_args(&src, "<打包程序>", false, &args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let mut dump = false;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--反汇编" | "--dis" => {
                dump = true;
                idx += 1;
            }
            "--原生" | "--native" => {
                set_native_mode(true);
                idx += 1;
            }
            "--调试" | "--debug" | "-d" => {
                set_debug_mode(true);
                idx += 1;
            }
            "--断点" | "--break" | "-b" => {
                if idx + 1 >= args.len() {
                    eprintln!("错误：--断点 后面要跟行号（或 文件:行）");
                    return ExitCode::FAILURE;
                }
                if let Ok(mut b) = debug_breakpoints().lock() {
                    b.push(args[idx + 1].clone());
                }
                set_debug_mode(true);
                idx += 2;
            }
            "--版本" | "--version" | "-V" => {
                println!("源语言 {}（仿 CPython 架构）", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--类型" | "--type" => {
                if idx + 1 >= args.len() {
                    eprintln!("错误：--类型 后面要跟 关闭|警告|错误");
                    return ExitCode::FAILURE;
                }
                match Mode::parse(&args[idx + 1]) {
                    Some(m) => {
                        set_type_mode(m);
                        idx += 2;
                    }
                    None => {
                        eprintln!("错误：无法识别的类型检查模式「{}」", args[idx + 1]);
                        return ExitCode::FAILURE;
                    }
                }
            }
            "--帮助" | "--help" | "-h" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            "--打包" | "--pack" => {
                if idx + 2 >= args.len() {
                    eprintln!("错误：--打包 需要「源文件」和「输出文件」两个参数");
                    return ExitCode::FAILURE;
                }
                let (src_path, out_path) = (args[idx + 1].clone(), args[idx + 2].clone());
                return match pack(&src_path, &out_path) {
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
            s if s.starts_with("--类型=") || s.starts_with("--type=") => {
                let v = s.splitn(2, '=').nth(1).unwrap_or("");
                match Mode::parse(v) {
                    Some(m) => {
                        set_type_mode(m);
                        idx += 1;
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
    let rest = &args[idx..];

    if rest.is_empty() {
        // 交互式解释器。
        return repl();
    }

    if rest[0] == "-c" {
        if rest.len() < 2 {
            eprintln!("错误：-c 后面缺少代码");
            return ExitCode::FAILURE;
        }
        return match run_source(&rest[1], "<命令行>", dump) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    // `-m 模块名`：按 CPython 的习惯在当前目录（以及 `源语言路径`）里
    // 找 `模块名.y`、`模块名\__main__.y`、`模块名\__init__.y` 执行。
    if rest[0] == "-m" {
        if rest.len() < 2 {
            eprintln!("错误：-m 后面缺少模块名");
            return ExitCode::FAILURE;
        }
        let name = &rest[1];
        let found = 定位模块(name);
        let path = match found {
            Some(p) => p,
            None => {
                eprintln!(
                    "错误：找不到模块「{}」（找过当前目录与 源语言路径 下的 {}.y / {}\\__main__.y / {}\\__init__.y）",
                    name, name, name, name
                );
                return ExitCode::FAILURE;
            }
        };
        let src = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("错误：无法读取模块「{}」：{}", path.display(), e);
                return ExitCode::FAILURE;
            }
        };
        let shown = path.display().to_string();
        return match run_source_args(&src, &shown, dump, &rest[2..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    let path = &rest[0];
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("错误：无法读取文件「{}」：{}", path, e);
            return ExitCode::FAILURE;
        }
    };
    match run_source_args(&src, path, dump, &rest[1..]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// `-m 模块名` 的模块定位：当前目录优先，其次 `源语言路径` 里的目录。
/// 依次尝试 `名字.y`、`名字\__main__.y`、`名字\__init__.y`。
fn 定位模块(name: &str) -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd);
    }
    if let Ok(extra) = std::env::var("源语言路径") {
        for part in extra.split(';') {
            let p = part.trim();
            if !p.is_empty() {
                dirs.push(std::path::PathBuf::from(p));
            }
        }
    }
    for dir in dirs {
        for cand in [
            dir.join(format!("{}.y", name)),
            dir.join(name).join("__main__.y"),
            dir.join(name).join("__init__.y"),
        ] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// 取出可执行文件尾部内嵌的源码（若本程序不是打包产物则返回 `None`）。
fn embedded_source() -> Option<String> {    let exe = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&exe).ok()?;
    let len = f.metadata().ok()?.len();
    if len < PACK_TAIL {
        return None;
    }
    f.seek(SeekFrom::End(-(PACK_TAIL as i64))).ok()?;
    let mut tail = [0u8; 24];
    f.read_exact(&mut tail).ok()?;
    if &tail[0..8] != PACK_MAGIC || &tail[16..24] != PACK_MAGIC {
        return None;
    }
    let n = u64::from_le_bytes(tail[8..16].try_into().ok()?) as usize;
    let start = len.checked_sub(PACK_TAIL + n as u64)?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = vec![0u8; n];
    f.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

/// 去掉可能已经存在的内嵌负载（避免打包一个「打包过的」解释器时叠加两层）。
fn strip_payload(data: &mut Vec<u8>) {
    let len = data.len() as u64;
    if len < PACK_TAIL {
        return;
    }
    let tail = &data[(len - PACK_TAIL) as usize..];
    if &tail[0..8] != PACK_MAGIC || &tail[16..24] != PACK_MAGIC {
        return;
    }
    let n = u64::from_le_bytes(tail[8..16].try_into().unwrap()) as u64;
    if let Some(keep) = len.checked_sub(PACK_TAIL + n) {
        data.truncate(keep as usize);
    }
}

/// 把脚本打包成独立可执行文件。
///
/// 做法：复制当前解释器 → 追加源码字节 → 追加尾部（魔数 + 长度 + 魔数）。
/// 运行打包产物时，解释器启动先找自己的尾部，找到就直接执行内嵌源码。
fn pack(src_path: &str, out_path: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("找不到当前解释器：{}", e))?;
    let mut data = std::fs::read(&exe).map_err(|e| format!("读取解释器失败：{}", e))?;
    strip_payload(&mut data);
    let mut src = std::fs::read(src_path).map_err(|e| format!("读取源码失败：{}", e))?;
    // 去掉 UTF-8 BOM，词法器不接受它。
    if src.starts_with(&[0xEF, 0xBB, 0xBF]) {
        src.drain(0..3);
    }
    let n = src.len() as u64;
    data.extend_from_slice(&src);
    data.extend_from_slice(PACK_MAGIC);
    data.extend_from_slice(&n.to_le_bytes());
    data.extend_from_slice(PACK_MAGIC);
    std::fs::write(out_path, &data).map_err(|e| format!("写入失败：{}", e))?;
    Ok(())
}

fn print_usage() {
    println!("源语言 —— 一门完全支持中文的、仿 CPython 架构的动态语言");
    println!();
    println!("用法：");
    println!("  源语言 <文件>            运行脚本");
    println!("  源语言 -c <代码>         执行一段代码");
    println!("  源语言                   进入交互式解释器");
    println!("  源语言 --反汇编 <文件>    打印字节码");
    println!("  源语言 --调试 <文件>      打开调试器（断点/单步/步出/查看栈）");
    println!("  源语言 --断点 12 <文件>   行断点；--断点 函数名 进入函数时停下");
    println!("  源语言 --原生 <文件>      把整数函数编译成机器码并与解释器对拍");
    println!("  源语言 --原生exe <源> <输出.exe>  生成独立的原生可执行文件");
    println!("  源语言 --对照表 [筛选]    列出中文名 ↔ 英文名对照表");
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
/// 把当前控制台的输入/输出代码页切到 UTF-8。
///
/// 只对真正的控制台生效；被重定向到文件/管道时这两个调用无害（直接失败返回 0）。
#[cfg(windows)]
fn 设置控制台为UTF8() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleOutputCP(cp: u32) -> i32;
        fn SetConsoleCP(cp: u32) -> i32;
    }
    const CP_UTF8: u32 = 65001;
    unsafe {
        SetConsoleOutputCP(CP_UTF8);
        SetConsoleCP(CP_UTF8);
    }
}

#[cfg(not(windows))]
fn 设置控制台为UTF8() {}

fn repl() -> ExitCode {
    let interactive = io::stdin().is_terminal();
    if interactive {
        println!("源语言 {}（仿 CPython 架构）", env!("CARGO_PKG_VERSION"));
        println!("输入「退出()」结束。");
    }
    let mut buffer = String::new();
    let mut vm = match yuanyu::vm::Vm::new() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    loop {
        if interactive {
            if buffer.is_empty() {
                print!(">>> ");
            } else {
                print!("... ");
            }
            let _ = io::stdout().flush();
        }
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) => {
                // 输入结束：把剩下的内容当最后一段执行。
                if !buffer.trim().is_empty() {
                    let src = std::mem::take(&mut buffer);
                    run_repl_chunk(&mut vm, &src);
                }
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
        let blank = line.trim().is_empty();
        if blank {
            if buffer.trim().is_empty() {
                buffer.clear();
                continue;
            }
            // 空行结束一个代码块。
        } else {
            let trimmed = line.trim_end();
            let is_header = trimmed.ends_with(':') || trimmed.ends_with('：');
            let is_continuation = line.starts_with(' ') || line.starts_with('\t');
            buffer.push_str(&line);
            if is_header || (is_continuation && !buffer.trim().is_empty()) {
                continue;
            }
        }
        let src = std::mem::take(&mut buffer);
        run_repl_chunk(&mut vm, &src);
    }
    ExitCode::SUCCESS
}

/// 交互式解释器里执行一段源码，并把结果打印出来。
fn run_repl_chunk(vm: &mut yuanyu::vm::Vm, src: &str) {
    match compile(src, "<交互>") {
        Ok(code) => match vm.run_repl_code(code) {
            Ok(v) => {
                if !matches!(v, Value::None) {
                    match vm.repr_of(&v) {
                        Ok(s) => println!("{}", s),
                        Err(e) => eprintln!("{}", e),
                    }
                }
            }
            Err(e) => print_runtime_error(&e),
        },
        Err(e) => eprintln!("{}", e),
    }
}

/// 让 `Read` 被引用（保留标准输入的扩展点）。
#[allow(dead_code)]
fn _read_hint() {
    let mut s = String::new();
    let _ = io::stdin().read_to_string(&mut s);
}

