// —— 复制 ——

fn 复制_深拷贝(v: &值) -> Result<值, 运行时错误> {
    match v {
        值::列表(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.borrow().iter() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(输出))))
        }
        值::元组(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.iter() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::元组(std::rc::Rc::new(输出)))
        }
        值::字典(d) => {
            let mut 输出 = crate::值模块::字典::新建();
            for (k, 值项2) in d.borrow().项() {
                输出.插入(复制_深拷贝(&k)?, 复制_深拷贝(&值项2)?);
            }
            Ok(值::字典(std::rc::Rc::new(std::cell::RefCell::new(输出))))
        }
        值::集合(项目) => {
            let mut 输出 = Vec::new();
            for 迭代项 in 项目.borrow().迭代() { 输出.push(复制_深拷贝(迭代项)?); }
            Ok(值::新建集合(输出))
        }
        值::字节数组(b) => Ok(值::字节数组(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        其他 => Ok(其他.clone()),
    }
}

fn 复制_浅拷贝(v: &值) -> Result<值, 运行时错误> {
    match v {
        值::列表(项目) => Ok(值::列表(std::rc::Rc::new(std::cell::RefCell::new(项目.borrow().clone())))),
        值::字典(d) => { let mut 数值维度 = crate::值模块::字典::新建(); for (k, v) in d.borrow().项() { 数值维度.插入(k, v); } Ok(值::字典(std::rc::Rc::new(std::cell::RefCell::new(数值维度)))) }
        值::集合(项目) => Ok(值::新建集合(项目.borrow().转向量())),
        值::字节数组(b) => Ok(值::字节数组(std::rc::Rc::new(std::cell::RefCell::new(b.borrow().clone())))),
        其他 => Ok(其他.clone()),
    }
}

fn 复制_深拷贝执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    复制_深拷贝(&v)
}

fn 复制_浅拷贝执行(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0)?;
    复制_浅拷贝(&v)
}

fn 建复制() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("深拷贝", "deepcopy", 复制_深拷贝执行);
    b.函数("浅拷贝", "copy", 复制_浅拷贝执行);
    b.完成("复制")
}
