use super::*;

impl 虚拟机 {
    // —— 异常辅助 ——

    /// 把异常值转成运行时错误。
    pub(crate) fn 异常值转错误(&mut self, v: &值) -> Result<运行时错误, 运行时错误> {
        match v {
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                let 异常类型 = self.解释器.异常项.英文名(&t.名称.borrow());
                let 消息值 = 实例
                    .borrow()
                    .字典字段
                    .borrow()
                    .get("__消息__")
                    .map(|m| self.转文本(m).unwrap_or_default())
                    .unwrap_or_default();
                let mut e = 运行时错误::新建(&异常类型, 消息值);
                e.载荷 = Some(v.clone());
                // 异常链与回溯对象：从实例的 `__原因__`/`__上下文__`/`__回溯__` 转成 Rust 结构。
                let (原因, context, suppress, 回溯值) = {
                    let i = 实例.borrow();
                    let d = i.字典字段.borrow();
                    (
                        d.get("__原因__").cloned(),
                        d.get("__上下文__").cloned(),
                        matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
                        d.get("__回溯__").cloned(),
                    )
                };
                e.抑制上下文 = suppress;
                let 回溯值条目集 = self.项目列表(回溯值.as_ref());
                if !回溯值条目集.is_empty() {
                    e.回溯 = 回溯值条目集;
                }
                if let Some(c) = 原因 {
                    if !matches!(c, 值::空) {
                        e.原因 = Some(Box::new(self.实例失败(&c, 0)));
                    }
                }
                if let Some(c) = context {
                    if !matches!(c, 值::空) {
                        e.上下文 = Some(Box::new(self.实例失败(&c, 0)));
                    }
                }
                Ok(e)
            }
            值::类型(t) => {
                let 名称 = t.名称.borrow().clone();
                let mut e = self.构造运行时错误(&名称, "");
                e.载荷 = Some(v.clone());
                Ok(e)
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("抛出异常时必须给出异常类或实例，得到的是{}", 其他.类型名()),
            )),
        }
    }

    /// 把异常实例转成 `运行时错误`（含原因/上下文/回溯），递归深度设上限。
    pub(super) fn 实例失败(&mut self, v: &值, 深度值: usize) -> 运行时错误 {
        if 深度值 > 32 {
            return 运行时错误::新建("RecursionError", "异常链过深");
        }
        let 值::实例(实例) = v else {
            return 运行时错误::新建("Exception", self.转文本(v).unwrap_or_default());
        };
        let t = 实例.borrow().所属类.clone();
        let 名称 = t.名称.borrow().clone();
        let 消息值 = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            d.get("__消息__").cloned()
        }
        .map(|m| self.转文本(&m).unwrap_or_default())
        .unwrap_or_default();
        let mut e = 运行时错误::新建(&名称, 消息值);
        e.载荷 = Some(v.clone());
        let (原因, context, suppress, 回溯值) = {
            let i = 实例.borrow();
            let d = i.字典字段.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
                d.get("__回溯__").cloned(),
            )
        };
        e.抑制上下文 = suppress;
        e.回溯 = self.项目列表(回溯值.as_ref());
        if let Some(c) = 原因 {
            if !matches!(c, 值::空) {
                e.原因 = Some(Box::new(self.实例失败(&c, 深度值 + 1)));
            }
        }
        if let Some(c) = context {
            if !matches!(c, 值::空) {
                e.上下文 = Some(Box::new(self.实例失败(&c, 深度值 + 1)));
            }
        }
        e
    }

    /// 把实例上已有的 `__原因__`/`__上下文__` 同步进 `运行时错误`（抛出时补挂后调用）。
    pub(super) fn 从实例同步链(&mut self, 错误值: &mut 运行时错误, 异常: &值) {
        let 值::实例(i) = 异常 else {
            return;
        };
        let (原因, context, suppress) = {
            let 实例 = i.borrow();
            let d = 实例.字典字段.borrow();
            (
                d.get("__原因__").cloned(),
                d.get("__上下文__").cloned(),
                matches!(d.get("__抑制上下文__"), Some(值::布尔(true))),
            )
        };
        if 错误值.原因.is_none() {
            if let Some(c) = 原因 {
                if !matches!(c, 值::空) {
                    错误值.原因 = Some(Box::new(self.实例失败(&c, 0)));
                }
            }
        }
        if 错误值.上下文.is_none() {
            if let Some(c) = context {
                if !matches!(c, 值::空) {
                    错误值.上下文 = Some(Box::new(self.实例失败(&c, 0)));
                }
            }
        }
        错误值.抑制上下文 = 错误值.抑制上下文 || suppress;
    }

    /// 把 `__回溯__` 实例链转成帧列表（最内层在前）。
    pub(super) fn 项目列表(&self, 回溯值: Option<&值>) -> Vec<回溯项> {
        let mut 输出 = Vec::new();
        let mut 当前 = 回溯值.cloned();
        let mut 深度值 = 0;
        while let Some(值::实例(i)) = 当前 {
            if 深度值 > 64 {
                break;
            }
            let (文件2, 行号, 函数, next) = {
                let 实例 = i.borrow();
                let d = 实例.字典字段.borrow();
                (
                    d.get("文件名").cloned(),
                    d.get("行号").cloned(),
                    d.get("函数名").cloned(),
                    d.get("下一层").cloned(),
                )
            };
            let 文件集合值: Rc<str> = match 文件2 {
                Some(值::文本(s)) => s,
                _ => Rc::from("<未知>"),
            };
            let 行值数量 = match 行号 {
                Some(值::整数(n)) => n.max(0) as u32,
                _ => 0,
            };
            let 函数值集合值: Rc<str> = match 函数 {
                Some(值::文本(s)) => s,
                _ => Rc::from("?"),
            };
            输出.push(回溯项 { 文件: 文件集合值, 行: 行值数量, 函数值: 函数值集合值 });
            当前 = next;
            深度值 += 1;
        }
        输出
    }

    /// 给异常实例挂上隐式上下文（`__上下文__`）：正在处理别的异常时又抛出新的，
    /// CPython 会记住前一个。显式的 `从` 原因由 `抛出源于` 另写入 `__原因__`。
    pub(super) fn 附加隐式上下文(&mut self, 错误值: &mut 运行时错误) {
        let 牺牲值 = match 错误值.载荷.as_ref() {
            Some(v @ 值::实例(_)) => v.clone(),
            _ => return,
        };
        let 当前 = match self.线程.帧列表.last().and_then(|f| f.已处理异常.last()) {
            Some(v @ 值::实例(_)) => v.clone(),
            _ => return,
        };
        let 相同值 = match (&牺牲值, &当前) {
            (值::实例(a), 值::实例(b)) => Rc::ptr_eq(a, b),
            _ => false,
        };
        if 相同值 {
            return;
        }
        if let 值::实例(i) = &牺牲值 {
            let 实例 = i.borrow();
            let mut d = 实例.字典字段.borrow_mut();
            if !d.contains_key("__上下文__") && !d.contains_key("__context__") {
                d.insert("__上下文__".to_string(), 当前.clone());
                d.insert("__context__".to_string(), 当前);
            }
        }
    }

    /// 异常实例是否匹配给定的类型。
    pub(super) fn 异常匹配(&mut self, 异常: &值, 类型: &值) -> Result<bool, 运行时错误> {
        match 类型 {
            值::类型(t) => {
                if let 值::实例(i) = 异常 {
                    let 类 = i.borrow().所属类.clone();
                    for m in 类.方法解析顺序.borrow().iter() {
                        if Rc::ptr_eq(m, t) {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            值::元组(项目) => {
                for 迭代项 in 项目.iter() {
                    if self.异常匹配(异常, 迭代项)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

}
