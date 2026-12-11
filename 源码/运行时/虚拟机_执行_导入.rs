use super::*;

/// 导入与断言类指令：导入、从导入、导入星号与断言。
impl 虚拟机 {
    /// 执行「导入」这一族的指令。
    ///
    /// 这一族包含：`导入`、`从导入`、`导入星号`、`断言`、`断言失败`
    pub(super) fn 执行_导入(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
        macro_rules! 帧 {
            () => {
                self.线程.帧列表.last_mut().unwrap()
            };
        }
        macro_rules! 弹出 {
            () => {
                帧!().栈.pop().unwrap_or(值::空)
            };
        }
        match 操作 {
            操作::导入(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                // 导入 包.子 要先把整条链都导进来，但**绑定的名字是顶层包**
                // （与 Python 一致：import a.b 之后只有  可见）。
                let 完整值 = self.导入模块(&名称)?;
                let 栈顶 = 名称.split('.').next().unwrap_or(名称.as_str()).to_string();
                let m = if 栈顶 == 名称 { 完整值 } else { self.导入模块(&栈顶)? };
                帧!().栈.push(m);
            }
            操作::从导入 {
                模块,
                名称,
                层级值,
            } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 属性 = match 帧!().代码.常量表.get(名称) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 完整值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let v = self.导入成员(&完整值, &属性)?;
                帧!().栈.push(v);
            }
            操作::导入星号 { 模块, 层级值 } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 方法名值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let 模块 = self.导入模块(&方法名值)?;
                if let 值::模块(mm) = &模块 {
                    let 项目: Vec<(String, 值)> = mm
                        .borrow()
                        .字典字段
                        .borrow()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (k, v) in 项目 {
                        if !k.starts_with('_') {
                            self.解释器.全局变量表.borrow_mut().insert(k, v);
                        }
                    }
                }
            }
            操作::断言(消息) => {
                let v = 弹出!();
                if !self.为真(&v)? {
                    let 文本错误 = match 消息 {
                        Some(i) => match 帧!().代码.常量表.get(i) {
                            Some(值::文本(s)) => s.to_string(),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    let e = if 文本错误.is_empty() {
                        self.构造运行时错误("AssertionError", "断言失败")
                    } else {
                        self.构造运行时错误("AssertionError", 文本错误)
                    };
                    return Err(e);
                }
            }
            操作::断言失败 => {
                let v = 弹出!();
                let 文本错误 = self.转文本(&v)?;
                return Err(self.构造运行时错误("AssertionError", 文本错误));
            },
            // 兜底：分发器不会把别的族的指令送进来。
            _ => {
                return Err(self.构造运行时错误(
                    "SystemError",
                    "指令分发到了错误的族",
                ));
            }
        }
        Ok(流程::继续)
    }
}
