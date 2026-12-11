use super::*;

/// 变量与名字类指令：常量、名称、全局表、局部槽、单元与自由变量。
impl 虚拟机 {
    /// 执行「变量」这一族的指令。
    ///
    /// 这一族包含：`装载常量`、`装载名称`、`存储名称`、`删除名称`、`装载全局`、`存储全局`、`删除全局`、`装载局部`、`存储局部`、`删除局部`、`装载单元`、`装载自由`、`存储单元`、`存储自由`、`删除自由`
    pub(super) fn 执行_变量(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::装载常量(i) => {
                let v = 帧!().代码.常量表.get(i).cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            // 模块作用域的名字就是模块的全局命名空间；类体帧有 `类命名空间`，
            // 先查类命名空间，再落到全局命名空间与内建命名空间。
            // 名字读写都改成「先克隆 `Rc<代码对象>`、再借用 `&str`」：原来是
            // 每条指令 `名称表[i].clone()` 一次（每次 malloc），现在是引用计数
            // +1（无分配）。`代码` 是独立的所有者，借用它不与 `帧!()` 打架。
            操作::装载名称(i) => {
                let 代码 = 帧!().代码.clone();
                let 名称 = 代码.名称表[i].as_str();
                let (类命名空间, 已记录) = {
                    let f = 帧!();
                    let 已记录 = f
                        .类项
                        .iter()
                        .rev()
                        .find(|(n, _)| n.as_str() == 名称)
                        .map(|(_, v)| v.clone());
                    (f.类命名空间.clone(), 已记录)
                };
                let 查到的 = match 已记录 {
                    Some(v) => Some(v),
                    None => match &类命名空间 {
                        Some(命名空间) => self.命名空间查找(命名空间, 名称)?,
                        None => None,
                    },
                };
                let v = match 查到的 {
                    Some(v) => v,
                    None => {
                        let g = 帧!().全局变量表.clone();
                        self.在其中查找(&g, 名称)?
                    }
                };
                帧!().栈.push(v);
            }
            操作::存储名称(i) => {
                let 代码 = 帧!().代码.clone();
                let 名称 = 代码.名称表[i].as_str();
                let v = 弹出!();
                let 类命名空间 = 帧!().类命名空间.clone();
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间设置(&命名空间, 名称, &v)?;
                        let f = 帧!();
                        记录类入口(&mut f.类项, 名称, v);
                    }
                    None => {
                        let g = 帧!().全局变量表.clone();
                        // 键已存在就地赋值：省掉每轮 `名称.to_string()` 的分配。
                        let mut 表 = g.borrow_mut();
                        match 表.get_mut(名称) {
                            Some(槽) => *槽 = v,
                            None => {
                                表.insert(名称.to_string(), v);
                            }
                        }
                    }
                }
            }
            操作::删除名称(i) => {
                let 代码 = 帧!().代码.clone();
                let 名称 = 代码.名称表[i].as_str();
                let (类命名空间, 全局表) = {
                    let f = 帧!();
                    (f.类命名空间.clone(), f.全局变量表.clone())
                };
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间删除(&命名空间, 名称)?;
                        let f = 帧!();
                        f.类项.retain(|(n, _)| n != 名称);
                    }
                    None => {
                        全局表.borrow_mut().remove(名称);
                    }
                }
            }
            操作::装载全局(i) => {
                let 代码 = 帧!().代码.clone();
                let g = 帧!().全局变量表.clone();
                let v = self.在其中查找(&g, 代码.名称表[i].as_str())?;
                帧!().栈.push(v);
            }
            操作::存储全局(i) => {
                let 代码 = 帧!().代码.clone();
                let 名称 = 代码.名称表[i].as_str();
                let v = 弹出!();
                let g = 帧!().全局变量表.clone();
                let mut 表 = g.borrow_mut();
                match 表.get_mut(名称) {
                    Some(槽) => *槽 = v,
                    None => {
                        表.insert(名称.to_string(), v);
                    }
                }
            }
            操作::删除全局(i) => {
                let 代码 = 帧!().代码.clone();
                let g = 帧!().全局变量表.clone();
                g.borrow_mut().remove(代码.名称表[i].as_str());
            }
            操作::装载局部(i) => {
                let v = 帧!().局部.get(i).cloned().unwrap_or(值::空);
                if matches!(v, 值::未绑定) {
                    let 名称 = 帧!()
                        .代码
                        .变量名表
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| "<局部>".to_string());
                    return Err(运行时错误::新建(
                        "NameError",
                        format!("局部变量 “{}” 在赋值前被引用", 名称),
                    ));
                }
                帧!().栈.push(v);
            }
            操作::存储局部(i) => {
                let v = 弹出!();
                let f = 帧!();
                if i < f.局部.len() {
                    f.局部[i] = v;
                }
            }
            操作::删除局部(i) => {
                let f = 帧!();
                if i < f.局部.len() {
                    f.局部[i] = 值::未绑定;
                }
            }
            操作::装载单元(i) | 操作::装载自由(i) => {
                let cell = 帧!().单元.get(i).cloned();
                let v = match cell {
                    Some(c) => c.borrow().clone(),
                    None => 值::空,
                };
                帧!().栈.push(v);
            }
            操作::存储单元(i) | 操作::存储自由(i) => {
                let v = 弹出!();
                if let Some(c) = 帧!().单元.get(i) {
                    *c.borrow_mut() = v;
                }
            }
            操作::删除自由(i) => {
                if let Some(c) = 帧!().单元.get(i) {
                    *c.borrow_mut() = 值::空;
                }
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
