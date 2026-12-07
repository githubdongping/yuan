use super::*;

impl 虚拟机 {
    // —— 执行 ——

    /// 执行一段代码（模块）。
    /// 交互模式执行：返回模块层最后一个表达式语句的值。
    pub fn 运行交互代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        self.上次弹出 = None;
        self.交互回显 = true;
        self.强制回显 += 1;
        let 结果值2 = self.运行代码(代码值);
        self.强制回显 -= 1;
        self.交互回显 = false;
        match 结果值2 {
            Ok(值::空) => Ok(self.上次弹出.take().unwrap_or(值::空)),
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn 运行代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        let 帧 = self.取帧(代码值, self.全局变量表.clone(), Vec::new());
        let 基准 = self.帧列表.len();
        self.帧列表.push(帧);
        let r = self.运行(基准);
        self.帧列表.truncate(基准);
        r
    }

    /// 主循环：一直执行，直到帧栈深度回到 `base`。
    pub(super) fn 运行(&mut self, 基准: usize) -> Result<值, 运行时错误> {
        let mut 结果值2 = 值::空;
        let mut 检查计数: usize = 0;
        loop {
            if self.帧列表.len() <= 基准 {
                return Ok(结果值2);
            }
            // 安全点：这里处在指令边界上，做循环垃圾回收是安全的。
            // 降频：每 64 条指令检查一次（`到期` 走 thread_local，过于频繁会吃掉热路径）。
            检查计数 = 检查计数.wrapping_add(1);
            if 检查计数 & 0x3F == 0 && crate::回收器::到期() {
                self.回收垃圾();
            }
            let 指令2 = {
                let f = self.帧列表.last().unwrap();
                if f.程序计数器 >= f.代码.指令表.len() {
                    return Err(self.构造运行时错误("SystemError", "代码对象意外结束"));
                }
                f.代码.指令表[f.程序计数器].clone()
            };
            {
                let f = self.帧列表.last_mut().unwrap();
                f.程序计数器 += 1;
            }
            // 调试钩子：只在显式开启调试时生效，且只在「换行」时判断。
            if self.调试.is_some() {
                self.调试检查(&指令2)?;
            }
            // 快路径：最常见的几条指令直接在这里处理，省掉一次函数调用与完整分发。
            let 快速值完成值 = {
                let f = self.帧列表.last_mut().unwrap();
                match &指令2.操作码 {
                    crate::字节码::操作::装载局部(i) => {
                        let v = f.局部.get(*i).cloned().unwrap_or(值::空);
                        if matches!(v, 值::未绑定) {
                            // 交给慢路径抛 UnboundLocalError（带回溯）。
                            false
                        } else {
                            f.栈.push(v);
                            true
                        }
                    }
                    crate::字节码::操作::存储局部(i) => {
                        let v = f.栈.pop().unwrap_or(值::空);
                        if *i < f.局部.len() {
                            f.局部[*i] = v;
                        }
                        true
                    }
                    crate::字节码::操作::装载常量(i) => {
                        let v = f.代码.常量表.get(*i).cloned().unwrap_or(值::空);
                        f.栈.push(v);
                        true
                    }
                    crate::字节码::操作::跳转(t) => {
                        f.程序计数器 = *t;
                        true
                    }
                    crate::字节码::操作::弹出并假跳转(t) => {
                        let v = f.栈.pop().unwrap_or(值::空);
                        match v {
                            值::布尔(false) => {
                                f.程序计数器 = *t;
                                true
                            }
                            值::布尔(true) => true,
                            其他 => {
                                f.栈.push(其他);
                                false
                            }
                        }
                    }
                    crate::字节码::操作::二元运算(操作) => {
                        let b = f.栈.pop().unwrap_or(值::空);
                        let a = f.栈.pop().unwrap_or(值::空);
                        let mut 已处理 = false;
                        if let (值::整数(x), 值::整数(y)) = (&a, &b) {
                            let r = match 操作 {
                                crate::语法树::二元运算::加 => x.checked_add(*y),
                                crate::语法树::二元运算::减 => x.checked_sub(*y),
                                crate::语法树::二元运算::乘 => x.checked_mul(*y),
                                _ => None,
                            };
                            if let Some(z) = r {
                                f.栈.push(值::整数(z));
                                已处理 = true;
                            }
                        }
                        if !已处理 {
                            f.栈.push(a);
                            f.栈.push(b);
                        }
                        已处理
                    }
                    crate::字节码::操作::循环迭代(目标2) => {
                        let mut 完成 = false;
                        let 候选迭代器 = match f.栈.last() {
                            Some(值::迭代器(迭代器2)) => Some(迭代器2.clone()),
                            _ => None,
                        };
                        if let Some(迭代器2) = 候选迭代器 {
                            if let Ok(mut 借用值) = 迭代器2.try_borrow_mut() {
                                if let crate::值模块::迭代来源::序列 {
                                    项目,
                                    下标2,
                                    活: None,
                                } = &mut 借用值.来源
                                {
                                    if *下标2 < 项目.len() {
                                        let v = 项目[*下标2].clone();
                                        *下标2 += 1;
                                        f.栈.push(v);
                                    } else {
                                        f.栈.pop();
                                        f.程序计数器 = *目标2;
                                    }
                                    完成 = true;
                                }
                            }
                        }
                        完成
                    }
                    _ => false,
                }
            };
            if 快速值完成值 {
                continue;
            }
            match self.执行(指令2) {
                Ok(流程::继续) => {}
                Ok(流程::等待) => {
                    // 任务挂起在某个未来上：帧原样留在任务里，直接退出。
                    return Ok(结果值2);
                }
                Ok(流程::Suspend) => {
                    // 生成器让出或结束：帧已经被取走，若已到 base 层就收尾。
                    if self.帧列表.len() <= 基准 {
                        return Ok(结果值2);
                    }
                }
                Ok(流程::返回(v)) => {
                    let f = self.帧列表.pop().unwrap();
                    if self.保留已完成 {
                        self.已完成 = Some(f);
                    } else { self.归还帧(f); }
                    if self.帧列表.len() <= 基准 {
                        结果值2 = v;
                    } else {
                        let 帧2 = self.帧列表.last_mut().unwrap();
                        帧2.栈.push(v);
                        // `异步 使用` 进入：进入结果之后紧跟退出对象。
                        if let Some(退出值) = self.待压退出.take() {
                            帧2.栈.push(退出值);
                        }
                        if self.待弃结果 {
                            帧2.栈.pop();
                            self.待弃结果 = false;
                        }
                    }
                }
                Err(错误值) => {
                    // 尝试在当前帧处理异常。
                    match self.处理异常(错误值.clone())? {
                        Some(()) => continue,
                        None => {
                            // 异步循环的子协程抛 StopAsyncIteration：跳出循环。
                            if 错误值.异常类型.as_ref() == "StopAsyncIteration" {
                                if let Some((_, 目标2)) = self.异步循环栈.pop() {
                                    if let Some(f) = self.帧列表.last_mut() {
                                        f.栈.pop();
                                        f.程序计数器 = 目标2;
                                    }
                                    continue;
                                }
                            }
                            self.帧列表.truncate(基准);
                            return Err(self
                                .上次错误
                                .clone()
                                .unwrap_or_else(|| 运行时错误::新建("RuntimeError", "未知错误")));
                        }
                    }
                }
            }
        }
    }

