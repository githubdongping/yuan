use super::*;

impl 虚拟机 {
    // —— 调试器 ——

    /// 开启调试器（可带初始断点）。
    /// 追加一个函数断点：进入名字匹配的函数时停下。
    pub fn 加函数断点(&mut self, 名: String) {
        if self.线程.调试.is_none() {
            self.线程.调试 = Some(调试状态::新建());
        }
        if let Some(状态) = self.线程.调试.as_mut() {
            if !状态.断点函数.iter().any(|n| n == &名) {
                状态.断点函数.push(名);
            }
        }
    }

    /// 清掉所有断点（行断点与函数断点），保留调试会话本身。
    pub fn 清除断点(&mut self) {
        if let Some(状态) = self.线程.调试.as_mut() {
            状态.断点.clear();
            状态.断点函数.clear();
        }
    }

    pub fn 启用调试(&mut self, 断点: Vec<(String, u32)>) {
        let mut 状态 = 调试状态::新建();
        状态.断点 = 断点;
        self.线程.调试 = Some(状态);
    }

    /// 主循环里每条指令调用一次：只在换行时判断要不要停下。
    pub(super) fn 调试检查(&mut self, 指令2: &指令) -> Result<(), 运行时错误> {
        let (文件2, 行号, 函数, 深度值) = {
            let f = self.线程.帧列表.last().unwrap();
            (
                f.代码.文件名.clone(),
                指令2.行,
                f.代码.名称.clone(),
                self.线程.帧列表.len(),
            )
        };
        let 停止值 = {
            let 状态 = match self.线程.调试.as_mut() {
                Some(s) => s,
                None => return Ok(()),
            };
            let 位置 = (文件2.clone(), 行号);
            if 状态.上次位置.as_ref() == Some(&位置) {
                return Ok(());
            }
            状态.上次位置 = Some(位置);
            let 命中 = 状态.断点.iter().any(|(f, l)| f == &文件2 && *l == 行号);
            let step = 状态.单步;
            let 溢出值 = 状态.步过深度.map(|d| 深度值 <= d).unwrap_or(false);
            let 输出 = 状态.步出深度.map(|d| 深度值 < d).unwrap_or(false);
            if 命中 || step || 溢出值 || 输出 {
                状态.单步 = false;
                状态.步过深度 = None;
                状态.步出深度 = None;
                true
            } else {
                false
            }
        };
        if 停止值 {
            return self.调试会话(&文件2, 行号, &函数, 深度值);
        }
        Ok(())
    }

    /// 程序里调用 `调试.断点()`：在当前位置停下（没有调试状态就临时开一个）。
    pub fn 调试断点(&mut self) -> Result<(), 运行时错误> {
        if self.线程.调试.is_none() {
            self.线程.调试 = Some(调试状态::新建());
        }
        let (文件2, 行号, 函数, 深度值) = match self.线程.帧列表.last() {
            Some(f) => {
                let 行号 = f
                    .代码
                    .指令表
                    .get(f.程序计数器.saturating_sub(1))
                    .map(|i| i.行)
                    .unwrap_or(f.代码.首行号);
                (f.代码.文件名.clone(), 行号, f.代码.名称.clone(), self.线程.帧列表.len())
            }
            None => return Ok(()),
        };
        if let Some(状态) = self.线程.调试.as_mut() {
            状态.上次位置 = Some((文件2.clone(), 行号));
        }
        self.调试会话(&文件2, 行号, &函数, 深度值)
    }

