//! 解析器：声明
//!
//! 本文件由「解析器」按职责拆出的一部分。

use super::*;

impl 解析器对象 {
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

    /// `类`（class）
    ///
    /// `at` 给出整条语句的起始位置（带装饰器时是 `@` 的位置）。
    pub(crate) fn 解析_类定义(
        &mut self,
        装饰器集: Vec<语法树::表达式>,
        位置值: Option<语法树::位置>,
    ) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = 位置值.unwrap_or_else(|| self.预看位置());
        self.前进(); // 类
        let 名称 = self.解析_标识符()?;
        let mut 基类集 = Vec::new();
        let mut 关键字表 = Vec::new();
        if self.吃运算符("(") {
            loop {
                if self.在运算符(")") {
                    break;
                }
                // 形如 `元类=类型` 的关键字实参
                if let 记号种类::名字(n) = self.预看().种类.clone() {
                    if matches!(&self.在位置预看(1).种类, 记号种类::操作(o) if o == "=") {
                        self.前进();
                        self.前进();
                        let 值 = self.解析_表达式()?;
                        关键字表.push(语法树::关键字实参 { 名称: n, 值项: 值 });
                        if !self.吃运算符(",") {
                            break;
                        }
                        continue;
                    }
                }
                基类集.push(self.解析_表达式()?);
                if !self.吃运算符(",") {
                    break;
                }
            }
            self.期待运算符(")")?;
        }
        let (主体, doc) = 拆分文档(self.解析_块()?);
        Ok(语句(
            语法树::语句::类定义(语法树::类定义 {
                名称: 名称,
                基类: 基类集,
                关键字表,
                函数体: 主体,
                装饰器: 装饰器集,
                文档: doc,
            }),
            位置,
        ))
    }

    /// `导入`（import）
    pub(crate) fn 解析_导入语句(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进(); // 导入
        let mut 名称集 = Vec::new();
        loop {
            let mut path = self.解析_标识符()?;
            while self.在运算符(".") {
                self.前进();
                path.push('.');
                path.push_str(&self.解析_标识符()?);
            }
            let 别名 = if self.吃关键字(关键字种类::As) {
                Some(self.解析_标识符()?)
            } else {
                None
            };
            名称集.push(语法树::别名 { 名称: path, 别名 });
            if !self.吃运算符(",") {
                break;
            }
        }
        Ok(语句(语法树::语句::导入 { 名称集 }, 位置))
    }

    /// `从 ... 导入 ...`
    pub(crate) fn 解析_从导入(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进(); // 从
        let mut 层级值 = 0usize;
        while self.在运算符(".") {
            self.前进();
            层级值 += 1;
        }
        let mut 模块 = String::new();
        if !self.在关键字(关键字种类::导入) {
            模块.push_str(&self.解析_标识符()?);
            while self.在运算符(".") {
                self.前进();
                模块.push('.');
                模块.push_str(&self.解析_标识符()?);
            }
        }
        self.期待关键字(关键字种类::导入)?;
        let mut 名称集 = Vec::new();
        loop {
            if self.吃运算符("*") {
                名称集.push(语法树::别名 {
                    名称: "*".to_string(),
                    别名: None,
                });
                break;
            }
            let 名称 = self.解析_标识符()?;
            let 别名 = if self.吃关键字(关键字种类::As) {
                Some(self.解析_标识符()?)
            } else {
                None
            };
            名称集.push(语法树::别名 { 名称: 名称, 别名 });
            if !self.吃运算符(",") {
                break;
            }
        }
        Ok(语句(
            语法树::语句::从导入 {
                模块,
                名称集,
                层级值,
            },
            位置,
        ))
    }

    /// `全局`（global）
    pub(crate) fn 解析_全局声明(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进();
        let mut 名称集 = Vec::new();
        loop {
            名称集.push(self.解析_标识符()?);
            if !self.吃运算符(",") {
                break;
            }
        }
        Ok(语句(语法树::语句::全局(名称集), 位置))
    }

    /// `外层`（nonlocal）
    pub(crate) fn 解析_非局部声明(&mut self) -> Result<语法树::语句节点, 编译错误> {
        let 位置 = self.预看位置();
        self.前进();
        let mut 名称集 = Vec::new();
        loop {
            名称集.push(self.解析_标识符()?);
            if !self.吃运算符(",") {
                break;
            }
        }
        Ok(语句(语法树::语句::非局部(名称集), 位置))
    }
}
