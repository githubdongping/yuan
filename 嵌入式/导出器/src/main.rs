//! 嵌入式导出器：把 `.y` 编译成桌面字节码，打印摘要 / 反汇编 / 生成 MCU 可用的 C 数据。
//!
//! 用法：
//!   导出器 <文件.y>                  # 打印代码对象摘要
//!   导出器 <文件.y> --反汇编          # 打印与 `源语言.exe --反汇编` 逐字节一致的文本
//!   导出器 <文件.y> --输出 <输出.c>   # 生成 `sy_program.h` 约定的 C 数据（M1）
//!   导出器 <文件.y> --输出容器 <输出.sy> # 生成板载程序容器 SYPK1（板上装载用）

#![allow(dead_code, non_snake_case)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::ExitCode;

use yuanyu::字节码::{处理器种类, 操作, 代码对象};
use yuanyu::语法树::{一元运算, 二元运算, 比较运算};
use yuanyu::值;

#[path = "容器.rs"]
mod 容器;
use 容器::{写容器, 汇编, 函数项};

/// 递归统计：代码对象个数、指令总数、各操作码出现次数。
fn 汇总(
    码: &代码对象,
    统计: &mut BTreeMap<String, usize>,
    对象数: &mut usize,
    指令数: &mut usize,
) {
    *对象数 += 1;
    *指令数 += 码.指令表.len();
    for 指 in &码.指令表 {
        *统计.entry(操作名(&指.操作码)).or_insert(0) += 1;
    }
    for 子 in &码.代码表 {
        汇总(子, 统计, 对象数, 指令数);
    }
}

/// `操作` 的 Debug 形如 `装载常量(0)` / `压入处理器 { .. }`，这里只取变体名。
fn 操作名(操作: &操作) -> String {
    let 文 = format!("{:?}", 操作);
    let 切点 = 文.find(|c| c == '(' || c == '{' || c == ' ');
    切点.map_or(文.clone(), |i| 文[..i].to_string())
}

fn 用法() {
    eprintln!("用法：导出器 <文件.y> [--反汇编 | --输出 <输出.c> | --输出容器 <输出.sy> | --内存报告]");
    eprintln!("  --反汇编       打印与桌面 `源语言.exe --反汇编` 完全一致的反汇编文本");
    eprintln!("  --输出 <路径>  生成嵌入式运行时约定格式的 C 源码（M1 子集）");
    eprintln!("  --输出容器 <路径>  生成板载程序容器 SYPK1（板上装载用）");
    eprintln!("  --内存报告     估算生成的静态数据与运行时堆占用");
}

/// 导出用操作码编号（与 `嵌入式/运行时/sy_program.h` 中的 `SY_操作_*` 一一对应）。
fn 操作编号(o: &操作) -> Option<(u8, i32)> {
    Some(match o {
        操作::装载常量(i) => (0, *i as i32),
        操作::装载名称(i) => (1, *i as i32),
        操作::存储名称(i) => (2, *i as i32),
        操作::装载全局(i) => (3, *i as i32),
        操作::存储全局(i) => (4, *i as i32),
        操作::装载局部(i) => (5, *i as i32),
        操作::存储局部(i) => (6, *i as i32),
        操作::装载单元(i) => (28, *i as i32),
        操作::存储单元(i) => (29, *i as i32),
        操作::装载自由(i) => (30, *i as i32),
        操作::存储自由(i) => (31, *i as i32),
        操作::弹出值 => (7, 0),
        操作::复制栈顶 => (8, 0),
        操作::二元运算(x) => (9, 二元运算编号(x)),
        操作::一元运算(x) => (10, 一元运算编号(x)),
        操作::比较(x) => (11, 比较运算编号(x)),
        操作::跳转(t) => (12, *t as i32),
        操作::弹出并假跳转(t) => (13, *t as i32),
        操作::弹出并真跳转(t) => (14, *t as i32),
        操作::调用(n) => (15, *n as i32),
        操作::返回 => (16, 0),
        操作::构建文本(n) => (17, *n as i32),
        操作::构建列表(n) => (18, *n as i32),
        操作::构建元组(n) => (19, *n as i32),
        操作::格式化值(_) => (23, 0),
        操作::取项 => (24, 0),
        操作::设项 => (25, 0),
        操作::旋转三 => (26, 0),
        操作::取迭代器 => (20, 0),
        操作::循环迭代(t) => (21, *t as i32),
        操作::装载属性(i) => (22, *i as i32),
        _ => return None,
    })
}

