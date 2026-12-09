//! 语言服务：LSP 3.17 的最小子集，stdio 上的 JSON-RPC。
//!
//! 设计目标是「任何编辑器都能把源语言当第一公民」：
//! VS Code / Neovim / Emacs 通过 `源语言 --lsp` 接进来即可，不需要 GUI 依赖。
//!
//! 当前支持：
//! - `initialize` / `initialized` / `shutdown` / `exit`
//! - `textDocument/didOpen` / `didChange`（全量同步）→ 诊断（解析错误 + 类型检查 + 未定义名）
//! - `textDocument/completion`（关键字、内建名、文档内标识符）
//! - `textDocument/hover`（关键字 / 内建 / 名字）
//! - `textDocument/documentSymbol`（顶层函数与类）
//! - `textDocument/definition` / `rename` / `documentHighlight` / `formatting` / `codeAction`
//!
//! 未支持（后续可加）：语义高亮、增量同步、跨文件跳转。
//!
//! JSON 是手写的：本项目零第三方依赖，只实现 LSP 用得到的那部分。

use std::io::{BufRead, BufReader, Read, Write};
use std::process::ExitCode;

use crate::解析器;
use crate::类型检查;
use crate::语法树::语句;

// ===== 迷你 JSON =====

#[derive(Clone, Debug)]
pub enum JSON {
    空,
    布尔(bool),
    数字(f64),
    字符串(String),
    数组(Vec<JSON>),
    对象(Vec<(String, JSON)>),
}

impl JSON {
    fn 取(&self, 键: &str) -> Option<&JSON> {
        match self {
            JSON::对象(项) => 项.iter().find(|(k, _)| k == 键).map(|(_, v)| v),
            _ => None,
        }
    }

    fn 文本(&self) -> Option<&str> {
        match self {
            JSON::字符串(s) => Some(s),
            _ => None,
        }
    }

    fn 整数(&self) -> Option<i64> {
        match self {
            JSON::数字(n) => Some(*n as i64),
            _ => None,
        }
    }
}

struct 解析状态<'a> {
    字节: &'a [u8],
    位置: usize,
}

impl<'a> 解析状态<'a> {
    fn 跳过空白(&mut self) {
        while self.位置 < self.字节.len() && (self.字节[self.位置] as char).is_ascii_whitespace() {
            self.位置 += 1;
        }
    }

    fn 看(&self) -> Option<u8> {
        self.字节.get(self.位置).copied()
    }

    fn 解析值(&mut self) -> Option<JSON> {
        self.跳过空白();
        match self.看()? {
            b'{' => self.解析对象(),
            b'[' => self.解析数组(),
            b'"' => self.解析字符串().map(JSON::字符串),
            b't' => {
                self.位置 += 4;
                Some(JSON::布尔(true))
            }
            b'f' => {
                self.位置 += 5;
                Some(JSON::布尔(false))
            }
            b'n' => {
                self.位置 += 4;
                Some(JSON::空)
            }
            _ => self.解析数字(),
        }
    }

    fn 解析数字(&mut self) -> Option<JSON> {
        let 起 = self.位置;
        while matches!(self.看(), Some(c) if c == b'-' || c == b'+' || c == b'.' || c == b'e' || c == b'E' || c.is_ascii_digit()) {
            self.位置 += 1;
        }
        if 起 == self.位置 {
            return None;
        }
        let 文本 = std::str::from_utf8(&self.字节[起..self.位置]).ok()?;
        文本.parse::<f64>().ok().map(JSON::数字)
    }

    fn 解析字符串(&mut self) -> Option<String> {
        if self.看()? != b'"' {
            return None;
        }
        self.位置 += 1;
        let mut 出 = String::new();
        loop {
            let c = self.看()?;
            match c {
                b'"' => {
                    self.位置 += 1;
                    return Some(出);
                }
                b'\\' => {
                    self.位置 += 1;
                    match self.看()? {
                        b'"' => 出.push('"'),
                        b'\\' => 出.push('\\'),
                        b'/' => 出.push('/'),
                        b'n' => 出.push('\n'),
                        b't' => 出.push('\t'),
                        b'r' => 出.push('\r'),
                        b'b' => 出.push('\u{8}'),
                        b'f' => 出.push('\u{c}'),
                        b'u' => {
                            let 十六 = self.字节.get(self.位置 + 1..self.位置 + 5)?;
                            let 值 = u32::from_str_radix(std::str::from_utf8(十六).ok()?, 16).ok()?;
                            self.位置 += 4;
                            出.push(char::from_u32(值)?);
                        }
                        _ => return None,
                    }
                    self.位置 += 1;
                }
                _ => {
                    // 原样收 UTF-8 字节。
                    let 起 = self.位置;
                    while self.位置 < self.字节.len()
                        && self.字节[self.位置] != b'"'
                        && self.字节[self.位置] != b'\\'
                    {
                        self.位置 += 1;
                    }
                    出.push_str(std::str::from_utf8(&self.字节[起..self.位置]).ok()?);
                }
            }
        }
    }

