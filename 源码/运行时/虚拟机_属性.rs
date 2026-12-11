use super::*;

impl 虚拟机 {
    // —— 属性 ——

    /// 取属性。
    ///
    /// 全面汉化：运行时只认中文名，英文名**不回退**
    /// （以前 `--兼容英文` 会在这里回退一次，现已退休）。
    pub fn 取属性(&mut self, 对象: &值, 名称: &str) -> Result<值, 运行时错误> {
        self.取属性本体(对象, 名称)
    }

    /// 取属性的本体（不做英文别名回退）。
    fn 取属性本体(&mut self, 对象: &值, 名称: &str) -> Result<值, 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                // CPython 的 `object.__dict__`：实例属性的快照字典。
                if 名称 == "__字典__" {
                    let mut 输出 = crate::值模块::字典::新建();
                    let 快照: Vec<(值, 值)> = 实例
                        .borrow()
                        .字典字段
                        .borrow()
                        .iter()
                        .map(|(k, v)| (值::文本(Rc::from(k.as_str())), v.clone()))
                        .collect();
                    for (k, v) in 快照 {
                        输出.插入(k, v);
                    }
                    return Ok(值::新建字典(输出));
                }
                let t = 实例.borrow().所属类.clone();
                if t.名称.borrow().as_str() == "超级" {
                    return self.父类属性(实例, 名称);
                }
                match 名称 {
                    "__类__" => return Ok(值::类型(t.clone())),
                    "__字典__" => {
                        let mut d = 字典::新建();
                        for (k, v) in 实例.borrow().字典字段.borrow().iter() {
                            d.插入(值::文本(Rc::from(k.as_str())), v.clone());
                        }
                        return Ok(值::新建字典(d));
                    }
                    // 异常链：CPython 里没设过也返回 `None`，不会报属性错误。
                    "__原因__" | "__上下文__"
                        if t.是异常 =>
                    {
                        return Ok(实例
                            .borrow()
                            .字典字段
                            .borrow()
                            .get(名称)
                            .cloned()
                            .unwrap_or(值::空))
                    }
                    "__抑制上下文__" | "__suppress_context__" if t.是异常 => {
                        return Ok(实例
                            .borrow()
                            .字典字段
                            .borrow()
                            .get(名称)
                            .cloned()
                            .unwrap_or(值::布尔(false)))
                    }
                    _ => {}
                }
                // 1/3. 类型 MRO 只查一次（数据描述符优先，普通方法稍后绑定）。
                // 快路径：MRO 上一个数据描述符都没有时（绝大多数类），实例字典
                // 必然优先于类成员，可以先查字典，省掉一次 MRO 哈希查找。
                if !Self::取写策略(&t).2 {
                    if let Some(v) = 实例.borrow().字典字段.borrow().get(名称) {
                        return Ok(v.clone());
                    }
                }
                let 类成员 = t.在继承链查找(名称);
                if let Some(desc) = &类成员 {
                    if crate::类型对象::是数据描述符(desc) {
                        return self.绑定描述符(desc, 对象);
                    }
                }
                // 2. 实例字典。
                if let Some(v) = 实例.borrow().字典字段.borrow().get(名称) {
                    return Ok(v.clone());
                }
                // 3. 类型 MRO（普通方法要绑定）。
                if let Some(v) = 类成员 {
                    return self.绑定描述符(&v, 对象);
                }
                // 4. `__获取属性__` 兜底。
                if let Some(f) = t.查特殊方法("__获取属性__", "__getattr__") {
                    return self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称))],
                        vec![],
                    );
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                对象.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::类型(t) => {
                // 类对象的内建属性：比类型字典优先。
                match 名称 {
                    "__名称__" | "__限定名__" => {
                        return Ok(值::文本(Rc::from(self.显示类型名(&t).as_str())))
                    }
                    "__模块__" => {
                        return Ok(t
                            .取成员("__模块__")
                            .unwrap_or_else(|| 值::文本(Rc::from("内建"))))
                    }
                    "__文档__" => {
                        return Ok(t.取成员("__文档__").unwrap_or(值::空))
                    }
                    "__字典__" => {
                        // CPython 的 `type.__dict__`（返回快照字典，只读语义足够）。
                        let mut 输出 = crate::值模块::字典::新建();
                        let 快照: Vec<(值, 值)> = t
                            .成员快照()
                            .into_iter()
                            .map(|(k, v)| (值::文本(Rc::from(k.as_str())), v))
                            .collect();
                        for (k, v) in 快照 {
                            输出.插入(k, v);
                        }
                        return Ok(值::新建字典(输出));
                    }
                    "__基类__" => {
                        let 基类集: Vec<值> = t
                            .基类
                            .borrow()
                            .iter()
                            .map(|b| 值::类型(b.clone()))
                            .collect();
                        return Ok(值::元组(Rc::new(基类集)));
                    }
                    "__方法解析顺序__" | "__mro__" => {
                        let 方法序: Vec<值> = t
                            .方法解析顺序
                            .borrow()
                            .iter()
                            .map(|b| 值::类型(b.clone()))
                            .collect();
                        return Ok(值::元组(Rc::new(方法序)));
                    }
                    "__类__" => {
                        return Ok(值::类型(self.类型(对象)));
                    }
                    _ => {}
                }
                // 元类的数据描述符优先于类自己的字典（CPython 的查找顺序）。
                let 元信息 = self.类型(对象);
                if let Some(desc) = 元信息.在继承链查找(名称) {
                    if crate::类型对象::是数据描述符(&desc) {
                        return self.绑定描述符(&desc, 对象);
                    }
                }
                if let Some(v) = t.在继承链查找(名称) {
                    // 类上访问描述符：`__获取描述器__(描述符, 空, 类)`。
                    // 这样 `类.类方法` 绑定到类、`类.静态方法` 原样返回、`类.属性` 返回属性对象。
                    if let 值::实例(_) = v {
                        let 数据表 = self.类型(&v);
                        if let Some(g) = 数据表.查特殊方法("__获取描述器__", "__get__") {
                            return self.调用值(
                                &g,
                                vec![v.clone(), 值::空, 值::类型(t.clone())],
                                vec![],
                            );
                        }
                    }
                    return Ok(v);
                }
                // 类自己的字典里没有：看元类（元类方法会绑定到类对象）。
                if let Some(v) = 元信息.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "类型 “{}” 没有属性 “{}”{}",
                t.名称.borrow(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::模块(m) => {
                let 模块副本 = m.borrow();
                let 命中 = 模块副本.字典字段.borrow().get(名称).cloned();
                if let Some(v) = 命中 {
                    return Ok(v);
                }
                // CPython 的 `module.__name__`：模块名由构造时记录，不占命名空间。
                if 名称 == "__名称__" || 名称 == "__name__" {
                    return Ok(值::文本(Rc::from(模块副本.名称.as_str())));
                }
                // 全面汉化：模块成员只认中文名，英文名不回退。
                // （以前 `--兼容英文` 会在这里回退一次，现已退休。）
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "模块 “{}” 没有属性 “{}”{}",
                m.borrow().名称,
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::函数(_) | 值::绑定方法(_) => {
                // 函数自省：CPython 的 `__name__` / `__qualname__` / `__doc__` / `__module__`。
                let 函数 = match 对象 {
                    值::函数(f) => f.clone(),
                    值::绑定方法(b) => match &b.函数值 {
                        值::函数(f) => f.clone(),
                        _ => {
                            return Err(self.构造运行时错误(
                                "AttributeError",
                                format!("函数 没有属性 “{}”", 名称),
                            ))
                        }
                    },
                    _ => unreachable!(),
                };
                // 用户自己设的属性优先（CPython 的 `f.__dict__`）。
                if let Some(v) = 函数.属性.borrow().get(名称) {
                    return Ok(v.clone());
                }
                match 名称 {
                    "__名称__" => return Ok(值::文本(Rc::from(函数.名称.as_str()))),
                    "__限定名__" => return Ok(值::文本(Rc::from(函数.限定名.as_str()))),
                    "__模块__" => {
                        return Ok(函数
                            .全局变量表
                            .borrow()
                            .get("__名称__")
                            .cloned()
                            .unwrap_or_else(|| 值::文本(Rc::from("内建"))))
                    }
                    "__文档__" => {
                        return Ok(match &函数.文档 {
                            Some(文档) => 值::文本(Rc::from(文档.as_str())),
                            None => 值::空,
                        })
                    }
                    "__缺省值__" => {
                        return Ok(if 函数.默认值.is_empty() {
                            值::空
                        } else {
                            值::元组(Rc::new(函数.默认值.clone()))
                        });
                    }
                    // 函数级注解：CPython 的 `f.__annotations__`。
                    // 没写注解时是空字典（不是空值）。
                    // 名字有三种写法：`__注解__`（双下划线式）、`注解`
                    // （本语言给 `__annotations__` 定的中文名）与英文
                    // `__annotations__`（`--兼容英文` 下经别名回退到「注解」）。
                    "__注解__" | "注解" => {
                        let 表 = 函数.属性.borrow();
                        return Ok(表
                            .get("__注解__")
                            .cloned()
                            .unwrap_or_else(|| 值::新建字典(crate::值模块::字典::新建())));
                    }
                    // 函数自己的属性表（CPython 的 `f.__dict__`）。
                    "__字典__" => {
                        let 表 = 函数.属性.borrow();
                        let mut d = crate::值模块::字典::新建();
                        for (k, v) in 表.iter() {
                            d.插入(值::文本(Rc::from(k.as_str())), v.clone());
                        }
                        return Ok(值::新建字典(d));
                    }
                    _ => {}
                }
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                        "函数 没有属性 “{}”{}",
                        名称,
                        crate::语法规范::提示后缀(名称)
                    ),
                ))
            }
            值::整数(数值) => match 名称 {
                "分子" => Ok(值::整数(*数值)),
                "分母" => Ok(值::整数(1)),
                "实部" => Ok(值::整数(*数值)),
                "虚部" => Ok(值::整数(0)),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                            "整数 没有属性 “{}”{}",
                            名称,
                            crate::语法规范::提示后缀(名称)
                        ),
                    ))
                }
            },
            值::浮点(数值) => match 名称 {
                "实部" => Ok(值::浮点(*数值)),
                "虚部" => Ok(值::浮点(0.0)),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                            "浮点数 没有属性 “{}”{}",
                            名称,
                            crate::语法规范::提示后缀(名称)
                        ),
                    ))
                }
            },
            值::复数(正则值, 导入值) => match 名称 {
                "实部" => Ok(值::浮点(*正则值)),
                "虚部" => Ok(值::浮点(*导入值)),
                "模" => Ok(值::浮点(正则值.hypot(*导入值))),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                "复数 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                    ))
                }
            },
            值::分数(数值实参, 分母) => match 名称 {
                "分子" => Ok(值::整数(*数值实参)),
                "分母" => Ok(值::整数(*分母)),
                _ => {
                    let t = self.类型(对象);
                    if let Some(v) = t.在继承链查找(名称) {
                        return self.绑定描述符(&v, 对象);
                    }
                    Err(self.构造运行时错误(
                        "AttributeError",
                        format!(
                "分数 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                    ))
                }
            },
            值::字典(d) => {
                // 字典的点号访问：CPython 没有这个语法，但源语言里
                // 库函数返回的字典用点号取字段更顺手，这里作为扩展支持。
                let 键值 = 值::文本(Rc::from(名称));
                if let Some(v) = d.borrow().取(&键值) {
                    return Ok(v.clone());
                }
                // 字典自己的方法（`键`/`值`/`项目` 等）走类型字典。
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "字典 没有属性 “{}”{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            值::内存视图(m) => {
                // CPython 把这几项做成属性（不是方法）：contiguous 家族、ndim、
                // obj、readonly、strides、suboffsets。这里同样直接返回取值。
                let 值项 = match 名称 {
                    "连续" | "contiguous" => Some(值::布尔(
                        crate::内建类型::内建类型_字节::c连续(&m) || crate::内建类型::内建类型_字节::f连续(&m),
                    )),
                    "维数" | "ndim" => Some(值::整数(
                        if m.形状.is_empty() { 1 } else { m.形状.len() as i64 },
                    )),
                    "对象" | "obj" => Some(值::字节数组(m.缓冲.clone())),
                    "只读" | "readonly" => Some(值::布尔(!m.可写)),
                    "步长表" | "strides" => {
                        let 形 = if m.形状.is_empty() {
                            vec![m.长度()]
                        } else {
                            m.形状.clone()
                        };
                        let 项: Vec<值> = (0..形.len())
                            .map(|i| 值::整数(m.步长.get(i).copied().unwrap_or(m.项大小 as isize) as i64))
                            .collect();
                        Some(值::元组(Rc::new(项)))
                    }
                    "子偏移" | "suboffsets" => Some(值::空),
                    _ => None,
                };
                if let Some(v) = 值项 {
                    return Ok(v);
                }
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!("内存视图 没有属性 “{}”{}", 名称, crate::语法规范::提示后缀(名称)),
                ))
            }
            值::文本(_) | 值::字节串(_) | 值::列表(_) | 值::元组(_)
            | 值::集合(_) | 值::生成器(_) | 值::字节数组(_) | 值::冻结集合(_)
            | 值::十进制(_)
            | 值::布尔(_) => {
                // 内建类型的方法直接挂在自己的类型字典里。
                let t = self.类型(对象);
                if let Some(v) = t.在继承链查找(名称) {
                    return self.绑定描述符(&v, 对象);
                }
                Err(self.构造运行时错误(
                    "AttributeError",
                    format!(
                "{} 没有属性 “{}”{}",
                对象.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!(
                "{} 没有属性 “{}”{}",
                其他.类型名(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
            )),
        }
    }

    /// 取类型的属性写入策略（带缓存）。
///
/// 返回 `(有无 __设置属性__, 槽位表)`。指纹取 MRO 上各类型版本号的折叠，
/// 任一基类被 `设成员` / `删成员` 改过，指纹就变、缓存自动失效。
fn 取写策略(
    t: &Rc<crate::类型对象::类型对象>,
) -> (Option<值>, Option<Rc<Vec<String>>>, bool) {
    let 指纹 = crate::类型对象::类型变更计数.load(std::sync::atomic::Ordering::Relaxed);
    if let Some((已存指纹, 方法, 槽位, 有描述符)) = t.写策略.borrow().as_ref() {
        if *已存指纹 == 指纹 {
            return (方法.clone(), 槽位.clone(), *有描述符);
        }
    }
    let 方法 = t.查特殊方法("__设置属性__", "__setattr__");
    let 槽位 = 取槽位表(t).map(std::rc::Rc::new);
    // 扫一遍 MRO 上的成员：只要有一个是数据描述符，`设属性` 就不能跳过
    // 「同名数据描述符优先」那一步（名字相关的检查无法整体缓存）。
    let mut 有描述符 = false;
    for 类型值 in t.方法解析顺序.borrow().iter() {
        for (_, 成员) in 类型值.成员表.borrow().iter() {
            if crate::类型对象::是数据描述符(成员) {
                有描述符 = true;
                break;
            }
        }
        if 有描述符 {
            break;
        }
    }
    *t.写策略.borrow_mut() = Some((指纹, 方法.clone(), 槽位.clone(), 有描述符));
    (方法, 槽位, 有描述符)
}

/// 设属性。
    pub fn 设属性(&mut self, 对象: &值, 名称: &str, 值: 值) -> Result<(), 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                let (设置属性方法, 槽位表, 有描述符) = Self::取写策略(&t);
                // 数据描述符优先（名字相关，无法整体缓存）。但「MRO 上一个数据
                // 描述符都没有」时可以整段跳过——绝大多数类都是这种情况。
                if 有描述符 {
                    if let Some(desc) = t.在继承链查找(名称) {
                        if crate::类型对象::是数据描述符(&desc) {
                            // 注意：`__设置描述器__` 在**描述符自己的类型**上，不在实例的类型上。
                            let 数据表 = self.类型(&desc);
                            if let Some(s) = 数据表.查特殊方法("__设置描述器__", "__set__") {
                                self.调用值(&s, vec![desc.clone(), 对象.clone(), 值], vec![])?;
                                return Ok(());
                            }
                        }
                    }
                }
                if let Some(f) = 设置属性方法 {
                    self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称)), 值],
                        vec![],
                    )?;
                    return Ok(());
                }
                // `__slots__`：只允许出现声明过的字段（以及 MRO 上任一类型的类属性）。
                if let Some(allowed) = 槽位表 {
                    if !allowed.iter().any(|s| s == 名称) && t.在继承链查找(名称).is_none() {
                        return Err(self.构造运行时错误(
                            "AttributeError",
                            format!(
                                "{} 用了 __槽位__，不能添加字段 “{}”（允许：{}）",
                                t.名称.borrow(),
                                名称,
                                allowed.join("、")
                            ),
                        ));
                    }
                }
                // 键已存在就地赋值：省掉每轮 `名称.to_string()` 的分配与重哈希。
                let 实例借用 = 实例.borrow();
                let mut 字段 = 实例借用.字典字段.borrow_mut();
                match 字段.get_mut(名称) {
                    Some(槽) => *槽 = 值,
                    None => {
                        字段.insert(名称.to_string(), 值);
                    }
                }
                Ok(())
            }
            值::模块(m) => {
                m.borrow_mut()
                    .字典字段
                    .borrow_mut()
                    .insert(名称.to_string(), 值);
                Ok(())
            }
            值::类型(t) => {
                // 给类设属性（`计数.总数 = ...`）。CPython 里这是完全合法的。
                t.设成员(名称, 值);
                Ok(())
            }
            值::函数(f) => {
                // 函数属性表（CPython 的 `f.__dict__`）：注解收集也落在这里。
                f.属性.borrow_mut().insert(名称.to_string(), 值);
                Ok(())
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!("不能给{}设置属性 “{}”", 其他.类型名(), 名称),
            )),
        }
    }

    /// 删属性。
    pub fn 删属性(&mut self, 对象: &值, 名称: &str) -> Result<(), 运行时错误> {
        match 对象 {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                // 1) 类上的数据描述符：`__删除描述器__(描述符, 实例)`。
                if let Some(v) = t.取成员(名称) {
                    if let 值::实例(d) = &v {
                        let 描述符类型 = d.borrow().所属类.clone();
                        if let Some(删除) =
                            描述符类型.查特殊方法("__删除描述器__", "__delete__")
                        {
                            self.调用值(&删除, vec![v.clone(), 对象.clone()], vec![])?;
                            return Ok(());
                        }
                    }
                }
                // 2) `__删除属性__` 钩子：类上定义了就先交给她。
                if let Some(f) = t.查特殊方法("__删除属性__", "__delattr__") {
                    self.调用值(
                        &f,
                        vec![对象.clone(), 值::文本(Rc::from(名称))],
                        vec![],
                    )?;
                    return Ok(());
                }
                // 3) 普通实例属性。
                let 存在 = 实例.borrow_mut().字典字段.borrow_mut().remove(名称).is_some();
                if !存在 {
                    return Err(self.构造运行时错误(
                        "AttributeError",
                        format!("{} 没有属性 “{}”", 对象.类型名(), 名称),
                    ));
                }
                Ok(())
            }
            值::模块(m) => {
                m.borrow_mut().字典字段.borrow_mut().remove(名称);
                Ok(())
            }
            其他 => Err(self.构造运行时错误(
                "AttributeError",
                format!("不能删除{}的属性 “{}”", 其他.类型名(), 名称),
            )),
        }
    }

    /// 把描述符绑定到实例。
    pub fn 绑定描述符(&mut self, desc: &值, 对象: &值) -> Result<值, 运行时错误> {
        match desc {
            值::函数(_) | 值::内建(_) => Ok(值::绑定方法(Rc::new(绑定方法对象 {
                函数值: desc.clone(),
                自身对象: 对象.clone(),
            }))),
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(getter) = t.查特殊方法("__获取描述器__", "__get__") {
                    // 槽的第一个参数恒是「描述符自己」，之后才是 (对象, 属主)。
                    let 拥有者 = self.类型(对象);
                    return self.调用值(
                        &getter,
                        vec![desc.clone(), 对象.clone(), 值::类型(拥有者)],
                        vec![],
                    );
                }
                Ok(desc.clone())
            }
            _ => Ok(desc.clone()),
        }
    }

    /// `超级` 对象的属性访问：从指定类的**下一个**类型开始沿 MRO 找。
    pub(super) fn 父类属性(
        &mut self,
        实例: &Rc<RefCell<crate::值模块::实例>>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        let (类, 对象) = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            (d.get("类").cloned(), d.get("对象").cloned())
        };
        let 类 = match 类 {
            Some(值::类型(t)) => t,
            _ => return Err(self.构造运行时错误("TypeError", "超级：第一个参数必须是类")),
        };
        let 对象 = match 对象 {
            Some(v) => v,
            None => return Err(self.构造运行时错误("TypeError", "超级：缺少对象")),
        };
        // 选 MRO：与 CPython 的 `super(type, 对象)` 一致——类对象先用它
        // **自己的** MRO（`__初始化子类__` 里的 `超级()`、元类 `__新建__`
        // 里的 `超级()` 都属于这种），自己的 MRO 里找不到 `类` 时再退回
        // 元类的 MRO（元类 `__初始化__(类, ...)` 里 `对象` 是刚建的类）。
        let 元信息 = self.类型(&对象);
        let 起点 = match &对象 {
            值::类型(tt) if tt.方法解析顺序.borrow().iter().any(|t| Rc::ptr_eq(t, &类)) => tt.clone(),
            _ => 元信息,
        };
        let 方法序 = 起点.方法解析顺序.borrow().clone();
        let 位置 = match 方法序.iter().position(|t| Rc::ptr_eq(t, &类)) {
            Some(p) => p,
            None => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!(
                        "超级：{} 不是 {} 的基类",
                        类.名称.borrow(),
                        起点.名称.borrow()
                    ),
                ))
            }
        };
        for 类型值 in 方法序.iter().skip(位置 + 1) {
            if let Some(v) = 类型值.取成员(名称) {
                return self.绑定描述符(&v, &对象);
            }
        }
        Err(self.构造运行时错误(
            "AttributeError",
            format!(
                "超级({}) 没有属性 “{}”{}",
                类.名称.borrow(),
                名称,
                crate::语法规范::提示后缀(名称)
            ),
        ))
    }

    /// 从**当前帧**按名字读一个局部（含闭包单元），零参 `超级()` 要用。
    pub fn 帧局部(
        &self,
        代码值: &Rc<代码对象>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        let f = match self.线程.帧列表.last() {
            Some(f) => f,
            None => return Err(self.构造运行时错误("RuntimeError", "当前没有正在执行的帧")),
        };
        if let Some(i) = 代码值.变量名表.iter().position(|n| n == 名称) {
            return Ok(f.局部.get(i).cloned().unwrap_or(值::空));
        }
        if let Some(i) = 代码值.单元变量表.iter().position(|n| n == 名称) {
            let 下标 = 代码值.自由变量表.len() + i;
            return Ok(f.单元.get(下标).map(|c| c.borrow().clone()).unwrap_or(值::空));
        }
        if let Some(i) = 代码值.自由变量表.iter().position(|n| n == 名称) {
            return Ok(f.单元.get(i).map(|c| c.borrow().clone()).unwrap_or(值::空));
        }
        Ok(值::空)
    }

    /// 查找特殊方法（中文名优先）。
    pub fn 特殊方法(&self, 对象: &值, 中文值2: &str, 英文值: &str) -> Result<Option<值>, 运行时错误> {
        let t = self.类型(对象);
        Ok(t.查特殊方法(中文值2, 英文值))
    }

}

/// 类建成后的收尾：让类体函数记住所属类，并补写 `__模块__`
///（对应 CPython 的 `type.__module__`）。
pub(crate) fn 类建成(
    结果值: &值,
    代码对象: &std::rc::Rc<crate::字节码::代码对象>,
    模块名: 值,
) {
    if let 值::类型(t) = 结果值 {
        for 子项 in &代码对象.代码表 {
            *子项.所属类.borrow_mut() = Some(t.clone());
        }
        t.设成员若缺("__模块__", 模块名);
    }
}
