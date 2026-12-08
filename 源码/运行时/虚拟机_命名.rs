use super::*;

impl 虚拟机 {
    // —— 垃圾回收 ——

    /// 从所有根出发做一次标记-清除，回收只能被自己引用的环状垃圾。
    ///
    /// 返回这次清掉的对象数。调用方应当保证处在**指令边界**上（安全点）。
    pub fn 回收垃圾(&mut self) -> usize {
        let mut 根集: Vec<值> = Vec::new();
        for (k, v) in self.解释器.全局变量表.borrow().iter() {
            根集.push(值::文本(Rc::from(k.as_str())));
            根集.push(v.clone());
        }
        for v in self.解释器.内建表.borrow().values() {
            根集.push(v.clone());
        }
        for v in self.解释器.模块表.borrow().values() {
            根集.push(v.clone());
        }
        for f in self.线程.帧列表.iter() {
            压帧根(f, &mut 根集);
        }
        if let Some(f) = self.线程.已完成.as_ref() {
            压帧根(f, &mut 根集);
        }
        for g in self.线程.生成器栈.iter() {
            let b = g.borrow();
            if let Some(f) = b.帧.as_ref() {
                压帧根(f, &mut 根集);
            }
            if let Some(根值2) = b.返回值.as_ref() {
                根集.push(根值2.clone());
            }
        }
        if let Some(v) = self.线程.上次让出.as_ref() {
            根集.push(v.clone());
        }
        if let Some(v) = self.线程.上次弹出.as_ref() {
            根集.push(v.clone());
        }
        if let Some(e) = self.线程.上次错误.as_ref() {
            if let Some(v) = e.载荷.as_ref() {
                根集.push(v.clone());
            }
        }
        crate::回收器::回收(&根集)
    }

    // —— 名字查找 ——

    /// 在**指定**的全局命名空间里找名字（先全局、再内建）。
    ///
    /// 必须按帧来找：模块 `甲` 里的函数读的是 `甲` 的全局命名空间，
    /// 而不是「当前 `self.globals`」—— 导入多个模块之后 `self.globals`
    /// 指向主程序那一份，用错就会报「名字没有定义」。
    pub(super) fn 在其中查找(
        &mut self,
        全局表: &Rc<RefCell<HashMap<String, 值>>>,
        名称: &str,
    ) -> Result<值, 运行时错误> {
        if let Some(v) = 全局表.borrow().get(名称) {
            return Ok(v.clone());
        }
        if let Some(v) = self.解释器.内建表.borrow().get(名称) {
            return Ok(v.clone());
        }
        // `--兼容英文` 打开时，英文名按「英文 → 中文」对照表回退一次
        // （内建函数、类型、异常类型、内建模块都能用英文写法）。
        if self.解释器.允许英文别名 {
            if let Some(中文名) = crate::语法规范::取中文别名(名称) {
                if let Some(v) = 全局表.borrow().get(&中文名) {
                    return Ok(v.clone());
                }
                if let Some(v) = self.解释器.内建表.borrow().get(&中文名) {
                    return Ok(v.clone());
                }
            }
        }
        Err(self.构造运行时错误(
            "NameError",
            format!(
                "名字 “{}” 没有定义{}",
                名称,
                crate::语法规范::提示后缀(名称)
            ),
        ))
    }

    // —— 类命名空间映射 ——

    /// 从类命名空间映射里读一个名字。映射可以是字典，也可以是带
    /// `__获取项__` 的实例（`__准备__` 返回的自定义映射）。
    pub(super) fn 命名空间查找(&mut self, 命名空间: &值, 名称: &str) -> Result<Option<值>, 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                Ok(d.borrow().取(&键值).cloned())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__获取项__", "__getitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    // 缺键通常抛 `键错误`，类体的名字查找要退回全局命名空间。
                    match self.调用值(&f, vec![命名空间.clone(), 键值], vec![]) {
                        Ok(v) => Ok(Some(v)),
                        Err(_) => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    /// 往类命名空间映射里写一个名字。
    pub(super) fn 命名空间设置(&mut self, 命名空间: &值, 名称: &str, 值: &值) -> Result<(), 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                d.borrow_mut().插入(键值, 值.clone());
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__设置项__", "__setitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    self.调用值(&f, vec![命名空间.clone(), 键值, 值.clone()], vec![])?;
                    Ok(())
                } else {
                    Err(self.构造运行时错误(
                        "TypeError",
                        "类命名空间必须是字典或支持 __设置项__ 的映射",
                    ))
                }
            }
            _ => Err(self.构造运行时错误(
                "TypeError",
                "类命名空间必须是字典或支持 __设置项__ 的映射",
            )),
        }
    }

    /// 从类命名空间映射里删一个名字。
    pub(super) fn 命名空间删除(&mut self, 命名空间: &值, 名称: &str) -> Result<(), 运行时错误> {
        match 命名空间 {
            值::字典(d) => {
                let 键值 = 值::文本(Rc::from(名称));
                d.borrow_mut().移除(&键值);
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__删除项__", "__delitem__") {
                    let 键值 = 值::文本(Rc::from(名称));
                    // 删除不存在的键时忽略（`删除 名字` 的语义由调用方决定）。
                    let _ = self.调用值(&f, vec![命名空间.clone(), 键值], vec![]);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

}
