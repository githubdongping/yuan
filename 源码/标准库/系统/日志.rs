// -- 日志（logging 的轻量子集） ------------------------------------------

/// 日志记录器：保存级别与已写出的记录。
use super::*;
pub(crate) fn 日志_取记录器(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名称 = if 实参.is_empty() {
        "根".to_string()
    } else {
        字符串(&实参, 0)?
    };
    // 记录器用一个简单的实例类，支持属性访问。
    let t = 日志_记录器类型(虚拟机)?;
    let mut 字段集: HashMap<String, 值> = HashMap::new();
    字段集.insert("名称".to_string(), 文本值(名称));
    字段集.insert("级别".to_string(), 值::整数(30));
    字段集.insert("记录".to_string(), 值::新建列表(日志_记录快照()));
    Ok(值::新建实例带字典(&t, 字段集))
}

/// 造（并缓存）记录器的类型。
pub(crate) fn 日志_记录器类型(虚拟机: &mut 虚拟机) -> Result<Rc<crate::类型对象::类型对象>, 运行时错误> {
    let mut d: HashMap<String, 值> = HashMap::new();
    d.insert(
        "记录".to_string(),
        值::内建(内建函数对象::新建("记录", "log", 日志_输出, "")),
    );
    let 基准 = 虚拟机.解释器.内建类型表.对象类型.clone();
    crate::类型对象::新建类型(
        "记录器",
        &[基准],
        d,
        crate::类型对象::类型种类::对象,
        false,
    )
}

/// 日志级别常量。
pub(crate) fn 建日志() -> 值 {
    let mut b = 模块构建器::新建();
    // 级别值与 CPython 一致（10/20/30/40/50）。
    b.值("调试", "DEBUG", 值::整数(10))
        .值("信息", "INFO", 值::整数(20))
        .值("警告", "WARNING", 值::整数(30))
        .值("错误", "ERROR", 值::整数(40))
        .值("严重", "CRITICAL", 值::整数(50))
        .函数("级别名", "getLevelName", 日志_级别名)
        .函数("取记录器", "getLogger", 日志_取记录器)
        .函数("配置", "basicConfig", 日志_基础配置);
    b.完成("日志")
}