    /// 交互式调试会话：读命令，直到「继续」或输入结束。
    pub(super) fn 调试会话(
        &mut self,
        文件2: &str,
        行号: u32,
        函数: &str,
        深度值: usize,
    ) -> Result<(), 运行时错误> {
        println!();
        println!("-- 调试：停在 {}:{}（{}）", 文件2, 行号, 函数);
        self.打印源码行(文件2, 行号);
        let mut last = String::new();
        loop {
            {
                use std::io::Write as _;
                print!("(调试) ");
                let _ = std::io::stdout().flush();
            }
            let mut 输入 = String::new();
            match std::io::stdin().read_line(&mut 输入) {
                Ok(0) | Err(_) => return Ok(()), // 输入结束：继续跑
                _ => {}
            }
            let 原文 = 输入.trim().trim_start_matches('\u{feff}').trim().to_string();
            let 命令值 = if 原文.is_empty() { last.clone() } else { 原文 };
            if 命令值.is_empty() {
                continue;
            }
            last = 命令值.clone();
            let mut 片段 = 命令值.split_whitespace();
            let 头部 = 片段.next().unwrap_or("");
            match 头部 {
                "继续" | "c" | "cont" | "continue" | "g" => return Ok(()),
                "单步" | "s" | "step" => {
                    if let Some(状态) = self.线程.调试.as_mut() {
                        状态.单步 = true;
                    }
                    return Ok(());
                }
                "步出" | "finish" => {
                    if let Some(状态) = self.线程.调试.as_mut() {
                        状态.步过深度 = Some(深度值);
                        状态.步出深度 = Some(深度值);
                    }
                    println!("（步出：执行到当前函数返回）");
                    return Ok(());
                }
                "下一步" | "n" | "next" => {
                    if let Some(状态) = self.线程.调试.as_mut() {
                        状态.步过深度 = Some(深度值);
                    }
                    return Ok(());
                }
                "栈" | "bt" | "where" => self.调试打印栈(),
                "局部" | "l" => {
                    let 文本错误 = self.调试局部文本()?;
                    print!("{}", 文本错误);
                }
                "源码" | "行" | "src" => self.打印源码行(文件2, 行号),
                "断点" | "b" | "break" => match 片段.next().and_then(|s| s.parse::<u32>().ok()) {
                    Some(l) => {
                        if let Some(状态) = self.线程.调试.as_mut() {
                            if !状态.断点.iter().any(|(f, x)| f == 文件2 && *x == l) {
                                状态.断点.push((文件2.to_string(), l));
                            }
                        }
                        println!("已在 {}:{} 设断点", 文件2, l);
                    }
                    None => {
                        let mut 列表值 = String::new();
                        if let Some(状态) = self.线程.调试.as_ref() {
                            for (f, l) in &状态.断点 {
                                列表值.push_str(&format!("  {}:{}\n", f, l));
                            }
                        }
                        if 列表值.is_empty() {
                            println!("（没有断点）");
                        } else {
                            print!("{}", 列表值);
                        }
                    }
                },
                "看" | "p" | "print" => match 片段.next() {
                    Some(名称) => println!("{}", self.调试查名字(名称)?),
                    None => println!("用法：看 名字"),
                },
                "帮助" | "h" | "?" => {
                    println!(
                        "命令：继续(cont) 单步(step) 下一步(next) 栈(bt) 局部(局部)\n      源码(src) 断点 [行] 看 名字 退出(quit)"
                    );
                }
                "退出" | "q" | "quit" => {
                    return Err(运行时错误::新建("SystemExit", "调试器退出"));
                }
                _ => println!("未知命令：{}（输入 帮助 查看命令）", 头部),
            }
        }
    }

    /// 打印源码某一行（文件读不到就静默跳过）。
    pub(super) fn 打印源码行(&self, 文件2: &str, 行号: u32) {
        if let Ok(文本错误) = std::fs::read_to_string(文件2) {
            if let Some(l) = 文本错误.lines().nth((行号 as usize).saturating_sub(1)) {
                println!("  {:>4} | {}", 行号, l);
            }
        }
    }

