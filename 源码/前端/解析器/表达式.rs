//! 解析器：表达式
//!
//! 本文件由「解析器」按职责拆出的一部分。

use super::*;

impl 解析器对象 {
    /// 表达式入口：处理条件表达式与海象赋值。
    ///
    /// 这里同时承担嵌套深度的计数，超过 [`最大深度`] 直接报错，
    /// 避免极端嵌套的源码把解析线程的栈撑爆。
    pub(crate) fn 解析_表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        self.深度值 += 1;
        if self.深度值 > 最大深度 {
            self.深度值 -= 1;
            return Err(self.错误("语法错误：表达式嵌套层级过深"));
        }
        let 结果 = self.解析_表达式内层();
        self.深度值 -= 1;
        结果
    }

    /// 表达式入口的实际内容。
    pub(crate) fn 解析_表达式内层(&mut self) -> Result<语法树::表达式, 编译错误> {
        let 主体 = self.解析_或表达式()?;
        // 条件表达式 `a 如果 c 否则 b`
        if self.在关键字(关键字种类::如果) {
            self.前进();
            let test = self.解析_或表达式()?;
            self.期待关键字(关键字种类::否则)?;
            let 否则分支 = self.解析_表达式()?;
            return Ok(语法树::表达式::条件表达式 {
                test: Box::new(test),
                主体: Box::new(主体),
                否则分支: Box::new(否则分支),
            });
        }
        // 海象 `名字 := 值`
        if self.在运算符(":=") {
            self.前进();
            let 值 = self.解析_表达式()?;
            return match 主体 {
                语法树::表达式::名字(名称) => Ok(语法树::表达式::命名表达式 {
                    目标: Box::new(语法树::表达式::名字(名称)),
                    值: Box::new(值),
                }),
                _ => Err(self.错误("语法错误：海象表达式的左侧必须是变量名")),
            };
        }
        Ok(主体)
    }

    /// 布尔或。
    pub(crate) fn 解析_或表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut values = vec![self.解析_与表达式()?];
        while self.吃关键字(关键字种类::或) {
            values.push(self.解析_与表达式()?);
        }
        if values.len() == 1 {
            Ok(values.pop().unwrap_or(语法树::表达式::None))
        } else {
            Ok(语法树::表达式::布尔运算 {
                操作: 语法树::布尔运算::或,
                values,
            })
        }
    }

    /// 布尔与。
    pub(crate) fn 解析_与表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut values = vec![self.解析_非表达式()?];
        while self.吃关键字(关键字种类::与) {
            values.push(self.解析_非表达式()?);
        }
        if values.len() == 1 {
            Ok(values.pop().unwrap_or(语法树::表达式::None))
        } else {
            Ok(语法树::表达式::布尔运算 {
                操作: 语法树::布尔运算::与,
                values,
            })
        }
    }

    /// 逻辑非。
    pub(crate) fn 解析_非表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        if self.吃关键字(关键字种类::非) {
            let 操作数 = self.解析_非表达式()?;
            return Ok(语法树::表达式::一元运算 {
                操作: 语法树::一元运算::非,
                操作数: Box::new(操作数),
            });
        }
        self.解析_比较()
    }

    /// 比较链。
    pub(crate) fn 解析_比较(&mut self) -> Result<语法树::表达式, 编译错误> {
        let 左侧值 = self.解析_按位或()?;
        let mut ops = Vec::new();
        let mut 比较器集 = Vec::new();
        loop {
            // `extra` 表示该运算符额外占用的记号数：`是 非` / `非 在`
            // 这类两词写法要吃掉两个记号。
            let (操作, extra) = if self.在运算符("==") {
                (Some(语法树::比较运算::相等), 0)
            } else if self.在运算符("!=") {
                (Some(语法树::比较运算::不等), 0)
            } else if self.在运算符("<=") {
                (Some(语法树::比较运算::小于等于), 0)
            } else if self.在运算符(">=") {
                (Some(语法树::比较运算::大于等于), 0)
            } else if self.在运算符("<") {
                (Some(语法树::比较运算::小于), 0)
            } else if self.在运算符(">") {
                (Some(语法树::比较运算::大于), 0)
            } else if self.在关键字(关键字种类::是) {
                // `是 非`（is not）
                if self.预看是关键字(1, 关键字种类::非) {
                    (Some(语法树::比较运算::不是), 1)
                } else {
                    (Some(语法树::比较运算::是), 0)
                }
            } else if self.在关键字(关键字种类::在) {
                (Some(语法树::比较运算::在), 0)
            } else if self.在关键字(关键字种类::非) {
                // `非 在`（not in）
                if self.预看是关键字(1, 关键字种类::在) {
                    (Some(语法树::比较运算::不在), 1)
                } else {
                    (None, 0)
                }
            } else if self.在关键字(关键字种类::不是) {
                (Some(语法树::比较运算::不是), 0)
            } else if self.在关键字(关键字种类::不在) {
                (Some(语法树::比较运算::不在), 0)
            } else {
                (None, 0)
            };
            let 操作 = match 操作 {
                Some(操作) => 操作,
                None => break,
            };
            self.前进();
            for _ in 0..extra {
                self.前进();
            }
            ops.push(操作);
            比较器集.push(self.解析_按位或()?);
        }
        if ops.is_empty() {
            Ok(左侧值)
        } else {
            Ok(语法树::表达式::比较 {
                左侧值: Box::new(左侧值),
                ops,
                比较器集,
            })
        }
    }

    /// 往后第 `n` 个记号是否是指定关键字。
    pub(crate) fn 预看是关键字(&self, n: usize, kw: 关键字种类) -> bool {
        matches!(&self.在位置预看(n).种类, 记号种类::关键字实参(k) if *k == kw)
    }

    /// 按位或。
    pub(crate) fn 解析_按位或(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_按位异或()?;
        while self.在运算符("|") {
            self.前进();
            let 右侧值 = self.解析_按位异或()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作: 语法树::二元运算::按位或,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 按位异或。
    pub(crate) fn 解析_按位异或(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_按位与()?;
        while self.在运算符("^") {
            self.前进();
            let 右侧值 = self.解析_按位与()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作: 语法树::二元运算::按位异或,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 按位与。
    pub(crate) fn 解析_按位与(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_移位()?;
        while self.在运算符("&") {
            self.前进();
            let 右侧值 = self.解析_移位()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作: 语法树::二元运算::按位与,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 移位。
    pub(crate) fn 解析_移位(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_算术表达式()?;
        loop {
            let 操作 = if self.在运算符("<<") {
                语法树::二元运算::左移
            } else if self.在运算符(">>") {
                语法树::二元运算::右移
            } else {
                break;
            };
            self.前进();
            let 右侧值 = self.解析_算术表达式()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 加减。
    pub(crate) fn 解析_算术表达式(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_项()?;
        loop {
            let 操作 = if self.在运算符("+") {
                语法树::二元运算::加
            } else if self.在运算符("-") {
                语法树::二元运算::减
            } else {
                break;
            };
            self.前进();
            let 右侧值 = self.解析_项()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 乘除取模与矩阵乘。
    pub(crate) fn 解析_项(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut 左侧值 = self.解析_一元()?;
        loop {
            let 操作 = if self.在运算符("*") {
                语法树::二元运算::乘
            } else if self.在运算符("//") {
                语法树::二元运算::整除
            } else if self.在运算符("/") {
                语法树::二元运算::除
            } else if self.在运算符("%") {
                语法树::二元运算::取模
            } else if self.在运算符("@") {
                语法树::二元运算::矩阵乘
            } else {
                break;
            };
            self.前进();
            let 右侧值 = self.解析_一元()?;
            左侧值 = 语法树::表达式::二元运算 {
                左侧值: Box::new(左侧值),
                操作,
                右侧值: Box::new(右侧值),
            };
        }
        Ok(左侧值)
    }

    /// 一元运算。
    pub(crate) fn 解析_一元(&mut self) -> Result<语法树::表达式, 编译错误> {
        let 操作 = if self.在运算符("-") {
            Some(语法树::一元运算::负)
        } else if self.在运算符("+") {
            Some(语法树::一元运算::正)
        } else if self.在运算符("~") {
            Some(语法树::一元运算::按位取反)
        } else {
            None
        };
        if let Some(操作) = 操作 {
            self.前进();
            let 操作数 = self.解析_一元()?;
            return Ok(语法树::表达式::一元运算 {
                操作,
                操作数: Box::new(操作数),
            });
        }
        self.解析_乘方()
    }

    /// 幂运算（右结合）。
    pub(crate) fn 解析_乘方(&mut self) -> Result<语法树::表达式, 编译错误> {
        let 基准 = self.解析_后缀()?;
        if self.在运算符("**") {
            self.前进();
            // 右操作数允许是一元表达式（`2 ** -1`），并因此右结合。
            let 右侧值 = self.解析_一元()?;
            return Ok(语法树::表达式::二元运算 {
                左侧值: Box::new(基准),
                操作: 语法树::二元运算::幂,
                右侧值: Box::new(右侧值),
            });
        }
        Ok(基准)
    }

    /// 后缀：属性、下标、调用。
    pub(crate) fn 解析_后缀(&mut self) -> Result<语法树::表达式, 编译错误> {
        let mut e = self.解析_原子()?;
        loop {
            if self.在运算符(".") {
                self.前进();
                // 点号后面允许直接写关键字：`文件.删除(...)`、`对象.全局`。
                // CPython 不允许 `对象.class`，但中文关键字里恰好有 `删除`/`空`/`真` 这些
                // 很自然的方法名；点在前面已无歧义，这里放宽。
                let 属性 = match self.预看().种类.clone() {
                    记号种类::关键字实参(k) => {
                        self.前进();
                        k.中文名().to_string()
                    }
                    _ => self.解析_标识符()?,
                };
                e = 语法树::表达式::属性 {
                    值: Box::new(e),
                    属性,
                };
            } else if self.在运算符("(") {
                let (实参, 关键字表) = self.解析_调用实参()?;
                e = 语法树::表达式::调用 {
                    函数: Box::new(e),
                    实参,
                    关键字表,
                };
            } else if self.在运算符("[") {
                match self.解析_下标()? {
                    下标形式::下标(下标2) => {
                        e = 语法树::表达式::下标形式 {
                            值: Box::new(e),
                            下标2: Box::new(下标2),
                        };
                    }
                    下标形式::切片(下界, 上界, step) => {
                        // 切片必须是**下标的形态**：`a[1:4]` → `下标形式 { 值: a, index: Slice{..} }`。
                        // 早先直接把整个表达式编成 `表达式::Slice`，会丢掉被切的对象。
                        e = 语法树::表达式::下标形式 {
                            值: Box::new(e),
                            下标2: Box::new(语法树::表达式::切片 {
                                下界: 下界.map(Box::new),
                                上界: 上界.map(Box::new),
                                step: step.map(Box::new),
                            }),
                        };
                    }
                }
            } else {
                break;
            }
        }
        Ok(e)
    }

    /// 调用实参。
    pub(crate) fn 解析_调用实参(&mut self) -> Result<(Vec<语法树::实参节点>, Vec<语法树::关键字实参>), 编译错误> {
        self.期待运算符("(")?;
        let mut 实参 = Vec::new();
        let mut 关键字表 = Vec::new();
        loop {
            if self.在运算符(")") {
                break;
            }
            // 关键字实参 `名字=值`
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
            // `**` 解包
            if self.吃运算符("**") {
                let 值 = self.解析_表达式()?;
                关键字表.push(语法树::关键字实参 {
                    // 「**」解包没有参数名，用 "**" 标记以便编译器区分
                    名称: "**".to_string(),
                    值项: 语法树::表达式::星号(Box::new(值)),
                });
                if !self.吃运算符(",") {
                    break;
                }
                continue;
            }
            // `*` 解包
            if self.吃运算符("*") {
                let 值 = self.解析_表达式()?;
                实参.push(语法树::实参节点 {
                    名称: None,
                    值项: 语法树::表达式::星号(Box::new(值)),
                });
                if !self.吃运算符(",") {
                    break;
                }
                continue;
            }
            let 首项 = self.解析_表达式()?;
            // 生成器表达式可以直接当唯一实参：`排序(x 循环 x 在 …)`。
            if self.在关键字(关键字种类::循环) {
                let 生成器集 = self.解析_推导子句()?;
                实参.push(语法树::实参节点 {
                    名称: None,
                    值项: 语法树::表达式::推导 {
                        种类: 语法树::推导种类::生成器对象,
                        元素: Box::new(首项),
                        值: None,
                        生成器集,
                    },
                });
                break;
            }
            实参.push(语法树::实参节点 {
                名称: None,
                值项: 首项,
            });
            if !self.吃运算符(",") {
                break;
            }
        }
        self.期待运算符(")")?;
        Ok((实参, 关键字表))
    }
}
