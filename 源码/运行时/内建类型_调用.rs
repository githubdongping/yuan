use super::*;

pub(crate) fn 生成器_发送(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let g = 取生成器(&实参, "send")?;
    let 已发送 = 实参.get(1).cloned().unwrap_or(值::空);
    if !g.borrow().开始时刻 && !matches!(已发送, 值::空) {
        return Err(类型错误("send", "不能向刚创建的生成器发送非空值"));
    }
    match 虚机.恢复生成器扩展(&g, Some(已发送), None)? {
        Some(v) => Ok(v),
        None => Err(虚机.构造运行时错误("StopIteration", "生成器已经结束")),
    }
}

pub(crate) fn 生成器_抛出(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let g = 取生成器(&实参, "throw")?;
    let 异常 = match 实参.get(1).cloned().unwrap_or(值::空) {
        值::类型(t) if t.是异常 => 虚机.调用值(&值::类型(t), vec![], vec![])?,
        其他 => 其他,
    };
    match 虚机.恢复生成器扩展(&g, None, Some(异常))? {
        Some(v) => Ok(v),
        None => Err(虚机.构造运行时错误("StopIteration", "生成器已经结束")),
    }
}

pub(crate) fn 生成器_关闭(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let g = 取生成器(&实参, "close")?;
    if g.borrow().已完成 {
        return Ok(值::空);
    }
    let 异常 = 虚机.解释器.异常项.创建实例("GeneratorExit", "")?;
    match 虚机.恢复生成器扩展(&g, None, Some(异常)) {
        // 生成器接住 GeneratorExit 之后还继续让出：CPython 报 运行时错误。
        Ok(Some(_)) => Err(虚机.构造运行时错误("RuntimeError", "生成器忽略了 GeneratorExit")),
        Ok(None) => Ok(值::空),
        Err(e) if e.异常类型.as_ref() == "GeneratorExit" => Ok(值::空),
        Err(e) => Err(e),
    }
}