    fn 解析数组(&mut self) -> Option<JSON> {
        self.位置 += 1; // [
        let mut 项 = Vec::new();
        loop {
            self.跳过空白();
            if self.看()? == b']' {
                self.位置 += 1;
                return Some(JSON::数组(项));
            }
            项.push(self.解析值()?);
            self.跳过空白();
            match self.看()? {
                b',' => self.位置 += 1,
                b']' => {
                    self.位置 += 1;
                    return Some(JSON::数组(项));
                }
                _ => return None,
            }
        }
    }

    fn 解析对象(&mut self) -> Option<JSON> {
        self.位置 += 1; // {
        let mut 项 = Vec::new();
        loop {
            self.跳过空白();
            if self.看()? == b'}' {
                self.位置 += 1;
                return Some(JSON::对象(项));
            }
            let 键 = self.解析字符串()?;
            self.跳过空白();
            if self.看()? != b':' {
                return None;
            }
            self.位置 += 1;
            let 值 = self.解析值()?;
            项.push((键, 值));
            self.跳过空白();
            match self.看()? {
                b',' => self.位置 += 1,
                b'}' => {
                    self.位置 += 1;
                    return Some(JSON::对象(项));
                }
                _ => return None,
            }
        }
    }
}

fn 解析文本(文本: &[u8]) -> Option<JSON> {
    let mut 状态 = 解析状态 { 字节: 文本, 位置: 0 };
    状态.解析值()
}

fn 序列化(值: &JSON) -> String {
    let mut 出 = String::new();
    写值(值, &mut 出);
    出
}

fn 写文本(文本: &str, 出: &mut String) {
    出.push('"');
    for c in 文本.chars() {
        match c {
            '"' => 出.push_str("\\\""),
            '\\' => 出.push_str("\\\\"),
            '\n' => 出.push_str("\\n"),
            '\r' => 出.push_str("\\r"),
            '\t' => 出.push_str("\\t"),
            c if (c as u32) < 0x20 => 出.push_str(&format!("\\u{:04x}", c as u32)),
            c => 出.push(c),
        }
    }
    出.push('"');
}

fn 写值(值: &JSON, 出: &mut String) {
    match 值 {
        JSON::空 => 出.push_str("null"),
        JSON::布尔(b) => 出.push_str(if *b { "true" } else { "false" }),
        JSON::数字(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                出.push_str(&format!("{}", *n as i64));
            } else {
                出.push_str(&n.to_string());
            }
        }
        JSON::字符串(s) => 写文本(s, 出),
        JSON::数组(项) => {
            出.push('[');
            for (i, v) in 项.iter().enumerate() {
                if i > 0 {
                    出.push(',');
                }
                写值(v, 出);
            }
            出.push(']');
        }
        JSON::对象(项) => {
            出.push('{');
            for (i, (k, v)) in 项.iter().enumerate() {
                if i > 0 {
                    出.push(',');
                }
                写文本(k, 出);
                出.push(':');
                写值(v, 出);
            }
            出.push('}');
        }
    }
}

// ===== stdio 上的 LSP 帧 =====

fn 读消息(读: &mut BufReader<std::io::StdinLock>) -> Option<Vec<u8>> {
    let mut 长度: Option<usize> = None;
    loop {
        let mut 行 = String::new();
        if 读.read_line(&mut 行).ok()? == 0 {
            return None;
        }
        let 行 = 行.trim_end_matches(['\r', '\n']);
        if 行.is_empty() {
            break;
        }
        let 小写 = 行.to_ascii_lowercase();
        if let Some(值) = 小写.strip_prefix("content-length:") {
            长度 = 值.trim().parse::<usize>().ok();
        }
    }
    let 长 = 长度?;
    let mut 缓冲 = vec![0u8; 长];
    读.read_exact(&mut 缓冲).ok()?;
    Some(缓冲)
}

