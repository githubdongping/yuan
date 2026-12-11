//! 解析器：原子
//!
//! 本文件由「解析器」按职责拆出的一部分。

use super::*;

impl 解析器对象 {
    /// 下标与切片。
    ///
    /// 普通下标 `a[b]` 走 [`语法树::表达式::下标形式`]，切片 `a[b:c]` 走
    /// [`语法树::表达式::Slice`]。二者在 AST 里严格区分：
    ///
    /// | 写法 | AST |
    /// |---|---|
    /// | `a[b]` | `下标形式 { 值: a, index: b }` |
    /// | `a[b:c]` | `下标形式 { 值: a, index: Slice{lower: Some(b), upper: Some(c), step: None} }` |
    /// | `a[b:]` | `下标形式 { 值: a, index: Slice{lower: Some(b), upper: None, step: None} }` |
    /// | `a[:c]` | `下标形式 { 值: a, index: Slice{lower: None, upper: Some(c), step: None} }` |
    /// | `a[::2]` | `下标形式 { 值: a, index: Slice{lower: None, upper: None, step: Some(2)} }` |
    /// | `a[:]` | `下标形式 { 值: a, index: Slice{lower: None, upper: None, step: None} }` |
    pub(crate) fn 解析_下标(&mut self) -> Result<下标形式, 编译错误> {
        self.期待运算符("[")?;
        let 下界 = if self.在运算符(":") {
            None
        } else {
            Some(self.解析_表达式()?)
        };
        if self.在运算符(":") {
            self.前进();
            let 上界 = if self.在运算符(":") || self.在运算符("]") {
                None
            } else {
                Some(self.解析_表达式()?)
            };
            let step = if self.吃运算符(":") {
                if self.在运算符("]") {
                    None
                } else {
                    Some(self.解析_表达式()?)
                }
            } else {
                None
            };
            self.期待运算符("]")?;
            return Ok(下标形式::切片(下界, 上界, step));
        }
        self.期待运算符("]")?;
        match 下界 {
            Some(e) => Ok(下标形式::下标(e)),
            None => Err(self.错误("语法错误：下标表达式缺失")),
        }
    }

    /// 原子表达式。
    pub(crate) fn 解析_原子(&mut self) -> Result<语法树::表达式, 编译错误> {
        match self.预看().种类.clone() {
            记号种类::整数(v) => {
                self.前进();
                Ok(语法树::表达式::整数(v))
            }
            记号种类::大整数文本(文本错误) => {
                self.前进();
                Ok(语法树::表达式::大整数(文本错误))
            }
            记号种类::浮点(v) => {
                self.前进();
                Ok(语法树::表达式::浮点(v))
            }
            记号种类::虚数(v) => {
                self.前进();
                Ok(语法树::表达式::调用 {
                    函数: Box::new(语法树::表达式::名字("复数".to_string())),
                    实参: vec![
                        语法树::实参节点 {
                            名称: None,
                            值项: 语法树::表达式::浮点(0.0),
                        },
                        语法树::实参节点 {
                            名称: None,
                            值项: 语法树::表达式::浮点(v),
                        },
                    ],
                    关键字表: Vec::new(),
                })
            }
            记号种类::文本(_) | 记号种类::格式文本(_) => self.解析_文本字面量(),
            记号种类::名字(n) if n == "让出自" => {
                self.前进();
                let e = self.解析_表达式()?;
                Ok(语法树::表达式::让出自(Box::new(e)))
            }
            记号种类::名字(n) => {
                self.前进();
                Ok(语法树::表达式::名字(n))
            }
            记号种类::关键字实参(kw) => match kw {
                关键字种类::真 => {
                    self.前进();
                    Ok(语法树::表达式::布尔(true))
                }
                关键字种类::假 => {
                    self.前进();
                    Ok(语法树::表达式::布尔(false))
                }
                关键字种类::None => {
                    self.前进();
                    Ok(语法树::表达式::None)
                }
                关键字种类::匿名函数 => self.解析_匿名函数(),
                关键字种类::等待 => {
                    self.前进();
                    let e = self.解析_后缀()?;
                    Ok(语法树::表达式::等待(Box::new(e)))
                }
                关键字种类::让出 => self.解析_让出(),
                其他 => Err(self.错误(format!(
                    "语法错误：关键字 '{}' 不能出现在表达式中",
                    其他.中文名()
                ))),
            },
            记号种类::操作(o) => match o.as_str() {
                "(" => self.解析_圆括号(),
                "[" => self.解析_列表显示(),
                "{" => self.解析_花括号显示(),
                "*" => {
                    self.前进();
                    let e = self.解析_表达式()?;
                    Ok(语法树::表达式::星号(Box::new(e)))
                }
                _ => Err(self.错误(format!("语法错误：意外的运算符 '{}'", o))),
            },
            _ => Err(self.错误(format!("语法错误：意外的记号 '{}'", self.描述()))),
        }
    }