    /// 打印从内到外的帧栈。
    pub(super) fn 调试打印栈(&self) {
        for i in (0..self.线程.帧列表.len()).rev() {
            let f = &self.线程.帧列表[i];
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|x| x.行)
                .unwrap_or(f.代码.首行号);
            println!("  #{} {}:{} 在 {}", i, f.代码.文件名, 行号, f.代码.名称);
        }
    }

    /// 当前帧的局部变量文本。
    pub(super) fn 调试局部文本(&mut self) -> Result<String, 运行时错误> {
        let (名称集, 值集) = match self.线程.帧列表.last() {
            Some(f) => (f.代码.变量名表.clone(), f.局部.clone()),
            None => return Ok("（没有帧）\n".into()),
        };
        let mut 输出 = String::new();
        for (n, v) in 名称集.iter().zip(值集.iter()) {
            let r = self.表示(v)?;
            输出.push_str(&format!("  {} = {}\n", n, r));
        }
        if 输出.is_empty() {
            输出.push_str("（没有局部变量）\n");
        }
        Ok(输出)
    }

    /// 按名字查值：从最内层帧的局部变量往外找，再找全局。
    pub(super) fn 调试查名字(&mut self, 名称: &str) -> Result<String, 运行时错误> {
        for i in (0..self.线程.帧列表.len()).rev() {
            let v = {
                let f = &self.线程.帧列表[i];
                match f.代码.变量名表.iter().position(|n| n == 名称) {
                    Some(位置) => Some(f.局部[位置].clone()),
                    None => None,
                }
            };
            if let Some(v) = v {
                return Ok(format!("{} = {}", 名称, self.表示(&v)?));
            }
        }
        let 全局值 = self.解释器.全局变量表.borrow().get(名称).cloned();
        if let Some(v) = 全局值 {
            return Ok(format!("{} = {}", 名称, self.表示(&v)?));
        }
        Ok(format!("（没有名字 {}）", 名称))
    }

    /// 构造运行时错误（附带当前帧的行号）。
    pub fn 构造运行时错误(&self, 异常类型: &str, 消息值: impl Into<String>) -> 运行时错误 {
        let mut e = 运行时错误::新建(异常类型, 消息值);
        if let Some(f) = self.线程.帧列表.last() {
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|i| i.行)
                .unwrap_or(f.代码.首行号);
            e.回溯.push(回溯项 {
                文件: Rc::from(f.代码.文件名.as_str()),
                行: 行号,
                函数值: Rc::from(f.代码.名称.as_str()),
            });
        }
        e
    }

    /// 把当前帧记进错误的回溯里（`抛出` 时调用；同一帧重复记录会去重）。
    pub(super) fn 压入回溯帧(&self, e: &mut 运行时错误) {
        if let Some(f) = self.线程.帧列表.last() {
            let 行号 = f
                .代码
                .指令表
                .get(f.程序计数器.saturating_sub(1))
                .map(|i| i.行)
                .unwrap_or(f.代码.首行号);
            let 条目 = 回溯项 {
                文件: Rc::from(f.代码.文件名.as_str()),
                行: 行号,
                函数值: Rc::from(f.代码.名称.as_str()),
            };
            if e.回溯.last().map(|t| (t.文件.clone(), t.行, t.函数值.clone()))
                != Some((条目.文件.clone(), 条目.行, 条目.函数值.clone()))
            {
                e.回溯.push(条目);
            }
        }
    }

    /// 把错误里收集到的帧链物化成 `回溯` 对象链（异常实例的 `__回溯__`）。
    pub(super) fn 回溯链(&self, entries: &[回溯项]) -> 值 {
        let mut 帧集: Vec<(String, usize, String)> = Vec::new();
        if entries.is_empty() {
            if let Some(f) = self.线程.帧列表.last() {
                let 行号 = f
                    .代码
                    .指令表
                    .get(f.程序计数器.saturating_sub(1))
                    .map(|i| i.行)
                    .unwrap_or(f.代码.首行号);
                帧集.push((f.代码.文件名.to_string(), 行号 as usize, f.代码.名称.to_string()));
            }
        } else {
            for e in entries {
                帧集.push((e.文件.to_string(), e.行 as usize, e.函数值.to_string()));
            }
        }
        // `err.回溯` 按「最内层在最前」收集；逐层向后串，链头就是最外层。
        let mut next = 值::空;
        for (文件2, 行号, 函数) in 帧集.into_iter() {
            // `tb_frame`：一层的帧快照（CPython 里是活的 frame 对象，
            // 这里把回溯要用的三项拷出来，`f_lineno` 留作英文别名）。
            let mut 帧字段: HashMap<String, 值> = HashMap::new();
            帧字段.insert("文件名".to_string(), 值::文本(Rc::from(文件2.as_str())));
            帧字段.insert("行号".to_string(), 值::整数(行号 as i64));
            帧字段.insert("f_lineno".to_string(), 值::整数(行号 as i64));
            帧字段.insert("函数名".to_string(), 值::文本(Rc::from(函数.as_str())));
            let 帧值 = 值::新建实例(实例 {
                所属类: self.解释器.内建类型表.帧类型.clone(),
                字典字段: RefCell::new(crate::快速表::转换(帧字段)),
                载荷: RefCell::new(None),
            });
            let mut d = HashMap::new();
            d.insert("文件名".to_string(), 值::文本(Rc::from(文件2.as_str())));
            d.insert("行号".to_string(), 值::整数(行号 as i64));
            d.insert("函数名".to_string(), 值::文本(Rc::from(函数.as_str())));
            d.insert("tb_lineno".to_string(), 值::整数(行号 as i64));
            d.insert("tb_next".to_string(), next.clone());
            d.insert("tb_frame".to_string(), 帧值);
            d.insert("下一层".to_string(), next);
            next = 值::新建实例(实例 {
                所属类: self.解释器.内建类型表.回溯类型.clone(),
                字典字段: RefCell::new(crate::快速表::转换(d)),
                载荷: RefCell::new(None),
            });
        }
        next
    }

    /// 在当前帧寻找处理器。返回 `None` 表示没有处理器，异常继续向上传播。
    pub(super) fn 处理异常(&mut self, 错误值: 运行时错误) -> Result<Option<()>, 运行时错误> {
        self.线程.上次错误 = Some(错误值.clone());
        let 异常值 = match 错误值.载荷.clone() {
            Some(v) => v,
            None => {
                self.解释器.异常项.创建实例(&错误值.异常类型, &错误值.消息)?
            }
        };
        // 异常实例上的 `__回溯__`：把错误里收集到的帧链物化成 `回溯` 对象。
        // 跨帧传播时回溯条目才逐渐齐全；每次覆盖成更完整的一条链。
        if !错误值.回溯.is_empty() {
            if let 值::实例(i) = &异常值 {
                let 回溯值 = self.回溯链(&错误值.回溯);
                let 实例 = i.borrow();
                let mut d = 实例.字典字段.borrow_mut();
                d.insert("__回溯__".to_string(), 回溯值.clone());
                d.insert("__traceback__".to_string(), 回溯值);
            }
        }
        loop {
            // 「等待 协程」压进来的子帧和调用者的帧在**同一个**帧栈上，
            // 所以这里没处理器时要把它弹掉、让父帧继续处理 ——
            // 否则异常会跳过父帧的 `尝试`，直接从最外层漏出去。
            let 已等待 = self
                .线程
                .帧列表
                .last()
                .map(|f| f.等待目标.is_some() && f.处理器.is_empty())
                .unwrap_or(false);
            if 已等待 {
                self.线程.帧列表.pop();
                continue;
            }
            let 处理 = match self.线程.帧列表.last_mut() {
                Some(f) => f.处理器.pop(),
                None => return Ok(None),
            };
            let 处理 = match 处理 {
                Some(h) => h,
                None => return Ok(None),
            };
            match 处理.种类 {
                处理器种类::捕获 => {
                    let 回溯值 = self.回溯链(&错误值.回溯);
                    let f = self.线程.帧列表.last_mut().unwrap();
                    // 与 CPython 的 exc_info 栈一致：进入新的 `except` 体时，
                    // 只有仍然挂在本帧处理器栈上的那些「正在处理」才算数，
                    // 处理器体里逃逸出去的旧异常要丢掉。
                    let 保留值 = f.处理器.len();
                    f.已处理异常.truncate(保留值);
                    f.已处理异常.push(异常值.clone());
                    f.栈.push(异常值.clone());
                    // 同一帧内抛出并捕获时没有跨帧条目，就用当前帧补一层。
                    if let 值::实例(i) = &异常值 {
                        let 实例 = i.borrow();
                        if !实例.字典字段.borrow().contains_key("__回溯__") {
                            let mut d = 实例.字典字段.borrow_mut();
                            d.insert("__回溯__".to_string(), 回溯值.clone());
                            d.insert("__traceback__".to_string(), 回溯值);
                        }
                    }
                    f.程序计数器 = 处理.目标;
                    return Ok(Some(()));
                }
                处理器种类::最终 => {
                    let f = self.线程.帧列表.last_mut().unwrap();
                    f.栈.push(异常值.clone());
                    f.程序计数器 = 处理.目标;
                    return Ok(Some(()));
                }
                处理器种类::使用 => {
                    // 调用 `__退出__(异常类型, 异常值, None)`。
                    let exit = match 处理.数据.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let 异常类型 = match &异常值 {
                        值::实例(i) => 值::类型(i.borrow().所属类.clone()),
                        _ => 值::空,
                    };
                    let r = self.调用值(&exit, vec![异常类型, 异常值.clone(), 值::空], vec![])?;
                    if r.为真() {
                        let f = self.线程.帧列表.last_mut().unwrap();
                        f.程序计数器 = 处理.目标;
                        return Ok(Some(()));
                    }
                    // 返回假 → 异常继续传播。
                    continue;
                }
                处理器种类::异步使用 => {
                    // 与 `With` 相同，但退出可调用对象返回的等待对象要驱动完。
                    let exit = match 处理.数据.clone() {
                        Some(v) => v,
                        None => continue,
                    };
                    let 异常类型 = match &异常值 {
                        值::实例(i) => 值::类型(i.borrow().所属类.clone()),
                        _ => 值::空,
                    };
                    let r = self.调用值(&exit, vec![异常类型, 异常值.clone(), 值::空], vec![])?;
                    let r = self.等待值(r)?;
                    if r.为真() {
                        let f = self.线程.帧列表.last_mut().unwrap();
                        f.程序计数器 = 处理.目标;
                        return Ok(Some(()));
                    }
                    continue;
                }
            }
        }
    }
}
