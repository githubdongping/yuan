/// 命名元组：造一个「元组」样的类型，带字段名。
///
/// CPython 的 `namedtuple` 用 `type` 现场造一个元组子类，字段可以
/// `点.甲` 访问。这里返回的是这个**类型**（`值::类型`），
/// 之后 `点(1, 2)` 就能造出带字段的元组实例。
use super::*;
pub(crate) fn 建命名元组(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = 字符串(&实参, 0)?;
    let 字段集: Vec<String> = match 实参.get(1) {
        Some(值::文本(s)) => s
            .split(|c: char| c == ',' || c == ' ')
            .map(|x| x.trim())
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string())
            .collect(),
        Some(值::列表(l)) => l
            .borrow()
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        Some(其他) => {
            return Err(文本错误(format!(
                "命名元组 的字段列表必须是文本或列表，得到「{}」",
                其他.类型名()
            )))
        }
        None => Vec::new(),
    };
    if 字段集.is_empty() {
        return Err(文本错误("命名元组 至少要有一个字段"));
    }
    // 字段名不能是关键字，否则 `点.字段` 会解析不出来。
    for f in &字段集 {
        if crate::语法规范::关键字自(f).is_some() {
            return Err(文本错误(format!("命名元组 的字段名 “{}” 是关键字", f)));
        }
    }
    let mut d: HashMap<String, 值> = HashMap::new();
    // 字段名存进类型字典，实例化时按它建实例。
    d.insert(
        "字段名".to_string(),
        值::新建列表(字段集.iter().map(|f| 文本值(f.clone())).collect()),
    );
    // 元组协议：取项、长度、迭代、表示都走元组语义。
    d.insert(
        "__获取项__".to_string(),
        值::内建(内建函数对象::新建("获取项", "getitem", 命名元组取项, "")),
    );
    d.insert(
        "__长度__".to_string(),
        值::内建(内建函数对象::新建("长度", "len", 命名元组长度, "")),
    );
    d.insert(
        "__迭代器__".to_string(),
        值::内建(内建函数对象::新建("迭代器", "迭代器", 命名元组迭代, "")),
    );
    d.insert(
        "__表示__".to_string(),
        值::内建(内建函数对象::新建("表示", "repr", 命名元组表示, "")),
    );
    d.insert(
        "__新建__".to_string(),
        值::内建(内建函数对象::新建("新建", "new", 命名元组新建, "")),
    );
    d.insert(
        "字段".to_string(),
        值::内建(内建函数对象::新建("字段", "fields", 命名元组字段, "")),
    );
    d.insert(
        "转字典".to_string(),
        值::内建(内建函数对象::新建("转字典", "asdict", 命名元组转字典, "")),
    );
    d.insert(
        "替换".to_string(),
        值::内建(内建函数对象::新建("替换", "replace", 命名元组替换, "")),
    );
    // 元组基类：命名元组仍然是元组。
    let 元组类型2 = 虚拟机.解释器.内建类型表.元组类型.clone();
    let t = crate::类型对象::新建类型(
        &名称,
        &[元组类型2],
        d,
        crate::类型对象::类型种类::元组,
        false,
    )?;
    Ok(值::类型(t))
}
