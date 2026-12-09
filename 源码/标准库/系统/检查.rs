// -- 检查（inspect 子集）：看对象长什么样的几个工具 ---------------------------
//
// 只做「读」：签名、文档、成员、各种「是不是」，以及限定名/源文件。
// 不碰源码文本（解释器不保留原始源码，`取源码` 就没有实现）。

use super::*;

fn 取函数(实参: &[值], 下标: usize) -> Result<Rc<crate::值模块::函数对象>, 运行时错误> {
    match 取实参(实参, 下标)? {
        值::函数(f) => Ok(f),
        值::绑定方法(m) => match &m.函数值 {
            值::函数(f) => Ok(f.clone()),
            其他 => Err(运行时错误::新建(
                "TypeError",
                format!("签名 只支持函数和方法，收到 {}", 其他.类型名()),
            )),
        },
        其他 => Err(运行时错误::新建(
            "TypeError",
            format!("签名 只支持函数和方法，收到 {}", 其他.类型名()),
        )),
    }
}

fn 参数条目(名: &str, 种类: &str, 有缺省: bool) -> 值 {
    let mut 项: crate::值模块::字典 = Default::default();
    项.插入(文本值("名"), 值::文本(Rc::from(名)));
    项.插入(文本值("种类"), 值::文本(Rc::from(种类)));
    项.插入(文本值("有缺省"), 值::布尔(有缺省));
    值::字典(Rc::new(RefCell::new(项)))
}

/// `签名(函数)` —— 返回形参表。
pub(crate) fn 检查_签名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数 = 取函数(&实参, 0)?;
    let 代码 = &函数.代码;
    let 总位置 = 代码.参数名表.len();
    let 仅位置 = 代码.位置参数个数.min(总位置);
    let 缺省数 = 函数.默认值.len();
    let 起始缺省 = 总位置.saturating_sub(缺省数);

    let mut 参数 = Vec::new();
    for (i, 名) in 代码.参数名表.iter().enumerate() {
        let 种类 = if i < 仅位置 { "仅位置" } else { "位置或关键字" };
        参数.push(参数条目(名, 种类, i >= 起始缺省));
    }
    for (i, 名) in 代码.仅关键字参数名表.iter().enumerate() {
        let 有缺省 = 函数
            .关键字默认值
            .iter()
            .any(|(键, _)| 键 == 名)
            || 代码.关键字默认名表.iter().any(|键| 键 == 名)
            || i < 函数.关键字默认值.len();
        参数.push(参数条目(名, "仅关键字", 有缺省));
    }
    if let Some(名) = &代码.可变参数名 {
        参数.push(参数条目(名, "可变位置", false));
    }
    if let Some(名) = &代码.可变关键字参数名 {
        参数.push(参数条目(名, "可变关键字", false));
    }

    let mut 结果: crate::值模块::字典 = Default::default();
    结果.插入(文本值("名称"), 值::文本(Rc::from(函数.名称.as_str())));
    结果.插入(
        文本值("限定名"),
        值::文本(Rc::from(函数.限定名.as_str())),
    );
    结果.插入(文本值("参数"), 值::列表(Rc::new(RefCell::new(参数))));
    结果.插入(
        文本值("可变参数"),
        match &代码.可变参数名 {
            Some(名) => 值::文本(Rc::from(名.as_str())),
            None => 值::空,
        },
    );
    结果.插入(
        文本值("可变关键字"),
        match &代码.可变关键字参数名 {
            Some(名) => 值::文本(Rc::from(名.as_str())),
            None => 值::空,
        },
    );
    Ok(值::字典(Rc::new(RefCell::new(结果))))
}

/// `取文档(对象)` —— 文档字符串，没有就是空文本。
pub(crate) fn 检查_取文档(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 文本 = match &对象 {
        值::函数(f) => f.文档.clone().unwrap_or_default(),
        值::绑定方法(m) => match &m.函数值 {
            值::函数(f) => f.文档.clone().unwrap_or_default(),
            值::内建(b) => b.文档.clone().unwrap_or_default(),
            _ => String::new(),
        },
        值::内建(b) => b.文档.clone().unwrap_or_default(),
        值::扩展函数(e) => e.中文名.clone(),
        值::模块(模块) => 模块.borrow().名称.clone(),
        _ => String::new(),
    };
    Ok(值::文本(Rc::from(文本.as_str())))
}

/// `取成员(对象)` —— 公开成员（名字不以 `_` 开头），返回 `[[名, 值], …]`。
pub(crate) fn 检查_取成员(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 名字表 = crate::内建函数::目录项(&对象);
    let mut 结果 = Vec::new();
    for 名 in 名字表 {
        if 名.starts_with('_') || 名.starts_with("__") {
            continue;
        }
        if let Ok(值项) = 虚机.取属性(&对象, &名) {
            结果.push(值::元组(Rc::new(vec![
                值::文本(Rc::from(名.as_str())),
                值项,
            ])));
        }
    }
    Ok(值::列表(Rc::new(RefCell::new(结果))))
}

/// `是类(对象)`。
pub(crate) fn 检查_是类(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(matches!(取实参(&实参, 0)?, 值::类型(_))))
}

/// `是函数(对象)`。
pub(crate) fn 检查_是函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(matches!(取实参(&实参, 0)?, 值::函数(_))))
}

/// `是方法(对象)`。
pub(crate) fn 检查_是方法(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(matches!(
        取实参(&实参, 0)?,
        值::绑定方法(_)
    )))
}

/// `是模块(对象)`。
pub(crate) fn 检查_是模块(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(matches!(取实参(&实参, 0)?, 值::模块(_))))
}

/// `是生成器(对象)`。
pub(crate) fn 检查_是生成器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(matches!(
        取实参(&实参, 0)?,
        值::生成器(_)
    )))
}

/// `取限定名(对象)`。
pub(crate) fn 检查_取限定名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let 名 = match &对象 {
        值::函数(f) => f.限定名.clone(),
        值::绑定方法(m) => match &m.函数值 {
            值::函数(f) => f.限定名.clone(),
            值::内建(b) => b.名称.clone(),
            _ => String::new(),
        },
        值::内建(b) => b.名称.clone(),
        值::类型(t) => t.名称.borrow().clone(),
        值::模块(模块) => 模块.borrow().名称.clone(),
        _ => String::new(),
    };
    Ok(值::文本(Rc::from(名.as_str())))
}

/// `取源文件(对象)` —— 函数定义所在的源文件名。
pub(crate) fn 检查_取源文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 函数 = 取函数(&实参, 0)?;
    Ok(值::文本(Rc::from(函数.代码.文件名.as_str())))
}

/// 构造 `检查` 模块。
pub(crate) fn 建检查() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("签名", "signature", 检查_签名);
    b.函数("取文档", "getdoc", 检查_取文档);
    b.函数("取成员", "getmembers", 检查_取成员);
    b.函数("是类", "isclass", 检查_是类);
    b.函数("是函数", "isfunction", 检查_是函数);
    b.函数("是方法", "ismethod", 检查_是方法);
    b.函数("是模块", "ismodule", 检查_是模块);
    b.函数("是生成器", "isgenerator", 检查_是生成器);
    b.函数("取限定名", "getqualname", 检查_取限定名);
    b.函数("取源文件", "getsourcefile", 检查_取源文件);
    b.完成("检查")
}