    /// 字符串字面量（含隐式拼接）。
    pub(crate) fn 解析_文本字面量(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 片段: Vec<语法树::格式化部分> = Vec::new();
        let mut 字面量值 = String::new();
        let mut 已有值格式化串 = false;
        loop {
            match self.预看().种类.clone() {
                记号种类::文本(s) => {
                    self.前进();
                    字面量值.push_str(&s);
                }
                记号种类::格式文本(segs) => {
                    let 记号值 = self.前进();
                    已有值格式化串 = true;
                    if !字面量值.is_empty() {
                        片段.push(语法树::格式化部分::字面(std::mem::take(&mut 字面量值)));
                    }
                    let 已转换 = self.转换格式串(&segs, 记号值.行, 记号值.列)?;
                    片段.extend(已转换);
                }
                _ => break,
            }
        }
        if !已有值格式化串 {
            return Ok(语法树::表达式::文本(字面量值));
        }
        if !字面量值.is_empty() {
            片段.push(语法树::格式化部分::字面(字面量值));
        }
        Ok(语法树::表达式::格式文本(片段))
    }

    /// 把词法层的 f-字符串 片段转换成 AST 片段。
    ///
    /// `line` / `col` 是这个 f-字符串 字面量的位置，用来给替换字段
    /// 里的错误兜底。
    pub(crate) fn 转换格式串(
        &self,
        segs: &[格式化段],
        行号: u32,
        列2: u32,
    ) -> Result<Vec<语法树::格式化部分>, 编译错误> {
        let mut 片段 = Vec::new();
        for 段 in segs {
            match &段.种类 {
                格式化段种类::字面(s) => 片段.push(语法树::格式化部分::字面(s.clone())),
                格式化段种类::表达式 {
                    记号表,
                    转换,
                    说明,
                } => {
                    let 表达式2 = self.解析_表达式记号(记号表, 行号, 列2)?;
                    match (转换, 说明) {
                        // 转换符与格式规格同时出现时优先保留转换符
                        // TODO(ast)：`格式化部分` 无法同时表达转换符与格式规格。
                        (Some(c), _) => 片段.push(语法树::格式化部分::表达式转换(表达式2, *c)),
                        (None, Some(说明)) => {
                            let 文本2 = 渲染说明符(说明);
                            片段.push(语法树::格式化部分::表达式格式(表达式2, 文本2));
                        }
                        (None, None) => 片段.push(语法树::格式化部分::表达式(表达式2)),
                    }
                }
            }
        }
        Ok(片段)
    }

    /// 用一段记号流解析出一个表达式（f-字符串 字段用）。
    ///
    /// `line` / `col` 是 f-字符串 字面量的位置：字段为空或子解析在
    /// 字段末尾出错时，用它兜底报错位置。
    pub(crate) fn 解析_表达式记号(
        &self,
        记号表: &[记号],
        行号: u32,
        列2: u32,
    ) -> Result<语法树::表达式, 编译错误> {
        if 记号表.is_empty() {
            return Err(编译错误 {
                消息: "语法错误：f-字符串 的替换字段为空".to_string(),
                文件: self.文件名.clone(),
                行: 行号,
                列: 列2,
            });
        }
        let mut 子串 = 解析器对象::新建(记号表.to_vec(), &self.文件名);
        子串.解析_表达式().map_err(|e| {
            if e.行 == 0 {
                编译错误 {
                    消息: e.消息,
                    文件: self.文件名.clone(),
                    行: 行号,
                    列: 列2,
                }
            } else {
                e
            }
        })
    }

