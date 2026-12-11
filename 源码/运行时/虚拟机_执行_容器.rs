use super::*;

/// 容器类指令：元组/列表/集合/字典互转、下标读写与可变容器操作。
impl 虚拟机 {
    /// 执行「容器」这一族的指令。
    ///
    /// 这一族包含：`迭代器转元组`、`元组转列表`、`列表转元组`、`元组转集合`、`转字典`、`字典合并`、`连接元组`、`解包`、`取项`、`取长度`、`设项`、`删除项`、`列表添加`、`列表扩展`、`集合添加`、`字典设项`、`字典更新`、`列表推导压入`
    pub(super) fn 执行_容器(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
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
            操作::迭代器转元组 => {
                let v = 弹出!();
                let 项目 = self.迭代为列表(&v)?;
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::元组转列表 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                帧!().栈.push(值::新建列表(项目));
            }
            操作::列表转元组 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::列表(l) => l.borrow().clone(),
                    其他 => vec![其他],
                };
                帧!().栈.push(值::元组(Rc::new(项目)));
            }
            操作::元组转集合 => {
                let v = 弹出!();
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                let mut 集合值 = Vec::new();
                for 迭代项 in 项目 {
                    if !self.集合包含项(&集合值, &迭代项)? {
                        集合值.push(迭代项);
                    }
                }
                帧!().栈.push(值::新建集合(集合值));
            }
            操作::转字典 => {
                let v = 弹出!();
                let mut d = 字典::新建();
                if let 值::字典(来源值) = &v {
                    for (k, 值项) in 来源值.borrow().项() {
                        d.插入(k, 值项);
                    }
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::字典合并 => {
                let b = 弹出!();
                let a = 弹出!();
                let mut d = 字典::新建();
                if let 值::字典(x) = &a {
                    for (k, v) in x.borrow().项() {
                        d.插入(k, v);
                    }
                }
                if let 值::字典(x) = &b {
                    for (k, v) in x.borrow().项() {
                        d.插入(k, v);
                    }
                }
                帧!().栈.push(值::新建字典(d));
            }
            操作::连接元组 { 个数 } => {
                let 项目 = 弹出多个!(个数);
                let mut 输出 = Vec::new();
                for 迭代项 in 项目 {
                    match 迭代项 {
                        值::元组(t) => 输出.extend(t.iter().cloned()),
                        其他 => 输出.push(其他),
                    }
                }
                帧!().栈.push(值::元组(Rc::new(输出)));
            }
            操作::解包 { 个数, 星号位置 } => {
                let v = 弹出!();
                let 来源值 = self.迭代为列表(&v)?;
                let mut 值集: Vec<值> = Vec::new();
                match 星号位置 {
                    None => {
                        for x in 来源值.into_iter().take(个数) {
                            值集.push(x);
                        }
                    }
                    Some(s) => {
                        // `a, *b, c = …`：星号吃掉中间的一段。
                        let n = 个数;
                        let 尾部长度 = n.saturating_sub(s + 1);
                        if 来源值.len() + 1 < n {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!("解包时值太少：需要 {} 个，得到 {} 个", n, 来源值.len()),
                            ));
                        }
                        let 分割值 = 来源值.len() - 尾部长度;
                        let 头结束 = s.min(分割值);
                        for x in 来源值[..头结束].iter() {
                            值集.push(x.clone());
                        }
                        let 中间值: Vec<值> = 来源值[头结束..分割值].to_vec();
                        值集.push(值::新建列表(中间值));
                        for x in 来源值[分割值..].iter() {
                            值集.push(x.clone());
                        }
                    }
                }
                // **逆序**压栈：首个元素在栈顶。
                for 迭代项 in 值集.into_iter().rev() {
                    帧!().栈.push(迭代项);
                }
            }
            操作::取项 => {
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                let v = self.取项(&对象, &下标)?;
                帧!().栈.push(v);
            }
            操作::取长度 => {
                let 对象 = 弹出!();
                // 模式匹配用：只有真序列才给长度，其它一律 -1（不命中）。
                // 注意不能拿「可迭代」当标准：字典能迭代出键，但 CPython 的
                // 序列模式不认字典，否则 `为 [甲, 乙]:` 会去取 字典[0] 报键错误。
                let n: i64 = match &对象 {
                    值::列表(l) => l.borrow().len() as i64,
                    值::元组(t) => t.len() as i64,
                    值::文本(s) => s.chars().count() as i64,
                    值::字节串(b) => b.len() as i64,
                    值::字节数组(b) => b.borrow().len() as i64,
                    _ => -1,
                };
                帧!().栈.push(值::整数(n));
            }
            操作::设项 => {
                let 值 = 弹出!();
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                self.设项(&对象, &下标, 值)?;
            }
            操作::删除项 => {
                let 下标 = 弹出!();
                let 对象 = 弹出!();
                self.删项(&对象, &下标)?;
            }
            操作::列表添加(槽位值) => {
                let v = 弹出!();
                let f = 帧!();
                if let Some(值::列表(l)) = f.局部.get(槽位值) {
                    l.borrow_mut().push(v);
                }
            }
            操作::列表扩展(槽位值) => {
                let v = 弹出!();
                let 项目 = self.迭代为列表(&v)?;
                let f = 帧!();
                if let Some(值::列表(l)) = f.局部.get(槽位值) {
                    l.borrow_mut().extend(项目);
                }
            }
            操作::集合添加(槽位值) => {
                let v = 弹出!();
                let f = 帧!();
                if let Some(值::集合(s)) = f.局部.get(槽位值) {
                    s.borrow_mut().插入(v);
                }
            }
            操作::字典设项(槽位值) => {
                let 值 = 弹出!();
                let 键值 = 弹出!();
                // 字典字面量的键必须可哈希（CPython 语义）。
                self.检查可哈希(&键值)?;
                let f = 帧!();
                if let Some(值::字典(d)) = f.局部.get(槽位值) {
                    d.borrow_mut().插入(键值, 值);
                }
            }
            操作::字典更新(槽位值) => {
                let v = 弹出!();
                // 字典解包要按键值对合并；`iterate_to_vec` 对字典只给键。
                let 对组: Vec<(值, 值)> = match &v {
                    值::字典(来源值) => 来源值.borrow().项(),
                    其他 => {
                        let 项目 = self.迭代为列表(其他)?;
                        项目
                            .into_iter()
                            .filter_map(|迭代项| match 迭代项 {
                                值::元组(t) if t.len() == 2 => {
                                    Some((t[0].clone(), t[1].clone()))
                                }
                                _ => None,
                            })
                            .collect()
                    }
                };
                // 解包进来的键同样必须可哈希（CPython 语义）。
                for (k, _) in &对组 {
                    self.检查可哈希(k)?;
                }
                let f = 帧!();
                if let Some(值::字典(d)) = f.局部.get(槽位值) {
                    for (k, 值项) in 对组 {
                        d.borrow_mut().插入(k, 值项);
                    }
                }
            }
            操作::列表推导压入 => {
                // 保留操作码，语义与 `列表添加` 相同。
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