fn 二元运算编号(x: &二元运算) -> i32 {
    match x {
        二元运算::加 => 0,
        二元运算::减 => 1,
        二元运算::乘 => 2,
        二元运算::矩阵乘 => 3,
        二元运算::除 => 4,
        二元运算::整除 => 5,
        二元运算::取模 => 6,
        二元运算::幂 => 7,
        二元运算::左移 => 8,
        二元运算::右移 => 9,
        二元运算::按位或 => 10,
        二元运算::按位异或 => 11,
        二元运算::按位与 => 12,
    }
}

fn 一元运算编号(x: &一元运算) -> i32 {
    match x {
        一元运算::非 => 0,
        一元运算::正 => 1,
        一元运算::负 => 2,
        一元运算::按位取反 => 3,
    }
}

fn 比较运算编号(x: &比较运算) -> i32 {
    match x {
        比较运算::相等 => 0,
        比较运算::不等 => 1,
        比较运算::小于 => 2,
        比较运算::小于等于 => 3,
        比较运算::大于 => 4,
        比较运算::大于等于 => 5,
        比较运算::是 => 6,
        比较运算::不是 => 7,
        比较运算::在 => 8,
        比较运算::不在 => 9,
    }
}

/// 把文本转成 C 字符串字面量，非 ASCII 用三位八进制转义（UTF-8 字节）。
fn c文本(s: &str) -> String {
    let mut 出 = String::from("\"");
    for b in s.as_bytes() {
        match b {
            b'"' => 出.push_str("\\\""),
            b'\\' => 出.push_str("\\\\"),
            b'\n' => 出.push_str("\\n"),
            b'\r' => 出.push_str("\\r"),
            b'\t' => 出.push_str("\\t"),
            0x20..=0x7e => 出.push(*b as char),
            _ => {
                let _ = write!(出, "\\{:03o}", b);
            }
        }
    }
    出.push('"');
    出
}

/// 常量池 → C 定义；返回（常量表初始化项, 额外定义）。
fn 常量定义(常量表: &[值]) -> Result<(Vec<String>, String), String> {
    let mut 项 = Vec::new();
    let mut 附加 = String::new();
    for (i, 常) in 常量表.iter().enumerate() {
        let 表达式 = 常量表达式(常, i, &mut 附加)?;
        项.push(表达式);
    }
    Ok((项, 附加))
}

fn 常量表达式(v: &值, id: usize, 附加: &mut String) -> Result<String, String> {
    Ok(match v {
        值::空 => "{ .标签 = SY_标签_空, .数据 = { .整数 = 0 } }".to_string(),
        值::布尔(b) => format!(
            "{{ .标签 = SY_标签_布尔, .数据 = {{ .整数 = {} }} }}",
            if *b { 1 } else { 0 }
        ),
        值::整数(n) => format!(
            "{{ .标签 = SY_标签_整数, .数据 = {{ .整数 = {}LL }} }}",
            n
        ),
        值::浮点(x) => format!(
            "{{ .标签 = SY_标签_浮点, .数据 = {{ .浮点 = {:?} }} }}",
            x
        ),
        值::文本(s) => {
            let 名 = format!("文本池_{}", id);
            let _ = writeln!(附加, "static const char {}[] = {};", 名, c文本(s));
            format!("{{ .标签 = SY_标签_文本, .数据 = {{ .文本 = {} }} }}", 名)
        }
        值::元组(项) => {
            let 名 = format!("元组池_{}_元素", id);
            let mut 元素 = Vec::new();
            for (j, 元) in 项.iter().enumerate() {
                元素.push(常量表达式(元, id * 100 + j, 附加)?);
            }
            let _ = writeln!(
                附加,
                "static const sy_值 {}[] = {{ {} }};",
                名,
                元素.join(", ")
            );
            format!(
                "{{ .标签 = SY_标签_元组, .数据 = {{ .元组 = {{ {}, {} }} }} }}",
                名,
                项.len()
            )
        }
        其他 => return Err(format!("M1 暂不支持该常量：{:?}", 其他)),
    })
}

fn 收集码<'a>(码: &'a 代码对象, 出: &mut Vec<&'a 代码对象>) {
    出.push(码);
    for 子 in &码.代码表 {
        收集码(子, 出);
    }
}

