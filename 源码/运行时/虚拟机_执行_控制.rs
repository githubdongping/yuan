use super::*;

/// 控制流与生成器类指令：跳转、条件跳转、返回、等待与让出。
impl 虚拟机 {
    /// 执行「控制」这一族的指令。
    ///
    /// 这一族包含：`跳转`、`弹出并假跳转`、`弹出并真跳转`、`返回`、`等待值`、`让出`、`让出自`
    pub(super) fn 执行_控制(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::记循环深度 => {
                let f = 帧!();
                let 高 = f.栈.len();
                f.循环深度.push(高);
            }
            操作::回循环深度 => {
                let f = 帧!();
                let 高 = f.循环深度.last().copied().unwrap_or(0);
                if f.栈.len() > 高 {
                    f.栈.truncate(高);
                }
            }
            操作::出循环深度 => {
                帧!().循环深度.pop();
            }
            操作::跳转(t) => {
                帧!().程序计数器 = t;
            }
            操作::弹出并假跳转(t) => {
                let v = 弹出!();
                if !self.为真(&v)? {
                    帧!().程序计数器 = t;
                }
            }
            操作::弹出并真跳转(t) => {
                let v = 弹出!();
                if self.为真(&v)? {
                    帧!().程序计数器 = t;
                }
            }
            操作::返回 => {
                let v = 弹出!();
                // 「等待 某协程」压进来的子帧：返回时把结果交回协程对象。
                let 已等待 = self.线程.帧列表.last().and_then(|f| f.等待目标.clone());
                if let Some(g) = 已等待 {
                    let mut b = g.borrow_mut();
                    b.已完成 = true;
                    b.返回值 = Some(v.clone());
                    b.帧 = None;
                    drop(b);
                    if let Some((顶部, _)) = self.线程.异步循环栈.last() {
                        if Rc::ptr_eq(顶部, &g) {
                            self.线程.异步循环栈.pop();
                        }
                    }
                }
                // 生成器帧的「返回」表示迭代结束，不返回值。
                let 是否生成值 = self
                    .线程
                    .帧列表
                    .last()
                    .map(|f| f.生成器)
                    .unwrap_or(false);
                if 是否生成值 {
                    let f = self.线程.帧列表.pop().unwrap();
                    if let Some(g) = self.线程.生成器栈.last() {
                        let mut b = g.borrow_mut();
                        b.帧 = None;
                        b.已完成 = true;
                        b.返回值 = Some(v.clone());
                    }
                    self.线程.生成器已完成 = true;
                    if self.线程.保留已完成 {
                        self.线程.已完成 = Some(f);
                    } else { self.归还帧(f); }
                    return Ok(流程::Suspend);
                }
                return Ok(流程::返回(v));
            }
            操作::等待值 => {
                let v = 弹出!();
                match &v {
                    // 未来：完成了就取值，没完成就让整个任务挂起。
                    值::未来(f) => {
                        let f = f.clone();
                        let 就绪值 = f.borrow().结果();
                        match 就绪值 {
                            Some(r) => 帧!().栈.push(r),
                            None => {
                                if !self.线程.任务模式 {
                                    return Err(self.构造运行时错误(
                                        "RuntimeError",
                                        "等待 一个还没完成的未来只能在任务里做（先用 运行(协程) 或 创建任务 调度它）",
                                    ));
                                }
                                self.线程.待定未来 = Some(f);
                                return Ok(流程::等待);
                            }
                        }
                    }
                    // 协程：把它的帧压进来当子帧，天然共享同一个任务帧栈，
                    // 于是它里头的 `等待` 挂起时整个任务一起挂起。
                    值::生成器(g) => {
                        let g = g.clone();
                        let (完成值, is_coro, 返回值2) = {
                            let b = g.borrow();
                            (b.已完成, b.是协程, b.返回值.clone())
                        };
                        if 完成值 {
                            帧!().栈.push(返回值2.unwrap_or(值::空));
                        } else if !is_coro {
                            // 普通生成器：照旧驱动到结束。
                            let 输出 = self.驱动协程(&g)?;
                            帧!().栈.push(输出);
                        } else {
                            let 帧值 = { g.borrow_mut().帧.take() };
                            match 帧值 {
                                Some(mut f) => {
                                    f.生成器 = false;
                                    f.等待目标 = Some(g.clone());
                                    self.线程.帧列表.push(f);
                                }
                                None => 帧!().栈.push(值::空),
                            }
                        }
                    }
                    其他 => 帧!().栈.push(其他.clone()),
                }
            }
            操作::让出 => {
                let v = 弹出!();
                self.线程.上次让出 = Some(v);
                self.线程.生成器已完成 = false;
                // 把当前帧整个存进生成器对象，退出执行循环实现「挂起」。
                if let Some(f) = self.线程.帧列表.pop() {
                    match self.线程.生成器栈.last() {
                        Some(g) => g.borrow_mut().帧 = Some(f),
                        None => {
                            return Err(self.构造运行时错误(
                                "SystemError",
                                "在非生成器里出现让出",
                            ))
                        }
                    }
                }
                return Ok(流程::Suspend);
            }
            操作::让出自 => {
                let v = 弹出!();
                let 父 = match self.线程.生成器栈.last() {
                    Some(g) => g.clone(),
                    None => {
                        return Err(
                            self.构造运行时错误("SystemError", "在非生成器里出现让出自")
                        )
                    }
                };
                if let 值::生成器(子项) = &v {
                    父.borrow_mut().委托 = Some(委托::生成器(子项.clone()));
                } else {
                    let 迭代项 = self.取迭代器(&v)?;
                    父.borrow_mut().委托 = Some(委托::迭代器(迭代项));
                }
                match self.驱动委托(&父) {
                    Ok(Some(y)) => {
                        // 委托目标让出了一个值：父生成器跟着挂起。
                        self.线程.上次让出 = Some(y);
                        self.线程.生成器已完成 = false;
                        if let Some(f) = self.线程.帧列表.pop() {
                            父.borrow_mut().帧 = Some(f);
                        }
                        return Ok(流程::Suspend);
                    }
                    Ok(None) => {
                        // 委托结束，返回值已经压在栈上，继续执行。
                    }
                    Err(e) => {
                        父.borrow_mut().委托 = None;
                        if self.处理异常(e.clone())?.is_none() {
                            return Err(e);
                        }
                    }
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
