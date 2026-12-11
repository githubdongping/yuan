use super::*;

/// 栈操作类指令：弹值、复制栈顶、交换与轮转。
impl 虚拟机 {
    /// 执行「栈」这一族的指令。
    ///
    /// 这一族包含：`弹出值`、`复制栈顶`、`交换`、`旋转三`
    pub(super) fn 执行_栈(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
        macro_rules! 帧 {
            () => {
                self.线程.帧列表.last_mut().unwrap()
            };
        }
        match 操作 {
            操作::弹出值 => {
                let v = 帧!().栈.pop();
                if self.线程.交互回显 && (self.线程.帧列表.len() <= 1 || self.线程.强制回显 > 0) {
                    self.线程.上次弹出 = v;
                }
            }
            操作::复制栈顶 => {
                let v = 帧!().栈.last().cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            操作::交换 => {
                let f = 帧!();
                let n = f.栈.len();
                if n >= 2 {
                    f.栈.swap(n - 1, n - 2);
                }
            }
            操作::旋转三 => {
                let f = 帧!();
                let n = f.栈.len();
                if n >= 3 {
                    let v = f.栈.remove(n - 3);
                    f.栈.push(v);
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