/// 把一条字节码映射成（操作码, 操作数）：常量/名字统一到合并后的全局池。
fn 映射指令(
    操作码: &操作,
    当前码: &代码对象,
    常量基: usize,
    名称映射: &[usize],
    id映射: &std::collections::HashMap<usize, usize>,
    导入表: &std::collections::HashMap<String, usize>,
    异常表: &mut Vec<i32>,
    星号表: &mut Vec<i32>,
    入口: usize,
) -> Result<(u8, i32), String> {
    Ok(match 操作码 {
        操作::装载常量(i) => (0, (常量基 + *i) as i32),
        操作::装载名称(i) => (1, 名称映射[*i] as i32),
        操作::存储名称(i) => (2, 名称映射[*i] as i32),
        操作::装载全局(i) => (3, 名称映射[*i] as i32),
        操作::存储全局(i) => (4, 名称映射[*i] as i32),
        操作::装载局部(i) => (5, *i as i32),
        操作::存储局部(i) => (6, *i as i32),
        操作::跳转(t) => (12, (入口 + *t) as i32),
        操作::弹出并假跳转(t) => (13, (入口 + *t) as i32),
        操作::弹出并真跳转(t) => (14, (入口 + *t) as i32),
        操作::循环迭代(t) => (21, (入口 + *t) as i32),
        操作::创建函数 {
            代码,
            默认值个数,
            仅关键字默认值个数,
            标志,
            闭包,
        } => {
            let _ = 闭包;
            if *默认值个数 != 0 || *仅关键字默认值个数 != 0 || *标志 != 0 {
                return Err(format!("M3 暂不支持默认值/生成器：{:?}", 操作码));
            }
            let 子: &代码对象 = 当前码
                .代码表
                .get(*代码)
                .ok_or_else(|| "创建函数：代码下标越界".to_string())?;
            let id = id映射
                .get(&(子 as *const 代码对象 as usize))
                .ok_or_else(|| "创建函数：找不到函数对象".to_string())?;
            (27, (*id - 1) as i32) /* 函数表下标 = 全局 id - 1（0 是模块体） */
        }
        操作::创建类 { 代码, 基类个数, .. } => {
            if *基类个数 != 0 {
                return Err("M4 暂不支持继承（基类数为 0）".to_string());
            }
            let 子: &代码对象 = 当前码
                .代码表
                .get(*代码)
                .ok_or_else(|| "创建类：代码下标越界".to_string())?;
            let id = id映射
                .get(&(子 as *const 代码对象 as usize))
                .ok_or_else(|| "创建类：找不到类体".to_string())?;
            (33, *id as i32)
        }
        操作::存储属性(i) => (34, 名称映射[*i] as i32),
        操作::压入处理器 { 目标, 种类, 槽位 } => {
            let 种: i32 = match 种类 {
                处理器种类::捕获 => 0,
                处理器种类::最终 => 1,
                处理器种类::使用 => 2,
                处理器种类::异步使用 => 3,
            };
            let 槽 = 槽位.map(|s| (s as i32) & 0x3F).unwrap_or(0);
            (36, (种 << 30) | (槽 << 24) | (((入口 + *目标) as i32) & 0xFFFFFF))
        }
        操作::弹出处理器 => (37, 0),
        操作::检查异常 { 目标, 绑定, 失败目标 } => {
            let 下标 = 异常表.len() / 4;
            异常表.push(0);
            异常表.push((入口 + *目标) as i32);
            异常表.push((入口 + *失败目标) as i32);
            异常表.push(绑定.map(|b| b as i32).unwrap_or(-1));
            (38, 下标 as i32)
        }
        操作::捕获全部 { 目标, 绑定 } => {
            let 下标 = 异常表.len() / 4;
            异常表.push(1);
            异常表.push((入口 + *目标) as i32);
            异常表.push(0);
            异常表.push(绑定.map(|b| b as i32).unwrap_or(-1));
            (38, 下标 as i32)
        }
        操作::检查星号 { 目标, 失败目标, 绑定, 剩余 } => {
            let 下标 = 星号表.len() / 4;
            星号表.push((入口 + *目标) as i32);
            星号表.push((入口 + *失败目标) as i32);
            星号表.push(*绑定 as i32);
            星号表.push(*剩余 as i32);
            (47, 下标 as i32)
        }
        操作::星号结束 { 剩余 } => (48, *剩余 as i32),
        操作::抛出 => (39, 0),
        操作::弹出异常 => (40, 0),
        操作::断言失败 => (41, 0),
        操作::交换 => (35, 0),
        操作::建立使用 => (42, 0),
        操作::结束使用 { 退出槽 } => (43, *退出槽 as i32),
        操作::装载属性(i) => (22, 名称映射[*i] as i32),
        操作::导入(n) => {
            let 名 = 当前码
                .名称表
                .get(*n)
                .ok_or_else(|| "导入：名字下标越界".to_string())?;
            let 下标 = 导入表
                .get(名)
                .ok_or_else(|| format!("M3 暂不支持导入模块「{}」", 名))?;
            (32, *下标 as i32)
        }
        _ => 操作编号(操作码).ok_or_else(|| format!("M1 暂不支持操作：{:?}", 操作码))?,
    })
}

