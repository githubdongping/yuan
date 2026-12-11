use super::*;

/// 迭代类指令：取迭代器、取异步迭代器，以及两种循环迭代。
impl 虚拟机 {
    /// 执行「迭代」这一族的指令。
    ///
    /// 这一族包含：`取迭代器`、`取异步迭代器`、`异步循环迭代`、`循环迭代`
    pub(super) fn 执行_迭代(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::取迭代器 => {
                let v = 弹出!();
                let 迭代项 = self.取迭代器(&v)?;
                帧!().栈.push(迭代项);
            }
            操作::取异步迭代器 => {
                let v = 弹出!();
                // 原生异步生成器（`异步 定义` + `让出`）自己就是异步迭代器。
                if matches!(&v, 值::生成器(_)) {
                    帧!().栈.push(v);
                    return Ok(流程::继续);
                }
                match self.取属性(&v, "__异步迭代__") {
                    Ok(f) => {
                        let r = self.调用值(&f, vec![], vec![])?;
                        帧!().栈.push(r);
                    }
                    Err(_) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("{} 不可异步迭代", self.显示类型名(&self.类型(&v))),
                        ));
                    }
                }
            }
            操作::异步循环迭代(目标2) => {
                let 迭代项 = 帧!().栈.last().cloned().unwrap_or(值::空);
                // 原生异步生成器：直接恢复它的帧，让出即取值、返回即结束。
                if let 值::生成器(g) = &迭代项 {
                    let g = g.clone();
                    match self.恢复生成器(&g)? {
                        Some(v) => {
                            帧!().栈.push(v);
                            return Ok(流程::继续);
                        }
                        None => {
                            帧!().栈.pop();
                            帧!().程序计数器 = 目标2;
                            return Ok(流程::继续);
                        }
                    }
                }
                let next = self.取属性(&迭代项, "__异步下一个__")?;
                let 可等待值 = match self.调用值(&next, vec![], vec![]) {
                    Ok(v) => v,
                    Err(e) if e.异常类型.as_ref() == "StopAsyncIteration" => {
                        帧!().栈.pop();
                        帧!().程序计数器 = 目标2;
                        return Ok(流程::继续);
                    }
                    Err(e) => return Err(e),
                };
                // 协程对象：把它的帧压进来当子帧（与 `等待` 同一条路径）。
                // 正常结束由 `返回` 把结果压回本帧栈；异常走 `处理异常` 的
                // 「等待子帧」回收，再由 `运行` 的错误分支识别 StopAsyncIteration。
                let 是活协程 = match &可等待值 {
                    值::生成器(g) => {
                        let b = g.borrow();
                        !b.已完成 && b.是协程
                    }
                    _ => false,
                };
                if 是活协程 {
                    let g = match &可等待值 {
                        值::生成器(g) => g.clone(),
                        _ => unreachable!(),
                    };
                    let 帧值 = g.borrow_mut().帧.take();
                    match 帧值 {
                        Some(mut f) => {
                            f.生成器 = false;
                            f.等待目标 = Some(g.clone());
                            self.线程.异步循环栈.push((g.clone(), 目标2));
                            self.线程.帧列表.push(f);
                        }
                        None => 帧!().栈.push(值::空),
                    }
                } else {
                    let v = self.等待值(可等待值)?;
                    帧!().栈.push(v);
                }
            }
            操作::循环迭代(目标2) => {
                let 迭代项 = 帧!().栈.last().cloned().unwrap_or(值::空);
                match self.迭代下一项(&迭代项)? {
                    Some(v) => 帧!().栈.push(v),
                    None => {
                        帧!().栈.pop();
                        帧!().程序计数器 = 目标2;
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
