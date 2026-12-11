use super::*;

pub(crate) fn 类型错误(消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", 消息.into())
}

pub(crate) fn 取实参<'a>(实参: &'a [值], i: usize, 英文值: &str) -> Result<&'a 值, 运行时错误> {
    实参.get(i)
        .ok_or_else(|| 类型错误(format!("{}() 缺少第 {} 个参数", 英文值, i + 1)))
}

pub(crate) fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

/// 遍历一个值（供内建函数使用）。
pub(crate) fn 逐项(虚机: &mut 虚拟机, v: &值) -> Result<Vec<值>, 运行时错误> {
    虚机.迭代为列表(v)
}

/// 注册一个内建函数（中文名 + 英文名）。
pub(crate) fn 注册函数(
    map: &mut HashMap<String, 值>,
    中文值2: &str,
    英文值: &str,
    函数体: 原生函数,
) {
    crate::语法规范::登记中文别名(英文值, 中文值2);
    let v = 值::内建(内建函数对象::新建(中文值2, 英文值, 函数体, ""));
    map.entry(中文值2.to_string()).or_insert(v);
}

/// 注册一个类型对象（中文名 + 英文名）。
pub(crate) fn 注册类型(map: &mut HashMap<String, 值>, 中文值2: &str, 英文值: &str, t: &Rc<crate::类型对象::类型对象>) {
    crate::语法规范::登记中文别名(英文值, 中文值2);
    let v = 值::类型(t.clone());
    map.entry(中文值2.to_string()).or_insert(v);
}