/// 编译期读取并编译被导入的同目录模块（只取模块级函数，不执行模块体）。
fn 加载模块(文件: &std::path::Path) -> Result<std::rc::Rc<代码对象>, String> {
    let 路径 = 文件.display().to_string();
    let 来源 = std::fs::read_to_string(文件)
        .map_err(|_| format!("M3 暂不支持导入模块：找不到 {}", 路径))?;
    let 模块 = yuanyu::解析器::解析_源码(&来源, &路径).map_err(|e| e.to_string())?;
    let 表 = yuanyu::符号表::构建(&模块);
    yuanyu::编译器::编译器对象::新建(表, &路径)
        .编译源码(&模块)
        .map_err(|e| e.to_string())
}

/// 把程序编译成各种表：导入模块内联、名字与常量合并、指令映射。
fn 汇编程序(路径: &str, 根: &代码对象) -> Result<汇编, String> {
    use std::collections::{BTreeMap, HashMap};

    let mut 全部: Vec<&代码对象> = Vec::new();
    收集码(根, &mut 全部);

    // 导入：编译期把同目录 `<名>.y` 的模块级函数展开进函数表（不执行模块体）。
    let 目录 = std::path::Path::new(路径)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut 导入模块: Vec<(String, std::rc::Rc<代码对象>)> = Vec::new();
    let mut 导入表: HashMap<String, usize> = HashMap::new();
    for 指 in &根.指令表 {
        let 名 = match &指.操作码 {
            操作::导入(n) => 根.名称表.get(*n).cloned().unwrap_or_default(),
            _ => continue,
        };
        if 导入表.contains_key(&名) {
            continue;
        }
        let 文件 = 目录.join(format!("{}.y", 名));
        导入模块.push((名.clone(), 加载模块(&文件)?));
        导入表.insert(名, 导入模块.len() - 1);
    }
    for (_, 码) in &导入模块 {
        收集码(&**码, &mut 全部);
    }

    let mut id映射: HashMap<usize, usize> = HashMap::new();
    for (i, c) in 全部.iter().enumerate() {
        id映射.insert(*c as *const 代码对象 as usize, i);
    }

    // 名字：按字符串去重合并成全局名表，各代码对象保留自己的下标映射。
    let mut 名表: Vec<String> = Vec::new();
    let mut 名索引: BTreeMap<String, usize> = BTreeMap::new();
    let mut 名称映射: Vec<Vec<usize>> = Vec::new();
    for c in &全部 {
        let mut m = Vec::new();
        for n in &c.名称表 {
            let idx = *名索引.entry(n.clone()).or_insert_with(|| {
                名表.push(n.clone());
                名表.len() - 1
            });
            m.push(idx);
        }
        名称映射.push(m);
    }

    // 常量：逐代码对象追加到全局常量池。
    let mut 常量总: Vec<值> = Vec::new();
    let mut 常量基: Vec<usize> = Vec::new();
    for c in &全部 {
        常量基.push(常量总.len());
        for k in &c.常量表 {
            常量总.push(k.clone());
        }
    }

    let mut 异常表: Vec<i32> = Vec::new();
    let mut 星号表: Vec<i32> = Vec::new();
    let mut 操作码: Vec<u8> = Vec::new();
    let mut 操作数: Vec<i32> = Vec::new();
    let mut 行号: Vec<i32> = Vec::new();
    let mut 入口: Vec<usize> = Vec::new();
    for (ci, c) in 全部.iter().enumerate() {
        入口.push(操作码.len());
        for 指 in &c.指令表 {
            let (op, 参) = 映射指令(
                &指.操作码,
                c,
                常量基[ci],
                &名称映射[ci],
                &id映射,
                &导入表,
                &mut 异常表,
                &mut 星号表,
                入口[ci],
            )?;
            操作码.push(op);
            操作数.push(参);
            行号.push(指.行 as i32);
        }
    }
    /* __退出__ 返回后的收尾指令固定放在程序末尾。 */
    操作码.push(46);
    操作数.push(0);
    行号.push(0);

    let 函数数 = 全部.len() - 1;

    // 捕获表：每个被内层捕获的代码对象，记录它在创建者帧单元数组里的下标。
    let mut 捕获: HashMap<usize, Vec<usize>> = HashMap::new();
    for c in &全部 {
        for 指 in &c.指令表 {
            if let 操作::创建函数 { 代码, 闭包, .. } = &指.操作码 {
                if let Some(子) = c.代码表.get(*代码) {
                    let 指针 = &**子 as *const 代码对象 as usize;
                    let id = id映射[&指针];
                    捕获.entry(id).or_insert_with(|| 闭包.clone());
                }
            }
        }
    }

    let mut 函数: Vec<函数项> = Vec::new();
    for (i, c) in 全部.iter().enumerate().skip(1) {
        let 表 = 捕获.get(&i);
        let mut 参元: Vec<u16> = Vec::new();
        for n in &c.参数名表 {
            参元.push(match c.单元变量表.iter().position(|x| x == n) {
                Some(j) => (j + 1) as u16,
                None => 0,
            });
        }
        // 参数槽：参数名表顺序 → 变量名表槽位；被内层捕获的形参不在局部表里，记 0xFFFF。
        let 参槽: Vec<u16> = c
            .参数名表
            .iter()
            .map(|n| c.变量名表.iter().position(|x| x == n).map(|j| j as u16).unwrap_or(0xFFFFu16))
            .collect();
        函数.push(函数项 {
            名称: c.名称.clone(),
            入口: 入口[i],
            参数数: c.参数个数,
            局部数: c.变量名表.len(),
            自由数: c.自由变量表.len(),
            单元数: c.单元变量表.len(),
            捕获表: 表.map(|v| v.iter().map(|x| *x as u16).collect()),
            参数单元: 参元,
            参数槽: 参槽,
        });
    }

    let mut 模块: Vec<(String, Vec<(String, usize)>)> = Vec::new();
    for (名, 码) in 导入模块.iter() {
        let mut 元素: Vec<(String, usize)> = Vec::new();
        for 子 in &码.代码表 {
            let 指针 = &**子 as *const 代码对象 as usize;
            if let Some(id) = id映射.get(&指针) {
                元素.push((子.名称.clone(), id - 1));
            }
        }
        模块.push((名.clone(), 元素));
    }

    Ok(汇编 {
        名表,
        常量: 常量总,
        操作码,
        操作数,
        行号,
        函数,
        函数数,
        模块,
        异常表,
        星号表,
    })
}

