use super::*;

/// 运算与比较类指令：二元、一元与比较运算。
impl 虚拟机 {
    /// 执行「运算」这一族的指令。
    ///
    /// 这一族包含：`二元运算`、`一元运算`、`比较`
    pub(super) fn 执行_运算(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::二元运算(操作) => {
                let b = 弹出!();
                let a = 弹出!();
                let v = self.二元运算(操作, &a, &b)?;
                帧!().栈.push(v);
            }
            操作::一元运算(操作) => {
                let a = 弹出!();
                let v = self.一元运算(操作, &a)?;
                帧!().栈.push(v);
            }
            操作::比较(操作) => {
                let b = 弹出!();
                let a = 弹出!();
                let v = self.比较(操作, &a, &b)?;
                帧!().栈.push(v);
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