/// 把内建函数与内建类型装入 `vm.解释器.内建表`。
pub fn 安装(虚机: &mut 虚拟机) -> Result<(), 运行时错误> {
    crate::语法规范::植入中文别名();
    let 基础表: Rc<内建类型表> = 虚机.解释器.内建类型表.clone();
    let mut b: HashMap<String, 值> = HashMap::new();

    // —— 内建函数 ——
    注册函数(&mut b, "打印", "print", 打印);
    注册函数(&mut b, "长度", "len", 长度);
    注册函数(&mut b, "范围", "range", 范围);
    注册函数(&mut b, "输入", "input", 输入);
    注册函数(&mut b, "是否实例", "isinstance", 是否实例);
    注册函数(&mut b, "属性", "property", 属性);
    注册函数(&mut b, "类方法", "classmethod", 类方法);
    注册函数(&mut b, "静态方法", "staticmethod", 静态方法);
    注册函数(&mut b, "是否子类", "issubclass", 是否子类);
    注册函数(&mut b, "绝对值", "abs", 绝对值);
    注册函数(&mut b, "最大", "max", 最大值);
    注册函数(&mut b, "最小", "min", 最小值);
    注册函数(&mut b, "求和", "sum", 求和);
    注册函数(&mut b, "排序", "sorted", 排序);
    注册函数(&mut b, "枚举", "enumerate", 枚举);
    注册函数(&mut b, "压缩", "zip", 压缩);
    注册函数(&mut b, "映射", "map", 映射);
    注册函数(&mut b, "过滤", "filter", 过滤);
    注册函数(&mut b, "反转", "reversed", 反转);
    注册函数(&mut b, "全局变量", "globals", 全局变量);
    注册函数(&mut b, "局部", "局部", 局部变量);
    注册函数(&mut b, "局部变量", "locals", 局部变量);
    注册函数(&mut b, "目录", "dir", 目录);
    注册函数(&mut b, "属性列表", "dir", 属性列表);
    注册函数(&mut b, "注解", "__annotations__", 注解);
    注册函数(&mut b, "注解记录", "__record_annotation__", 注解记录);
    注册函数(&mut b, "可调用", "callable", 可调用);
    注册函数(&mut b, "码位", "ord", 码位);
    注册函数(&mut b, "求值", "eval", 求值);
    注册函数(&mut b, "执行", "exec", 执行);
    注册函数(&mut b, "变量", "vars", 变量);
    注册函数(&mut b, "商余", "divmod", 商余);
    注册函数(&mut b, "幂", "pow", 幂);
    注册函数(&mut b, "格式", "format", 格式化);
    注册类型(&mut b, "切片", "slice", &基础表.切片类型);
    注册函数(&mut b, "标识", "id", 标识);
    注册函数(&mut b, "全部", "all", 全部为真);
    注册函数(&mut b, "任意", "any", 任一为真);
    注册函数(&mut b, "表示", "repr", 表示);
    注册函数(&mut b, "迭代", "iter", 迭代器);
    注册函数(&mut b, "下一个", "next", 下一项);
    注册函数(&mut b, "序号", "ord", 字符转码点);
    注册函数(&mut b, "字符", "chr", 码点转字符);
    注册函数(&mut b, "舍入", "round", 舍入);
    注册函数(&mut b, "哈希", "hash", 哈希值);
    注册函数(&mut b, "调用", "is_callable", 是否可调用);
    注册函数(&mut b, "ASCII表示", "ascii", ASCII表示);
    注册函数(&mut b, "获取属性", "getattr", 取属性);
    注册函数(&mut b, "设置属性", "setattr", 设属性);
    注册函数(&mut b, "有属性", "hasattr", 有属性);
    注册函数(&mut b, "取属性", "getattr", 取属性);
    注册函数(&mut b, "删除属性", "delattr", 删属性);
    注册函数(&mut b, "十六进制文本", "hex", 取十六进制文本);
    注册函数(&mut b, "八进制文本", "oct", 取八进制文本);
    注册函数(&mut b, "二进制文本", "bin", 取二进制文本);
    注册函数(&mut b, "打开", "open", 打开);
    注册函数(&mut b, "退出", "exit", 退出);
    注册函数(&mut b, "退出解释器", "quit", 退出);
    注册函数(&mut b, "帮助", "help", 帮助);
    注册函数(&mut b, "断点", "breakpoint", 断点);
    注册函数(&mut b, "垃圾回收", "collect", 回收);
    // —— 事件循环 ——
    注册函数(&mut b, "睡眠", "sleep", 睡眠);
    注册函数(&mut b, "运行", "run", 运行);
    注册函数(&mut b, "创建任务", "create_task", 创建任务);
    注册函数(&mut b, "新建未来", "new_future", 新建未来);
    注册函数(&mut b, "完成", "complete", 完成未来);

    // —— 内建类型（中文名 + 英文名）——
    // 注意：`整数`/`文本` 这些名字**只**绑类型对象，调用时由 `虚拟机::实例化`
    // 负责转换。注册用的是 `or_insert`（先到先得），所以这里不能再有同名的
    // `注册函数`，否则类型名会被转换函数占住，`是否实例(x, 整数)` 就会报错。
    注册类型(&mut b, "对象", "object", &基础表.对象类型);
    注册类型(&mut b, "整数", "int", &基础表.整数类型);
    注册类型(&mut b, "浮点数", "float", &基础表.浮点类型);
    注册类型(&mut b, "复数", "complex", &基础表.复数类型);
    注册类型(&mut b, "分数", "fractions", &基础表.分数类型);
    注册类型(&mut b, "十进制", "decimal", &基础表.十进制类型);
    注册类型(&mut b, "内存视图", "memoryview", &基础表.内存视图类型);
    注册类型(&mut b, "布尔值", "bool", &基础表.布尔类型);
    注册类型(&mut b, "文本", "str", &基础表.文本类型);
    注册类型(&mut b, "字节串", "bytes", &基础表.字节串类型);
    注册类型(&mut b, "字节数组", "bytearray", &基础表.字节数组类型);
    注册类型(&mut b, "列表", "list", &基础表.列表类型);
    注册类型(&mut b, "元组", "tuple", &基础表.元组类型);
    注册类型(&mut b, "字典", "dict", &基础表.字典类型);
    注册类型(&mut b, "集合", "set", &基础表.集合类型);
    注册类型(&mut b, "冻结集合", "frozenset", &基础表.冻结集合类型);
    注册类型(&mut b, "类型", "type", &基础表.类型类型);
    注册类型(&mut b, "函数", "function", &基础表.函数类型);
    注册类型(&mut b, "模块", "module", &基础表.模块类型);

    // —— 建类与建实例的默认实现 ——
    // `类型.__新建__` 既处理 `类型(x)`，也处理 `类 名(...)` 的类创建；
    // `对象.__新建__` 是所有普通类的默认实例构造。
    let 类型标记 = 基础表.类型类型.clone();
    {
        let new = 按格式("__新建__", "__new__", 类型新建);
        类型标记.设成员("__新建__", new.clone());
        let 初始值 = 按格式("__初始化__", "__init__", 类型初始化);
        类型标记.设成员("__初始化__", 初始值.clone());
    }
    类型标记.槽位表.borrow_mut().填充(&类型标记);
    let 对象值临时值 = 基础表.对象类型.clone();
    {
        let new = 按格式("__新建__", "__new__", 对象新建);
        对象值临时值.设成员("__新建__", new.clone());
        let 钩子 = 按格式("__初始化子类__", "__init_subclass__", 对象初始化子类);
        对象值临时值.设成员("__初始化子类__", 钩子.clone());
    }
    对象值临时值.槽位表.borrow_mut().填充(&对象值临时值);

    // —— 常量 ——
    b.insert("真".to_string(), 值::布尔(true));
    b.insert("假".to_string(), 值::布尔(false));
    b.insert("空".to_string(), 值::空);
    b.insert("未实现".to_string(), 值::未实现);

    // —— 异常类型（中文名与英文名指向同一类型对象）——
    for 英文值 in 虚机.解释器.异常项.名字表() {
        if let Some(t) = 虚机.解释器.异常项.取(&英文值) {
            let 中文值2 = crate::语法规范::异常中文名(&英文值)
                .map(|s| s.to_string())
                .unwrap_or_else(|| 英文值.clone());
            b.entry(中文值2).or_insert_with(|| 值::类型(t.clone()));
        }
    }

    // —— 模块自身的元信息 ——
    b.insert("__名称__".to_string(), 文本值("内建"));

    // —— 描述符与 super ——
    let 对象类型2 = 基础表.对象类型.clone();
    let mut 属性字典: HashMap<String, 值> = HashMap::new();
    for (中文值2, 英文值, f) in [
        ("__获取描述器__", "__get__", 属性取 as crate::值模块::原生函数),
        ("__设置描述器__", "__set__", 属性设 as crate::值模块::原生函数),
        ("__删除描述器__", "__delete__", 属性删除 as crate::值模块::原生函数),
        ("获取器", "getter", 属性取器 as crate::值模块::原生函数),
        ("设置器", "setter", 属性设器 as crate::值模块::原生函数),
        ("删除器", "deleter", 属性删器 as crate::值模块::原生函数),
    ] {
        属性字典.insert(中文值2.to_string(), 按格式(中文值2, 英文值, f));
    }
    let 属性类型 = crate::类型对象::新建类型(
        "属性",
        std::slice::from_ref(&对象类型2),
        属性字典,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    注册类型(&mut b, "属性", "property", &属性类型);

    let mut 类方法字典: HashMap<String, 值> = HashMap::new();
    for (中文值2, 英文值, f) in [
        ("__获取描述器__", "__get__", 类方法取 as crate::值模块::原生函数),
    ] {
        类方法字典.insert(中文值2.to_string(), 按格式(中文值2, 英文值, f));
    }
    let 类方法类型 = crate::类型对象::新建类型(
        "类方法",
        std::slice::from_ref(&对象类型2),
        类方法字典,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    注册类型(&mut b, "类方法", "classmethod", &类方法类型);

    let mut 静态方法字典: HashMap<String, 值> = HashMap::new();
    for (中文值2, 英文值, f) in [
        ("__获取描述器__", "__get__", 静态方法取 as crate::值模块::原生函数),
    ] {
        静态方法字典.insert(中文值2.to_string(), 按格式(中文值2, 英文值, f));
    }
    let 静态方法类型 = crate::类型对象::新建类型(
        "静态方法",
        std::slice::from_ref(&对象类型2),
        静态方法字典,
        crate::类型对象::类型种类::对象,
        false,
    )?;
    注册类型(&mut b, "静态方法", "staticmethod", &静态方法类型);
    注册类型(&mut b, "回溯", "traceback", &基础表.回溯类型);
    注册类型(&mut b, "帧", "frame", &基础表.帧类型);

    let 超级类型 = crate::类型对象::新建类型(
        "超级",
        std::slice::from_ref(&对象类型2),
        HashMap::new(),
        crate::类型对象::类型种类::对象,
        false,
    )?;
    // 注意：`超级` 这个名字绑给**函数**而不是类型 —— 类型注册在先会把它占住，
    // 于是 `超级()` 变成 `实例化`，拿不到当前帧的定义类。
    // 用一个内部名字记下类型对象，`父类型` 要用它当实例的类。
    b.insert("__超级类型__".to_string(), 值::类型(超级类型.clone()));
    注册函数(&mut b, "超级", "super", 父类型);

    *虚机.解释器.内建表.borrow_mut() = b;
    // 用源语言写的内建模块：启动时执行一遍，登记成模块对象。
    虚机.安装源模块("异常组", include_str!("异常组.y"))?;
    Ok(())
}

/// `垃圾回收()`：强制做一次循环垃圾回收。
///
/// 可选参数是自动回收的阈值（0 = 每次自动触发都关闭自动回收），
/// 返回这次清掉的对象数。
/// `睡眠(秒)` —— 返回一个「到点就完成」的未来。
///
/// 在任务里 `等待 睡眠(0.05)` 会真正挂起，把 CPU 让给别的任务；
/// 不在任务里等待它，循环也会按时把它完成。
pub(crate) fn 睡眠(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 秒集 = match 实参.first() {
        Some(v) => match v.取数值() {
            Some(n) => n.取浮点(),
            None => {
                return Err(虚机.构造运行时错误(
                    "TypeError",
                    format!("睡眠 需要数字，得到 {}", v.类型名()),
                ))
            }
        },
        None => 0.0,
    };
    if 秒集.is_nan() || 秒集 < 0.0 {
        return Err(虚机.构造运行时错误("ValueError", "睡眠 的秒数不能是负数或 NaN"));
    }
    let 截止时间 = std::time::Instant::now() + std::time::Duration::from_secs_f64(秒集);
    let f = crate::事件循环::未来对象::待定(crate::事件循环::待办操作::睡眠(截止时间));
    // 任务运行期间 `vm.线程.事件循环` 正被借出去跑，先暂存，循环下一步会收走。
    虚机.线程.待定定时器.push((截止时间, f.clone()));
    Ok(值::未来(f))
}

/// `运行(协程)` —— 提交一个任务，跑到底，返回它的返回值。
pub(crate) fn 运行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 协程值 = match 实参.first() {
        Some(值::生成器(g)) if g.borrow().是协程 => g.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("运行 需要一个协程（异步定义的函数），得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "运行 需要一个协程")),
    };
    let 句柄 = 虚机.线程.事件循环.提交(&协程值)?;
    // 循环需要 `&mut 虚拟机`，而它自己也是 `虚拟机` 的字段 —— 先搬出来再还给回去。
    let mut 低位指针 = std::mem::take(&mut 虚机.线程.事件循环);
    let r = 低位指针.运行(虚机);
    虚机.线程.事件循环 = 低位指针;
    r?;
    let 输出 = 句柄.borrow().结果();
    Ok(输出.unwrap_or(值::空))
}

/// `创建任务(协程)` —— 提交一个任务但**不**等它，返回一个代表它的未来。
pub(crate) fn 创建任务(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 协程值 = match 实参.first() {
        Some(值::生成器(g)) if g.borrow().是协程 => g.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("创建任务 需要一个协程，得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "创建任务 需要一个协程")),
    };
    let 句柄 = crate::事件循环::未来对象::待定(crate::事件循环::待办操作::手动);
    虚机.线程.待定提交.push((协程值, 句柄.clone()));
    Ok(值::未来(句柄))
}

/// `新建未来()` —— 一个手工完成的未来（配合 `完成()` 用）。
pub(crate) fn 新建未来(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    Ok(值::未来(crate::事件循环::未来对象::待定(
        crate::事件循环::待办操作::手动,
    )))
}

/// `完成(未来, 值)` —— 把未来置成就绪，并唤醒等它的任务。
pub(crate) fn 完成未来(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = match 实参.first() {
        Some(值::未来(f)) => f.clone(),
        Some(其他) => {
            return Err(虚机.构造运行时错误(
                "TypeError",
                format!("完成 需要未来对象，得到 {}", 其他.类型名()),
            ))
        }
        None => return Err(虚机.构造运行时错误("TypeError", "完成 需要一个未来对象")),
    };
    let v = 实参.get(1).cloned().unwrap_or(值::空);
    let 等待集 = f.borrow_mut().完成(v);
    虚机.线程.待定唤醒.extend(等待集);
    Ok(值::空)
}

pub(crate) fn 回收(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(值::整数(t)) = 实参.first() {
        let t = *t;
        crate::回收器::配置(t > 0, if t > 0 { t as usize } else { 0 });
    }
    let n = 虚机.回收垃圾();
    Ok(值::整数(n as i64))
}

/// `打印(值, …)` —— 关键字：`分隔=`（sep）、`结束=`（end）、`文件=`（file）、`刷新=`（flush）。
///
/// 与 CPython 的 `print` 一一对应：`打印(1, 2, 结束="")` 就是 `print(1, 2, end="")`。
pub(crate) fn 打印(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚机);
    let 分隔符 = match 关键字.get("分隔") {
        Some(v) => 虚机.转文本(v)?,
        None => " ".to_string(),
    };
    let 结束 = match 关键字.get("结束") {
        Some(v) => 虚机.转文本(v)?,
        None => "\n".to_string(),
    };
    let mut 片段: Vec<String> = Vec::with_capacity(实参.len());
    for a in &实参 {
        片段.push(虚机.转文本(a)?);
    }
    let 全文 = format!("{}{}", 片段.join(&分隔符), 结束);
    match 关键字.get("文件").cloned() {
        None | Some(值::空) => {
            print!("{}", 全文);
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
        Some(文件对象) => {
            // 写到文件对象：调用它的「写」方法。
            let 写 = 虚机.取属性(&文件对象, "写")?;
            虚机.调用值(&写, vec![文本值(全文)], vec![])?;
            if matches!(关键字.get("刷新"), Some(值::布尔(true))) {
                if let Ok(刷新) = 虚机.取属性(&文件对象, "刷新") {
                    let _ = 虚机.调用值(&刷新, vec![], vec![]);
                }
            }
        }
    }
    Ok(值::空)
}

pub(crate) fn 输入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = crate::内建形参::取走(虚机);
    let 提示值 = if let Some(p) = 实参.first() {
        虚机.转文本(p)?
    } else if let Some(v) = 关键字.get("提示") {
        虚机.转文本(v)?
    } else {
        String::new()
    };
    print!("{}", 提示值);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut 行 = String::new();
    match std::io::stdin().read_line(&mut 行) {
        Ok(0) => Err(运行时错误::新建("EOFError", "输入：读到文件末尾")),
        Ok(_) => {
            while 行.ends_with('\n') || 行.ends_with('\r') {
                行.pop();
            }
            Ok(文本值(行))
        }
        Err(e) => Err(运行时错误::新建("OSError", format!("输入失败：{}", e))),
    }
}

pub(crate) fn 长度(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "len")?;
    let r = match v {
        // 惰性范围的长度用算术算出来，不materialize。
        值::迭代器(迭代项) => {
            let 借用值 = 迭代项.borrow();
            match 借用值.来源 {
                crate::值模块::迭代来源::范围 { 当前值, 结束, step } => {
                    范围长度(当前值, 结束, step)
                }
                _ => return Err(类型错误("长度()：迭代器没有长度")),
            }
        }
        值::文本(s) => s.chars().count() as i64,
        值::字节串(b) => b.len() as i64,
        值::字节数组(b) => b.borrow().len() as i64,
        值::内存视图(m) => m.长度() as i64,
        值::列表(l) => l.borrow().len() as i64,
        值::元组(t) => t.len() as i64,
        值::字典(d) => d.borrow().长度() as i64,
        值::字典视图(d, _) => d.borrow().长度() as i64,
        值::集合(s) => s.borrow().长度() as i64,
        值::冻结集合(s) => s.len() as i64,
        值::实例(i) => {
            let t = i.borrow().所属类.clone();
            match t.查特殊方法("__长度__", "__len__") {
                Some(f) => {
                    let r = 虚机.调用值(&f, vec![v.clone()], vec![])?;
                    match r {
                        值::整数(n) => n,
                        _ => return Err(类型错误("长度：__长度__ 应当返回整数")),
                    }
                }
                None => return Err(类型错误("长度：对象不支持长度")),
            }
        }
        其他 => return Err(类型错误(format!("长度：不支持「{}」", 其他.类型名()))),
    };
    Ok(值::整数(r))
}

/// 惰性范围的元素个数（不materialize）。
pub(crate) fn 范围长度(起点: i64, 停止值: i64, step: i64) -> i64 {
    if step > 0 {
        if 停止值 <= 起点 { 0 } else { (停止值 - 起点 + step - 1) / step }
    } else {
        if 停止值 >= 起点 { 0 } else { (起点 - 停止值 + (-step) - 1) / (-step) }
    }
}

pub(crate) fn 范围(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 关键字：`起始=`（start）、`停止=`（stop）、`步长=`（step），与 CPython 一致。
    let 关键字 = crate::内建形参::取走(虚机);
    let n = 实参.len();
    if n == 0 && 关键字.is_empty() {
        return Err(类型错误("范围() 至少需要一个参数"));
    }
    let get = |i: usize| -> Option<i64> {
        match &实参[i] {
            值::整数(x) => Some(*x),
            值::布尔(x) => Some(*x as i64),
            值::浮点(f) => Some(*f as i64),
            _ => None,
        }
    };
    // 位置槽位随实参个数变：一个实参是「停止」，两个是「起始/停止」，三个才是「起始/停止/步长」。
    // 关键字只在对应槽没有位置值时生效；两边都给就是「给多了值」（跟 CPython 一样报错）。
    let 关键字取 = |名: &str, 槽: Option<usize>, 缺省: i64| -> Result<i64, 运行时错误> {
        let 位置值 = match 槽 {
            Some(i) if i < n => get(i),
            _ => None,
        };
        let 关键字值 = 关键字.get(名).and_then(|v| match v {
            值::整数(x) => Some(*x),
            值::布尔(x) => Some(*x as i64),
            值::浮点(f) => Some(*f as i64),
            _ => None,
        });
        match (位置值, 关键字值) {
            (Some(_), Some(_)) => Err(类型错误(format!("范围() 参数 “{}” 给多了值", 名))),
            (Some(v), None) => Ok(v),
            (None, Some(v)) => Ok(v),
            (None, None) => Ok(缺省),
        }
    };
    let (起点, 停止值, step) = match n {
        0 => (
            关键字取("起始", None, 0)?,
            关键字取("停止", None, 0)?,
            关键字取("步长", None, 1)?,
        ),
        1 => (
            关键字取("起始", None, 0)?,
            关键字取("停止", Some(0), 0)?,
            关键字取("步长", None, 1)?,
        ),
        2 => (
            关键字取("起始", Some(0), 0)?,
            关键字取("停止", Some(1), 0)?,
            关键字取("步长", None, 1)?,
        ),
        _ => (
            关键字取("起始", Some(0), 0)?,
            关键字取("停止", Some(1), 0)?,
            关键字取("步长", Some(2), 1)?,
        ),
    };
    if step == 0 {
        return Err(运行时错误::新建("ValueError", "范围：步长不能为零"));
    }
    // 惰性：只记下边界，不预先造出元素。
    // `范围(10 ** 9)` 因此是常数级内存，和 CPython 的 `range` 一致。
    Ok(值::迭代器(Rc::new(RefCell::new(crate::值模块::迭代器对象 {
        来源: crate::值模块::迭代来源::范围 {
            当前值: 起点,
            结束: 停止值,
            step,
        },
    }))))
}

pub(crate) fn 列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::新建列表(项目))
}