/// 生成 C 源码（M1 子集）：把各种表写成 `sy_program.h` 约定的静态数据。
fn 生成C(路径: &str, a: &汇编) -> Result<String, String> {
    let (常量项, 常量附加) = 常量定义(&a.常量)?;

    let mut 捕获声明: Vec<String> = Vec::new();
    let mut 函数项: Vec<String> = Vec::new();
    for (i, f) in a.函数.iter().enumerate() {
        let 全局 = i + 1; /* 函数表下标 = 全局 id - 1（0 是模块体） */
        let 有参元 = f.参数单元.iter().any(|x| *x != 0);
        let 有参槽 = !f.参数槽.is_empty();
        if 有参元 {
            捕获声明.push(format!(
                "static const unsigned short 参数单元_{}[] = {{ {} }};",
                全局,
                f.参数单元.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
            ));
        }
        if 有参槽 {
            捕获声明.push(format!(
                "static const unsigned short 参数槽_{}[] = {{ {} }};",
                全局,
                f.参数槽.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
            ));
        }
        if let Some(表) = &f.捕获表 {
            捕获声明.push(format!(
                "static const unsigned short 捕获表_{}[] = {{ {} }};",
                全局,
                if 表.is_empty() {
                    "0".to_string()
                } else {
                    表.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
                }
            ));
        }
        函数项.push(format!(
            "{{ .入口 = {}, .参数数 = {}, .局部数 = {}, .自由数 = {}, .单元数 = {}, .捕获数 = {}, .捕获表 = {}, .参数单元 = {}, .参数单元数 = {}, .参数槽 = {}, .参数槽数 = {}, .名称 = {} }}",
            f.入口,
            f.参数数,
            f.局部数,
            f.自由数,
            f.单元数,
            f.捕获表.as_ref().map(|v| v.len()).unwrap_or(0),
            if f.捕获表.is_some() { format!("捕获表_{}", 全局) } else { "NULL".to_string() },
            if 有参元 { format!("参数单元_{}", 全局) } else { "NULL".to_string() },
            if 有参元 { f.参数单元.len() } else { 0 },
            if 有参槽 { format!("参数槽_{}", 全局) } else { "NULL".to_string() },
            f.参数槽.len(),
            c文本(&f.名称)
        ));
    }
    if 函数项.is_empty() {
        函数项.push(
            "{ .入口 = 0, .参数数 = 0, .局部数 = 0, .自由数 = 0, .单元数 = 0, .捕获数 = 0, .捕获表 = NULL, .参数单元 = NULL, .参数单元数 = 0, .参数槽 = NULL, .参数槽数 = 0, .名称 = \"\" }"
                .to_string(),
        );
    }

    let mut 模块项声明: Vec<String> = Vec::new();
    let mut 模块表项: Vec<String> = Vec::new();
    for (i, (名, 元素表)) in a.模块.iter().enumerate() {
        let mut 元素: Vec<String> = Vec::new();
        for (子名, 序号) in 元素表 {
            元素.push(format!("{{ {}, {} }}", c文本(子名), 序号));
        }
        模块项声明.push(format!(
            "static const sy_模块项 模块项_{}[] = {{ {} }};",
            i,
            if 元素.is_empty() {
                "{ \"\", 0 }".to_string()
            } else {
                元素.join(", ")
            }
        ));
        模块表项.push(format!("{{ {}, {}, 模块项_{} }}", c文本(名), 元素表.len(), i));
    }

    let mut 出 = String::new();
    let _ = writeln!(出, "/* 由 嵌入式/导出器 生成，勿手改。源文件：{} */", 路径);
    let _ = writeln!(出, "#include \"sy_program.h\"");
    let _ = writeln!(
        出,
        "/* {}（桌面解释器与 C 运行时共同约定的字节码格式）*/",
        yuanyu::字节码格式::版本说明()
    );
    let _ = writeln!(
        出,
        "const unsigned SY_程序字节码格式版本 = {}u;",
        yuanyu::字节码格式::版本
    );
    let _ = writeln!(出);
    出.push_str(&常量附加);
    let _ = writeln!(
        出,
        "static const char* const 名表[] = {{ {} }};",
        if a.名表.is_empty() {
            "空指针".to_string()
        } else {
            a.名表.iter().map(|n| c文本(n)).collect::<Vec<_>>().join(", ")
        }
    );
    let _ = writeln!(出, "static const sy_值 常量表[] = {{ {} }};", 常量项.join(", "));
    let _ = writeln!(
        出,
        "static const unsigned char 操作码表[] = {{ {} }};",
        a.操作码.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
    );
    let _ = writeln!(
        出,
        "static const int 操作数表[] = {{ {} }};",
        a.操作数.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
    );
    let _ = writeln!(
        出,
        "static const int 行表[] = {{ {} }};",
        a.行号.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
    );
    for 行 in &捕获声明 {
        let _ = writeln!(出, "{}", 行);
    }
    for 行 in &模块项声明 {
        let _ = writeln!(出, "{}", 行);
    }
    if 模块表项.is_empty() {
        let _ = writeln!(出, "static const sy_模块 模块表[] = {{ {{ NULL, 0, NULL }} }};");
    } else {
        let _ = writeln!(出, "static const sy_模块 模块表[] = {{ {} }};", 模块表项.join(", "));
    }
    if a.异常表.is_empty() {
        let _ = writeln!(出, "static const int 异常表[] = {{ 0 }};");
    } else {
        let _ = writeln!(
            出,
            "static const int 异常表[] = {{ {} }};",
            a.异常表.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
        );
    }
    if a.星号表.is_empty() {
        let _ = writeln!(出, "static const int 星号表[] = {{ 0 }};");
    } else {
        let _ = writeln!(
            出,
            "static const int 星号表[] = {{ {} }};",
            a.星号表.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
        );
    }
    let _ = writeln!(出, "static const sy_函数 函数表[] = {{ {} }};", 函数项.join(", "));
    let _ = writeln!(出);
    let _ = writeln!(出, "const sy_程序 SY_主程序 = {{");
    let _ = writeln!(出, "    .名表 = 名表,");
    let _ = writeln!(出, "    .名字数 = {},", a.名表.len());
    let _ = writeln!(出, "    .常量表 = 常量表,");
    let _ = writeln!(出, "    .常量数 = {},", a.常量.len());
    let _ = writeln!(出, "    .操作码 = 操作码表,");
    let _ = writeln!(出, "    .操作数 = 操作数表,");
    let _ = writeln!(出, "    .行号 = 行表,");
    let _ = writeln!(出, "    .指令数 = {},", a.操作码.len());
    let _ = writeln!(出, "    .函数表 = 函数表,");
    let _ = writeln!(出, "    .函数数 = {},", a.函数数);
    let _ = writeln!(出, "    .模块表 = 模块表,");
    let _ = writeln!(出, "    .模块数 = {},", a.模块.len());
    let _ = writeln!(出, "    .异常表 = 异常表,");
    let _ = writeln!(出, "    .异常项数 = {},", a.异常表.len() / 4);
    let _ = writeln!(出, "    .星号表 = 星号表,");
    let _ = writeln!(出, "    .星号项数 = {},", a.星号表.len() / 4);
    let _ = writeln!(出, "}};");
    Ok(出)
}

