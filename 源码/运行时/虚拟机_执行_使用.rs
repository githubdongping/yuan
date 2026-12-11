use super::*;

/// 上下文管理器类指令：进入与退出 `使用`（with）块。
impl 虚拟机 {
    /// 执行「使用」这一族的指令。
    ///
    /// 这一族包含：`建立使用`、`建立异步使用`、`结束异步使用`、`结束使用`
    pub(super) fn 执行_使用(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::建立使用 => {
                let 上下文值 = 弹出!();
                let 进入值 = self.特殊方法(&上下文值, "__进入__", "__enter__")?;
                let exit = self.特殊方法(&上下文值, "__退出__", "__exit__")?;
                let 类型名称 = self.显示类型名(&self.类型(&上下文值));
                if 进入值.is_none() {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("{} 不支持使用语句（缺少 __进入__）", 类型名称),
                    ));
                }
                if exit.is_none() {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("{} 不支持使用语句（缺少 __退出__）", 类型名称),
                    ));
                }
                let 退出值边界值 = match &exit {
                    Some(e) => self.绑定描述符(e, &上下文值)?,
                    None => 值::空,
                };
                let 结果值2 = match 进入值 {
                    Some(f) => self.调用值(&f, vec![上下文值.clone()], vec![])?,
                    None => 上下文值.clone(),
                };
                // 栈序：先压 `__进入__` 的返回值，再压退出可调用对象（它在栈顶，
                // 紧跟着的 `存储局部(exit_slot)` 正好把它存起来）。
                帧!().栈.push(结果值2);
                帧!().栈.push(退出值边界值);
            }
            操作::建立异步使用 => {
                let 上下文值 = 弹出!();
                let 进入值 = self.取属性(&上下文值, "__异步进入__")?;
                let exit = self.取属性(&上下文值, "__异步退出__")?;
                let 已进入 = self.调用值(&进入值, vec![], vec![])?;
                if self.压协程子帧(已进入.clone())? {
                    // 子帧跑完后 `返回` 会把进入结果压栈，随后补压退出对象。
                    self.线程.待压退出 = Some(exit);
                } else {
                    let 结果值2 = self.等待值(已进入)?;
                    // 栈序：先压 `__异步进入__` 的结果，再压退出可调用对象。
                    帧!().栈.push(结果值2);
                    帧!().栈.push(exit);
                }
            }
            操作::结束异步使用 { 退出槽 } => {
                let exit = 帧!().局部.get(退出槽).cloned().unwrap_or(值::空);
                let r = self.调用值(&exit, vec![值::空, 值::空, 值::空], vec![])?;
                if self.压协程子帧(r.clone())? {
                    self.线程.待弃结果 = true;
                } else {
                    self.等待值(r)?;
                }
            }
            操作::结束使用 { 退出槽 } => {
                let exit = 帧!().局部.get(退出槽).cloned().unwrap_or(值::空);
                self.调用值(&exit, vec![值::空, 值::空, 值::空], vec![])?;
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