pub(crate) fn 元组(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::元组(Rc::new(项目)))
}

pub(crate) fn 字典(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    if let Some(v) = 实参.first() {
        match v {
            值::字典(其他) => {
                for (k, v) in 其他.borrow().项() {
                    d.插入(k, v);
                }
            }
            _ => {
                let 项目 = 逐项(虚机, v)?;
                for 迭代项 in 项目 {
                    let 对 = 逐项(虚机, &迭代项)?;
                    if 对.len() != 2 {
                        return Err(运行时错误::新建("ValueError", "字典()：元素不是键值对"));
                    }
                    d.插入(对[0].clone(), 对[1].clone());
                }
            }
        }
    }
    Ok(值::新建字典(d))
}

pub(crate) fn 集合(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 输出: Vec<值> = Vec::new();
    if let Some(v) = 实参.first() {
        for 迭代项 in 逐项(虚机, v)? {
            if !输出.contains(&迭代项) {
                输出.push(迭代项);
            }
        }
    }
    Ok(值::新建集合(输出))
}

/// `类型.__新建__`：单参数时返回类型；三个参数时创建类。
///
/// 兼容两种写法：`超级().__新建__(名, 基, 命名空间)`（方法式，3 个实参），
/// 以及 CPython 惯例 `超级().__新建__(本元类, 名, 基, 命名空间)`（4 个实参）。
pub(crate) fn 类型新建(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() == 2 {
        return Ok(值::类型(虚机.类型(&实参[1])));
    }
    let (类, rest) = match 实参.len() {
        4 => (实参[0].clone(), &实参[1..]),
        5 => (实参[1].clone(), &实参[2..]),
        _ => {
            return Err(类型错误(
                "类型.__新建__() 需要 3 个参数：名字、基类元组、命名空间",
            ))
        }
    };
    let 类 = match 类 {
        值::类型(t) => t,
        _ => return Err(类型错误("类型.__新建__() 的第一个参数必须是类型")),
    };
    let 关键字实参 = std::mem::take(&mut 虚机.线程.待定关键字);
    虚机.创建类值(&类, rest, &关键字实参)
}