/// 估算一次导出在 MCU 上占用的静态数据与固定运行时池。
fn 内存报告(路径: &str, 根: &代码对象) -> String {
    let mut 码 = Vec::new();
    收集码(根, &mut 码);

    let mut 指令数 = 0usize;
    let mut 常量数 = 0usize;
    let mut 常量字节 = 0usize;
    let mut 名称表 = BTreeMap::<String, usize>::new();
    let mut 局部槽最大 = 0usize;
    for c in &码 {
        指令数 += c.指令表.len();
        局部槽最大 = 局部槽最大.max(c.变量名表.len());
        for k in &c.常量表 {
            常量数 += 1;
            常量字节 += match k {
                值::文本(s) => s.len() + 1,
                _ => 16,
            };
        }
        for n in c.名称表.iter().chain(c.变量名表.iter()) {
            *名称表.entry(n.clone()).or_insert(0) += 1;
        }
    }
    let 名称字节: usize = 名称表.keys().map(|n| n.len() + 1).sum();
    // 运行时是「uint8 操作码[] + int32 操作数[]」平行数组，每条 5 字节。
    let 指令字节 = 指令数 * 5;
    let 静态合计 = 指令字节 + 常量字节 + 名称字节;

    let 配置 = 读配置();
    let 堆 = 配置.get("SY_堆大小").copied().unwrap_or(0);
    let 文本池 = 配置.get("SY_文本池大小").copied().unwrap_or(0);
    let 列表池 = 配置
        .get("SY_列表槽")
        .copied()
        .unwrap_or(0)
        * 16usize;

    let mut 行 = Vec::new();
    行.push(format!("程序：{}", 路径));
    行.push(format!("函数对象：{} 个（最深层局部槽 {} 个）", 码.len(), 局部槽最大));
    行.push(format!("指令：{} 条 / {} 字节（5 字节/条）", 指令数, 指令字节));
    行.push(format!("常量池：{} 个 / {} 字节", 常量数, 常量字节));
    行.push(format!("名称表：{} 个 / {} 字节（去重后）", 名称表.len(), 名称字节));
    行.push(format!("静态数据合计：{} 字节（约 {:.1} KB）", 静态合计, 静态合计 as f64 / 1024.0));
    行.push(format!(
        "固定池：堆 {} 字节、文本池 {} 字节、列表池 {} 字节",
        堆, 文本池, 列表池
    ));
    行.join("\n")
}

