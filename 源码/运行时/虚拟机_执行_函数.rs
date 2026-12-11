use super::*;

/// 函数与类类指令：创建函数与创建类。
impl 虚拟机 {
    /// 执行「函数」这一族的指令。
    ///
    /// 这一族包含：`创建函数`、`创建类`
    pub(super) fn 执行_函数(&mut self, 操作: crate::字节码::操作) -> Result<流程, 运行时错误> {
        macro_rules! 帧 {
            () => {
                self.线程.帧列表.last_mut().unwrap()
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
                    属性: RefCell::new(HashMap::new()),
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
                let 类型标记 = self.解释器.内建类型表.类型类型.clone();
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
                self.线程.待定类项 = Some(entries);
                let 结果值2 = self.调用值(
                    &值::类型(元信息.clone()),
                    vec![值::文本(Rc::from(类名值.as_str())), 基类集元组, 命名空间],
                    关键字实参,
                );
                self.线程.待定类项 = None;
                let 结果值2 = 结果值2?;
                // 让直接写在类体里的函数知道「自己定义在哪个类」，零参 `超级()` 要用。
                let 模块名 = {
                    let f = 帧!();
                    f.全局变量表.borrow().get("__名称__").cloned().unwrap_or_else(|| 值::文本(Rc::from("内建")))
                };
                super::虚拟机_属性::类建成(&结果值2, &代码对象2, 模块名);
                帧!().栈.push(结果值2);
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
