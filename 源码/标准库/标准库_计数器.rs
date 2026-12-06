// —— 集合工具（collections 的核心部分） ——

use super::*;
use crate::值模块::字典;

pub(crate) fn 取列表(a: &值, 英文值: &str) -> Result<Rc<RefCell<Vec<值>>>, 运行时错误> {
    match a {
        值::列表(l) => Ok(l.clone()),
        其他 => Err(文本错误(format!("{} 需要列表，得到「{}」", 英文值, 其他.类型名()))),
    }
}

pub(crate) fn 建计数器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 虚拟机.迭代为列表(&取实参(&实参, 0)?)?;
    let mut d = 字典::新建();
    for 迭代项 in 项目 {
        let n = match d.取(&迭代项) {
            Some(值::整数(n)) => *n + 1,
            _ => 1,
        };
        d.插入(迭代项, 值::整数(n));
    }
    Ok(值::新建字典(d))
}
