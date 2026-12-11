use super::*;

/// 异常类指令：处理器栈、抛出、断言与异常匹配。
impl 虚拟机 {
    /// 执行「异常」这一族的指令。
    ///
    /// 这一族包含：`压入处理器`、`弹出处理器`、`弹出异常`、`最终块结束`、`抛出`、`抛出源于`、`重新抛出`、`设置待处理异常`、`检查异常`、`检查星号`、`星号结束`、`捕获全部`
    pub(super) fn 执行_异常(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::压入处理器 { 目标, 种类, 槽位 } => {
                let 数据2 = match 槽位 {
                    Some(s) => 帧!().局部.get(s).cloned(),
                    None => None,
                };
                帧!().处理器.push(处理器 {
                    目标: 目标,
                    种类: 种类,
                    数据: 数据2,
                });
            }
            操作::弹出处理器 => {
                帧!().处理器.pop();
            }
            操作::弹出异常 => {
                // 只退出「正在处理」状态；异常值早在处理器体开头就丢弃了。
                帧!().已处理异常.pop();
            }
            操作::最终块结束 { .. } => {
                // `finally` 收尾：正常路径继续往下走。
            }
            操作::抛出 => {
                let v = 弹出!();
                let mut 错误值 = self.异常值转错误(&v)?;
                self.压入回溯帧(&mut 错误值);
                self.附加隐式上下文(&mut 错误值);
                self.从实例同步链(&mut 错误值, &v);
                return Err(错误值);
            }
            操作::抛出源于 => {
                let 异常 = 弹出!();
                let 原因 = 弹出!();
                let mut 错误值 = self.异常值转错误(&异常)?;
                self.压入回溯帧(&mut 错误值);
                self.附加隐式上下文(&mut 错误值);
                // 显式原因：写入 `__原因__`，并标记「抑制上下文」——
                // 对应 CPython 的 `raise ... from ...`（含 `from None`）。
                if let 值::实例(i) = &异常 {
                    let 实例 = i.borrow();
                    let mut d = 实例.字典字段.borrow_mut();
                    d.insert("__原因__".to_string(), 原因.clone());
                    d.insert("__cause__".to_string(), 原因);
                    d.insert("__抑制上下文__".to_string(), 值::布尔(true));
                    d.insert("__suppress_context__".to_string(), 值::布尔(true));
                }
                self.从实例同步链(&mut 错误值, &异常);
                return Err(错误值);
            }
            操作::重新抛出 => {
                let 当前 = self.线程.帧列表.last().and_then(|f| f.已处理异常.last()).cloned();
                return match 当前 {
                    Some(v) => Err(self.异常值转错误(&v)?),
                    None => Err(self.构造运行时错误("RuntimeError", "没有正在处理的异常")),
                };
            }
            操作::设置待处理异常 => {
                帧!().栈.pop();
            }
            操作::检查异常 { 目标, 绑定, 失败目标 } => {
                let 类型 = 弹出!();
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                if self.异常匹配(&异常, &类型)? {
                    self.线程.当前异常 = Some(异常.clone());
                    if let Some(槽位值) = 绑定 {
                        let f = 帧!();
                        if 槽位值 < f.局部.len() {
                            f.局部[槽位值] = 异常;
                        }
                    }
                    帧!().程序计数器 = 目标;
                } else {
                    // 不匹配：跳到下一个 `except` 的类型判断（或最后抛出）。
                    帧!().程序计数器 = 失败目标;
                }
            }
            操作::检查星号 { 目标, 失败目标, 绑定, 剩余 } => {
                let 类型 = 弹出!();
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                // 首次进入分派块时把异常组拆成子异常列表，之后每个分支
                // 都在这份「剩余」列表上继续拆。
                let 当前值 = 帧!().局部.get(剩余).cloned().unwrap_or(值::空);
                let 其余列表 = match 当前值 {
                    值::列表(l) => l,
                    _ => {
                        let 项目 = self.异常组调用("剥", vec![异常.clone()])?;
                        let l = match 项目 {
                            值::列表(l) => l,
                            其他 => Rc::new(RefCell::new(self.迭代为列表(&其他)?)),
                        };
                        if 剩余 < 帧!().局部.len() {
                            帧!().局部[剩余] = 值::列表(l.clone());
                        }
                        l
                    }
                };
                let 分割值 = self.异常组调用(
                    "拆开",
                    vec![值::新建列表(其余列表.borrow().clone()), 类型.clone()],
                )?;
                let (matched, 剩余集) = match 分割值 {
                    值::元组(t) if t.len() == 2 => (t[0].clone(), t[1].clone()),
                    其他 => {
                        let 已显示 = self.表示(&其他)?;
                        return Err(self.构造运行时错误(
                            "SystemError",
                            format!("异常组拆分返回了意外的值：{}", 已显示),
                        ));
                    }
                };
                let 已匹配条目集 = match &matched {
                    值::列表(l) => l.borrow().clone(),
                    _ => Vec::new(),
                };
                if 已匹配条目集.is_empty() {
                    帧!().程序计数器 = 失败目标;
                } else {
                    let 分组值 = self.异常组调用("成组", vec![matched.clone(), 异常.clone()])?;
                    let f = 帧!();
                    if 绑定 < f.局部.len() {
                        f.局部[绑定] = 分组值;
                    }
                    if 剩余 < f.局部.len() {
                        f.局部[剩余] = 剩余集.clone();
                    }
                    帧!().程序计数器 = 目标;
                }
            }
            操作::星号结束 { 剩余 } => {
                let 异常 = 弹出!();
                let 剩余集 = 帧!().局部.get(剩余).cloned().unwrap_or(值::空);
                let 计数 = match &剩余集 {
                    值::列表(l) => l.borrow().len(),
                    _ => 0,
                };
                if 计数 > 0 {
                    // 还有没人认领的子异常：把剩下的重新包成组抛出。
                    let 错误值 = match self.异常组调用("重抛", vec![异常, 剩余集]) {
                        Ok(_) => self.构造运行时错误("RuntimeError", "异常组里还有未处理的异常"),
                        Err(e) => e,
                    };
                    return Err(错误值);
                }
            }
            操作::捕获全部 { 目标, 绑定 } => {
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                if let Some(槽位值) = 绑定 {
                    let f = 帧!();
                    if 槽位值 < f.局部.len() {
                        f.局部[槽位值] = 异常;
                    }
                }
                帧!().程序计数器 = 目标;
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