/// `类型.__初始化__`：类创建完成后什么也不做（占位，供元类 `超级()` 链使用）。
pub(crate) fn 类型初始化(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

/// `对象.__初始化子类__`：默认实现不接受任何类关键字，与 CPython 一致。
pub(crate) fn 对象初始化子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    if !关键字.is_empty() {
        return Err(类型错误("对象.__初始化子类__() 不接受关键字参数"));
    }
    let _ = 实参;
    Ok(值::空)
}

/// `对象.__新建__`：造一个空实例。
pub(crate) fn 对象新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 类 = match 实参.first() {
        Some(值::类型(t)) => t.clone(),
        _ => return Err(类型错误("对象.__新建__() 的第一个参数必须是类型")),
    };
    Ok(值::新建实例(crate::值模块::实例 {
        所属类: 类,
        字典字段: RefCell::new(crate::快速表::转换(HashMap::new())),
        载荷: RefCell::new(None),
    }))
}

pub(crate) fn 取类型(v: &值) -> Option<Rc<crate::类型对象::类型对象>> {
    match v {
        值::类型(t) => Some(t.clone()),
        _ => None,
    }
}

pub(crate) fn 是否实例(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "isinstance")?;
    let 类 = 取实参(&实参, 1, "isinstance")?;
    let 目标集: Vec<Rc<crate::类型对象::类型对象>> = match 类 {
        值::元组(t) => t.iter().filter_map(取类型).collect(),
        其他 => match 取类型(其他) {
            Some(t) => vec![t],
            None => return Err(类型错误("isinstance()：第二个参数必须是类型或类型元组")),
        },
    };
    // CPython 里 `bool` 是 `int` 的子类：`isinstance(True, int)` 为真。
    if matches!(对象, 值::布尔(_)) {
        let 整数类型 = 虚机.类型(&值::整数(0));
        if 目标集.iter().any(|t| Rc::ptr_eq(t, &整数类型)) {
            return Ok(值::布尔(true));
        }
    }
    let 实际值 = 虚机.类型(对象);
    for t in &目标集 {
        if Rc::ptr_eq(&实际值, t)
            || 实际值
                .方法解析顺序
                .borrow()
                .iter()
                .any(|x| Rc::ptr_eq(x, t))
        {
            return Ok(值::布尔(true));
        }
    }
    Ok(值::布尔(false))
}

