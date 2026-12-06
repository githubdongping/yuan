// -- 单元测试（unittest 的轻量子集） ------------------------------------

/// 断言相等。
use super::*;
pub(crate) fn 单元测试_断言相等(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0)?;
    let b = 取实参(&实参, 1)?;
    let 相同值 = 虚拟机.比较(crate::语法树::比较运算::相等, &a, &b)?.为真();
    if !相同值 {
        let 剩余值 = 虚拟机.表示(&a)?;
        let 只读值 = 虚拟机.表示(&b)?;
        return Err(运行时错误::新建("AssertionError", format!("断言失败：{} != {}", 剩余值, 只读值)));
    }
    Ok(值::空)
}

/// 断言不等。
pub(crate) fn 单元测试_断言不等(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0)?;
    let b = 取实参(&实参, 1)?;
    let 相同值 = 虚拟机.比较(crate::语法树::比较运算::相等, &a, &b)?.为真();
    if 相同值 {
        let 剩余值 = 虚拟机.表示(&a)?;
        return Err(运行时错误::新建("AssertionError", format!("断言失败：{} == {}", 剩余值, 剩余值)));
    }
    Ok(值::空)
}

/// 断言为真。
pub(crate) fn 单元测试_断言真(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0)?;
    if !a.为真() {
        return Err(运行时错误::新建("AssertionError", "断言失败：不是真"));
    }
    Ok(值::空)
}

/// 断言为假。
pub(crate) fn 单元测试_断言假(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0)?;
    if a.为真() {
        return Err(运行时错误::新建("AssertionError", "断言失败：不是假"));
    }
    Ok(值::空)
}

/// 断言抛出某种异常。
pub(crate) fn 单元测试_断言抛出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 异常名称 = 字符串(&实参, 0)?;
    let f = 取实参(&实参, 1)?;
    let r = 虚拟机.调用值(&f, vec![], vec![]);
    match r {
        Ok(_) => Err(运行时错误::新建("AssertionError", format!("断言失败：应该抛出 {}，却没有抛", 异常名称))),
        Err(e) => {
            let 消息 = e.消息.clone();
            if !消息.contains(&异常名称) && !消息.contains(&异常名中文(&异常名称)) {
                return Err(运行时错误::新建(
                    "AssertionError",
                    format!("断言失败：期望 {}，却得到 {}", 异常名称, 消息),
                ));
            }
            Ok(值::空)
        }
    }
}

/// 英文异常名转中文名。
pub(crate) fn 异常名中文(英文值: &str) -> String {
    crate::语法规范::取中文别名(英文值).unwrap_or_else(|| 英文值.to_string())
}

/// 记录一次通过的断言。
pub(crate) fn 单元测试_计数(pass: bool) {
    单元测试状态.with(|s| {
        let mut 状态 = s.borrow_mut();
        if pass {
            状态.0 += 1;
        } else {
            状态.1 += 1;
        }
    });
}

thread_local! {
    static 单元测试状态: RefCell<(usize, usize)> = RefCell::new((0, 0));
}

/// 测试用例：注册一个测试函数并立刻运行。
pub(crate) fn 单元测试_用例(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0)?;
    let r = 虚拟机.调用值(&f, vec![], vec![]);
    match r {
        Ok(_) => {
            单元测试_计数(true);
            Ok(值::空)
        }
        Err(e) => {
            单元测试_计数(false);
            Err(e)
        }
    }
}

/// 测试用例：注册一个测试函数（不立即运行）。
pub(crate) fn 单元测试_套件(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚拟机;
    let _ = 实参;
    Ok(值::空)
}

/// 断言统计。
pub(crate) fn 单元测试_结果计数(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let (ok, bad) = 单元测试状态.with(|s| *s.borrow());
    Ok(列表值(vec![值::整数(ok as i64), 值::整数(bad as i64)]))
}

/// 重置断言统计。
pub(crate) fn 单元测试_重置(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    单元测试状态.with(|s| *s.borrow_mut() = (0, 0));
    Ok(值::空)
}

/// 单元测试模块。
pub(crate) fn 建单元测试() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("断言相等", "assertEqual", 单元测试_断言相等)
        .函数("断言不等", "assertNotEqual", 单元测试_断言不等)
        .函数("断言为真", "assertTrue", 单元测试_断言真)
        .函数("断言为假", "assertFalse", 单元测试_断言假)
        .函数("断言抛出", "assertRaises", 单元测试_断言抛出)
        .函数("测试用例", "TestCase", 单元测试_用例)
        .函数("测试集", "TestSuite", 单元测试_套件)
        .函数("统计", "count", 单元测试_结果计数)
        .函数("重置", "reset", 单元测试_重置);
    b.完成("单元测试")
}