fn 写消息(值: &JSON) {
    let 正文 = 序列化(值);
    let 出口 = std::io::stdout();
    let mut 锁 = 出口.lock();
    let _ = write!(锁, "Content-Length: {}\r\n\r\n{}", 正文.len(), 正文);
    let _ = 锁.flush();
}

fn 响应(id: &JSON, 结果: JSON) -> JSON {
    JSON::对象(vec![
        ("jsonrpc".into(), JSON::字符串("2.0".into())),
        ("id".into(), id.clone()),
        ("result".into(), 结果),
    ])
}

fn 通知(方法: &str, 参数: JSON) -> JSON {
    JSON::对象(vec![
        ("jsonrpc".into(), JSON::字符串("2.0".into())),
        ("method".into(), JSON::字符串(方法.into())),
        ("params".into(), 参数),
    ])
}

fn 范围(行: u32, 列: u32, 尾长: u32) -> JSON {
    JSON::对象(vec![
        (
            "start".into(),
            JSON::对象(vec![
                ("line".into(), JSON::数字(行 as f64)),
                ("character".into(), JSON::数字(列 as f64)),
            ]),
        ),
        (
            "end".into(),
            JSON::对象(vec![
                ("line".into(), JSON::数字(行 as f64)),
                ("character".into(), JSON::数字((列 + 尾长) as f64)),
            ]),
        ),
    ])
}

// ===== 关键字表（补全/悬停用；与 语法/模块.rs 的关键字一致） =====

const 关键字表: &[(&str, &str)] = &[
    ("定义", "定义函数或方法"),
    ("类", "定义类"),
    ("返回", "从函数返回值"),
    ("让出", "生成器让出一个值"),
    ("让出 从", "从子生成器让出 (yield from)"),
    ("匿名", "匿名函数 (lambda)"),
    ("如果", "条件分支"),
    ("或如", "另一个条件分支 (elif)"),
    ("否则", "条件分支的否则"),
    ("匹配", "模式匹配 (match)"),
    ("为", "模式匹配的分支 / 循环的元素名"),
    ("循环", "遍历可迭代对象 (for)"),
    ("当", "条件循环 (while)"),
    ("跳出", "跳出循环 (break)"),
    ("继续", "进入下一轮 (continue)"),
    ("在", "成员判断 (in)"),
    ("与", "逻辑与"),
    ("或", "逻辑或"),
    ("非", "逻辑非"),
    ("是", "身份比较 (is)"),
    ("不是", "身份比较取反 (is not)"),
    ("不在", "成员判断取反 (not in)"),
    ("尝试", "异常处理 (try)"),
    ("捕获", "捕获异常 (except)"),
    ("捕获*", "捕获异常组 (except*)"),
    ("最终", "无论如何都执行 (finally)"),
    ("抛出", "抛出异常 (raise)"),
    ("导入", "导入模块 (import)"),
    ("从", "从模块导入名字 (from)"),
    ("作为", "起别名 (as)"),
    ("使用", "上下文管理器 (with)"),
    ("全局", "声明全局变量"),
    ("非局部", "声明外层变量 (nonlocal)"),
    ("删除", "删除名字 (del)"),
    ("断言", "断言 (assert)"),
    ("空值", "空值 (None)"),
    ("空", "空值 (None 的旧写法)"),
    ("空语句", "什么也不做 (pass)"),
    ("无操作", "什么也不做 (pass 的旧写法)"),
    ("异步", "异步函数/循环 (async)"),
    ("等待", "等待协程 (await)"),
    ("真", "布尔真"),
    ("假", "布尔假"),
    ("外层", "外层变量 (nonlocal 的旧写法)"),
];

// ===== 服务状态 =====

struct 服务 {
    地址: String,
    文档: String,
    内建名: Vec<String>,
}

impl 服务 {
    fn 新建() -> 服务 {
        服务 {
            地址: String::new(),
            文档: String::new(),
            内建名: Self::收集内建名(),
        }
    }

    /// 起一个虚拟机、装好内建函数，然后把内建名当补全候选。
    ///
    /// 内建函数、类型、异常类型都住在 `解释器.内建表`（不是全局变量表），
    /// 所以这里读的是内建表；英文别名（`print` / `len` / `ValueError` …）也一并收进来，
    /// 免得把合法的英文写法报成「名字没有定义」。
    fn 收集内建名() -> Vec<String> {
        let mut 名字集 = Vec::new();
        if let Ok(mut 虚机) = crate::虚拟机::虚拟机::新建() {
            if crate::内建函数::安装(&mut 虚机).is_ok() {
                for 键 in 虚机.解释器.内建表.borrow().keys() {
                    名字集.push(键.clone());
                }
                for (英文名, _) in crate::语法规范::全部中文别名() {
                    名字集.push(英文名);
                }
            }
        }
        名字集.sort();
        名字集.dedup();
        名字集
    }