    /// 圆括号：元组、生成器表达式或分组。
    pub(crate) fn 解析_圆括号(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.期待运算符("(")?;
        if self.吃运算符(")") {
            return Ok(语法树::表达式::元组(Vec::new()));
        }
        let first = self.解析_表达式或星号()?;
        if self.在关键字(关键字种类::循环) {
            let 生成器集 = self.解析_推导子句()?;
            self.期待运算符(")")?;
            return Ok(语法树::表达式::推导 {
                种类: 语法树::推导种类::生成器对象,
                元素: Box::new(first),
                值: None,
                生成器集,
            });
        }
        if self.在运算符(",") {
            let mut 元素集 = vec![first];
            while self.吃运算符(",") {
                if self.在列表结尾() {
                    break;
                }
                元素集.push(self.解析_表达式或星号()?);
            }
            self.期待运算符(")")?;
            return Ok(语法树::表达式::元组(元素集));
        }
        self.期待运算符(")")?;
        Ok(first)
    }

    /// 方括号：列表或列表推导式。
    pub(crate) fn 解析_列表显示(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.期待运算符("[")?;
        if self.吃运算符("]") {
            return Ok(语法树::表达式::列表(Vec::new()));
        }
        let first = self.解析_表达式或星号()?;
        if self.在关键字(关键字种类::循环) {
            let 生成器集 = self.解析_推导子句()?;
            self.期待运算符("]")?;
            return Ok(语法树::表达式::推导 {
                种类: 语法树::推导种类::列表,
                元素: Box::new(first),
                值: None,
                生成器集,
            });
        }
        let mut 元素集 = vec![first];
        while self.吃运算符(",") {
            if self.在列表结尾() {
                break;
            }
            元素集.push(self.解析_表达式或星号()?);
        }
        self.期待运算符("]")?;
        Ok(语法树::表达式::列表(元素集))
    }

    /// 花括号：字典、集合或它们的推导式。
    pub(crate) fn 解析_花括号显示(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.期待运算符("{")?;
        if self.吃运算符("}") {
            return Ok(语法树::表达式::字典(Vec::new()));
        }
        // 以 `**` 开头只能是字典
        if self.在运算符("**") {
            let mut 项目 = Vec::new();
            loop {
                if self.在运算符("}") {
                    break;
                }
                if self.吃运算符("**") {
                    let 值 = self.解析_表达式()?;
                    项目.push((None, 值));
                } else {
                    let 键 = self.解析_表达式()?;
                    self.期待运算符(":")?;
                    let 值 = self.解析_表达式()?;
                    项目.push((Some(键), 值));
                }
                if !self.吃运算符(",") {
                    break;
                }
            }
            self.期待运算符("}")?;
            return Ok(语法树::表达式::字典(项目));
        }
        let first = self.解析_表达式()?;
        if self.在运算符(":") {
            self.前进();
            let 值 = self.解析_表达式()?;
            if self.在关键字(关键字种类::循环) {
                let 生成器集 = self.解析_推导子句()?;
                self.期待运算符("}")?;
                return Ok(语法树::表达式::推导 {
                    种类: 语法树::推导种类::字典,
                    元素: Box::new(first),
                    值: Some(Box::new(值)),
                    生成器集,
                });
            }
            let mut 项目 = vec![(Some(first), 值)];
            while self.吃运算符(",") {
                if self.在列表结尾() {
                    break;
                }
                if self.吃运算符("**") {
                    let v = self.解析_表达式()?;
                    项目.push((None, v));
                } else {
                    let 键 = self.解析_表达式()?;
                    self.期待运算符(":")?;
                    let v = self.解析_表达式()?;
                    项目.push((Some(键), v));
                }
            }
            self.期待运算符("}")?;
            return Ok(语法树::表达式::字典(项目));
        }
        // 集合
        if self.在关键字(关键字种类::循环) {
            let 生成器集 = self.解析_推导子句()?;
            self.期待运算符("}")?;
            return Ok(语法树::表达式::推导 {
                种类: 语法树::推导种类::集合,
                元素: Box::new(first),
                值: None,
                生成器集,
            });
        }
        let mut 元素集 = vec![first];
        while self.吃运算符(",") {
            if self.在列表结尾() {
                break;
            }
            元素集.push(self.解析_表达式()?);
        }
        self.期待运算符("}")?;
        Ok(语法树::表达式::集合(元素集))
    }

