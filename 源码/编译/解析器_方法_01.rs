use super::*;

impl 解析器对象 {
    /// 新建解析器。
    pub(crate) fn 新建(记号表: Vec<记号>, 文件名值: &str) -> Self {
        let 文件2: Rc<str> = Rc::from(文件名值);
        let 结束 = 记号 {
            种类: 记号种类::结束标记,
            行: 0,
            列: 0,
        };
        解析器对象 {
            记号表,
            位置: 0,
            文件名: 文件2,
            结束,
            深度值: 0,
        }
    }

    /// 当前记号。
    pub(crate) fn 预看(&self) -> &记号 {
        self.记号表.get(self.位置).unwrap_or(&self.结束)
    }

    /// 从当前位置往后第 `n` 个记号。
    pub(crate) fn 在位置预看(&self, n: usize) -> &记号 {
        self.记号表.get(self.位置 + n).unwrap_or(&self.结束)
    }

    /// 当前记号的位置（语句的起始位置）。
    pub(crate) fn 预看位置(&self) -> 语法树::位置 {
        let t = self.预看();
        语法树::位置 {
            行: t.行,
            列: t.列,
        }
    }

    /// 消费当前记号并前进。
    pub(crate) fn 前进(&mut self) -> 记号 {
        let 记号值 = self.记号表.get(self.位置).cloned().unwrap_or_else(|| self.结束.clone());
        if self.位置 < self.记号表.len() {
            self.位置 += 1;
        }
        记号值
    }

    /// 当前记号是否是指定运算符。
    pub(crate) fn 在运算符(&self, 操作: &str) -> bool {
        matches!(&self.预看().种类, 记号种类::操作(o) if o == 操作)
    }

    /// 当前记号是否是指定关键字。
    pub(crate) fn 在关键字(&self, kw: 关键字种类) -> bool {
        matches!(&self.预看().种类, 记号种类::关键字实参(k) if *k == kw)
    }

    /// 当前记号是否是指定名字（用于 `不是` / `不在` 这类非关键字写法）。
    pub(crate) fn 在名字(&self, 名称: &str) -> bool {
        matches!(&self.预看().种类, 记号种类::名字(n) if n == 名称)
    }

