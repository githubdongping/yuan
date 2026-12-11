use super::*;
pub(crate) fn 美化打印_格式(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值项 = 取实参(&实参, 0)?;
    let 宽度 = 美化打印_宽度(&实参, 1)?;
    Ok(文本值(美化打印_排版(虚拟机, &值项, 宽度, 0)?))
}

pub(crate) fn 美化打印_美化(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 值项 = 取实参(&实参, 0)?;
    let 宽度 = 美化打印_宽度(&实参, 1)?;
    let s = 美化打印_排版(虚拟机, &值项, 宽度, 0)?;
    println!("{}", s);
    Ok(值::空)
}

pub(crate) fn 美化打印_排版(
    虚拟机: &mut 虚拟机,
    值项: &值,
    宽度: usize,
    层级: usize,
) -> Result<String, 运行时错误> {
    let 缩进 = 层级 * 4;
    let 一值2 = match 值项 {
        值::字典(字典值) => 美化打印_字典单行(虚拟机, 字典值)?,
        _ => 虚拟机.表示(值项)?,
    };
    if !一值2.contains('\n') && 一值2.chars().count() + 缩进 <= 宽度 {
        return Ok(一值2);
    }
    match 值项 {
        值::列表(项目) => {
            let 条目集值项 = 项目.borrow();
            if 条目集值项.is_empty() {
                return Ok("[]".to_string());
            }
            let mut s = String::from("[\n");
            for (i, 迭代项) in 条目集值项.iter().enumerate() {
                s.push_str(&" ".repeat((层级 + 1) * 4));
                s.push_str(&美化打印_排版(虚拟机, 迭代项, 宽度, 层级 + 1)?);
                if i + 1 < 条目集值项.len() {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(缩进));
            s.push(']');
            Ok(s)
        }
        值::元组(项目) => {
            if 项目.is_empty() {
                return Ok("()".to_string());
            }
            let mut s = String::from("(\n");
            for (i, 迭代项) in 项目.iter().enumerate() {
                s.push_str(&" ".repeat((层级 + 1) * 4));
                s.push_str(&美化打印_排版(虚拟机, 迭代项, 宽度, 层级 + 1)?);
                if i + 1 < 项目.len() || 项目.len() == 1 {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(缩进));
            s.push(')');
            Ok(s)
        }
        值::字典(字典值) => {
            let mut 对组 = 字典值.borrow().项();
            // 与 CPython 的 pprint 默认 `sort_dicts=真` 一致：按键的显示文本排序。
            let mut 带键值: Vec<(String, (值, 值))> = Vec::with_capacity(对组.len());
            for (k, 值项) in 对组.drain(..) {
                带键值.push((虚拟机.表示(&k)?, (k, 值项)));
            }
            带键值.sort_by(|a, b| a.0.cmp(&b.0));
            let 对组: Vec<(值, 值)> = 带键值.into_iter().map(|(_, 键值2)| 键值2).collect();
            if 对组.is_empty() {
                return Ok("{}".to_string());
            }
            let mut s = String::from("{\n");
            for (i, (k, 值项2)) in 对组.iter().enumerate() {
                s.push_str(&" ".repeat((层级 + 1) * 4));
                s.push_str(&虚拟机.表示(k)?);
                s.push_str(": ");
                s.push_str(&美化打印_排版(虚拟机, 值项2, 宽度, 层级 + 1)?);
                if i + 1 < 对组.len() {
                    s.push(',');
                }
                s.push('\n');
            }
            s.push_str(&" ".repeat(缩进));
            s.push('}');
            Ok(s)
        }
        _ => Ok(一值2),
    }
}

pub(crate) fn 美化打印_字典单行(
    虚拟机: &mut 虚拟机,
    字典值: &Rc<RefCell<crate::值模块::字典>>,
) -> Result<String, 运行时错误> {
    let mut 带键值: Vec<(String, (值, 值))> = Vec::new();
    for (k, v) in 字典值.borrow().项() {
        带键值.push((虚拟机.表示(&k)?, (k, v)));
    }
    带键值.sort_by(|a, b| a.0.cmp(&b.0));
    let mut s = String::from("{");
    for (i, (_, (k, v))) in 带键值.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&虚拟机.表示(k)?);
        s.push_str(": ");
        s.push_str(&虚拟机.表示(v)?);
    }
    s.push('}');
    Ok(s)
}

// ———————————————————————————————————————————————————————————
// 字符串常量（字符串 子集）
// ———————————————————————————————————————————————————————————

pub(crate) const 字符串标点: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";

pub(crate) fn 建字符串常量() -> 值 {
    let 数字集 = "0123456789";
    let 下界 = "abcdefghijklmnopqrstuvwxyz";
    let 上界 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let 字母集 = format!("{}{}", 下界, 上界);
    let 十六进制数字 = "0123456789abcdefABCDEF";
    let 八进制数字 = "01234567";
    let 空白集 = " \t\n\r\u{b}\u{c}";
    let 可打印 = format!("{}{}{}{}", 数字集, 字母集, 字符串标点, 空白集);
    let mut b = 模块构建器::新建();
    b.值("ascii小写", "ascii_lowercase", 文本值(下界))
        .值("ascii大写", "ascii_uppercase", 文本值(上界))
        .值("ascii字母", "ascii_letters", 文本值(字母集))
        .值("数字", "digits", 文本值(数字集))
        .值("十六进制数字", "hexdigits", 文本值(十六进制数字))
        .值("八进制数字", "octdigits", 文本值(八进制数字))
        .值("标点", "punctuation", 文本值(字符串标点))
        .值("空白", "whitespace", 文本值(空白集))
        .值("可打印", "printable", 文本值(可打印))
        .函数("首字母大写", "capwords", 首词大写);
    b.完成("字符串常量")
}

pub(crate) fn 首词大写(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 词集: Vec<String> = 文本错误
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = String::new();
                    s.extend(first.to_uppercase());
                    s.push_str(&chars.as_str().to_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect();
    Ok(文本值(词集.join(" ")))
}