    fn 处理(&mut self, 消息: &JSON) -> bool {
        let 方法 = match 消息.取("method").and_then(JSON::文本) {
            Some(m) => m.to_string(),
            None => return true,
        };
        let 参数 = 消息.取("params").cloned().unwrap_or(JSON::空);
        let id = 消息.取("id").cloned();
        match 方法.as_str() {
            "initialize" => {
                if let Some(id) = id {
                    写消息(&响应(&id, Self::能力()));
                }
            }
            "initialized" => {}
            "shutdown" => {
                if let Some(id) = id {
                    写消息(&响应(&id, JSON::空));
                }
            }
            "exit" => return false,
            "textDocument/didOpen" | "textDocument/didChange" => {
                if let Some(文档) = 参数.取("textDocument") {
                    if let Some(地址) = 文档.取("uri").and_then(JSON::文本) {
                        self.地址 = 地址.to_string();
                    }
                }
                // didOpen 的 text 在 textDocument.text；didChange 在 contentChanges[0].text。
                let mut 文本 = 参数
                    .取("textDocument")
                    .and_then(|d| d.取("text"))
                    .and_then(JSON::文本)
                    .map(|s| s.to_string());
                if 文本.is_none() {
                    文本 = 参数
                        .取("contentChanges")
                        .and_then(|c| match c {
                            JSON::数组(项) => 项.first().and_then(|v| v.取("text")),
                            _ => None,
                        })
                        .and_then(JSON::文本)
                        .map(|s| s.to_string());
                }
                if let Some(文本) = 文本 {
                    self.文档 = 文本;
                    self.发布诊断();
                }
            }
            "textDocument/didSave" | "textDocument/didClose" => {}
            "textDocument/completion" => {
                if let Some(id) = id {
                    let 结果 = self.补全(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/hover" => {
                if let Some(id) = id {
                    let 结果 = self.悬停(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = id {
                    let 结果 = self.文档符号();
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/definition" => {
                if let Some(id) = id {
                    let 结果 = self.定义跳转(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/rename" => {
                if let Some(id) = id {
                    let 结果 = self.重命名(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = id {
                    let 结果 = self.格式化();
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = id {
                    let 结果 = self.代码动作(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            "textDocument/documentHighlight" => {
                if let Some(id) = id {
                    let 结果 = self.高亮(&参数);
                    写消息(&响应(&id, 结果));
                }
            }
            _ => {
                // 未实现的方法：请求回 null，通知忽略。
                if let Some(id) = id {
                    写消息(&响应(&id, JSON::空));
                }
            }
        }
        true
    }

    fn 能力() -> JSON {
        JSON::对象(vec![
            (
                "capabilities".into(),
                JSON::对象(vec![
                    ("textDocumentSync".into(), JSON::数字(1.0)),
                    (
                        "completionProvider".into(),
                        JSON::对象(vec![
                            ("triggerCharacters".into(), JSON::数组(vec![JSON::字符串(".".into())])),
                            ("resolveProvider".into(), JSON::布尔(false)),
                        ]),
                    ),
                    ("hoverProvider".into(), JSON::布尔(true)),
                    ("documentSymbolProvider".into(), JSON::布尔(true)),
                    ("definitionProvider".into(), JSON::布尔(true)),
                    ("renameProvider".into(), JSON::布尔(true)),
                    ("documentHighlightProvider".into(), JSON::布尔(true)),
                    ("documentFormattingProvider".into(), JSON::布尔(true)),
                    ("codeActionProvider".into(), JSON::布尔(true)),
                ]),
            ),
            (
                "serverInfo".into(),
                JSON::对象(vec![
                    ("name".into(), JSON::字符串("源语言语言服务".into())),
                    ("version".into(), JSON::字符串(env!("CARGO_PKG_VERSION").into())),
                ]),
            ),
        ])
    }

    fn 行文本(&self, 行: u32) -> String {
        self.文档
            .lines()
            .nth(行 as usize)
            .unwrap_or("")
            .to_string()
    }

    /// 光标处的词（按「标识符字符」向两侧扩展）。
    fn 光标词(&self, 行: u32, 列: u32) -> (String, u32) {
        let 文本 = self.行文本(行);
        let 字符集: Vec<char> = 文本.chars().collect();
        let 位置 = (列 as usize).min(字符集.len());
        let 是标识 = |c: char| c.is_alphanumeric() || c == '_';
        let mut 起 = 位置;
        while 起 > 0 && 是标识(字符集[起 - 1]) {
            起 -= 1;
        }
        let mut 止 = 位置;
        while 止 < 字符集.len() && 是标识(字符集[止]) {
            止 += 1;
        }
        (字符集[起..止].iter().collect(), 起 as u32)
    }

    fn 补全(&self, 参数: &JSON) -> JSON {
        let (行, 列) = Self::位置(参数);
        let (前缀, _) = self.光标词(行, 列);
        let mut 项: Vec<JSON> = Vec::new();
        let mut 已见 = std::collections::HashSet::new();
        let 加 = |名称: &str, 种类: u32, 说明: &str, 项: &mut Vec<JSON>, 已见: &mut std::collections::HashSet<String>| {
            if !名称.is_empty() && !名称.starts_with(&前缀) {
                return;
            }
            if !已见.insert(名称.to_string()) {
                return;
            }
            项.push(JSON::对象(vec![
                ("label".into(), JSON::字符串(名称.to_string())),
                ("kind".into(), JSON::数字(种类 as f64)),
                ("detail".into(), JSON::字符串(说明.to_string())),
            ]));
        };
        for (名, 说明) in 关键字表 {
            加(名, 14, &format!("关键字：{}", 说明), &mut 项, &mut 已见);
        }
        for 名 in self.文档标识符() {
            加(&名, 6, "名字（本文件）", &mut 项, &mut 已见);
        }
        let 前缀2 = 前缀.clone();
        for 名 in &self.内建名 {
            if 名.starts_with(&前缀2) {
                加(名, 3, "内建函数", &mut 项, &mut 已见);
            }
        }
        JSON::数组(项)
    }

    fn 位置(参数: &JSON) -> (u32, u32) {
        let 位置 = 参数.取("position");
        let 行 = 位置.and_then(|p| p.取("line")).and_then(JSON::整数).unwrap_or(0) as u32;
        let 列 = 位置.and_then(|p| p.取("character")).and_then(JSON::整数).unwrap_or(0) as u32;
        (行, 列)
    }

    fn 悬停(&self, 参数: &JSON) -> JSON {
        let (行, 列) = Self::位置(参数);
        let (词, 起) = self.光标词(行, 列);
        if 词.is_empty() {
            return JSON::空;
        }
        let mut 文本 = None;
        for (名, 说明) in 关键字表 {
            if *名 == 词 {
                文本 = Some(format!("**关键字** `{}`\n\n{}", 名, 说明));
                break;
            }
        }
        if 文本.is_none() && self.内建名.iter().any(|n| *n == 词) {
            文本 = Some(format!("**内建函数** `{}`", 词));
        }
        let 文本 = 文本.unwrap_or_else(|| format!("`{}`", 词));
        JSON::对象(vec![
            (
                "contents".into(),
                JSON::对象(vec![("kind".into(), JSON::字符串("markdown".into())), ("value".into(), JSON::字符串(文本))]),
            ),
            ("range".into(), 范围(行, 起, 词.chars().count() as u32)),
        ])
    }

    fn 文档符号(&self) -> JSON {
        let 模块 = match 解析器::解析_源码(&self.文档, "当前.y") {
            Ok(m) => m,
            Err(_) => return JSON::数组(Vec::new()),
        };
        let mut 项 = Vec::new();
        for 节点 in &模块.函数体 {
            let (名称, 种类) = match &节点.节点 {
                语句::函数定义(f) => (f.名称.clone(), 12.0),
                语句::类定义(c) => (c.名称.clone(), 5.0),
                _ => continue,
            };
            let 行 = 节点.位置.行.saturating_sub(1);
            let 列 = 节点.位置.列.saturating_sub(1);
            项.push(JSON::对象(vec![
                ("name".into(), JSON::字符串(名称)),
                ("kind".into(), JSON::数字(种类)),
                ("range".into(), 范围(行, 列, 1)),
                (
                    "selectionRange".into(),
                    范围(行, 列, 1),
                ),
            ]));
        }
        JSON::数组(项)
    }

    /// 文档里出现过的中文标识符（简版：按非标识符切分，去重）。
    fn 文档标识符(&self) -> Vec<String> {
        let mut 集合 = std::collections::BTreeSet::new();
        let mut 当前 = String::new();
        for c in self.文档.chars() {
            if c.is_alphanumeric() || c == '_' {
                当前.push(c);
            } else {
                if 当前.chars().count() >= 2 && 当前.chars().any(|c| !c.is_ascii_digit()) {
                    集合.insert(当前.clone());
                }
                当前.clear();
            }
        }
        if 当前.chars().count() >= 2 {
            集合.insert(当前);
        }
        集合.into_iter().collect()
    }

    /// 全文档找 `词` 的整词出现位置（行、列），按出现顺序。
    fn 出现位置(&self, 词: &str) -> Vec<(u32, u32)> {
        let mut 结果 = Vec::new();
        let 词长 = 词.chars().count();
        for (行号, 行) in self.文档.lines().enumerate() {
            let 字符集: Vec<char> = 行.chars().collect();
            let 是标识 = |c: char| c.is_alphanumeric() || c == '_';
            let mut i = 0;
            while i + 词长 <= 字符集.len() {
                let 片段: String = 字符集[i..i + 词长].iter().collect();
                let 左界 = i == 0 || !是标识(字符集[i - 1]);
                let 右界 = i + 词长 == 字符集.len() || !是标识(字符集[i + 词长]);
                if 片段 == 词 && 左界 && 右界 {
                    结果.push((行号 as u32, i as u32));
                    i += 词长;
                } else {
                    i += 1;
                }
            }
        }
        结果
    }

    /// 定义位置：`定义 词`、`类 词`，或行首 `词 =`（模块级赋值）。
    fn 定义位置(&self, 词: &str) -> Option<(u32, u32)> {
        for (行号, 行) in self.文档.lines().enumerate() {
            let 去掉缩进 = 行.trim_start();
            let 缩进 = 行.chars().count() - 去掉缩进.chars().count();
            let 候选 = [
                format!("定义 {}(", 词),
                format!("定义 {} ", 词),
                format!("定义 {}:", 词),
                format!("类 {}:", 词),
                format!("类 {}(", 词),
                format!("{} = ", 词),
            ];
            if 候选.iter().any(|前缀| 去掉缩进.starts_with(前缀.as_str())) {
                let 列 = if 去掉缩进.starts_with(&format!("{} = ", 词)) {
                    缩进 as u32
                } else {
                    // `定义 ` / `类 ` 之后
                    (缩进 + 3) as u32
                };
                return Some((行号 as u32, 列));
            }
        }
        None
    }

    fn 定义跳转(&self, 参数: &JSON) -> JSON {
        let (行, 列) = Self::位置(参数);
        let (词, _) = self.光标词(行, 列);
        if 词.is_empty() {
            return JSON::空;
        }
        let (定行, 定列) = match self.定义位置(&词) {
            Some(位置) => 位置,
            None => return JSON::空,
        };
        JSON::对象(vec![
            ("uri".into(), JSON::字符串(self.地址.clone())),
            ("range".into(), 范围(定行, 定列, 词.chars().count() as u32)),
        ])
    }

    fn 重命名(&self, 参数: &JSON) -> JSON {
        let (行, 列) = Self::位置(参数);
        let (词, _) = self.光标词(行, 列);
        let 新名 = 参数
            .取("newName")
            .and_then(JSON::文本)
            .unwrap_or("")
            .to_string();
        if 词.is_empty() || 新名.is_empty() {
            return JSON::空;
        }
        let 词长 = 词.chars().count() as u32;
        let 编辑集: Vec<JSON> = self
            .出现位置(&词)
            .into_iter()
            .map(|(行, 列)| {
                JSON::对象(vec![
                    ("range".into(), 范围(行, 列, 词长)),
                    ("newText".into(), JSON::字符串(新名.clone())),
                ])
            })
            .collect();
        if 编辑集.is_empty() {
            return JSON::空;
        }
        JSON::对象(vec![(
            "changes".into(),
            JSON::对象(vec![(self.地址.clone(), JSON::数组(编辑集))]),
        )])
    }

    fn 高亮(&self, 参数: &JSON) -> JSON {
        let (行, 列) = Self::位置(参数);
        let (词, _) = self.光标词(行, 列);
        if 词.is_empty() {
            return JSON::数组(Vec::new());
        }
        let 词长 = 词.chars().count() as u32;
        let 项: Vec<JSON> = self
            .出现位置(&词)
            .into_iter()
            .map(|(行, 列)| {
                JSON::对象(vec![
                    ("range".into(), 范围(行, 列, 词长)),
                    ("kind".into(), JSON::数字(1.0)),
                ])
            })
            .collect();
        JSON::数组(项)
    }

    /// 整篇文档格式化：去行尾空白、连续空行压到最多 2 行、保证以换行结尾。
    ///
    /// 只做**不改变语义**的空白整理：不重排缩进（制表符宽度由词法器决定，
    /// 改动缩进可能改变块结构），不动运算符两侧空格。
    fn 格式化(&self) -> JSON {
        let 原文行: Vec<&str> = self.文档.lines().collect();
        if 原文行.is_empty() {
            return JSON::数组(Vec::new());
        }
        let mut 新行: Vec<String> = Vec::new();
        let mut 空行数 = 0usize;
        for 行 in &原文行 {
            let 去尾 = 行.trim_end();
            if 去尾.is_empty() {
                空行数 += 1;
                if 空行数 > 2 {
                    continue;
                }
                新行.push(String::new());
            } else {
                空行数 = 0;
                新行.push(去尾.to_string());
            }
        }
        let mut 新文本 = 新行.join("\n");
        if !新文本.ends_with('\n') {
            新文本.push('\n');
        }
        if 新文本 == self.文档 {
            return JSON::数组(Vec::new());
        }
        let 末行 = 原文行.len().saturating_sub(1) as f64;
        let 末列 = 原文行.last().map(|l| l.chars().count()).unwrap_or(0) as f64;
        JSON::数组(vec![JSON::对象(vec![
            (
                "range".into(),
                JSON::对象(vec![
                    (
                        "start".into(),
                        JSON::对象(vec![
                            ("line".into(), JSON::数字(0.0)),
                            ("character".into(), JSON::数字(0.0)),
                        ]),
                    ),
                    (
                        "end".into(),
                        JSON::对象(vec![
                            ("line".into(), JSON::数字(末行)),
                            ("character".into(), JSON::数字(末列)),
                        ]),
                    ),
                ]),
            ),
            ("newText".into(), JSON::字符串(新文本)),
        ])])
    }

    /// 代码动作：把诊断里的「未定义名」变成「补充 `让 名字 = …` 占位」建议。
    fn 代码动作(&self, 参数: &JSON) -> JSON {
        let 诊断集 = 参数
            .取("context")
            .and_then(|c| c.取("diagnostics"))
            .and_then(|d| match d {
                JSON::数组(项) => Some(项.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let mut 动作 = Vec::new();
        for 诊断 in 诊断集 {
            let 消息 = 诊断.取("message").and_then(JSON::文本).unwrap_or("");
            let 名字 = 消息
                .split('“')
                .nth(1)
                .and_then(|r| r.split('”').next())
                .unwrap_or("");
            if 名字.is_empty() {
                continue;
            }
            let 行 = 诊断
                .取("range")
                .and_then(|r| r.取("start"))
                .and_then(|p| p.取("line"))
                .and_then(JSON::整数)
                .unwrap_or(0);
            let 缩进: String = self
                .行文本(行 as u32)
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let 编辑 = JSON::对象(vec![
                ("file".into(), JSON::字符串(self.地址.clone())),
                (
                    "range".into(),
                    JSON::对象(vec![
                        (
                            "start".into(),
                            JSON::对象(vec![
                                ("line".into(), JSON::数字(行 as f64)),
                                ("character".into(), JSON::数字(0.0)),
                            ]),
                        ),
                        (
                            "end".into(),
                            JSON::对象(vec![
                                ("line".into(), JSON::数字(行 as f64)),
                                ("character".into(), JSON::数字(0.0)),
                            ]),
                        ),
                    ]),
                ),
                ("newText".into(), JSON::字符串(format!("{}让 {} = 0\n", 缩进, 名字))),
            ]);
            动作.push(JSON::对象(vec![
                ("title".into(), JSON::字符串(format!("补充变量 `{}` 的赋值", 名字))),
                ("kind".into(), JSON::字符串("quickfix".into())),
                ("edit".into(), JSON::对象(vec![("changes".into(), JSON::对象(vec![(
                    self.地址.clone(),
                    JSON::数组(vec![编辑]),
                )]))])),
            ]));
        }
        JSON::数组(动作)
    }

    fn 发布诊断(&self) {
        let mut 项 = Vec::new();
        match 解析器::解析_源码(&self.文档, "当前.y") {
            Ok(模块) => {
                for 诊断 in 类型检查::检查(&模块, "当前.y") {
                    let 行 = 诊断.位置.行.saturating_sub(1);
                    let 列 = 诊断.位置.列.saturating_sub(1);
                    项.push(Self::诊断项("错误", 诊断.消息, 行, 列));
                }
                // 未定义名字：运行期才会炸，这里提前报，好让编辑器给快速修复。
                for 未定义 in crate::语言服务_名字::检查(&模块, &self.文档, &self.内建名) {
                    let 行 = 未定义.行.saturating_sub(1);
                    let 列 = 未定义.列.saturating_sub(1);
                    项.push(Self::诊断项(
                        "错误",
                        format!("名字 “{}” 没有定义", 未定义.名字),
                        行,
                        列,
                    ));
                }
            }
            Err(e) => {
                let 行 = e.行.saturating_sub(1);
                let 列 = e.列.saturating_sub(1);
                项.push(Self::诊断项("错误", e.消息, 行, 列));
            }
        }
        写消息(&通知(
            "textDocument/publishDiagnostics",
            JSON::对象(vec![
                ("uri".into(), JSON::字符串(self.地址.clone())),
                ("diagnostics".into(), JSON::数组(项)),
            ]),
        ));
    }

    fn 诊断项(_等级: &str, 消息: String, 行: u32, 列: u32) -> JSON {
        JSON::对象(vec![
            ("range".into(), 范围(行, 列, 1)),
            ("severity".into(), JSON::数字(1.0)),
            (
                "source".into(),
                JSON::字符串("源语言语言服务".into()),
            ),
            ("message".into(), JSON::字符串(消息)),
        ])
    }
}

// ===== 入口 =====

pub fn 运行() -> ExitCode {
    let 入 = std::io::stdin();
    let mut 读 = BufReader::new(入.lock());
    let mut 服务 = 服务::新建();
    while let Some(缓冲) = 读消息(&mut 读) {
        if let Some(消息) = 解析文本(&缓冲) {
            if !服务.处理(&消息) {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 造服务(文本: &str) -> 服务 {
        let mut s = 服务::新建();
        s.地址 = "file:///测试.y".to_string();
        s.文档 = 文本.to_string();
        s
    }

    #[test]
    fn 定义跳转找到函数定义行() {
        let s = 造服务("定义 问候():\n    返回 1\n打印(问候())\n");
        let 参数 = JSON::对象(vec![
            ("position".into(), JSON::对象(vec![
                ("line".into(), JSON::数字(2.0)),
                ("character".into(), JSON::数字(4.0)),
            ])),
        ]);
        let 结果 = s.定义跳转(&参数);
        let 行 = 结果.取("range").and_then(|r| r.取("start")).and_then(|p| p.取("line")).and_then(JSON::整数);
        assert_eq!(行, Some(0));
    }

    #[test]
    fn 重命名返回整词替换() {
        let s = 造服务("甲 = 1\n打印(甲 + 甲)\n");
        let 参数 = JSON::对象(vec![
            ("position".into(), JSON::对象(vec![
                ("line".into(), JSON::数字(1.0)),
                ("character".into(), JSON::数字(3.0)),
            ])),
            ("newName".into(), JSON::字符串("乙".into())),
        ]);
        let 结果 = s.重命名(&参数);
        let 编辑 = 结果.取("changes").and_then(|c| c.取("file:///测试.y")).and_then(|v| match v {
            JSON::数组(项) => Some(项.len()),
            _ => None,
        });
        assert_eq!(编辑, Some(3));
    }

    #[test]
    fn 格式化去行尾空白并压空行() {
        let s = 造服务("甲 = 1   \n\n\n\n打印(甲)");
        match s.格式化() {
            JSON::数组(项) => {
                assert_eq!(项.len(), 1);
                let 新文本 = 项[0].取("newText").and_then(JSON::文本).unwrap_or("");
                assert_eq!(新文本, "甲 = 1\n\n\n打印(甲)\n");
            }
            _ => panic!("应为数组"),
        }
    }

    #[test]
    fn 格式化已规范时无编辑() {
        let s = 造服务("甲 = 1\n打印(甲)\n");
        match s.格式化() {
            JSON::数组(项) => assert!(项.is_empty()),
            _ => panic!("应为数组"),
        }
    }

    #[test]
    fn 高亮列出全部出现() {
        let s = 造服务("x = 1\nprint(x)\nx = 2\n");
        let 参数 = JSON::对象(vec![
            ("position".into(), JSON::对象(vec![
                ("line".into(), JSON::数字(1.0)),
                ("character".into(), JSON::数字(6.0)),
            ])),
        ]);
        let 结果 = s.高亮(&参数);
        match 结果 {
            JSON::数组(项) => assert_eq!(项.len(), 3),
            _ => panic!("应为数组"),
        }
    }
}