pub(crate) fn 是否子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0, "issubclass")?;
    let b = 取实参(&实参, 1, "issubclass")?;
    let ta = match 取类型(a) {
        Some(x) => x,
        None => return Err(类型错误("issubclass()：第一个参数必须是类型")),
    };
    let 目标集: Vec<Rc<crate::类型对象::类型对象>> = match b {
        值::元组(t) => {
            let mut 集 = Vec::new();
            for 项 in t.iter() {
                match 取类型(项) {
                    Some(x) => 集.push(x),
                    None => return Err(类型错误("issubclass()：第二个参数必须是类型或类型元组")),
                }
            }
            集
        }
        其他 => match 取类型(其他) {
            Some(x) => vec![x],
            None => return Err(类型错误("issubclass()：第二个参数必须是类型或类型元组")),
        },
    };
    // CPython 里 `bool` 是 `int` 的子类：`issubclass(bool, int)` 为真。
    let 布尔类型 = 虚机.类型(&值::布尔(false));
    let 整数类型 = 虚机.类型(&值::整数(0));
    if Rc::ptr_eq(&ta, &布尔类型) && 目标集.iter().any(|t| Rc::ptr_eq(t, &整数类型)) {
        return Ok(值::布尔(true));
    }
    Ok(值::布尔(目标集.iter().any(|tb| {
        Rc::ptr_eq(&ta, tb) || ta.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, tb))
    })))
}

