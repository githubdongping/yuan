use super::*;

impl 虚拟机 {
    // —— 迭代 ——

    /// 取迭代器。
    pub fn 取迭代器(&mut self, v: &值) -> Result<值, 运行时错误> {
        let 迭代项 = match v {
            值::迭代器(_) => v.clone(),
            值::生成器(g) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::生成器 {
                    值: 值::生成器(g.clone()),
                },
            }))),
            值::列表(l) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: l.borrow().clone(),
                    下标2: 0,
                    活: Some(l.clone()),
                },
            }))),
            值::元组(t) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: t.as_ref().clone(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::集合(s) => {
                let 项目 = s.borrow().转向量();
                let 期望 = s.borrow().长度();
                值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                    来源: 迭代来源::集合 {
                        项目,
                        下标2: 0,
                        来源: Some(s.clone()),
                        期望,
                    },
                })))
            }
            值::冻结集合(s) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: s.as_ref().clone(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::文本(s) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::文本 {
                    chars: s.chars().collect(),
                    下标2: 0,
                },
            }))),
            值::字节串(b) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: b.iter().map(|x| 值::整数(*x as i64)).collect(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::字节数组(b) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: b
                        .borrow()
                        .iter()
                        .map(|x| 值::整数(*x as i64))
                        .collect(),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::内存视图(m) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: if m.形状.len() > 1 {
                        (0..m.长度())
                            .map(|i| 值::内存视图(Rc::new(m.子视图(i))))
                            .collect()
                    } else {
                        (0..m.元素个数())
                            .filter_map(|i| m.解码元素(i))
                            .collect()
                    },
                    下标2: 0,
                    活: None,
                },
            }))),
            值::字典(d) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::字典 {
                    项目: d.borrow().键(),
                    下标2: 0,
                    来源: Some(d.clone()),
                    期望: d.borrow().长度(),
                },
            }))),
            值::字典视图(d, kind) => 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::序列 {
                    项目: crate::值模块::字典视图项目(d, *kind),
                    下标2: 0,
                    活: None,
                },
            }))),
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                // 优先用 `__迭代器__`。
                if let Some(f) = t.查特殊方法("__迭代器__", "__iter__") {
                    let r = self.调用值(&f, vec![v.clone()], vec![])?;
                    return Ok(包成迭代器(r));
                }
                // 其次用 `__下一个__`。
                if t.查特殊方法("__下一个__", "__next__").is_some() {
                    return Ok(值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                        来源: 迭代来源::自定义 { 对象: v.clone() },
                    }))));
                }
                // 否则按序列处理。
                if let Some(值::列表(l)) = 实例.borrow().载荷.borrow().as_ref() {
                    let 项目 = l.borrow().clone();
                    return Ok(值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                        来源: 迭代来源::序列 {
                            项目,
                            下标2: 0,
                            活: None,
                        },
                    }))));
                }
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不是可迭代对象", v.类型名()),
                ));
            }
            值::类型(_) => {
                // 类对象要遍历，看元类的 `__迭代__`（CPython 的 `iter(枚举类)`
                // 就是走 `type(类).__iter__`）。
                let 元 = self.类型(v);
                match 元.查特殊方法("__迭代__", "__iter__") {
                    Some(f) => {
                        let r = self.调用值(&f, vec![v.clone()], vec![])?;
                        return self.取迭代器(&r);
                    }
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "「类型」不是可迭代对象".to_string(),
                        ))
                    }
                }
            }
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不是可迭代对象", 其他.类型名()),
                ))
            }
        };
        Ok(迭代项)
    }

    /// 取下一个值。返回 `None` 表示迭代结束。
    pub fn 迭代下一项(&mut self, 迭代项: &值) -> Result<Option<值>, 运行时错误> {
        let 迭代器 = match 迭代项 {
            值::迭代器(i) => i.clone(),
            _ => return Ok(None),
        };
        // 生成器要先取出句柄、放掉对迭代器的借用，再恢复它的帧。
        let 生成值 = {
            let b = 迭代器.borrow();
            match &b.来源 {
                迭代来源::生成器 { 值 } => match 值 {
                    值::生成器(g) => Some(g.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        if let Some(g) = 生成值 {
            return self.恢复生成器(&g);
        }
        let mut 借用值 = 迭代器.borrow_mut();
        match &mut 借用值.来源 {
            迭代来源::序列 { 项目, 下标2, 活 } => {
                if let Some(表) = 活 {
                    let 持有 = 表.borrow();
                    if *下标2 < 持有.len() {
                        let v = 持有[*下标2].clone();
                        *下标2 += 1;
                        Ok(Some(v))
                    } else {
                        Ok(None)
                    }
                } else if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::范围 {
                当前值,
                结束,
                step,
            } => {
                let 完成值 = if *step > 0 { *当前值 >= *结束 } else { *当前值 <= *结束 };
                if 完成值 {
                    Ok(None)
                } else {
                    let v = 值::整数(*当前值);
                    *当前值 += *step;
                    Ok(Some(v))
                }
            }
            迭代来源::字典 {
                项目,
                下标2,
                来源,
                期望,
            } => {
                if let Some(d) = 来源 {
                    if d.borrow().长度() != *期望 {
                        return Err(运行时错误::新建(
                            "RuntimeError",
                            "字典在迭代期间改变了大小",
                        ));
                    }
                }
                if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::集合 {
                项目,
                下标2,
                来源,
                期望,
            } => {
                if let Some(s) = 来源 {
                    if s.borrow().长度() != *期望 {
                        return Err(运行时错误::新建(
                            "RuntimeError",
                            "集合在迭代期间改变了大小",
                        ));
                    }
                }
                if *下标2 < 项目.len() {
                    let v = 项目[*下标2].clone();
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::文本 { chars, 下标2 } => {
                if *下标2 < chars.len() {
                    let v = 值::文本(Rc::from(chars[*下标2].to_string().as_str()));
                    *下标2 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            }
            迭代来源::生成器 { .. } => {
                // 上面已经处理过（生成器要先放掉借用再恢复帧）。
                Ok(None)
            }
            迭代来源::自定义 { 对象 } => {
                let 对象 = 对象.clone();
                drop(借用值);
                let t = self.类型(&对象);
                if let Some(f) = t.查特殊方法("__下一个__", "__next__") {
                    match self.调用值(&f, vec![对象], vec![]) {
                        Ok(v) => Ok(Some(v)),
                        Err(e)
                            if matches!(
                                e.异常类型.as_ref(),
                                "StopIteration" | "停止迭代" | "结束迭代"
                            ) =>
                        {
                            Ok(None)
                        }
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// 把可迭代对象展开成 `Vec<值>`。
    /// 让生成器跑到下一次 `让出`。
    ///
    /// 返回 `Ok(Some(v))` 表示让出了 `v`，`Ok(None)` 表示已经结束。
    pub fn 恢复生成器(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
    ) -> Result<Option<值>, 运行时错误> {
        self.恢复生成器扩展(g, None, None)
    }

    /// 推进 `让出自` 的委托目标一次（父帧仍在执行栈上，用于 `操作::YieldFrom`）。
    ///
    /// `Ok(Some(v))` 表示委托目标让出了 `v`；`Ok(None)` 表示委托已经结束，
    /// 结束值（子生成器的返回值，或普通迭代器的 `空`）已经压进父帧栈。
    pub(super) fn 驱动委托(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
    ) -> Result<Option<值>, 运行时错误> {
        let d = g.borrow().委托.clone();
        match d {
            Some(委托::生成器(子项)) => match self.恢复生成器扩展(&子项, None, None)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let 根值2 = 子项.borrow().返回值.clone().unwrap_or(值::空);
                    g.borrow_mut().委托 = None;
                    if let Some(f) = self.线程.帧列表.last_mut() {
                        f.栈.push(根值2);
                    }
                    Ok(None)
                }
            },
            Some(委托::迭代器(迭代项)) => match self.迭代下一项(&迭代项)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().委托 = None;
                    if let Some(f) = self.线程.帧列表.last_mut() {
                        f.栈.push(值::空);
                    }
                    Ok(None)
                }
            },
            None => Ok(None),
        }
    }

    /// 父生成器挂在 `让出自` 上时，把恢复动作转发给委托目标。
    ///
    /// 返回 `Ok(Some(v))` 表示委托目标让出了 `v`（父生成器继续挂起），
    /// `Ok(None)` 表示委托结束（结束值已压进父帧，父生成器接着跑）。
    pub(super) fn 步进委托(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
        已发送: Option<值>,
        已抛出: Option<值>,
    ) -> Result<Option<值>, 运行时错误> {
        let d = g.borrow().委托.clone();
        match d {
            Some(委托::生成器(子项)) => match self.恢复生成器扩展(&子项, 已发送, 已抛出)? {
                Some(v) => Ok(Some(v)),
                None => {
                    let 根值2 = 子项.borrow().返回值.clone().unwrap_or(值::空);
                    g.borrow_mut().委托 = None;
                    if let Some(f) = g.borrow_mut().帧.as_mut() {
                        f.栈.push(根值2);
                    }
                    Ok(None)
                }
            },
            Some(委托::迭代器(迭代项)) => match self.迭代下一项(&迭代项)? {
                Some(v) => Ok(Some(v)),
                None => {
                    g.borrow_mut().委托 = None;
                    if let Some(f) = g.borrow_mut().帧.as_mut() {
                        f.栈.push(值::空);
                    }
                    Ok(None)
                }
            },
            None => Ok(None),
        }
    }

    /// 让生成器前进，支持 `发送`（`send`）与 `抛出`（`throw`）/`关闭`（`close`）。
    ///
    /// - `sent`：从 `让出` 处恢复时要交给 `让出` 表达式的值；
    /// - `thrown`：在挂起点注入的异常（生成器内部的 `尝试` 能接住）。
    pub fn 恢复生成器扩展(
        &mut self,
        g: &Rc<RefCell<生成器对象>>,
        已发送: Option<值>,
        已抛出: Option<值>,
    ) -> Result<Option<值>, 运行时错误> {
        let mut 已抛出 = 已抛出;
        let mut 已压入 = false;
        // 挂在 `让出自` 上：先把动作转发给委托目标。
        if g.borrow().委托.is_some() {
            match self.步进委托(g, 已发送.clone(), 已抛出.take()) {
                Ok(Some(v)) => {
                    self.线程.上次让出 = Some(v.clone());
                    return Ok(Some(v));
                }
                Ok(None) => {
                    // 委托结束：结束值已经压进父帧栈，不能再压发送值。
                    g.borrow_mut().委托 = None;
                    已压入 = true;
                }
                Err(e) => {
                    // 委托目标抛出的异常，按「在 `让出自` 处抛出」注入父生成器。
                    g.borrow_mut().委托 = None;
                    let 异常 = match e.载荷.clone() {
                        Some(p) => p,
                        None => self.解释器.异常项.创建实例(&e.异常类型, &e.消息)?,
                    };
                    已抛出 = Some(异常);
                }
            }
        }
        let 帧 = {
            let mut b = g.borrow_mut();
            if b.已完成 {
                return Ok(None);
            }
            if b.帧.is_none() {
                return Ok(None);
            }
            b.开始时刻 = true;
            b.帧.take()
        };
        let mut 帧 = match 帧 {
            Some(f) => f,
            None => return Ok(None),
        };
        // 从 `让出` 处恢复：把发送的值压回栈上，作为 `让出` 表达式的值。
        // 注入异常时没有值可压——`让出` 处直接抛异常。
        if 帧.程序计数器 > 0 && 已抛出.is_none() && !已压入 {
            帧.栈.push(已发送.unwrap_or(值::空));
        }
        let 基准 = self.线程.帧列表.len();
        self.线程.帧列表.push(帧);
        self.线程.生成器栈.push(g.clone());
        self.线程.上次让出 = None;
        self.线程.生成器已完成 = false;
        let 结果值2 = (|| -> Result<(), 运行时错误> {
            if let Some(异常) = 已抛出 {
                // 注入异常：生成器内部有处理器就跳进去，否则异常从这里出去。
                let 错误值 = self.异常值转错误(&异常)?;
                match self.处理异常(错误值.clone())? {
                    Some(()) => {}
                    None => return Err(错误值),
                }
            }
            self.运行(基准)?;
            Ok(())
        })();
        self.线程.生成器栈.pop();
        if let Err(e) = 结果值2 {
            // 异常穿出生成器：它从此结束，帧不再保留。
            self.线程.帧列表.truncate(基准);
            let mut b = g.borrow_mut();
            b.已完成 = true;
            b.帧 = None;
            return Err(e);
        }
        if self.线程.生成器已完成 && self.线程.上次让出.is_none() {
            g.borrow_mut().已完成 = true;
        }
        Ok(self.线程.上次让出.take())
    }

    /// 跑一个任务，直到它结束或挂起在某个未来上。
    ///
    /// 任务的帧栈是它**私有**的：进入时搬到 `self.frames`，退出时搬回去。
    /// 这样「任务挂起」就等于「帧还留在任务里」，恢复时原样接着跑。
    pub fn 恢复任务(
        &mut self,
        任务值: &Rc<RefCell<crate::事件循环::任务>>,
    ) -> Result<(), 运行时错误> {
        let (outer, waiting) = {
            let mut t = 任务值.borrow_mut();
            let 帧集 = std::mem::take(&mut t.帧列表);
            (std::mem::replace(&mut self.线程.帧列表, 帧集), t.等待中.take())
        };
        // 上次挂起是因为 `等待` 一个未来：这次恢复要把它的结果压回栈上
        // （`等待` 挂起时已经把未来从栈上弹掉了）。
        if let Some(f) = waiting {
            if let Some(r) = f.borrow().结果() {
                if let Some(栈顶) = self.线程.帧列表.last_mut() {
                    栈顶.栈.push(r);
                }
            }
        }
        self.线程.任务模式 = true;
        self.线程.待定未来 = None;
        let r = self.运行(0);
        self.线程.任务模式 = false;
        let 内部 = std::mem::replace(&mut self.线程.帧列表, outer);
        let 已挂起 = self.线程.待定未来.take();
        match r {
            Ok(v) => {
                let mut t = 任务值.borrow_mut();
                t.帧列表 = 内部;
                if t.帧列表.is_empty() && 已挂起.is_none() {
                    t.已完成 = true;
                    t.结果值 = Some(v);
                } else {
                    t.等待中 = 已挂起;
                }
                Ok(())
            }
            Err(e) => {
                let mut t = 任务值.borrow_mut();
                t.帧列表.clear();
                t.已完成 = true;
                Err(e)
            }
        }
    }

    /// 把协程对象压成子帧（与 `等待` 同一条路径）。成功压入返回 true；
    /// 不是「活协程」返回 false，由调用方走普通值/驱动路径。
    pub(super) fn 压协程子帧(&mut self, 可等待值: 值) -> Result<bool, 运行时错误> {
        let g = match &可等待值 {
            值::生成器(g) => {
                let b = g.borrow();
                if b.已完成 || !b.是协程 {
                    return Ok(false);
                }
                g.clone()
            }
            _ => return Ok(false),
        };
        let 帧值 = g.borrow_mut().帧.take();
        match 帧值 {
            Some(mut f) => {
                f.生成器 = false;
                f.等待目标 = Some(g);
                self.线程.帧列表.push(f);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// 驱动一个等待对象（`等待` 的值）：协程跑到结束返回结果，其他值原样返回。
    pub fn 等待值(&mut self, v: 值) -> Result<值, 运行时错误> {
        match v {
            值::生成器(g) => self.驱动协程(&g),
            其他 => Ok(其他),
        }
    }

    /// 把协程跑到结束，返回它的返回值。
    ///
    /// 这是本实现的「事件循环」：没有真正的 I/O 调度，`等待` 就是把子协程
    /// 一路推到结束（子协程里再 `等待` 会递归驱动），语义与 CPython 一致，
    /// 只是没有并发。
    pub fn 驱动协程(&mut self, g: &Rc<RefCell<生成器对象>>) -> Result<值, 运行时错误> {
        loop {
            if g.borrow().已完成 {
                break;
            }
            let step = self.恢复生成器(g)?;
            if step.is_none() && g.borrow().已完成 {
                break;
            }
        }
        let 返回值2 = g.borrow().返回值.clone();
        Ok(返回值2.unwrap_or(值::空))
    }

    /// 把生成器函数变成一个生成器对象（此时**还不会执行函数体**）。
    pub fn 创建生成器(
        &mut self,
        f: &Rc<函数对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        let 代码值 = f.代码.clone();
        let mut 帧 = self.取帧(代码值.clone(), f.全局变量表.clone(), f.闭包.clone());
        self.绑定实参(&代码值, &f.默认值, &f.关键字默认值, 实参, 关键字实参, &mut 帧)?;
        帧.生成器 = true;
        let g = Rc::new(RefCell::new(生成器对象 {
            帧: Some(帧),
            已完成: false,
            名称: f.限定名.clone(),
            返回值: None,
            是协程: 代码值.标志 & crate::字节码::flags::协程标志 != 0,
            开始时刻: false,
            委托: None,
        }));
        crate::回收器::登记生成器(&g);
        Ok(值::生成器(g))
    }

    pub fn 迭代为列表(&mut self, v: &值) -> Result<Vec<值>, 运行时错误> {
        match v {
            值::列表(l) => Ok(l.borrow().clone()),
            值::元组(t) => Ok(t.as_ref().clone()),
            值::集合(s) => Ok(s.borrow().转向量()),
            值::冻结集合(s) => Ok(s.as_ref().clone()),
            值::字典(d) => Ok(d.borrow().键()),
            值::文本(s) => Ok(s.chars().map(|c| 值::文本(Rc::from(c.to_string().as_str()))).collect()),
            其他 => {
                let 迭代项 = self.取迭代器(其他)?;
                let mut 输出 = Vec::new();
                loop {
                    match self.迭代下一项(&迭代项)? {
                        Some(x) => 输出.push(x),
                        None => break,
                    }
                    if 输出.len() > 100_000_000 {
                        return Err(self.构造运行时错误("MemoryError", "展开的对象过大"));
                    }
                }
                Ok(输出)
            }
        }
    }

}

/// 把 `__迭代器__` 的返回值规整成真正的迭代器。
///
/// 常见写法是 `定义 __迭代器__(自己): 返回 自己`——这时拿到的是实例本身，
/// 而 `迭代下一项` 只认 `值::迭代器`，直接返回实例会让 `循环` 一次都不执行。
/// 所以这里对「带 `__下一个__` 的实例」再包一层自定义迭代器。
fn 包成迭代器(r: 值) -> 值 {
    if let 值::实例(实例) = &r {
        let t = 实例.borrow().所属类.clone();
        if t.查特殊方法("__下一个__", "__next__").is_some() {
            return 值::迭代器(Rc::new(RefCell::new(迭代器对象 {
                来源: 迭代来源::自定义 { 对象: r.clone() },
            })));
        }
    }
    r
}