    pub(super) fn 执行(&mut self, 指令2: crate::字节码::指令) -> Result<流程, 运行时错误> {        let 操作 = 指令2.操作码;
        let 行号 = 指令2.行;
        let _ = 行号;
        macro_rules! 帧 {
            () => {
                self.帧列表.last_mut().unwrap()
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
            操作::装载常量(i) => {
                let v = 帧!().代码.常量表.get(i).cloned().unwrap_or(值::空);
                帧!().栈.push(v);
            }
            // 模块作用域的名字就是模块的全局命名空间；类体帧有 `类命名空间`，
            // 先查类命名空间，再落到全局命名空间与内建命名空间。
            操作::装载名称(i) => {
                let (名称, 类命名空间, 已记录) = {
                    let f = 帧!();
                    let 已记录 = f
                        .类项
                        .iter()
                        .rev()
                        .find(|(n, _)| n == &f.代码.名称表[i])
                        .map(|(_, v)| v.clone());
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), 已记录)
                };
                let mut 值 = 已记录;
                if 值.is_none() {
                    if let Some(命名空间) = &类命名空间 {
                        值 = self.命名空间查找(命名空间, &名称)?;
                    }
                }
                match 值 {
                    Some(v) => 帧!().栈.push(v),
                    None => {
                        let g = 帧!().全局变量表.clone();
                        let v = self.在其中查找(&g, &名称)?;
                        帧!().栈.push(v);
                    }
                }
            }
            操作::存储名称(i) => {
                let (名称, 类命名空间, 全局表) = {
                    let f = 帧!();
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), f.全局变量表.clone())
                };
                let v = 弹出!();
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间设置(&命名空间, &名称, &v)?;
                        let f = 帧!();
                        记录类入口(&mut f.类项, &名称, v);
                    }
                    None => {
                        全局表.borrow_mut().insert(名称, v);
                    }
                }
            }
            操作::删除名称(i) => {
                let (名称, 类命名空间, 全局表) = {
                    let f = 帧!();
                    (f.代码.名称表[i].clone(), f.类命名空间.clone(), f.全局变量表.clone())
                };
                match 类命名空间 {
                    Some(命名空间) => {
                        self.命名空间删除(&命名空间, &名称)?;
                        let f = 帧!();
                        f.类项.retain(|(n, _)| n != &名称);
                    }
                    None => {
                        全局表.borrow_mut().remove(&名称);
                    }
                }
            }
            操作::装载全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let g = 帧!().全局变量表.clone();
                let v = self.在其中查找(&g, &名称)?;
                帧!().栈.push(v);
            }
            操作::存储全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let v = 弹出!();
                let g = 帧!().全局变量表.clone();
                g.borrow_mut().insert(名称, v);
            }
            操作::删除全局(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let g = 帧!().全局变量表.clone();
                g.borrow_mut().remove(&名称);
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
            }
            操作::弹出值 => {
                let v = 帧!().栈.pop();
                if self.交互回显 && (self.帧列表.len() <= 1 || self.强制回显 > 0) {
                    self.上次弹出 = v;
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
            }
            操作::装载属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 对象 = 弹出!();
                let v = self.取属性(&对象, &名称)?;
                帧!().栈.push(v);
            }
            操作::存储属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 值 = 弹出!();
                let 对象 = 弹出!();
                self.设属性(&对象, &名称, 值)?;
            }
            操作::删除属性(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                let 对象 = 弹出!();
                self.删属性(&对象, &名称)?;
            }
            操作::调用(n) => {
                let 实参 = 弹出多个!(n);
                let 被调者 = 弹出!();
                let v = self.调用值(&被调者, 实参, vec![])?;
                帧!().栈.push(v);
            }
            操作::关键字调用 { 参数个数, 关键字个数, 关键字名 } => {
                let 关键字名集值项 = 帧!().代码.常量表.get(关键字名).cloned();
                let 名称集: Vec<String> = match 关键字名集值项 {
                    Some(值::元组(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let 值集 = 弹出多个!(关键字个数);
                let 实参 = 弹出多个!(参数个数);
                let 被调者 = 弹出!();
                let 关键字实参: Vec<(String, 值)> = 名称集
                    .into_iter()
                    .zip(值集)
                    .collect();
                let v = self.调用值(&被调者, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
            操作::解包调用 => {
                let 关键字 = 弹出!();
                let 元组2 = 弹出!();
                let 被调者 = 弹出!();
                let 实参: Vec<值> = match 元组2 {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => vec![其他],
                };
                let 关键字实参: Vec<(String, 值)> = match &关键字 {
                    值::字典(d) => d
                        .borrow()
                        .项()
                        .into_iter()
                        .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v)))
                        .collect(),
                    _ => Vec::new(),
                };
                let v = self.调用值(&被调者, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
            操作::调用方法(name_i, n) => {
                let 名称 = 帧!().代码.名称表[name_i].clone();
                let 实参 = 弹出多个!(n);
                let 对象 = 弹出!();
                let m = self.取属性(&对象, &名称)?;
                let v = self.调用值(&m, 实参, vec![])?;
                帧!().栈.push(v);
            }
            操作::调用方法带关键字(name_i, n, kwnames_i) => {
                let 名称 = 帧!().代码.名称表[name_i].clone();
                let 关键字名集值项 = 帧!().代码.常量表.get(kwnames_i).cloned();
                let 名称集: Vec<String> = match 关键字名集值项 {
                    Some(值::元组(t)) => t.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
                    _ => Vec::new(),
                };
                let 关键字数 = 名称集.len();
                let 值集 = 弹出多个!(关键字数);
                let 实参 = 弹出多个!(n);
                let 对象 = 弹出!();
                let m = self.取属性(&对象, &名称)?;
                let 关键字实参: Vec<(String, 值)> = 名称集.into_iter().zip(值集).collect();
                let v = self.调用值(&m, 实参, 关键字实参)?;
                帧!().栈.push(v);
            }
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
            }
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
                帧!().栈.push(值::切片 {
                    下界: if matches!(下界, 值::空) {
                        None
                    } else {
                        Some(Box::new(下界))
                    },
                    上界: if matches!(上界, 值::空) {
                        None
                    } else {
                        Some(Box::new(上界))
                    },
                    step: if matches!(step, 值::空) {
                        None
                    } else {
                        Some(Box::new(step))
                    },
                });
            }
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
                            self.异步循环栈.push((g.clone(), 目标2));
                            self.帧列表.push(f);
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
                let 已等待 = self.帧列表.last().and_then(|f| f.等待目标.clone());
                if let Some(g) = 已等待 {
                    let mut b = g.borrow_mut();
                    b.已完成 = true;
                    b.返回值 = Some(v.clone());
                    b.帧 = None;
                    drop(b);
                    if let Some((顶部, _)) = self.异步循环栈.last() {
                        if Rc::ptr_eq(顶部, &g) {
                            self.异步循环栈.pop();
                        }
                    }
                }
                // 生成器帧的「返回」表示迭代结束，不返回值。
                let 是否生成值 = self
                    .帧列表
                    .last()
                    .map(|f| f.生成器)
                    .unwrap_or(false);
                if 是否生成值 {
                    let f = self.帧列表.pop().unwrap();
                    if let Some(g) = self.生成器栈.last() {
                        let mut b = g.borrow_mut();
                        b.帧 = None;
                        b.已完成 = true;
                        b.返回值 = Some(v.clone());
                    }
                    self.生成器已完成 = true;
                    if self.保留已完成 {
                        self.已完成 = Some(f);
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
                                if !self.任务模式 {
                                    return Err(self.构造运行时错误(
                                        "RuntimeError",
                                        "等待 一个还没完成的未来只能在任务里做（先用 运行(协程) 或 创建任务 调度它）",
                                    ));
                                }
                                self.待定未来 = Some(f);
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
                                    self.帧列表.push(f);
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
                self.上次让出 = Some(v);
                self.生成器已完成 = false;
                // 把当前帧整个存进生成器对象，退出执行循环实现「挂起」。
                if let Some(f) = self.帧列表.pop() {
                    match self.生成器栈.last() {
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
                let 父 = match self.生成器栈.last() {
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
                        self.上次让出 = Some(y);
                        self.生成器已完成 = false;
                        if let Some(f) = self.帧列表.pop() {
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
            }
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
                let 当前 = self.帧列表.last().and_then(|f| f.已处理异常.last()).cloned();
                return match 当前 {
                    Some(v) => Err(self.异常值转错误(&v)?),
                    None => Err(self.构造运行时错误("RuntimeError", "没有正在处理的异常")),
                };
            }
            操作::设置待处理异常 => {
                帧!().栈.pop();
            }
            操作::导入(i) => {
                let 名称 = 帧!().代码.名称表[i].clone();
                // 导入 包.子 要先把整条链都导进来，但**绑定的名字是顶层包**
                // （与 Python 一致：import a.b 之后只有  可见）。
                let 完整值 = self.导入模块(&名称)?;
                let 栈顶 = 名称.split('.').next().unwrap_or(名称.as_str()).to_string();
                let m = if 栈顶 == 名称 { 完整值 } else { self.导入模块(&栈顶)? };
                帧!().栈.push(m);
            }
            操作::从导入 {
                模块,
                名称,
                层级值,
            } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 属性 = match 帧!().代码.常量表.get(名称) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 完整值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let v = self.导入成员(&完整值, &属性)?;
                帧!().栈.push(v);
            }
            操作::导入星号 { 模块, 层级值 } => {
                let 方法名值 = match 帧!().代码.常量表.get(模块) {
                    Some(值::文本(s)) => s.to_string(),
                    _ => String::new(),
                };
                let 方法名值 = self.解析导入名(方法名值.as_str(), 层级值)?;
                let 模块 = self.导入模块(&方法名值)?;
                if let 值::模块(mm) = &模块 {
                    let 项目: Vec<(String, 值)> = mm
                        .borrow()
                        .字典字段
                        .borrow()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (k, v) in 项目 {
                        if !k.starts_with('_') {
                            self.全局变量表.borrow_mut().insert(k, v);
                        }
                    }
                }
            }
            操作::断言(消息) => {
                let v = 弹出!();
                if !self.为真(&v)? {
                    let 文本错误 = match 消息 {
                        Some(i) => match 帧!().代码.常量表.get(i) {
                            Some(值::文本(s)) => s.to_string(),
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    let e = if 文本错误.is_empty() {
                        self.构造运行时错误("AssertionError", "断言失败")
                    } else {
                        self.构造运行时错误("AssertionError", 文本错误)
                    };
                    return Err(e);
                }
            }
            操作::断言失败 => {
                let v = 弹出!();
                let 文本错误 = self.转文本(&v)?;
                return Err(self.构造运行时错误("AssertionError", 文本错误));
            }
            操作::检查异常 { 目标, 绑定, 失败目标 } => {
                let 类型 = 弹出!();
                let 异常 = 帧!().栈.last().cloned().unwrap_or(值::空);
                if self.异常匹配(&异常, &类型)? {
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
            }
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
                    self.待压退出 = Some(exit);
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
                    self.待弃结果 = true;
                } else {
                    self.等待值(r)?;
                }
            }
            操作::结束使用 { 退出槽 } => {
                let exit = 帧!().局部.get(退出槽).cloned().unwrap_or(值::空);
                self.调用值(&exit, vec![值::空, 值::空, 值::空], vec![])?;
            }
            操作::创建函数 {
                代码,
                默认值个数,
                仅关键字默认值个数,
                闭包,
                ..
            } => {
                let 关键字默认集值项 = 弹出多个!(仅关键字默认值个数);
                let 默认值集值项 = 弹出多个!(默认值个数);
                let 代码对象2 = {
                    let f = 帧!();
                    f.代码.代码表.get(代码).cloned()
                };
                let 代码对象2 = match 代码对象2 {
                    Some(c) => c,
                    None => {
                        return Err(self.构造运行时错误("SystemError", "找不到嵌套代码对象"));
                    }
                };
                let 单元: Vec<Rc<RefCell<值>>> = {
                    let f = 帧!();
                    闭包
                        .iter()
                        .filter_map(|i| f.单元.get(*i).cloned())
                        .collect()
                };
                // 仅关键字参数的默认值：按 `code.kwdefault_names` 的顺序配对。
                let mut 关键字默认集: Vec<(String, 值)> = Vec::new();
                for (i, 名称) in 代码对象2.关键字默认名表.iter().enumerate() {
                    if let Some(v) = 关键字默认集值项.get(i) {
                        关键字默认集.push((名称.clone(), v.clone()));
                    }
                }
                let 文档值 = 代码对象2.文档.clone();
                let f = 函数对象 {
                    名称: 代码对象2.名称.clone(),
                    限定名: 代码对象2.限定名.clone(),
                    代码: 代码对象2,
                    全局变量表: 帧!().全局变量表.clone(),
                    闭包: 单元,
                    默认值: 默认值集值项,
                    关键字默认值: 关键字默认集,
                    文档: 文档值,
                };
                帧!().栈.push(值::函数(Rc::new(f)));
            }
            操作::创建类 { 代码, 基类个数, 名称, 关键字名 } => {
                let 关键字值集 = 弹出多个!(关键字名.len());
                let 基类集 = 弹出多个!(基类个数);
                let 代码对象2 = {
                    let f = 帧!();
                    f.代码.代码表.get(代码).cloned()
                };
                let 代码对象2 = match 代码对象2 {
                    Some(c) => c,
                    None => {
                        return Err(self.构造运行时错误("SystemError", "找不到类的代码对象"));
                    }
                };
                let (类名值, kw_names) = {
                    let f = 帧!();
                    let 类名值 = match f.代码.常量表.get(名称) {
                        Some(值::文本(s)) => s.to_string(),
                        _ => 代码对象2.名称.clone(),
                    };
                    let 关键字集: Vec<String> = 关键字名
                        .iter()
                        .map(|i| f.代码.名称表[*i].clone())
                        .collect();
                    (类名值, 关键字集)
                };
                // 类关键字：`元类=` 单独取出来，其余转给 `__准备__` 与 `__初始化子类__`。
                let mut 关键字实参: Vec<(String, 值)> = Vec::new();
                for (n, v) in kw_names.into_iter().zip(关键字值集) {
                    关键字实参.push((n, v));
                }
                let 元信息关键字 = 关键字实参
                    .iter()
                    .position(|(k, _)| k == "元类" || k == "元类");
                let 显式值元信息 = 元信息关键字.map(|i| 关键字实参.remove(i).1);
                // 基类必须是类型。
                let mut 基础值类型集 = Vec::new();
                for b in &基类集 {
                    match b {
                        值::类型(t) => 基础值类型集.push(t.clone()),
                        其他 => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", 其他.类型名()),
                            ))
                        }
                    }
                }
                // 元类：显式指定优先；否则取所有基类元类里最派生的那个。
                let 类型标记 = self.内建类型表.类型类型.clone();
                let 元信息 = match 显式值元信息 {
                    Some(值::类型(m)) => m,
                    Some(其他) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("元类必须是类型，得到的是{}", 其他.类型名()),
                        ))
                    }
                    None => {
                        let mut m = 类型标记.clone();
                        for b in &基础值类型集 {
                            let 位图 = b
                                .元类
                                .borrow()
                                .clone()
                                .unwrap_or_else(|| 类型标记.clone());
                            if !位图.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, &类型标记)) {
                                continue;
                            }
                            if 位图.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, &m)) {
                                m = 位图;
                            }
                        }
                        m
                    }
                };
                // `__准备__`：元类上的实现（若有）先造命名空间。
                // 按 CPython 的调用约定传 `(元类, 名字, 基类元组, **类关键字)`。
                let 基类集元组 = 值::元组(Rc::new(基类集.clone()));
                let 命名空间 = match 元信息.查特殊方法("__准备__", "__prepare__") {
                    Some(mut prep) => {
                        let 比较值函数值 = match &prep {
                            值::实例(i) => {
                                let 是否比较值 =
                                    i.borrow().所属类.名称.borrow().as_str() == "类方法";
                                if 是否比较值 {
                                    i.borrow().字典字段.borrow().get("函数").cloned()
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        };
                        if let Some(f) = 比较值函数值 {
                            prep = f;
                        }
                        self.调用值(
                            &prep,
                            vec![
                                值::类型(元信息.clone()),
                                值::文本(Rc::from(类名值.as_str())),
                                基类集元组.clone(),
                            ],
                            关键字实参.clone(),
                        )?
                    }
                    None => 值::新建字典(字典::新建()),
                };
                match &命名空间 {
                    值::字典(_) => {}
                    值::实例(i) => {
                        let 已有值 = i
                            .borrow()
                            .所属类
                            .查特殊方法("__设置项__", "__setitem__")
                            .is_some();
                        if !已有值 {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "`__准备__` 必须返回字典或支持 `__设置项__` 的映射",
                            ));
                        }
                    }
                    其他 => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!(
                                "`__准备__` 必须返回字典或映射，得到的是{}",
                                其他.类型名()
                            ),
                        ))
                    }
                }
                // 执行类体，再把命名空间交给元类建类。
                let (命名空间, entries) = self.执行类体(&代码对象2, 命名空间)?;
                self.待定类项 = Some(entries);
                let 结果值2 = self.调用值(
                    &值::类型(元信息.clone()),
                    vec![值::文本(Rc::from(类名值.as_str())), 基类集元组, 命名空间],
                    关键字实参,
                );
                self.待定类项 = None;
                let 结果值2 = 结果值2?;
                // 让直接写在类体里的函数知道「自己定义在哪个类」，零参 `超级()` 要用。
                let 模块名 = {
                    let f = 帧!();
                    f.全局变量表.borrow().get("__名称__").cloned().unwrap_or_else(|| 值::文本(Rc::from("内建")))
                };
                super::虚拟机_属性::类建成(&结果值2, &代码对象2, 模块名);
                帧!().栈.push(结果值2);
            }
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
                // 模式匹配用：不可迭代的值视为「长度不匹配」（-1），
                // 交给后续 `比较` 得到假，而不是把 `类型错误` 抛给用户
                // （CPython 里序列/映射模式对不匹配的类型只是不命中）。
                let n = match self.迭代为列表(&对象) {
                    Ok(列表) => 列表.len() as i64,
                    Err(_) => -1,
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
                let f = 帧!();
                if let Some(值::字典(d)) = f.局部.get(槽位值) {
                    for (k, 值项) in 对组 {
                        d.borrow_mut().插入(k, 值项);
                    }
                }
            }
            操作::列表推导压入 => {
                // 保留操作码，语义与 `列表添加` 相同。
            }
        }
        Ok(流程::继续)
    }
}