    /// 推导式的 `循环 ... 在 ... [如果 ...]` 子句链。
    pub(crate) fn 解析_推导子句(&mut self) -> Result<Vec<语法树::推导>, 编译错误> {
        let mut 生成器集 = Vec::new();
        loop {
            let 是异步 = if self.在关键字(关键字种类::异步) {
                self.前进();
                true
            } else {
                false
            };
            if !self.吃关键字(关键字种类::循环) {
                if 是异步 {
                    return Err(self.错误("语法错误：'异步' 之后必须跟 '循环'"));
                }
                break;
            }
            let 目标2 = self.解析_目标列表()?;
            self.期待关键字(关键字种类::在)?;
            let 迭代器 = self.解析_或表达式()?;
            let mut 如果表 = Vec::new();
            while self.在关键字(关键字种类::如果) {
                self.前进();
                如果表.push(self.解析_或表达式()?);
            }
            生成器集.push(语法树::推导 {
                目标: 目标2,
                迭代器,
                如果表,
                是异步: 是异步,
            });
            if !(self.在关键字(关键字种类::循环) || self.在关键字(关键字种类::异步)) {
                break;
            }
        }
        Ok(生成器集)
    }

    /// `匿名`（lambda）
    pub(crate) fn 解析_匿名函数(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.前进(); // 匿名
        let mut 实参 = 语法树::形参表::default();
        loop {
            if self.在运算符(":") {
                break;
            }
            if self.在运算符("*") {
                self.前进();
                if !self.在运算符(",") && !self.在运算符(":") {
                    实参.可变参数 = Some(self.解析_标识符()?);
                }
            } else if self.在运算符("**") {
                self.前进();
                实参.关键字参数 = Some(self.解析_标识符()?);
            } else {
                let 名称 = self.解析_标识符()?;
                let default = if self.吃运算符("=") {
                    Some(self.解析_表达式()?)
                } else {
                    None
                };
                实参.实参.push(名称);
                if let Some(d) = default {
                    实参.默认值.push(d);
                }
            }
            if !self.吃运算符(",") {
                break;
            }
        }
        self.期待运算符(":")?;
        let 主体 = self.解析_表达式()?;
        Ok(语法树::表达式::匿名函数 {
            实参: Box::new(实参),
            主体: Box::new(主体),
        })
    }

    /// `让出`（yield）
    pub(crate) fn 解析_让出(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.前进(); // 让出
        let 是否来自 = self.在关键字(关键字种类::From)
            || matches!(&self.预看().种类, 记号种类::名字(n) if n == "自");
        if 是否来自 {
            self.前进();
            let e = self.解析_表达式()?;
            return Ok(语法树::表达式::让出自(Box::new(e)));
        }
        if self.在表达式开头() {
            let 值 = self.解析_表达式列表()?;
            return Ok(语法树::表达式::让出(Some(Box::new(值))));
        }
        Ok(语法树::表达式::让出(None))
    }

    /// 解析一个表达式，允许 `*` 解包。
    pub(crate) fn 解析_表达式或星号(&mut self) -> Result<语法树::表达式, 编译错误> {
        if self.在运算符("*") {
            self.前进();
            let e = self.解析_表达式()?;
            return Ok(语法树::表达式::星号(Box::new(e)));
        }
        self.解析_表达式()
    }

