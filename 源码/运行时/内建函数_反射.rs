//! 内建函数：属性反射与描述符。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

pub(crate) fn 表示(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(虚机.表示(取实参(&实参, 0, "repr")?)?))
}

pub(crate) fn 属性列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        // CPython 的 `dir()`：不传参数时返回当前作用域里的名字。
        let mut 名单: Vec<String> = Vec::new();
        if let Some(帧) = 虚机.线程.帧列表.last() {
            for 名 in 帧.代码.变量名表.iter() {
                名单.push(名.clone());
            }
            for (名, _) in 帧.全局变量表.borrow().iter() {
                名单.push(名.clone());
            }
        }
        名单.sort();
        名单.dedup();
        let 项目: Vec<值> = 名单
            .iter()
            .map(|名| 值::文本(Rc::from(名.as_str())))
            .collect();
        return Ok(值::新建列表(项目));
    }
    目录(虚机, 实参)
}

pub(crate) fn 取属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "getattr")?;
    let 名称 = match 取实参(&实参, 1, "getattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("获取属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    match 虚机.取属性(对象, &名称) {
        Ok(v) => Ok(v),
        Err(e) => {
            if 实参.len() >= 3 {
                Ok(实参[2].clone())
            } else {
                Err(e)
            }
        }
    }
}

pub(crate) fn 设属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "setattr")?;
    let 名称 = match 取实参(&实参, 1, "setattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("设置属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    let 值 = 取实参(&实参, 2, "setattr")?.clone();
    虚机.设属性(对象, &名称, 值)?;
    Ok(值::空)
}

pub(crate) fn 有属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "hasattr")?;
    let 名称 = match 取实参(&实参, 1, "hasattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("有属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    Ok(值::布尔(虚机.取属性(对象, &名称).is_ok()))
}

pub(crate) fn 删属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "delattr")?.clone();
    let 名称 = match 取实参(&实参, 1, "delattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("删除属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    虚机.删属性(&对象, &名称)?;
    Ok(值::空)
}

pub(crate) fn 可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "callable")?.clone();
    let 结果 = match &对象 {
        值::函数(_) | 值::内建(_) | 值::扩展函数(_) | 值::绑定方法(_) | 值::类型(_) => true,
        值::实例(_) => 虚机.取属性(&对象, "__调用__").is_ok(),
        _ => false,
    };
    Ok(值::布尔(结果))
}

/// `ASCII表示(x)`（`ascii`）：与 `表示(x)` 相同，但把非 ASCII 字符写成 `\uXXXX`。
pub(crate) fn ASCII表示(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "ascii")?.clone();
    let 文本 = match 表示(虚机, vec![v])? {
        值::文本(t) => t.to_string(),
        其他 => return Ok(其他),
    };
    let mut 输出 = String::with_capacity(文本.len());
    for c in 文本.chars() {
        if c.is_ascii() {
            输出.push(c);
        } else {
            let mut 缓冲 = [0u16; 2];
            for 单元 in c.encode_utf16(&mut 缓冲) {
                输出.push_str(&format!("\\u{:04x}", 单元));
            }
        }
    }
    Ok(文本值(输出))
}

/// 让 `类型种类` 在本模块被引用（避免未使用导入告警）。
#[allow(dead_code)]
pub(crate) fn _种类提示(_: 类型种类) {}

// ———————————————————————————————————————————————————————————
// 描述符：属性 / 类方法 / 静态方法 / 超级
// ———————————————————————————————————————————————————————————

/// 造一个内建函数值。
pub(crate) fn 按格式(中文值2: &str, 英文值: &str, 函数体: crate::值模块::原生函数) -> 值 {
    值::内建(crate::值模块::内建函数对象::新建(中文值2, 英文值, 函数体, ""))
}

/// 读描述符实例上的一个字段。
pub(crate) fn 属性字段(v: &值, 键值: &str) -> 值 {
    match v {
        值::实例(i) => i
            .borrow()
            .字典字段
            .borrow()
            .get(键值)
            .cloned()
            .unwrap_or(值::空),
        _ => 值::空,
    }
}

/// 复制描述符实例并替换一个字段（`.设置器(...)` 这种链式用法）。
pub(crate) fn 属性设置(v: &值, 键值: &str, 值项: 值) -> 值 {
    match v {
        值::实例(i) => {
            let 类值 = i.borrow().所属类.clone();
            let mut d = i.borrow().字典字段.borrow().clone();
            d.insert(键值.to_string(), 值项);
            值::新建实例带字典(&类值, d)
        }
        _ => v.clone(),
    }
}

pub(crate) fn 属性取(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 对象 = 实参.get(1).cloned().unwrap_or(值::空);
    // 类上访问（`类.属性`）返回属性对象本身，与 Python 一致。
    if matches!(对象, 值::空) {
        return Ok(自身);
    }
    let 取值器 = 属性字段(&自身, "取");
    if matches!(取值器, 值::空) {
        return Err(虚机.构造运行时错误("AttributeError", "属性不可读"));
    }
    虚机.调用值(&取值器, vec![对象], vec![])
}