/// 从 `嵌入式/运行时/sy_config.h` 读 `#define SY_xxx 数字`。
fn 读配置() -> BTreeMap<String, usize> {
    let mut 出 = BTreeMap::new();
    let mut 候选 = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        let mut p = exe.as_path();
        for _ in 0..6 {
            if let Some(父) = p.parent() {
                p = 父;
                候选.push(p.join("嵌入式/运行时/sy_config.h"));
                候选.push(p.join("运行时/sy_config.h"));
            } else {
                break;
            }
        }
    }
    候选.push(std::path::PathBuf::from("嵌入式/运行时/sy_config.h"));
    for 路径 in 候选 {
        let Ok(文本) = std::fs::read_to_string(&路径) else { continue };
        for 行 in 文本.lines() {
            let 行 = 行.trim();
            let Some(余) = 行.strip_prefix("#define SY_") else { continue };
            let mut 部件 = 余.split_whitespace();
            let Some(名) = 部件.next() else { continue };
            let Some(值) = 部件.next() else { continue };
            let 值 = 值.trim_end_matches('u').trim_end_matches('U');
            if let Ok(n) = 值.parse::<usize>() {
                出.insert(format!("SY_{}", 名), n);
            }
        }
        if !出.is_empty() {
            break;
        }
    }
    出
}

/// 校验本机 C 运行时声明的字节码格式版本与桌面解释器一致。
///
/// 不一致时**必须**停下来：硬着头皮生成出来的 C 数据，跑到板子上是
/// 「能跑但结果是错的」，那种 bug 比编译不过难查一百倍。
fn 校验格式版本() -> Result<(), String> {
    let 配置 = 读配置();
    let Some(运行时版本) = 配置.get("SY_字节码格式版本") else {
        return Err(
            "运行时/sy_config.h 里没有 SY_字节码格式版本；\n\n请补一行：\n  #define SY_字节码格式版本 {}u".to_string()
                .replace("{}", &yuanyu::字节码格式::版本.to_string()),
        );
    };
    let 桌面版本 = yuanyu::字节码格式::版本 as usize;
    if *运行时版本 != 桌面版本 {
        return Err(format!(
            "字节码格式不一致：桌面解释器是 v{}，运行时/sy_config.h 写的是 v{}。\n\n两端必须同版本；改完记得同步两仓的 字节码格式版本.txt 并一起提交。",
            桌面版本, 运行时版本
        ));
    }
    Ok(())
}