    /// 解析逗号分隔的表达式列表，逗号存在时组成元组。
    pub(crate) fn 解析_表达式列表(&mut self) -> Result<语法树::表达式, 编译错误> {
        let first = self.解析_表达式或星号()?;
        if !self.在运算符(",") {
            return Ok(first);
        }
        let mut 元素集 = vec![first];
        while self.吃运算符(",") {
            if self.在列表结尾() {
                break;
            }
            元素集.push(self.解析_表达式或星号()?);
        }
        Ok(语法树::表达式::元组(元素集))
    }

    /// 解析赋值目标（可以带逗号，构成元组目标）。
    ///
    /// 目标用的是**受限文法**：不允许比较、布尔、条件表达式这些层级。
    /// 原因很实际 —— `循环 i 在 列表:` 里的 `在` 属于语句头，如果目标
    /// 允许比较运算，`i 在 列表` 会被整个吞成一个比较表达式，语句头就
    /// 找不到 `在` 了。CPython 的 `star_targets` 也是同样的做法。
    pub(crate) fn 解析_目标列表(&mut self) -> Result<语法树::表达式, 编译错误> {
        let first = self.解析_目标项()?;
        if !self.在运算符(",") {
            return Ok(first);
        }
        let mut 元素集 = vec![first];
        while self.吃运算符(",") {
            if self.在列表结尾() {
                break;
            }
            元素集.push(self.解析_目标项()?);
        }
        Ok(语法树::表达式::元组(元素集))
    }

    /// 单个赋值目标项（允许 `*` 解包）。
    pub(crate) fn 解析_目标项(&mut self) -> Result<语法树::表达式, 编译错误> {
        if self.在运算符("*") {
            self.前进();
            let e = self.解析_目标表达式()?;
            return Ok(语法树::表达式::星号(Box::new(e)));
        }
        self.解析_目标表达式()
    }