    /// 消费指定运算符，成功返回 `true`。
    pub(crate) fn 吃运算符(&mut self, 操作: &str) -> bool {
        if self.在运算符(操作) {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 消费指定关键字，成功返回 `true`。
    pub(crate) fn 吃关键字(&mut self, kw: 关键字种类) -> bool {
        if self.在关键字(kw) {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 要求当前记号是指定运算符。
    pub(crate) fn 期待运算符(&mut self, 操作: &str) -> Result<(), 编译错误> {
        if self.吃运算符(操作) {
            Ok(())
        } else {
            Err(self.错误(format!("语法错误：期望 '{}'，却遇到 '{}'", 操作, self.描述())))
        }
    }

    /// 要求当前记号是指定关键字。
    pub(crate) fn 期待关键字(&mut self, kw: 关键字种类) -> Result<(), 编译错误> {
        if self.吃关键字(kw) {
            Ok(())
        } else {
            Err(self.错误(format!(
                "语法错误：期望 '{}'，却遇到 '{}'",
                kw.中文名(),
                self.描述()
            )))
        }
    }

    /// 当前是否已经到文件末尾。
    pub(crate) fn 在结尾(&self) -> bool {
        matches!(self.预看().种类, 记号种类::结束标记)
    }

    /// 当前是否是逻辑行结束。
    pub(crate) fn 在换行(&self) -> bool {
        matches!(self.预看().种类, 记号种类::换行)
    }

    /// 当前是否是缩进。
    pub(crate) fn 在缩进(&self) -> bool {
        matches!(self.预看().种类, 记号种类::缩进)
    }

    /// 当前是否是反缩进。
    pub(crate) fn 在取消缩进(&self) -> bool {
        matches!(self.预看().种类, 记号种类::取消缩进)
    }

    /// 消费一个逻辑行结束。
    pub(crate) fn 吃换行(&mut self) -> bool {
        if self.在换行() {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 要求一个逻辑行结束。
    pub(crate) fn 期待换行(&mut self) -> Result<(), 编译错误> {
        if self.吃换行() {
            return Ok(());
        }
        if self.在结尾() {
            return Ok(());
        }
        Err(self.错误(format!("语法错误：期望换行，却遇到 '{}'", self.描述())))
    }

    /// 构造编译期错误。
    pub(crate) fn 错误(&self, 消息值: impl Into<String>) -> 编译错误 {
        let t = self.预看();
        // 兜底记号的行列是 0，报错时统一落到 1 行 1 列。
        let (行号, 列2) = if t.行 == 0 { (1, 1) } else { (t.行, t.列) };
        编译错误 {
            消息: 消息值.into(),
            文件: self.文件名.clone(),
            行: 行号,
            列: 列2,
        }
    }

    /// 描述当前记号，用于错误信息。
    pub(crate) fn 描述(&self) -> String {
        match &self.预看().种类 {
            记号种类::名字(n) => n.clone(),
            记号种类::关键字实参(k) => k.中文名().to_string(),
            记号种类::操作(o) => o.clone(),
            记号种类::整数(v) => v.to_string(),
            记号种类::大整数文本(v) => v.clone(),
            记号种类::浮点(v) => v.to_string(),
            记号种类::虚数(v) => format!("{}j", v),
            记号种类::文本(_) => "字符串".to_string(),
            记号种类::格式文本(_) => "f-字符串".to_string(),
            记号种类::换行 => "换行".to_string(),
            记号种类::缩进 => "缩进".to_string(),
            记号种类::取消缩进 => "反缩进".to_string(),
            记号种类::结束标记 => "文件结束".to_string(),
        }
    }

    /// 读一个标识符。
    pub(crate) fn 解析_标识符(&mut self) -> Result<String, 编译错误> {
        match self.预看().种类.clone() {
            记号种类::名字(n) => {
                self.前进();
                Ok(n)
            }
            记号种类::关键字实参(k) => Err(self.错误(format!(
                "语法错误：此处需要标识符，却遇到关键字 '{}'",
                k.中文名()
            ))),
            _ => Err(self.错误(format!(
                "语法错误：此处需要标识符，却遇到 '{}'",
                self.描述()
            ))),
        }
    }

    /// 解析整个模块。
    pub(crate) fn 解析_模块(&mut self) -> Result<语法树::模块节点, 编译错误> {
        let mut 主体 = Vec::new();
        while !self.在结尾() {
            self.跳过换行();
            if self.在结尾() {
                break;
            }
            if self.是复合开头() {
                主体.push(self.解析_复合语句()?);
            } else {
                let 行号 = self.解析_简单语句行()?;
                主体.extend(行号);
            }
        }
        Ok(语法树::模块节点 { 函数体: 主体 })
    }

    /// 跳过空行记号。
    ///
    /// 词法层已经吞掉了纯注释行与空行，正常不会留下孤立换行；
    /// 这里再兜一层，避免外部构造的记号流把解析器带进死路。
    pub(crate) fn 跳过换行(&mut self) {
        while self.在换行() {
            self.前进();
        }
    }

    /// 当前记号是否开启一条复合语句。
    pub(crate) fn 是复合开头(&self) -> bool {
        match &self.预看().种类 {
            记号种类::操作(o) => o == "@",
            记号种类::关键字实参(k) => matches!(
                k,
                关键字种类::如果 | 关键字种类::当 | 关键字种类::循环 | 关键字种类::定义 | 关键字种类::类 | 关键字种类::尝试 | 关键字种类::使用 | 关键字种类::匹配 | 关键字种类::异步
            ),
            _ => false,
        }
    }

    /// 解析一个语句块（`:` 之后的部分）。
    pub(crate) fn 解析_块(&mut self) -> Result<Vec<语法树::语句节点>, 编译错误> {
        self.期待运算符(":")?;
        self.深度值 += 1;
        if self.深度值 > 最大深度 {
            self.深度值 -= 1;
            return Err(self.错误("语法错误：语句嵌套层级过深"));
        }
        let 结果 = self.解析_块体();
        self.深度值 -= 1;
        结果
    }

    /// 语句块的实际内容。
    pub(crate) fn 解析_块体(&mut self) -> Result<Vec<语法树::语句节点>, 编译错误> {
        if self.在换行() {
            self.前进();
            if !self.在缩进() {
                return Err(self.错误("语法错误：期望缩进的语句块"));
            }
            self.前进();
            let mut 语句集 = Vec::new();
            while !self.在取消缩进() && !self.在结尾() {
                self.跳过换行();
                if self.在取消缩进() || self.在结尾() {
                    break;
                }
                if self.是复合开头() {
                    语句集.push(self.解析_复合语句()?);
                } else {
                    let 行号 = self.解析_简单语句行()?;
                    语句集.extend(行号);
                }
            }
            if self.在取消缩进() {
                self.前进();
            } else {
                return Err(self.错误("语法错误：语句块缺少反缩进"));
            }
            Ok(语句集)
        } else {
            // 同行写法：`如果 x: 打印(x)`
            let 语句集 = self.解析_简单语句行()?;
            Ok(语句集)
        }
    }

    /// 解析一行里的若干简单语句（以 `;` 分隔）。
    pub(crate) fn 解析_简单语句行(&mut self) -> Result<Vec<语法树::语句节点>, 编译错误> {
        let mut 语句集 = Vec::new();
        loop {
            语句集.push(self.解析_简单语句()?);
            if self.吃运算符(";") {
                // 行尾分号是允许的
                if self.在换行() || self.在结尾() {
                    break;
                }
                continue;
            }
            break;
        }
        self.期待换行()?;
        Ok(语句集)
    }

    /// 解析一条简单语句（不含换行消费）。
    pub(crate) fn 解析_简单语句(&mut self) -> Result<语法树::语句节点, 编译错误> {
        // 语句的起始位置：第一个记号的行列。
        let 位置 = self.预看位置();
        match self.预看().种类.clone() {
            记号种类::关键字实参(kw) => match kw {
                关键字种类::返回 => {
                    self.前进();
                    let 值 = if self.在表达式开头() {
                        Some(self.解析_表达式列表()?)
                    } else {
                        None
                    };
                    Ok(语句(语法树::语句::返回(值), 位置))
                }
                关键字种类::删除 => {
                    self.前进();
                    let mut 目标集 = Vec::new();
                    loop {
                        目标集.push(self.解析_表达式()?);
                        if !self.吃运算符(",") {
                            break;
                        }
                    }
                    Ok(语句(语法树::语句::删除(目标集), 位置))
                }
                关键字种类::空语句 => {
                    self.前进();
                    Ok(语句(语法树::语句::空语句, 位置))
                }
                关键字种类::跳出 => {
                    self.前进();
                    Ok(语句(语法树::语句::跳出, 位置))
                }
                关键字种类::继续 => {
                    self.前进();
                    Ok(语句(语法树::语句::继续, 位置))
                }
                关键字种类::抛出 => {
                    self.前进();
                    let 异常 = if self.在表达式开头() {
                        Some(self.解析_表达式()?)
                    } else {
                        None
                    };
                    let 原因 = if self.吃关键字(关键字种类::From) {
                        Some(self.解析_表达式()?)
                    } else {
                        None
                    };
                    Ok(语句(语法树::语句::抛出 { 异常, 原因 }, 位置))
                }
                关键字种类::断言 => {
                    self.前进();
                    let test = self.解析_表达式()?;
                    let 消息 = if self.吃运算符(",") {
                        Some(self.解析_表达式()?)
                    } else {
                        None
                    };
                    Ok(语句(语法树::语句::断言 { test, 消息 }, 位置))
                }
                关键字种类::为 => Err(self.错误("语法错误：'为' 分句只能出现在 '匹配' 语句中")),
                关键字种类::导入 => self.解析_导入语句(),
                关键字种类::From => self.解析_从导入(),
                关键字种类::全局 => self.解析_全局声明(),
                关键字种类::非局部 => self.解析_非局部声明(),
                关键字种类::否则 | 关键字种类::或如 | 关键字种类::捕获 | 关键字种类::最终 => Err(self.错误(format!(
                    "语法错误：'{}' 没有匹配的语句头",
                    kw.中文名()
                ))),
                _ => self.解析_赋值或表达式(),
            },
            _ => self.解析_赋值或表达式(),
        }
    }

    /// 解析赋值语句或表达式语句。
    pub(crate) fn 解析_赋值或表达式(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        // 这里用**完整表达式文法**：语句既可能是赋值，也可能是光秃秃的
        // 表达式（`a 与 b 或 c` 这种）。赋值目标是否合法，交给后面的
        // `检查可赋值` 判定。
        let first = self.解析_表达式列表()?;

        // 注解赋值 `x: int = 5`
        if self.在运算符(":") {
            self.前进();
            let 注解 = self.解析_表达式()?;
            let 值 = if self.吃运算符("=") {
                Some(self.解析_表达式列表()?)
            } else {
                None
            };
            return Ok(语句(
                语法树::语句::注解赋值 {
                    目标: first,
                    注解,
                    值,
                },
                位置,
            ));
        }

        // 普通赋值（含多目标 `a = b = c`）
        if self.在运算符("=") {
            let mut 目标集 = vec![first];
            let 值;
            loop {
                self.前进(); // '='
                let e = self.解析_表达式列表()?;
                if self.在运算符("=") {
                    目标集.push(e);
                } else {
                    值 = e;
                    break;
                }
            }
            for t in &目标集 {
                self.检查可赋值(t)?;
            }
            return Ok(语句(语法树::语句::赋值 { 目标集, 值 }, 位置));
        }

        // 增强赋值 `x += 1`
        if let Some(操作) = self.增强运算符() {
            self.前进();
            let 值 = self.解析_表达式列表()?;
            return Ok(语句(
                语法树::语句::增强赋值 {
                    目标: first,
                    操作,
                    值,
                },
                位置,
            ));
        }

        Ok(语句(语法树::语句::表达式(first), 位置))
    }

    /// 当前记号是否是增强赋值运算符，返回对应二元运算符。
    pub(crate) fn 增强运算符(&self) -> Option<语法树::二元运算> {
        let 操作 = match &self.预看().种类 {
            记号种类::操作(o) => o.as_str(),
            _ => return None,
        };
        Some(match 操作 {
            "+=" => 语法树::二元运算::加,
            "-=" => 语法树::二元运算::减,
            "*=" => 语法树::二元运算::乘,
            "/=" => 语法树::二元运算::除,
            "//=" => 语法树::二元运算::整除,
            "%=" => 语法树::二元运算::取模,
            "@=" => 语法树::二元运算::矩阵乘,
            "&=" => 语法树::二元运算::按位与,
            "|=" => 语法树::二元运算::按位或,
            "^=" => 语法树::二元运算::按位异或,
            ">>=" => 语法树::二元运算::右移,
            "<<=" => 语法树::二元运算::左移,
            "**=" => 语法树::二元运算::幂,
            _ => return None,
        })
    }

    /// 检查目标是否可以赋值。
    pub(crate) fn 检查可赋值(&self, 目标2: &语法树::表达式) -> Result<(), 编译错误> {
        let 成功值 = match 目标2 {
            语法树::表达式::名字(_)
            | 语法树::表达式::属性 { .. }
            | 语法树::表达式::下标形式 { .. } => true,
            语法树::表达式::元组(项目) | 语法树::表达式::列表(项目) => {
                项目.iter().all(|e| matches!(e, 语法树::表达式::名字(_) | 语法树::表达式::星号(_)))
            }
            语法树::表达式::星号(_) => true,
            _ => false,
        };
        if 成功值 {
            Ok(())
        } else {
            Err(self.错误("语法错误：无法赋值给该表达式"))
        }
    }

    /// 解析一条复合语句（含装饰器）。
    pub(crate) fn 解析_复合语句(&mut self) -> Result<语法树::语句节点, 编译错误> {
        // 装饰器
        if self.在运算符("@") {
            // 装饰器属于同一条语句，位置取第一个记号 `@`。
            let 位置 = self.预看位置();
            let mut 装饰器集 = Vec::new();
            while self.吃运算符("@") {
                装饰器集.push(self.解析_表达式()?);
                self.期待换行()?;
            }
            match self.预看().种类.clone() {
                记号种类::关键字实参(关键字种类::定义) => return self.解析_函数定义(装饰器集, Some(位置), false),
                记号种类::关键字实参(关键字种类::类) => return self.解析_类定义(装饰器集, Some(位置)),
                _ => {
                    return Err(self.错误("语法错误：装饰器之后必须跟 '定义' 或 '类'"));
                }
            }
        }
        match self.预看().种类.clone() {
            记号种类::关键字实参(关键字种类::如果) => self.解析_如果语句(),
            记号种类::关键字实参(关键字种类::当) => self.解析_当语句(),
            记号种类::关键字实参(关键字种类::循环) => self.解析_循环语句(false),
            记号种类::关键字实参(关键字种类::定义) => self.解析_函数定义(Vec::new(), None, false),
            记号种类::关键字实参(关键字种类::类) => self.解析_类定义(Vec::new(), None),
            记号种类::关键字实参(关键字种类::尝试) => self.解析_尝试语句(),
            记号种类::关键字实参(关键字种类::使用) => self.解析_使用语句(false),
            记号种类::关键字实参(关键字种类::匹配) => self.解析_匹配语句(),
            记号种类::关键字实参(关键字种类::异步) => self.解析_异步语句(),
            _ => Err(self.错误("语法错误：此处不是复合语句")),
        }
    }

    /// `如果` / `或如` / `否则`
    pub(crate) fn 解析_如果语句(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进(); // 如果
        if !self.在表达式开头() {
            return Err(self.错误("语法错误：'如果' 语句缺少条件表达式"));
        }
        let test = self.解析_表达式()?;
        let 主体 = self.解析_块()?;
        let 否则分支 = self.解析_或如否则()?;
        Ok(语句(语法树::语句::如果 { test, 主体, 否则分支 }, 位置))
    }

    /// `或如` / `否则` 分支。
    pub(crate) fn 解析_或如否则(&mut self) -> Result<Vec<语法树::语句节点>, 编译错误> {
        if self.在关键字(关键字种类::或如) {
            let 位置 = self.预看位置();
            self.前进(); // 或如
            let test = self.解析_表达式()?;
            let 主体 = self.解析_块()?;
            let 否则分支 = self.解析_或如否则()?;
            Ok(vec![语句(语法树::语句::如果 { test, 主体, 否则分支 }, 位置)])
        } else if self.吃关键字(关键字种类::否则) {
            self.解析_块()
        } else {
            Ok(Vec::new())
        }
    }

    /// `当`（while）
    pub(crate) fn 解析_当语句(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进(); // 当
        let test = self.解析_表达式()?;
        let 主体 = self.解析_块()?;
        let 否则分支 = if self.吃关键字(关键字种类::否则) {
            self.解析_块()?
        } else {
            Vec::new()
        };
        Ok(语句(语法树::语句::当 { test, 主体, 否则分支 }, 位置))
    }

    /// `循环`（for）
    pub(crate) fn 解析_循环语句(&mut self, 是异步: bool) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进(); // 循环
        let 目标2 = self.解析_目标列表()?;
        self.期待关键字(关键字种类::在)?;
        let 迭代器 = self.解析_表达式列表()?;
        let 主体 = self.解析_块()?;
        let 否则分支 = if self.吃关键字(关键字种类::否则) {
            self.解析_块()?
        } else {
            Vec::new()
        };
        Ok(语句(
            语法树::语句::循环 {
                目标: 目标2,
                迭代器,
                主体,
                否则分支,
                是异步,
            },
            位置,
        ))
    }

    /// `定义`（def）
    ///
    /// `at` 给出整条语句的起始位置（带装饰器时是 `@` 的位置）。
    pub(crate) fn 解析_函数定义(
        &mut self,
        装饰器集: Vec<语法树::表达式>,
        位置值: Option<语法树::位置>,
        是异步: bool,
    ) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = 位置值.unwrap_or_else(|| self.预看位置());
        self.前进(); // 定义
        let 名称 = self.解析_标识符()?;
        let 实参 = self.解析_形参()?;
        let 返回表 = if self.吃运算符("->") {
            Some(self.解析_表达式()?)
        } else {
            None
        };
        let (主体, doc) = 拆分文档(self.解析_块()?);
        Ok(语句(
            语法树::语句::函数定义(语法树::函数定义 {
                是异步: 是异步,
                名称: 名称,
                实参: 实参,
                函数体: 主体,
                装饰器: 装饰器集,
                返回表,
                文档: doc,
            }),
            位置,
        ))
    }

    /// 形参表。
    pub(crate) fn 解析_形参(&mut self) -> Result<语法树::形参表, 编译错误> {
        self.期待运算符("(")?;
        let mut 输出 = 语法树::形参表::default();
        let mut 仅位置: Vec<String> = Vec::new();
        let mut 常规值: Vec<String> = Vec::new();
        let mut 常规值默认值集: Vec<Option<语法树::表达式>> = Vec::new();
        let mut 关键字限定: Vec<String> = Vec::new();
        let mut 关键字默认值: Vec<Option<语法树::表达式>> = Vec::new();
        let mut 已见斜杠值 = false;
        let mut 已见星号值 = false;

        loop {
            if self.在运算符(")") {
                break;
            }
            if self.吃运算符("/") {
                if 已见斜杠值 {
                    return Err(self.错误("语法错误：位置限定符 '/' 不能重复"));
                }
                已见斜杠值 = true;
                仅位置 = 常规值.clone();
                常规值.clear();
                常规值默认值集.clear();
                // TODO(ast)：位置限定参数的默认值在 `形参表` 里无处存放，此处丢弃。
            } else if self.在运算符("*") {
                self.前进();
                if self.在运算符(",") || self.在运算符(")") {
                    // 裸 `*`：其后全是仅关键字参数
                    已见星号值 = true;
                } else {
                    if 输出.可变参数.is_some() {
                        return Err(self.错误("语法错误：重复的 '*' 参数"));
                    }
                    输出.可变参数 = Some(self.解析_标识符()?);
                    已见星号值 = true;
                }
            } else if self.吃运算符("**") {
                if 输出.关键字参数.is_some() {
                    return Err(self.错误("语法错误：重复的 '**' 参数"));
                }
                输出.关键字参数 = Some(self.解析_标识符()?);
            } else {
                let 名称 = self.解析_标识符()?;
                if self.吃运算符(":") {
                    let 注解 = self.解析_表达式()?;
                    输出.注解.push((名称.clone(), 注解));
                }
                let default = if self.吃运算符("=") {
                    Some(self.解析_表达式()?)
                } else {
                    None
                };
                if 已见星号值 {
                    关键字限定.push(名称);
                    关键字默认值.push(default);
                } else {
                    常规值.push(名称);
                    常规值默认值集.push(default);
                }
            }
            if !self.吃运算符(",") {
                break;
            }
        }
        self.期待运算符(")")?;

        输出.仅位置 = 仅位置;
        输出.实参 = 常规值;
        输出.关键字限定 = 关键字限定;
        输出.关键字默认值 = 关键字默认值;
        // `defaults` 只覆盖 `args` 尾部那些带默认值的参数
        let mut 默认值集: Vec<语法树::表达式> = Vec::new();
        while let Some(Some(d)) = 常规值默认值集.last() {
            默认值集.push(d.clone());
            常规值默认值集.pop();
        }
        默认值集.reverse();
        输出.默认值 = 默认值集;
        Ok(输出)
    }
}