fn main() -> ExitCode {
    let 实参: Vec<String> = std::env::args().skip(1).collect();

    let mut 文件名: Option<String> = None;
    let mut 要反汇编 = false;
    let mut 要内存报告 = false;
    let mut 输出路径: Option<String> = None;
    let mut 等输出 = false;
    let mut 容器路径: Option<String> = None;
    let mut 等容器 = false;
    for a in &实参 {
        if 等输出 {
            输出路径 = Some(a.clone());
            等输出 = false;
            continue;
        }
        if 等容器 {
            容器路径 = Some(a.clone());
            等容器 = false;
            continue;
        }
        match a.as_str() {
            "--反汇编" | "--dis" => 要反汇编 = true,
            "--内存报告" | "--mem" => 要内存报告 = true,
            "--输出" | "-o" => 等输出 = true,
            "--输出容器" | "--容器" | "--sy" => 等容器 = true,
            "-h" | "--帮助" | "--help" => {
                用法();
                return ExitCode::SUCCESS;
            }
            _ if 文件名.is_none() => 文件名 = Some(a.clone()),
            _ => {
                eprintln!("错误：多余的参数「{}」", a);
                用法();
                return ExitCode::FAILURE;
            }
        }
    }
    if 等输出 {
        eprintln!("错误：--输出 需要一个路径");
        return ExitCode::FAILURE;
    }
    if 等容器 {
        eprintln!("错误：--输出容器 需要一个路径");
        return ExitCode::FAILURE;
    }

    let Some(路径) = 文件名 else {
        用法();
        return ExitCode::FAILURE;
    };

    let 来源 = match std::fs::read_to_string(&路径) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("错误：读不了文件 {}：{}", 路径, e);
            return ExitCode::FAILURE;
        }
    };

    let 模块 = match yuanyu::解析器::解析_源码(&来源, &路径) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    // 字节码格式契约：桌面解释器 ↔ C 运行时。不一致就别往下走。
    if let Err(e) = 校验格式版本() {
        eprintln!("错误：{}", e);
        return ExitCode::FAILURE;
    }
    let 表 = yuanyu::符号表::构建(&模块);
    let 代码值 = match yuanyu::编译器::编译器对象::新建(表, &路径).编译源码(&模块) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    if let Some(输出) = 容器路径 {
        let 表 = match 汇编程序(&路径, &代码值) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("导出失败：{}", e);
                return ExitCode::FAILURE;
            }
        };
        match 写容器(&表) {
            Ok(字节) => {
                if let Err(e) = std::fs::write(&输出, 字节) {
                    eprintln!("错误：写不了 {}：{}", 输出, e);
                    return ExitCode::FAILURE;
                }
                println!("已生成：{}", 输出);
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("导出失败：{}", e);
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(输出) = 输出路径 {
        match 汇编程序(&路径, &代码值).and_then(|a| 生成C(&路径, &a)) {
            Ok(文本) => {
                if let Err(e) = std::fs::write(&输出, 文本) {
                    eprintln!("错误：写不了 {}：{}", 输出, e);
                    return ExitCode::FAILURE;
                }
                println!("已生成：{}", 输出);
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("导出失败：{}", e);
                return ExitCode::FAILURE;
            }
        }
    }

    if 要反汇编 {
        println!("{}", 代码值.反汇编文本());
        return ExitCode::SUCCESS;
    }

    if 要内存报告 {
        println!("{}", 内存报告(&路径, &代码值));
        return ExitCode::SUCCESS;
    }

    let mut 统计: BTreeMap<String, usize> = BTreeMap::new();
    let mut 对象数 = 0usize;
    let mut 指令数 = 0usize;
    汇总(&代码值, &mut 统计, &mut 对象数, &mut 指令数);

    println!("程序：{}", 路径);
    println!("代码对象数：{}（含嵌套）", 对象数);
    println!("指令总数：{}", 指令数);
    println!("常量个数：{}", 代码值.常量表.len());
    println!("名字个数：{}", 代码值.名称表.len());
    println!("操作码使用情况（{} 种）：", 统计.len());
    for (名, 次) in &统计 {
        println!("  {:<24} {}", 名, 次);
    }
    ExitCode::SUCCESS
}
