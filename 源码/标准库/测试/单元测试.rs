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
///
/// 与 CPython 的 `assertRaises` 对齐：
///
/// - 第一个参数可以是**异常类**（`断言抛出(值错误, 函数)`）、异常类的英文名
///   （`"ValueError"`）或中文名（`"值错误"`），也可以是它们的元组/列表；
/// - **按类型判定**，子类也算命中（`断言抛出(异常, 函数)` 接得住 `值错误`）；
///   不再拿错误消息文本去 `contains`（旧实现遇到消息里恰好有异常名就会误判）。
pub(crate) fn 单元测试_断言抛出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 期望 = 取实参(&实参, 0)?;
    let f = 取实参(&实参, 1)?;
    let 允许 = 期望异常类型(虚拟机, &期望)?;
    let 显示 = 异常显示名(&期望);
    match 虚拟机.调用值(&f, vec![], vec![]) {
        Ok(_) => Err(运行时错误::新建("AssertionError", format!("断言失败：应该抛出 {}，却没有抛", 显示))),
        Err(e) => {
            if 异常属于(虚拟机, &e, &允许) {
                Ok(值::空)
            } else {
                Err(运行时错误::新建(
                    "AssertionError",
                    format!("断言失败：期望 {}，却得到 {}：{}", 显示, 异常名中文(&e.异常类型), e.消息),
                ))
            }
        }
    }
}

/// 把「期望的异常」归一成类型对象列表（支持异常类 / 英文名 / 中文名 / 元组 / 列表）。
fn 期望异常类型(
    虚拟机: &虚拟机,
    期望: &值,
) -> Result<Vec<Rc<crate::类型对象::类型对象>>, 运行时错误> {
    match 期望 {
        值::类型(t) => Ok(vec![t.clone()]),
        值::文本(名) => {
            let 英文值 = 虚拟机.解释器.异常项.英文名(名.as_ref());
            match 虚拟机.解释器.异常项.取(&英文值) {
                Some(t) => Ok(vec![t.clone()]),
                None => Err(文本错误(&format!("断言抛出：不认识的异常类型 “{}”", 名))),
            }
        }
        值::元组(项) => 逐项归一(虚拟机, 项.iter()),
        值::列表(项) => 逐项归一(虚拟机, 项.borrow().iter()),
        _ => Err(文本错误(
            "断言抛出 的第一个参数必须是异常类型、异常名，或者它们的元组",
        )),
    }
}

fn 逐项归一<'a>(
    虚拟机: &虚拟机,
    项: impl Iterator<Item = &'a 值>,
) -> Result<Vec<Rc<crate::类型对象::类型对象>>, 运行时错误> {
    let mut 全部 = Vec::new();
    for v in 项 {
        全部.extend(期望异常类型(虚拟机, v)?);
    }
    Ok(全部)
}

/// 实际抛出的异常是否属于允许的类型之一（按 MRO 判子类）。
fn 异常属于(虚拟机: &虚拟机, 实得: &运行时错误, 允许: &[Rc<crate::类型对象::类型对象>]) -> bool {
    let 英文值 = 虚拟机.解释器.异常项.英文名(实得.异常类型.as_ref());
    match 虚拟机.解释器.异常项.取(&英文值) {
        Some(t) => {
            let 链 = t.方法解析顺序.borrow();
            允许
                .iter()
                .any(|期望| 链.iter().any(|候选| Rc::ptr_eq(候选, 期望)))
        }
        None => 允许
            .iter()
            .any(|期望| 期望.名称.borrow().as_str() == 实得.异常类型.as_ref()),
    }
}

/// 期望值的显示名（给断言失败消息用）。
fn 异常显示名(期望: &值) -> String {
    match 期望 {
        值::类型(t) => t.名称.borrow().clone(),
        值::文本(名) => 名.to_string(),
        _ => "异常".to_string(),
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

/// 测试集：收集多个测试函数，依次运行并统计。
///
/// 与 CPython 的 `TestSuite` 一致：**一个失败不影响后面的用例继续跑**。
/// 参数可以是若干函数，也可以是装着函数的列表/元组（`测试集([甲, 乙])`）。
/// 全部跑完后，若有失败，抛出**第一个**失败（方便 `统计()` 之外也能看出问题）。
pub(crate) fn 单元测试_套件(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 函数集: Vec<值> = Vec::new();
    for v in &实参 {
        match v {
            值::列表(项) => 函数集.extend(项.borrow().iter().cloned()),
            值::元组(项) => 函数集.extend(项.iter().cloned()),
            _ => 函数集.push(v.clone()),
        }
    }
    let mut 第一个错误: Option<运行时错误> = None;
    for f in 函数集 {
        虚拟机.调用值(&f, vec![], vec![])
            .map(|_| 单元测试_计数(true))
            .unwrap_or_else(|e| {
                单元测试_计数(false);
                if 第一个错误.is_none() {
                    第一个错误 = Some(e);
                }
            });
    }
    match 第一个错误 {
        Some(e) => Err(e),
        None => Ok(值::空),
    }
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