pub(crate) fn 属性设(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 对象 = 实参.get(1).cloned().unwrap_or(值::空);
    let 值项 = 实参.get(2).cloned().unwrap_or(值::空);
    let 设值器 = 属性字段(&自身, "设");
    if matches!(设值器, 值::空) {
        return Err(虚机.构造运行时错误("AttributeError", "属性没有设置器，不能赋值"));
    }
    虚机.调用值(&设值器, vec![对象, 值项], vec![])?;
    Ok(值::空)
}

pub(crate) fn 属性删除(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 对象 = 实参.get(1).cloned().unwrap_or(值::空);
    let 删除器 = 属性字段(&自身, "删");
    if matches!(删除器, 值::空) {
        return Err(虚机.构造运行时错误("AttributeError", "属性没有删除器，不能删除"));
    }
    虚机.调用值(&删除器, vec![对象], vec![])?;
    Ok(值::空)
}

pub(crate) fn 属性取器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "取", f))
}

pub(crate) fn 属性设器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "设", f))
}

pub(crate) fn 属性删器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "删", f))
}

pub(crate) fn 类方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 拥有者 = 实参.get(2).cloned().unwrap_or(值::空);
    let f = 属性字段(&自身, "函数");
    Ok(值::绑定方法(Rc::new(crate::值模块::绑定方法对象 {
        函数值: f,
        自身对象: 拥有者,
    })))
}

pub(crate) fn 静态方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(属性字段(&自身, "函数"))
}

/// `超级()`（零参，从当前帧推）与 `超级(类, 对象)`。
pub(crate) fn 父类型(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (类, 对象) = match 实参.len() {
        0 => {
            let (代码值, first_name) = {
                let f = match 虚机.线程.帧列表.last() {
                    Some(f) => f,
                    None => {
                        return Err(虚机.构造运行时错误("RuntimeError", "超级() 只能在方法里调用"))
                    }
                };
                let first = match f.代码.参数名表.first() {
                    Some(n) => n.clone(),
                    None => {
                        return Err(虚机.构造运行时错误("RuntimeError", "超级() 只能在方法里调用"))
                    }
                };
                (f.代码.clone(), first)
            };
            let t = match 代码值.所属类.borrow().clone() {
                Some(t) => t,
                None => {
                    return Err(
                        虚机.构造运行时错误("RuntimeError", "超级() 只能用在类体里定义的方法中")
                    )
                }
            };
            let 对象 = 虚机.帧局部(&代码值, &first_name)?;
            (值::类型(t), 对象)
        }
        2 => (实参[0].clone(), 实参[1].clone()),
        _ => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("超级() 接受 0 个或 2 个参数，却给了 {} 个", 实参.len()),
            ))
        }
    };
    if !matches!(&类, 值::类型(_)) {
        return Err(虚机.构造运行时错误(
            "TypeError",
            format!("超级 的第一个参数必须是类，得到的是{}", 类.类型名()),
        ));
    }
    // 实例的类是「超级」类型，而不是传进来的那个类（传进来的类只是查找起点）。
    let 超级类型 = match 虚机.解释器.内建表.borrow().get("__超级类型__").cloned() {
        Some(值::类型(t)) => t,
        _ => return Err(虚机.构造运行时错误("SystemError", "找不到 超级 类型")),
    };
    let mut d = HashMap::new();
    d.insert("类".to_string(), 类);
    d.insert("对象".to_string(), 对象);
    Ok(值::新建实例带字典(&超级类型, d))
}

/// `属性(获取器, 设置器?)`：把函数包装成数据描述符（property）。
pub(crate) fn 属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        return Err(类型错误("属性() 至少需要一个获取器"));
    }
    let 位置二 = 虚机.解释器.内建类型表.属性类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("获取器".to_string(), 实参[0].clone());
    字典.insert(
        "设置器".to_string(),
        实参.get(1).cloned().unwrap_or(值::空),
    );
    Ok(值::新建实例(实例 {
        所属类: 位置二,
        字典字段: RefCell::new(crate::快速表::转换(字典)),
        载荷: RefCell::new(None),
    }))
}

/// `类方法(函数)`：把函数包成绑定到类的描述符。
pub(crate) fn 类方法(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 实参.first().cloned().ok_or_else(|| 类型错误("类方法() 需要一个函数"))?;
    let t = 虚机.解释器.内建类型表.类方法类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("函数".to_string(), f);
    Ok(值::新建实例(实例 {
        所属类: t,
        字典字段: RefCell::new(crate::快速表::转换(字典)),
        载荷: RefCell::new(None),
    }))
}

/// `静态方法(函数)`：把函数包成原样返回的描述符。
pub(crate) fn 静态方法(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 实参
        .first()
        .cloned()
        .ok_or_else(|| 类型错误("静态方法() 需要一个函数"))?;
    let t = 虚机.解释器.内建类型表.静态方法类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("函数".to_string(), f);
    Ok(值::新建实例(实例 {
        所属类: t,
        字典字段: RefCell::new(crate::快速表::转换(字典)),
        载荷: RefCell::new(None),
    }))
}