pub(crate) fn 是否可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let v = 取实参(&实参, 0, "callable")?;
    let 成功值 = matches!(
        v,
        值::函数(_) | 值::内建(_) | 值::绑定方法(_) | 值::类型(_)
    ) || matches!(v, 值::实例(i) if i.borrow().所属类.查特殊方法("__调用__", "__call__").is_some());
    Ok(值::布尔(成功值))
}

pub(crate) fn 绝对值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "abs")?;
    match v {
        值::整数(n) => Ok(值::整数(n.abs())),
        值::浮点(f) => Ok(值::浮点(f.abs())),
        值::复数(re, im) => Ok(值::浮点(re.hypot(*im))),
        值::大整数(b) => Ok(if b.负 { 值::自动整数(b.取负()) } else { 值::大整数(b.clone()) }),
        值::布尔(b) => Ok(值::整数(if *b { 1 } else { 0 })),
        值::实例(_) => {
            let t = 虚机.类型(v);
            match t.查特殊方法("__绝对值__", "__abs__") {
                Some(f) => 虚机.调用值(&f, vec![v.clone()], vec![]),
                None => Err(类型错误("绝对值()：对象不支持")),
            }
        }
        其他 => Err(类型错误(format!("绝对值()：不支持「{}」", 其他.类型名()))),
    }
}