    /// 受限的目标表达式：从按位或这一层开始解析，
    /// 即**跳过**比较 / 布尔 / 条件表达式 / 海象这几层。
    pub(crate) fn 解析_目标表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.解析_按位或()
    }

    /// 当前记号是否可以结束一个表达式列表。
    pub(crate) fn 在列表结尾(&self) -> bool {
        match &self.预看().种类 {
            记号种类::换行 | 记号种类::结束标记 | 记号种类::缩进 | 记号种类::取消缩进 => true,
            记号种类::操作(o) => matches!(o.as_str(), ")" | "]" | "}" | "=" | ":" | ";"),
            _ => false,
        }
    }

    /// 当前记号是否可以开始一个表达式。
    pub(crate) fn 在表达式开头(&self) -> bool {
        match &self.预看().种类 {
            记号种类::名字(_) | 记号种类::整数(_) | 记号种类::浮点(_) | 记号种类::虚数(_) | 记号种类::文本(_) => true,
            记号种类::格式文本(_) => true,
            记号种类::关键字实参(k) => matches!(
                k,
                关键字种类::真 | 关键字种类::假 | 关键字种类::None | 关键字种类::匿名函数 | 关键字种类::等待 | 关键字种类::让出 | 关键字种类::非
            ),
            记号种类::操作(o) => matches!(o.as_str(), "(" | "[" | "{" | "-" | "+" | "~" | "*"),
            _ => false,
        }
    }

    /// 解析模式（允许 `|` 或模式）。
    pub(crate) fn 解析_模式(&mut self) -> Result<语法树::模式节点, 编译错误> {
        let mut 备选集 = vec![self.解析_闭合模式()?];
        while self.吃运算符("|") {
            备选集.push(self.解析_闭合模式()?);
        }
        if 备选集.len() == 1 {
            Ok(备选集.pop().unwrap_or(语法树::模式节点::通配))
        } else {
            Ok(语法树::模式节点::或(备选集))
        }
    }

    /// 解析不能含 `|` 的模式。
    pub(crate) fn 解析_闭合模式(&mut self) -> Result<语法树::模式节点, 编译错误> {
        // 星号捕获 `*名字`
        if self.在运算符("*") {
            self.前进();
            let 名称 = self.解析_标识符()?;
            // TODO(ast)：`模式节点` 没有星号捕获的表示，用 "*名字" 标记。
            return Ok(语法树::模式节点::捕获(format!("*{}", 名称)));
        }
        // 序列模式 `[a, b]`
        if self.在运算符("[") {
            self.前进();
            let mut 项目 = Vec::new();
            while !self.在运算符("]") {
                项目.push(self.解析_模式()?);
                if !self.吃运算符(",") {
                    break;
                }
            }
            self.期待运算符("]")?;
            return Ok(语法树::模式节点::序列(项目));
        }
        // 序列模式 `(a, b)`
        if self.在运算符("(") {
            self.前进();
            let mut 项目 = Vec::new();
            while !self.在运算符(")") {
                项目.push(self.解析_模式()?);
                if !self.吃运算符(",") {
                    break;
                }
            }
            self.期待运算符(")")?;
            return Ok(语法树::模式节点::序列(项目));
        }
        // 映射模式 `{"键": 模式}`
        if self.在运算符("{") {
            self.前进();
            let mut 项目 = Vec::new();
            let mut 其余 = None;
            while !self.在运算符("}") {
                if self.吃运算符("**") {
                    其余 = Some(Box::new(self.解析_模式()?));
                } else {
                    let 键 = self.解析_表达式()?;
                    self.期待运算符(":")?;
                    let 值 = self.解析_模式()?;
                    项目.push((键, 值));
                }
                if !self.吃运算符(",") {
                    break;
                }
            }
            self.期待运算符("}")?;
            return Ok(语法树::模式节点::映射(项目, 其余));
        }
        // 名字：通配 / 捕获 / 值模式 / 类模式
        if let 记号种类::名字(名称) = self.预看().种类.clone() {
            if 名称 == "_" {
                self.前进();
                return Ok(语法树::模式节点::通配);
            }
            // 类模式 `名字(...)`
            if matches!(&self.在位置预看(1).种类, 记号种类::操作(o) if o == "(") {
                let 类 = self.解析_点分名()?;
                self.期待运算符("(")?;
                let mut 实参 = Vec::new();
                let mut 关键字属性集 = Vec::new();
                while !self.在运算符(")") {
                    if let 记号种类::名字(n) = self.预看().种类.clone() {
                        if matches!(&self.在位置预看(1).种类, 记号种类::操作(o) if o == "=") {
                            self.前进();
                            self.前进();
                            let 模式值 = self.解析_模式()?;
                            关键字属性集.push((n, 模式值));
                            if !self.吃运算符(",") {
                                break;
                            }
                            continue;
                        }
                    }
                    实参.push(self.解析_模式()?);
                    if !self.吃运算符(",") {
                        break;
                    }
                }
                self.期待运算符(")")?;
                return Ok(语法树::模式节点::类 {
                    类,
                    实参,
                    关键字属性集,
                });
            }
            // 值模式 `名字.属性`
            if matches!(&self.在位置预看(1).种类, 记号种类::操作(o) if o == ".") {
                let 表达式2 = self.解析_点分名()?;
                return Ok(语法树::模式节点::值(表达式2));
            }
            self.前进();
            return Ok(语法树::模式节点::捕获(名称));
        }
        // 其余都是字面量模式。注意只解析到「按位或」之下：顶层的 `|` 属于或模式。
        let 表达式2 = self.解析_按位异或()?;
        Ok(语法树::模式节点::值(表达式2))
    }

    /// 解析点号连接的名称（值模式与类模式都用它）。
    pub(crate) fn 解析_点分名(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 表达式2 = 语法树::表达式::名字(self.解析_标识符()?);
        while self.在运算符(".") {
            self.前进();
            let 属性 = self.解析_标识符()?;
            表达式2 = 语法树::表达式::属性 {
                值: Box::new(表达式2),
                属性,
            };
        }
        Ok(表达式2)
    }
}
