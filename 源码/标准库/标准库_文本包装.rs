use super::*;
pub(crate) fn 配置_新建(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::新建字典(crate::值模块::字典::新建()))
}

pub(crate) fn 配置_读(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 原文 = 字符串(&实参, 0)?;
    // 是真实文件就读文件，否则当配置文本本身（方便 `读文本`）。
    let 文本错误 = match std::fs::read_to_string(&原文) {
        Ok(t) => t,
        Err(_) => 原文,
    };
    Ok(配置_解析(&文本错误))
}

pub(crate) fn 配置_解析(文本错误: &str) -> 值 {
    let cfg = 值::新建字典(crate::值模块::字典::新建());
    let mut 当前: Option<Rc<RefCell<crate::值模块::字典>>> = None;
    for 原文 in 文本错误.lines() {
        let 行 = 原文.trim();
        if 行.is_empty() || 行.starts_with('#') || 行.starts_with(';') {
            continue;
        }
        if 行.starts_with('[') && 行.ends_with(']') {
            let 名称 = 行[1..行.len() - 1].trim().to_string();
            let 秒值 = Rc::new(RefCell::new(crate::值模块::字典::新建()));
            if let 值::字典(d) = &cfg {
                d.borrow_mut().插入(文本值(名称), 值::字典(秒值.clone()));
            }
            当前 = Some(秒值);
            continue;
        }
        if let Some(秒值) = &当前 {
            if let Some((k, v)) = 行.split_once('=').or_else(|| 行.split_once(':')) {
                秒值.borrow_mut().插入(
                    文本值(k.trim().to_string()),
                    文本值(v.trim().to_string()),
                );
            }
        }
    }
    cfg
}

pub(crate) fn 配置_写(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let path = 字符串(&实参, 1)?;
    let 值::字典(d) = &cfg else {
        return Err(文本错误("配置.写 的第一个参数必须是配置字典"));
    };
    let 对组 = d.borrow().项();
    let mut 输出 = String::new();
    for (名称, 秒值) in 对组 {
        let 值::文本(名称) = &名称 else { continue };
        if let 值::字典(标准差值) = &秒值 {
            输出.push_str(&format!("[{}]\n", 名称));
            for (k, v) in 标准差值.borrow().项() {
                输出.push_str(&format!("{} = {}\n", 配置_转文本(&k), 配置_转文本(&v)));
            }
            输出.push('\n');
        }
    }
    std::fs::write(&path, 输出).map_err(|e| {
        运行时错误::新建("IOError", format!("无法写入配置文件 “{}”：{}", path, e))
    })?;
    Ok(值::空)
}

pub(crate) fn 配置_转文本(v: &值) -> String {
    match v {
        值::文本(s) => s.to_string(),
        其他 => format!("{:?}", 其他),
    }
}

pub(crate) fn 配置_段(cfg: &值, 名称: &str) -> Option<Rc<RefCell<crate::值模块::字典>>> {
    let 值::字典(d) = cfg else { return None };
    let b = d.borrow();
    match b.取(&值::文本(Rc::from(名称))) {
        Some(值::字典(秒值)) => Some(Rc::clone(秒值)),
        _ => None,
    }
}

pub(crate) fn 配置_取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 秒值 = 字符串(&实参, 1)?;
    let 键值 = 字符串(&实参, 2)?;
    match 配置_段(&cfg, &秒值) {
        Some(s) => match s.borrow().取(&值::文本(Rc::from(键值.as_str()))) {
            Some(v) => Ok(v.clone()),
            None => match 实参.get(3) {
                Some(default) => Ok(default.clone()),
                None => Err(运行时错误::新建(
                    "KeyError",
                    format!("段 “{}” 里没有键 “{}”", 秒值, 键值),
                )),
            },
        },
        None => match 实参.get(3) {
            Some(default) => Ok(default.clone()),
            None => Err(运行时错误::新建(
                "KeyError",
                format!("没有段 “{}”", 秒值),
            )),
        },
    }
}

pub(crate) fn 配置_设(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 秒值 = 字符串(&实参, 1)?;
    let 键值 = 字符串(&实参, 2)?;
    let 值 = 取实参(&实参, 3)?;
    let 值::字典(d) = &cfg else {
        return Err(文本错误("配置.设 的第一个参数必须是配置字典"));
    };
    let 秒值字典 = match 配置_段(&cfg, &秒值) {
        Some(s) => s,
        None => {
            let s = Rc::new(RefCell::new(crate::值模块::字典::新建()));
            d.borrow_mut()
                .插入(值::文本(Rc::from(秒值.as_str())), 值::字典(s.clone()));
            s
        }
    };
    秒值字典
        .borrow_mut()
        .插入(值::文本(Rc::from(键值.as_str())), 值);
    Ok(值::空)
}

pub(crate) fn 配置_段名(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 值::字典(d) = &cfg else { return Ok(值::新建列表(Vec::new())) };
    let keys: Vec<值> = d.borrow().键().into_iter().collect();
    Ok(值::新建列表(keys))
}

pub(crate) fn 配置_项(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 秒值 = 字符串(&实参, 1)?;
    match 配置_段(&cfg, &秒值) {
        Some(s) => {
            let mut 输出 = crate::值模块::字典::新建();
            for (k, v) in s.borrow().项() {
                输出.插入(k, v);
            }
            Ok(值::新建字典(输出))
        }
        None => Err(运行时错误::新建("KeyError", format!("没有段 “{}”", 秒值))),
    }
}

pub(crate) fn 配置_有(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 秒值 = 字符串(&实参, 1)?;
    let 键值 = 字符串(&实参, 2)?;
    let 已有值 = 配置_段(&cfg, &秒值)
        .map(|s| s.borrow().取(&值::文本(Rc::from(键值.as_str()))).is_some())
        .unwrap_or(false);
    Ok(值::布尔(已有值))
}

pub(crate) fn 配置_有段(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let cfg = 取实参(&实参, 0)?;
    let 秒值 = 字符串(&实参, 1)?;
    Ok(值::布尔(配置_段(&cfg, &秒值).is_some()))
}

// ———————————————————————————————————————————————————————————
// 文本包装（textwrap 子集）
// ———————————————————————————————————————————————————————————

pub(crate) fn 建文本包装() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("换行", "wrap", 文本包装_换行)
        .函数("填充", "fill", 文本包装_填充)
        .函数("缩进", "indent", 文本包装_缩进函数)
        .函数("去缩进", "dedent", 文本包装_去缩进函数)
        .函数("截断", "shorten", 文本包装_缩短);
    b.完成("文本包装")
}
