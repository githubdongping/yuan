use super::*;

/// 构造类指令：列表、元组、集合、字典、格式化文本与切片。
impl 虚拟机 {
    /// 执行「构建」这一族的指令。
    ///
    /// 这一族包含：`构建列表`、`构建元组`、`构建集合`、`构建字典`、`格式化值`、`构建文本`、`构建切片`
    pub(super) fn 执行_构建(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
        macro_rules! 弹出多个 {
            ($n:expr) => {{
                let f = 帧!();
                let n = $n;
                let 位置值 = f.栈.len() - n;
                f.栈.drain(位置值..).collect::<Vec<_>>()
            }};
        }
        match 操作 {
            操作::构建列表(n) => {
                let 项目 = 弹出多个!(n);
                帧!().栈.push(值::新建列表(项目));
            }
            操作::构建元组(n) => {
                let 项目 = 弹出多个!(n);
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::构建集合(n) => {
                let 项目 = 弹出多个!(n);
                let mut 集合值: Vec<值> = Vec::new();
                for 迭代项 in 项目 {
                    // 集合字面量的成员必须可哈希（CPython 语义）。
                    self.检查可哈希(&迭代项)?;
                    if !self.集合包含项(&集合值, &迭代项)? {
                        集合值.push(迭代项);
                    }
                }
                帧!().栈.push(值::新建集合(集合值));
            }
            操作::构建字典(n) => {
                let 项目 = 弹出多个!(n * 2);
                let mut d = 字典::新建();
                let mut i = 0;
                while i + 1 < 项目.len() {
                    // 字典字面量的键必须可哈希（CPython 语义）。
                    self.检查可哈希(&项目[i])?;
                    d.插入(项目[i].clone(), 项目[i + 1].clone());
                    i += 2;
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::格式化值(代码值) => {
                let 说明 = 弹出!();
                let v = 弹出!();
                let 说明文本 = match &说明 {
                    值::文本(s) => s.to_string(),
                    其他 => self.转文本(其他)?,
                };
                let mut 值项 = v;
                if 代码值 != 0 {
                    let 文本错误 = match 代码值 {
                        2 | 3 => self.表示(&值项)?,
                        _ => self.转文本(&值项)?,
                    };
                    值项 = 值::文本(Rc::from(文本错误.as_str()));
                }
                let 已渲染 = crate::内建类型::应用格式说明(self, &值项, &说明文本)?;
                帧!().栈.push(值::文本(Rc::from(已渲染.as_str())));
            }
            操作::构建文本(n) => {
                let 项目 = 弹出多个!(n);
                let mut s = String::new();
                for 迭代项 in 项目 {
                    s.push_str(&self.转文本(&迭代项)?);
                }
                帧!().栈.push(值::文本(Rc::from(s.as_str())));
            }
            操作::构建切片 => {
                let step = 弹出!();
                let 上界 = 弹出!();
                let 下界 = 弹出!();
                帧!().栈.push(值::新建切片(
                    if matches!(下界, 值::空) {
                        None
                    } else {
                        Some(Box::new(下界))
                    },
                    if matches!(上界, 值::空) {
                        None
                    } else {
                        Some(Box::new(上界))
                    },
                    if matches!(step, 值::空) {
                        None
                    } else {
                        Some(Box::new(step))
                    },
                ));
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
