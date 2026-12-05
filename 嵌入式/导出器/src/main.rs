//! 嵌入式导出器（M0）：把 `.y` 编译成桌面字节码，打印摘要或反汇编。
//!
//! 它**不自己实现**词法/语法/编译，而是直接调用桌面的
//! `解析器 → 符号表 → 编译器` 管线——同一份语义，导出结果才可信。
//!
//! 用法：
//!   导出器 <文件.y>             # 打印代码对象摘要（M1 规划用）
//!   导出器 <文件.y> --反汇编     # 打印与 `源语言.exe --反汇编` 逐字节一致的文本

use std::collections::BTreeMap;
use std::process::ExitCode;

/// 递归统计：代码对象个数、指令总数、各操作码出现次数。
fn 汇总(
    码: &yuanyu::字节码::代码对象,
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
fn 操作名(操作: &yuanyu::字节码::操作) -> String {
    let 文 = format!("{:?}", 操作);
    let 切点 = 文.find(|c| c == '(' || c == '{' || c == ' ');
    切点.map_or(文.clone(), |i| 文[..i].to_string())
}

fn 用法() {
    eprintln!("用法：导出器 <文件.y> [--反汇编]");
    eprintln!("  --反汇编   打印与桌面 `源语言.exe --反汇编` 完全一致的反汇编文本");
}

fn main() -> ExitCode {
    let 实参: Vec<String> = std::env::args().skip(1).collect();

    let mut 文件名: Option<String> = None;
    let mut 要反汇编 = false;
    for a in &实参 {
        match a.as_str() {
            "--反汇编" | "--dis" => 要反汇编 = true,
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

    // 与桌面 `编译源码` 完全一致的管线。
    let 模块 = match yuanyu::解析器::解析_源码(&来源, &路径) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    let 表 = yuanyu::符号表::构建(&模块);
    let 代码值 = match yuanyu::编译器::编译器对象::新建(表, &路径).编译源码(&模块) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    if 要反汇编 {
        println!("{}", 代码值.反汇编文本());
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