/// 收集 `最大`/`最小` 的比较对象。
pub(crate) fn 收集候选(虚机: &mut 虚拟机, 实参: &[值]) -> Result<Vec<值>, 运行时错误> {
    if 实参.len() == 1 {
        逐项(虚机, &实参[0])
    } else {
        Ok(实参.to_vec())
    }
}

pub(crate) fn 取极值(虚机: &mut 虚拟机, 实参: Vec<值>, want_max: bool, 英文值: &str) -> Result<值, 运行时错误> {
    let 候选集 = 收集候选(虚机, &实参)?;
    // 关键字 `键=`/`key=`（先映射再比较）与 `默认=`/`default=`（空序列时的返回值）。
    let 关键字 = std::mem::take(&mut 虚机.线程.待定关键字);
    let mut 键值: Option<值> = None;
    let mut 默认值: Option<值> = None;
    for (k, v) in 关键字 {
        match k.as_str() {
            "键" | "key" => 键值 = Some(v),
            "默认" | "default" => 默认值 = Some(v),
            _ => return Err(类型错误(format!("{}() 不支持关键字参数 “{}”", 英文值, k))),
        }
    }
    if 候选集.is_empty() {
        if let Some(d) = 默认值 {
            return Ok(d);
        }
        return Err(运行时错误::新建(
            "ValueError",
            format!("{}()：参数为空", 英文值),
        ));
    }
    let 键函数 = |虚机: &mut 虚拟机, v: &值| -> Result<值, 运行时错误> {
        match &键值 {
            Some(f) => 虚机.调用值(f, vec![v.clone()], vec![]),
            None => Ok(v.clone()),
        }
    };
    let mut 最优值 = 候选集[0].clone();
    let mut 最优值键值 = 键函数(虚机, &最优值)?;
    for c in 候选集.iter().skip(1) {
        let 检查值 = 键函数(虚机, c)?;
        let 操作 = if want_max { 比较运算::大于 } else { 比较运算::小于 };
        if 虚机.比较(操作, &检查值, &最优值键值)?.为真() {
            最优值 = c.clone();
            最优值键值 = 检查值;
        }
    }
    Ok(最优值)
}

pub(crate) fn 最大值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, true, "max")
}

pub(crate) fn 最小值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, false, "min")
}
