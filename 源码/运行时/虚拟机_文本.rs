use super::*;

impl 虚拟机 {
    // —— 文本化 ——

    /// `str(x)` 的结果。
    pub fn 转文本(&mut self, v: &值) -> Result<String, 运行时错误> {
        match v {
            值::文本(s) => Ok(s.to_string()),
            值::分数(数值实参, 分母) => Ok(if *分母 == 1 {
                数值实参.to_string()
            } else {
                format!("{}/{}", 数值实参, 分母)
            }),
            值::十进制(v, s) => Ok(十进制转文本(*v, *s)),
            值::字节串(b) => Ok(字节串表示(b)),
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                let 名称 = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", 名称, 片段.join(", ")))
            }
            值::字节数组(b) => Ok(字节数组表示(&b.borrow())),
            _ => {
                if let 值::实例(i) = v {
                    let t = i.borrow().所属类.clone();
                    if t.是异常 {
                        let 消息 = self.异常消息(v)?;
                        return self.转文本(&消息);
                    }
                    if let Some(f) = t.查特殊方法("__字符串__", "__str__") {
                        let r = self.调用值(&f, vec![v.clone()], vec![])?;
                        return self.转文本(&r);
                    }
                    if let Some(f) = t.查特殊方法("__表示__", "__repr__") {
                        let r = self.调用值(&f, vec![v.clone()], vec![])?;
                        return self.转文本(&r);
                    }
                }
                Ok(self.表示(v)?)
            }
        }
    }

    /// 异常实例携带的消息文本。
    pub fn 异常消息(&mut self, v: &值) -> Result<值, 运行时错误> {
        if let 值::实例(i) = v {
            let 已存储 = i.borrow().字典字段.borrow().get("__消息__").cloned();
            if let Some(m) = 已存储 {
                return Ok(m);
            }
        }
        Ok(值::文本(Rc::from("")))
    }

    /// 类型的中文显示名（异常类型按其中文名显示）。
    pub fn 显示类型名(&self, t: &Rc<crate::类型对象::类型对象>) -> String {
        let 英文值 = t.名称.borrow().clone();
        if t.是异常 {
            if let Some(中文值2) = crate::语法规范::异常中文名(&英文值) {
                return 中文值2.to_string();
            }
        }
        英文值
    }

    /// `repr(x)` 的结果。
    pub fn 表示(&mut self, v: &值) -> Result<String, 运行时错误> {
        match v {
            值::未来(f) => Ok(if f.borrow().是待定() {
                "<未来（等待中）>".to_string()
            } else {
                "<未来（已完成）>".to_string()
            }),
            值::空 => Ok("空".into()),
            值::未实现 => Ok("未实现".into()),
            值::未绑定 => Ok("<未绑定>".into()),
            值::布尔(b) => Ok(if *b { "真".into() } else { "假".into() }),
            值::整数(i) => Ok(i.to_string()),
            值::大整数(b) => Ok(b.到文本()),
            值::浮点(f) => Ok(浮点表示(*f)),
            值::复数(正则值, 导入值) => Ok(复数表示(*正则值, *导入值)),
            值::分数(数值实参, 分母) => Ok(分数表示(*数值实参, *分母)),
            值::十进制(v, s) => Ok(format!("十进制('{}')", 十进制转文本(*v, *s))),
            值::内存视图(m) => Ok(format!(
                "<内存视图 格式={} 长度={} 偏移={}>",
                m.格式,
                m.长度(),
                m.偏移
            )),

              值::部分(p) => {
                  let 目标2 = self.表示(&p.函数值)?;
                  let mut 片段 = Vec::new();
                  for a in p.实参.iter() {
                      片段.push(self.表示(a)?);
                  }
                  Ok(format!("部分({}, [{}])", 目标2, 片段.join(", ")))
              }            值::文本(s) => Ok(文本表示(s)),
            值::字节串(b) => Ok(字节串表示(b)),
            值::字节数组(b) => Ok(字节数组表示(&b.borrow())),
            值::列表(l) => {
                let 项目 = l.borrow().clone();
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                Ok(format!("[{}]", 片段.join(", ")))
            }
            值::元组(t) => {
                let mut 片段 = Vec::new();
                for 迭代项 in t.iter() {
                    片段.push(self.表示(迭代项)?);
                }
                // CPython 的单元素元组带尾逗号：`(1,)`。
                if 片段.len() == 1 {
                    Ok(format!("({},)", 片段[0]))
                } else {
                    Ok(format!("({})", 片段.join(", ")))
                }
            }
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    return Ok(format!("范围({}, {}, {})", 当前值, 结束, step));
                }
                drop(借用值);
                Ok(format!("<迭代器>"))
            }
            值::字典(d) => {
                let 项目 = d.borrow().项();
                let mut 片段 = Vec::new();
                for (k, 值项) in 项目 {
                    // 文本键用双引号（CPython 用单引号，这是刻意的显示差异）。
                    let 键集 = match &k {
                        值::文本(t) => format!("\"{}\"", t),
                        其他 => self.表示(其他)?,
                    };
                    片段.push(format!("{}: {}", 键集, self.表示(&值项)?));
                }
                Ok(format!("{{{}}}", 片段.join(", ")))
            }
            值::集合(s) => {
                let 项目 = s.borrow().转向量();
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                Ok(format!("{{{}}}", 片段.join(", ")))
            }
            值::冻结集合(s) => {
                let mut 片段 = Vec::new();
                for 迭代项 in s.iter() {
                    片段.push(self.表示(迭代项)?);
                }
                if 片段.is_empty() {
                    Ok("冻结集合()".into())
                } else {
                    Ok(format!("冻结集合({{{}}})", 片段.join(", ")))
                }
            }
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__表示__", "__repr__") {
                    let r = self.调用值(&f, vec![v.clone()], vec![])?;
                    return self.转文本(&r);
                }
                if t.是异常 {
                    let 中文值2 = crate::语法规范::异常中文名(&t.名称.borrow())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| t.名称.borrow().clone());
                    let 消息 = self.异常消息(v)?;
                    let 已显示 = self.转文本(&消息)?;
                    return Ok(if 已显示.is_empty() {
                        format!("{}()", 中文值2)
                    } else {
                        format!("{}({})", 中文值2, self.表示(&消息)?)
                    });
                }
                Ok(format!("<{} 对象>", self.显示类型名(&t)))
            }
            值::类型(t) => Ok(format!("<类型 {}>", self.显示类型名(&t))),
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                let mut 片段 = Vec::new();
                for 迭代项 in 项目 {
                    片段.push(self.表示(&迭代项)?);
                }
                let 名称 = match kind {
                    0 => "字典键视图",
                    1 => "字典值视图",
                    _ => "字典项视图",
                };
                Ok(format!("{}([{}])", 名称, 片段.join(", ")))
            }
            值::函数(f) => Ok(format!("<函数 {}>", f.名称)),
            值::内建(f) => Ok(format!("<内建函数 {}>", f.名称)),
            值::扩展函数(f) => Ok(format!("<扩展函数 {}>", f.中文名)),
            值::绑定方法(_) => Ok("<绑定方法>".into()),
            值::模块(m) => Ok(format!("<模块 {}>", m.borrow().名称)),
            值::生成器(g) => {
                let b = g.borrow();
                if b.已完成 {
                    Ok(format!("<生成器 {}（已结束）>", b.名称))
                } else if b.帧.is_some() {
                    Ok(format!("<生成器 {}（运行中）>", b.名称))
                } else {
                    Ok(format!("<生成器 {}>", b.名称))
                }
            }
            值::切片 { 下界, 上界, step } => Ok(Self::切片显示(下界, 上界, step)),
        }
    }

}
