//! 内建命名空间 —— 对应 CPython 的 `Python/bltinmodule.c`。
//!
//! 所有内建函数都以**中文名**为主名注册，同时登记英文别名；
//! 异常类型则同时登记中文名与英文名（两者指向同一个类型对象）。
//! 于是 `长度(x)` 与 `len(x)`、`捕获 值错误:` 与 `捕获 ValueError:`
//! 走的是同一条查找路径。

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use crate::语法树::比较运算;
use crate::内建类型::内建类型表;
use crate::错误::运行时错误;
use crate::类型对象::类型种类;
use crate::值模块::{内建函数对象, 实例, 原生函数, 字典, 值};
use crate::虚拟机::虚拟机;

// ———————————————————————————————————————————————————————————
// 小工具
// ———————————————————————————————————————————————————————————

fn 类型错误(消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", 消息.into())
}

fn 取实参<'a>(实参: &'a [值], i: usize, 英文值: &str) -> Result<&'a 值, 运行时错误> {
    实参.get(i)
        .ok_or_else(|| 类型错误(format!("{}() 缺少第 {} 个参数", 英文值, i + 1)))
}

fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

/// 遍历一个值（供内建函数使用）。
fn 逐项(虚机: &mut 虚拟机, v: &值) -> Result<Vec<值>, 运行时错误> {
    虚机.迭代为列表(v)
}

/// 注册一个内建函数（中文名 + 英文名）。
fn 注册函数(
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
fn 注册类型(map: &mut HashMap<String, 值>, 中文值2: &str, 英文值: &str, t: &Rc<crate::类型对象::类型对象>) {
    crate::语法规范::登记中文别名(英文值, 中文值2);
    let v = 值::类型(t.clone());
    map.entry(中文值2.to_string()).or_insert(v);
}

// ———————————————————————————————————————————————————————————
// 安装
// ———————————————————————————————————————————————————————————

/// 把内建函数与内建类型装入 `vm.内建表`。
pub fn 安装(虚机: &mut 虚拟机) -> Result<(), 运行时错误> {
    crate::语法规范::植入中文别名();
    let 基础表: Rc<内建类型表> = 虚机.内建类型表.clone();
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
    注册函数(&mut b, "局部变量", "局部", 局部变量);
    注册函数(&mut b, "目录", "dir", 目录);
    注册函数(&mut b, "属性列表", "dir", 属性列表);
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
    注册函数(&mut b, "迭代", "迭代器", 迭代器);
    注册函数(&mut b, "下一个", "next", 下一项);
    注册函数(&mut b, "序号", "ord", 字符转码点);
    注册函数(&mut b, "字符", "chr", 码点转字符);
    注册函数(&mut b, "舍入", "round", 舍入);
    注册函数(&mut b, "哈希", "hash", 哈希值);
    注册函数(&mut b, "调用", "callable", 是否可调用);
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
    注册类型(&mut b, "对象", "对象", &基础表.对象类型);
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
    注册类型(&mut b, "字典", "字典", &基础表.字典类型);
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
        let mut d = 类型标记.字典字段.borrow_mut();
        let new = 按格式("__新建__", "__new__", 类型新建);
        d.insert("__新建__".to_string(), new.clone());
        let 初始值 = 按格式("__初始化__", "__init__", 类型初始化);
        d.insert("__初始化__".to_string(), 初始值.clone());
    }
    类型标记.槽位表.borrow_mut().填充(&类型标记);
    let 对象值临时值 = 基础表.对象类型.clone();
    {
        let mut d = 对象值临时值.字典字段.borrow_mut();
        let new = 按格式("__新建__", "__new__", 对象新建);
        d.insert("__新建__".to_string(), new.clone());
        let 钩子 = 按格式("__初始化子类__", "__init_subclass__", 对象初始化子类);
        d.insert("__初始化子类__".to_string(), 钩子.clone());
    }
    对象值临时值.槽位表.borrow_mut().填充(&对象值临时值);

    // —— 常量 ——
    b.insert("真".to_string(), 值::布尔(true));
    b.insert("假".to_string(), 值::布尔(false));
    b.insert("空".to_string(), 值::空);
    b.insert("未实现".to_string(), 值::未实现);

    // —— 异常类型（中文名与英文名指向同一类型对象）——
    for 英文值 in 虚机.异常项.名字表() {
        if let Some(t) = 虚机.异常项.取(&英文值) {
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

    *虚机.内建表.borrow_mut() = b;
    // 用源语言写的内建模块：启动时执行一遍，登记成模块对象。
    虚机.安装源模块("异常组", include_str!("异常组.y"))?;
    Ok(())
}

// ———————————————————————————————————————————————————————————
// 输出与输入
// ———————————————————————————————————————————————————————————

/// `垃圾回收()`：强制做一次循环垃圾回收。
///
/// 可选参数是自动回收的阈值（0 = 每次自动触发都关闭自动回收），
/// 返回这次清掉的对象数。
/// `睡眠(秒)` —— 返回一个「到点就完成」的未来。
///
/// 在任务里 `等待 睡眠(0.05)` 会真正挂起，把 CPU 让给别的任务；
/// 不在任务里等待它，循环也会按时把它完成。
fn 睡眠(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
    // 任务运行期间 `vm.事件循环` 正被借出去跑，先暂存，循环下一步会收走。
    虚机.待定定时器.push((截止时间, f.clone()));
    Ok(值::未来(f))
}

/// `运行(协程)` —— 提交一个任务，跑到底，返回它的返回值。
fn 运行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
    let 句柄 = 虚机.事件循环.提交(&协程值)?;
    // 循环需要 `&mut 虚拟机`，而它自己也是 `虚拟机` 的字段 —— 先搬出来再还给回去。
    let mut 低位指针 = std::mem::take(&mut 虚机.事件循环);
    let r = 低位指针.运行(虚机);
    虚机.事件循环 = 低位指针;
    r?;
    let 输出 = 句柄.borrow().结果();
    Ok(输出.unwrap_or(值::空))
}

/// `创建任务(协程)` —— 提交一个任务但**不**等它，返回一个代表它的未来。
fn 创建任务(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
    虚机.待定提交.push((协程值, 句柄.clone()));
    Ok(值::未来(句柄))
}

/// `新建未来()` —— 一个手工完成的未来（配合 `完成()` 用）。
fn 新建未来(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    Ok(值::未来(crate::事件循环::未来对象::待定(
        crate::事件循环::待办操作::手动,
    )))
}

/// `完成(未来, 值)` —— 把未来置成就绪，并唤醒等它的任务。
fn 完成未来(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
    虚机.待定唤醒.extend(等待集);
    Ok(值::空)
}

fn 回收(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if let Some(值::整数(t)) = 实参.first() {
        let t = *t;
        crate::回收器::配置(t > 0, if t > 0 { t as usize } else { 0 });
    }
    let n = 虚机.回收垃圾();
    Ok(值::整数(n as i64))
}

fn 打印(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = " ".to_string();
    let 结束 = "\n".to_string();
    let mut 片段: Vec<String> = Vec::with_capacity(实参.len());
    for a in &实参 {
        片段.push(虚机.转文本(a)?);
    }
    print!("{}{}", 片段.join(&分隔符), 结束);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Ok(值::空)
}

fn 输入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 提示值 = if let Some(p) = 实参.first() {
        虚机.转文本(p)?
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

// ———————————————————————————————————————————————————————————
// 长度 / 范围 / 转换
// ———————————————————————————————————————————————————————————

fn 长度(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
fn 范围长度(起点: i64, 停止值: i64, step: i64) -> i64 {
    if step > 0 {
        if 停止值 <= 起点 { 0 } else { (停止值 - 起点 + step - 1) / step }
    } else {
        if 停止值 >= 起点 { 0 } else { (起点 - 停止值 + (-step) - 1) / (-step) }
    }
}

fn 范围(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = 实参.len();
    if n == 0 {
        return Err(类型错误("范围() 至少需要一个参数"));
    }
    let get = |i: usize| -> i64 {
        match &实参[i] {
            值::整数(x) => *x,
            值::布尔(x) => *x as i64,
            值::浮点(f) => *f as i64,
            _ => 0,
        }
    };
    let (起点, 停止值, step) = match n {
        1 => (0, get(0), 1),
        2 => (get(0), get(1), 1),
        _ => (get(0), get(1), get(2)),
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

fn 列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::新建列表(项目))
}

fn 元组(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = match 实参.first() {
        None => Vec::new(),
        Some(v) => 逐项(虚机, v)?,
    };
    Ok(值::元组(Rc::new(项目)))
}

fn 字典(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 集合(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

// ———————————————————————————————————————————————————————————
// 类型
// ———————————————————————————————————————————————————————————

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
    let 关键字实参 = std::mem::take(&mut 虚机.待定关键字);
    虚机.创建类值(&类, rest, &关键字实参)
}

/// `类型.__初始化__`：类创建完成后什么也不做（占位，供元类 `超级()` 链使用）。
fn 类型初始化(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::空)
}

/// `对象.__初始化子类__`：默认实现不接受任何类关键字，与 CPython 一致。
fn 对象初始化子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
    if !关键字.is_empty() {
        return Err(类型错误("对象.__初始化子类__() 不接受关键字参数"));
    }
    let _ = 实参;
    Ok(值::空)
}

/// `对象.__新建__`：造一个空实例。
fn 对象新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 类 = match 实参.first() {
        Some(值::类型(t)) => t.clone(),
        _ => return Err(类型错误("对象.__新建__() 的第一个参数必须是类型")),
    };
    Ok(值::新建实例(crate::值模块::实例 {
        所属类: 类,
        字典字段: RefCell::new(HashMap::new()),
        载荷: RefCell::new(None),
    }))
}

fn 取类型(v: &值) -> Option<Rc<crate::类型对象::类型对象>> {
    match v {
        值::类型(t) => Some(t.clone()),
        _ => None,
    }
}

fn 是否实例(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "isinstance")?;
    let 类 = 取实参(&实参, 1, "isinstance")?;
    let 目标集: Vec<Rc<crate::类型对象::类型对象>> = match 类 {
        值::元组(t) => t.iter().filter_map(取类型).collect(),
        其他 => match 取类型(其他) {
            Some(t) => vec![t],
            None => return Err(类型错误("isinstance()：第二个参数必须是类型或类型元组")),
        },
    };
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

fn 是否子类(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let a = 取实参(&实参, 0, "issubclass")?;
    let b = 取实参(&实参, 1, "issubclass")?;
    let (ta, tb) = match (取类型(a), 取类型(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(类型错误("issubclass()：参数必须是类型")),
    };
    let _ = 虚机;
    Ok(值::布尔(
        Rc::ptr_eq(&ta, &tb) || ta.方法解析顺序.borrow().iter().any(|x| Rc::ptr_eq(x, &tb)),
    ))
}

fn 是否可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let v = 取实参(&实参, 0, "callable")?;
    let 成功值 = matches!(
        v,
        值::函数(_) | 值::内建(_) | 值::绑定方法(_) | 值::类型(_)
    ) || matches!(v, 值::实例(i) if i.borrow().所属类.查特殊方法("__调用__", "__call__").is_some());
    Ok(值::布尔(成功值))
}

// ———————————————————————————————————————————————————————————
// 数值
// ———————————————————————————————————————————————————————————

fn 绝对值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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
fn 收集候选(虚机: &mut 虚拟机, 实参: &[值]) -> Result<Vec<值>, 运行时错误> {
    if 实参.len() == 1 {
        逐项(虚机, &实参[0])
    } else {
        Ok(实参.to_vec())
    }
}

fn 取极值(虚机: &mut 虚拟机, 实参: Vec<值>, want_max: bool, 英文值: &str) -> Result<值, 运行时错误> {
    let 候选集 = 收集候选(虚机, &实参)?;
    // 关键字 `键=`/`key=`（先映射再比较）与 `默认=`/`default=`（空序列时的返回值）。
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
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

fn 最大值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, true, "max")
}
fn 最小值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取极值(虚机, 实参, false, "min")
}

fn 求和(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "sum")?)?;
    let 起点 = 实参.get(1).cloned().unwrap_or(值::整数(0));
    // 整数相加保持精确整数（CPython 3.12+ 对整数仍是精确累加）。
    let 全部整数 = matches!(起点, 值::整数(_)) && 项目.iter().all(|v| matches!(v, 值::整数(_)));
    if 全部整数 {
        let mut 累加器: i128 = match 起点 {
            值::整数(n) => n as i128,
            _ => 0,
        };
        for 迭代项 in &项目 {
            if let 值::整数(n) = 迭代项 {
                累加器 += *n as i128;
            }
        }
        if let Ok(v) = i64::try_from(累加器) {
            return Ok(值::整数(v));
        }
    }
    // 浮点情形用 Neumaier 补偿求和，匹配 CPython 3.12+ 的 `sum([0.1, 0.2, 0.3]) == 0.6`。
    let 全部数值 = matches!(起点, 值::整数(_) | 值::浮点(_))
        && 项目.iter().all(|v| matches!(v, 值::整数(_) | 值::浮点(_)));
    if 全部数值 {
        let 任意值浮点 = matches!(起点, 值::浮点(_)) || 项目.iter().any(|v| matches!(v, 值::浮点(_)));
        let mut s = match 起点 {
            值::整数(n) => n as f64,
            值::浮点(f) => f,
            _ => 0.0,
        };
        let mut c = 0.0f64;
        for 迭代项 in &项目 {
            let x = match 迭代项.取数值() {
                Some(n) => n.取浮点(),
                None => 0.0,
            };
            let t = s + x;
            if s.abs() >= x.abs() {
                c += (s - t) + x;
            } else {
                c += (x - t) + s;
            }
            s = t;
        }
        let 合计 = s + c;
        if !任意值浮点 {
            let r = 合计.round();
            if (合计 - r).abs() <= 1e-9 * 合计.abs().max(1.0) {
                return Ok(值::浮点(r));
            }
        }
        return Ok(值::浮点(合计));
    }
    let mut 累加器 = 起点;
    for 迭代项 in &项目 {
        累加器 = 虚机.二元运算(crate::语法树::二元运算::加, &累加器, 迭代项)?;
    }
    Ok(累加器)
}

fn 排序(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 项目 = 逐项(虚机, 取实参(&实参, 0, "sorted")?)?;
    let mut 反转值 = if 实参.len() > 2 {
        虚机.为真(&实参[2])?
    } else {
        false
    };
    // 第二参数是「键函数」，第三参数是「是否倒序」；也接受关键字 `键=`/`key=`、`逆序=`/`reverse=`。
    let mut 键值 = 实参.get(1).cloned().filter(|v| !matches!(v, 值::空));
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
    for (k, v) in 关键字 {
        match k.as_str() {
            "键" | "key" => 键值 = Some(v),
            "逆序" | "reverse" => 反转值 = 虚机.为真(&v)?,
            _ => return Err(类型错误(format!("排序() 不支持关键字参数 “{}”", k))),
        }
    }
    let mut 带键值: Vec<(值, 值)> = Vec::with_capacity(项目.len());
    for 迭代项 in 项目 {
        let k = match &键值 {
            Some(f) => 虚机.调用值(f, vec![迭代项.clone()], vec![])?,
            None => 迭代项.clone(),
        };
        带键值.push((k, 迭代项));
    }
    let n = 带键值.len();
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            // 逆序时比较方向反过来，但相等键不交换——保持稳定（与 CPython 的 reverse=True 一致）。
            let 交换值 = if 反转值 {
                虚机
                    .比较(比较运算::小于, &带键值[j - 1].0, &带键值[j].0)?
                    .为真()
            } else {
                虚机
                    .比较(比较运算::小于, &带键值[j].0, &带键值[j - 1].0)?
                    .为真()
            };
            if !交换值 {
                break;
            }
            带键值.swap(j, j - 1);
            j -= 1;
        }
    }
    Ok(值::新建列表(带键值.into_iter().map(|(_, v)| v).collect()))
}

fn 全部为真(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    for 迭代项 in 逐项(虚机, 取实参(&实参, 0, "all")?)? {
        if !虚机.为真(&迭代项)? {
            return Ok(值::布尔(false));
        }
    }
    Ok(值::布尔(true))
}

fn 任一为真(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    for 迭代项 in 逐项(虚机, 取实参(&实参, 0, "any")?)? {
        if 虚机.为真(&迭代项)? {
            return Ok(值::布尔(true));
        }
    }
    Ok(值::布尔(false))
}

fn 舍入(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 取实参(&实参, 0, "round")?;
    let 数值维度 = match 实参.get(1) {
        None | Some(值::空) => None,
        Some(值::整数(n)) => Some(*n),
        Some(其他) => {
            return Err(类型错误(format!(
                "舍入() 的位数必须是整数，收到「{}」",
                其他.类型名()
            )))
        }
    };
    let _ = 虚机;
    match v {
        值::整数(n) => match 数值维度 {
            None => Ok(值::整数(*n)),
            Some(d) if d >= 0 => Ok(值::整数(*n)),
            Some(d) => {
                let m = 10i64.checked_pow((-d).min(18) as u32);
                match m {
                    Some(m) => {
                        let q = (*n as f64) / (m as f64);
                        Ok(值::整数(q.round_ties_even() as i64 * m))
                    }
                    None => Ok(值::整数(0)),
                }
            }
        },
        值::浮点(f) => Ok(match 数值维度 {
            None => 值::整数(f.round_ties_even() as i64),
            Some(d) if d >= 0 => {
                let p = d.min(17) as usize;
                let s = format!("{:.*}", p, f);
                match s.parse::<f64>() {
                    Ok(x) => 值::浮点(x),
                    Err(_) => 值::浮点(*f),
                }
            }
            Some(d) => {
                let m = 10f64.powi((-d).min(308) as i32);
                // CPython：浮点只要给了位数（哪怕负数）结果仍是浮点。
                值::浮点((f / m).round_ties_even() * m)
            }
        }),
        其他 => Err(类型错误(format!("舍入()：不支持「{}」", 其他.类型名()))),
    }
}

fn 哈希值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    use std::hash::{Hash, Hasher};
    let v = 取实参(&实参, 0, "hash")?;
    // 自定义对象的哈希走 `__哈希__` 槽；其余按值本身。
    if let 值::实例(i) = v {
        let t = i.borrow().所属类.clone();
        if let Some(f) = t.查特殊方法("__哈希__", "__hash__") {
            let r = 虚机.调用值(&f, vec![v.clone()], vec![])?;
            return match r {
                值::整数(n) => Ok(值::整数(n)),
                值::布尔(b) => Ok(值::整数(b as i64)),
                值::浮点(x) => Ok(值::整数(x as i64)),
                其他 => Err(运行时错误::新建(
                    "TypeError",
                    format!(
                        "__哈希__ 必须返回整数，却返回了 {}",
                        其他.类型名()
                    ),
                )),
            };
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    Ok(值::整数(h.finish() as i64))
}

// ———————————————————————————————————————————————————————————
// 序列 / 迭代
// ———————————————————————————————————————————————————————————

fn 枚举(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 项目 = 逐项(虚机, 取实参(&实参, 0, "enumerate")?)?;
    let 起点 = if 实参.len() > 1 {
        match &实参[1] {
            值::整数(n) => *n,
            _ => 0,
        }
    } else {
        0
    };
    let mut 输出: Vec<值> = Vec::with_capacity(项目.len());
    for (i, 迭代项) in 项目.into_iter().enumerate() {
        输出.push(值::元组(Rc::new(vec![值::整数(起点 + i as i64), 迭代项])));
    }
    Ok(值::新建列表(输出))
}

fn 压缩(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 序列集: Vec<Vec<值>> = Vec::with_capacity(实参.len());
    for a in &实参 {
        序列集.push(逐项(虚机, a)?);
    }
    let n = 序列集.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut 输出: Vec<值> = Vec::with_capacity(n);
    for i in 0..n {
        let mut 行项: Vec<值> = Vec::with_capacity(序列集.len());
        for s in &序列集 {
            行项.push(s[i].clone());
        }
        输出.push(值::元组(Rc::new(行项)));
    }
    Ok(值::新建列表(输出))
}

fn 映射(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0, "map")?.clone();
    let mut 序列集: Vec<Vec<值>> = Vec::with_capacity(实参.len() - 1);
    for a in &实参[1..] {
        序列集.push(逐项(虚机, a)?);
    }
    let n = 序列集.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut 输出: Vec<值> = Vec::with_capacity(n);
    for i in 0..n {
        let 行项: Vec<值> = 序列集.iter().map(|s| s[i].clone()).collect();
        输出.push(虚机.调用值(&f, 行项, vec![])?);
    }
    Ok(值::新建列表(输出))
}

fn 过滤(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取实参(&实参, 0, "filter")?.clone();
    let 项目 = 逐项(虚机, 取实参(&实参, 1, "filter")?)?;
    let mut 输出: Vec<值> = Vec::new();
    for 迭代项 in 项目 {
        let 保留值 = match f {
            值::空 => 虚机.为真(&迭代项)?,
            _ => {
                let r = 虚机.调用值(&f, vec![迭代项.clone()], vec![])?;
                虚机.为真(&r)?
            }
        };
        if 保留值 {
            输出.push(迭代项);
        }
    }
    Ok(值::新建列表(输出))
}

fn 格式化(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参
        .first()
        .cloned()
        .ok_or_else(|| 类型错误("格式() 需要至少一个参数"))?;
    let 说明 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        None => String::new(),
        Some(其他) => {
            return Err(类型错误(format!(
                "格式() 的格式说明符必须是文本，得到「{}」",
                其他.类型名()
            )))
        }
    };
    let 输出 = crate::内建类型::应用格式说明(虚机, &v, &说明)?;
    Ok(值::文本(Rc::from(输出)))
}

fn 商余(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() != 2 {
        return Err(类型错误("商余() 需要两个参数"));
    }
    let a = 虚机.二元运算(crate::语法树::二元运算::整除, &实参[0], &实参[1])?;
    let b = 虚机.二元运算(crate::语法树::二元运算::取模, &实参[0], &实参[1])?;
    Ok(值::元组(Rc::new(vec![a, b])))
}

fn 模幂(mut 基准: i128, mut exp: i128, m: i128) -> i128 {
    let mut 结果值: i128 = 1 % m;
    基准 %= m;
    while exp > 0 {
        if exp & 1 == 1 {
            结果值 = (结果值 * 基准) % m;
        }
        基准 = (基准 * 基准) % m;
        exp >>= 1;
    }
    结果值
}

fn 幂(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.len() < 2 || 实参.len() > 3 {
        return Err(类型错误("幂() 需要 2 或 3 个参数"));
    }
    if 实参.len() == 2 {
        return 虚机.二元运算(crate::语法树::二元运算::幂, &实参[0], &实参[1]);
    }
    let 到序号 = |v: &值| -> Result<i128, 运行时错误> {
        match v {
            值::整数(i) => Ok(*i as i128),
            _ => Err(类型错误("幂() 的三参数形式只支持整数")),
        }
    };
    let 基准 = 到序号(&实参[0])?;
    let exp = 到序号(&实参[1])?;
    let m = 到序号(&实参[2])?;
    if m == 0 {
        return Err(运行时错误::新建("ValueError", "幂() 的模不能为零".to_string()));
    }
    let r = 模幂(基准, exp, m);
    Ok(值::整数(r as i64))
}

fn 变量(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 实参.first() {
        None => 局部变量(虚机, 实参),
        Some(值::字典(d)) => Ok(值::字典(d.clone())),
        Some(值::实例(实例)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = 实例
                .borrow()
                .字典字段
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(值::类型(t)) => {
            let mut 输出 = 字典::新建();
            let 对组: Vec<(String, 值)> = t
                .字典字段
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in 对组 {
                输出.插入(值::文本(Rc::from(k)), v);
            }
            Ok(值::字典(Rc::new(RefCell::new(输出))))
        }
        Some(其他) => Err(类型错误(format!(
            "变量() 不支持「{}」",
            其他.类型名()
        ))),
    }
}

/// 对象的标识：能拿到 `Rc` 指针的就用指针地址，其余用内容哈希。
fn 标识值(v: &值) -> i64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let 细值 = |p: *const u8| p as usize as i64;
    match v {
        值::大整数(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::内存视图(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::部分(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::文本(r) => 细值(r.as_ptr()),
        值::字节串(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字节数组(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::列表(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::元组(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字典(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::字典视图(r, _) => 细值(Rc::as_ptr(r) as *const u8),
        值::集合(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::冻结集合(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::实例(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::类型(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::函数(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::内建(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::绑定方法(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::模块(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::迭代器(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::生成器(r) => 细值(Rc::as_ptr(r) as *const u8),
        值::未来(r) => 细值(Rc::as_ptr(r) as *const u8),
        _ => {
            let mut h = DefaultHasher::new();
            v.hash(&mut h);
            h.finish() as i64
        }
    }
}

fn 标识(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 实参
        .first()
        .ok_or_else(|| 类型错误("标识() 需要一个参数"))?;
    Ok(值::整数(标识值(v)))
}

fn 切片(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 选项 = |v: Option<&值>| -> Option<Box<值>> {
        match v {
            None | Some(值::空) => None,
            Some(v) => Some(Box::new(v.clone())),
        }
    };
    if 实参.len() > 3 {
        return Err(类型错误("切片() 最多三个参数"));
    }
    Ok(值::切片 {
        下界: 选项(实参.first()),
        上界: 选项(实参.get(1)),
        step: 选项(实参.get(2)),
    })
}

fn 全局变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = 虚机
        .全局变量表
        .borrow()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

fn 局部变量(虚机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = 字典::新建();
    let 对组: Vec<(String, 值)> = match 虚机.帧列表.last() {
        Some(f) if f.代码.名称 != "<模块>" => f
            .代码
            .变量名表
            .iter()
            .cloned()
            .zip(f.局部.iter().cloned())
            .collect(),
        _ => 虚机
            .全局变量表
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    for (k, v) in 对组 {
        d.插入(值::文本(Rc::from(k)), v);
    }
    Ok(值::字典(Rc::new(RefCell::new(d))))
}

fn 收集类名(类: &Rc<crate::类型对象::类型对象>, 输出: &mut Vec<String>) {
    for t in 类.方法解析顺序.borrow().iter() {
        输出.extend(t.字典字段.borrow().keys().cloned());
    }
}

fn 目录项(对象: &值) -> Vec<String> {
    match 对象 {
        值::实例(实例) => {
            let (类, keys) = {
                let i = 实例.borrow();
                let keys: Vec<String> = i.字典字段.borrow().keys().cloned().collect();
                (i.所属类.clone(), keys)
            };
            let mut 输出 = keys;
            收集类名(&类, &mut 输出);
            输出
        }
        值::类型(t) => {
            let mut 输出 = Vec::new();
            收集类名(t, &mut 输出);
            输出
        }
        值::字典(d) => d
            .borrow()
            .键()
            .into_iter()
            .map(|k| match k {
                值::文本(s) => s.to_string(),
                其他 => format!("{:?}", 其他),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn 目录(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 名称集: Vec<String> = match 实参.first() {
        None => {
            let mut 输出: Vec<String> = Vec::new();
            if let Some(f) = 虚机.帧列表.last() {
                输出.extend(f.代码.变量名表.iter().cloned());
            }
            输出.extend(虚机.全局变量表.borrow().keys().cloned());
            输出
        }
        Some(v) => {
            let mut 输出 = 目录项(v);
            let t = 虚机.类型(v);
            收集类名(&t, &mut 输出);
            输出
        }
    };
    名称集.sort();
    名称集.dedup();
    let 项目: Vec<值> = 名称集.into_iter().map(|n| 值::文本(Rc::from(n))).collect();
    Ok(值::新建列表(项目))
}

fn 属性列表(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        return Err(类型错误("属性列表() 需要一个参数"));
    }
    目录(虚机, 实参)
}

fn 反转(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let mut 项目 = 逐项(虚机, 取实参(&实参, 0, "reversed")?)?;
    项目.reverse();
    Ok(值::新建列表(项目))
}

fn 迭代器(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    虚机.取迭代器(取实参(&实参, 0, "迭代器")?)
}

fn 下一项(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 迭代项 = 取实参(&实参, 0, "next")?;
    let step = match 迭代项 {
        值::生成器(g) => 虚机.恢复生成器(&g.clone())?,
        _ => 虚机.迭代下一项(迭代项)?,
    };
    match step {
        Some(v) => Ok(v),
        None => match 实参.get(1) {
            Some(d) => Ok(d.clone()),
            None => Err(运行时错误::新建("StopIteration", "迭代结束")),
        },
    }
}

fn 表示(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(虚机.表示(取实参(&实参, 0, "repr")?)?))
}

fn 取属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 设属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "setattr")?;
    let 名称 = match 取实参(&实参, 1, "setattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("设置属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    let 值 = 取实参(&实参, 2, "setattr")?.clone();
    虚机.设属性(对象, &名称, 值)?;
    Ok(值::空)
}

fn 有属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "hasattr")?;
    let 名称 = match 取实参(&实参, 1, "hasattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("有属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    Ok(值::布尔(虚机.取属性(对象, &名称).is_ok()))
}

fn 删属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "delattr")?.clone();
    let 名称 = match 取实参(&实参, 1, "delattr")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("删除属性()：属性名必须是文本，不是「{}」", 其他.类型名()))),
    };
    虚机.删属性(&对象, &名称)?;
    Ok(值::空)
}

fn 可调用(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0, "callable")?.clone();
    let 结果 = match &对象 {
        值::函数(_) | 值::内建(_) | 值::扩展函数(_) | 值::绑定方法(_) | 值::类型(_) => true,
        值::实例(_) => 虚机.取属性(&对象, "__调用__").is_ok(),
        _ => false,
    };
    Ok(值::布尔(结果))
}

fn 码位(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let 文本 = match 取实参(&实参, 0, "ord")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("码位() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let mut 字符 = 文本.chars();
    match (字符.next(), 字符.next()) {
        (Some(c), None) => Ok(值::整数(c as i64)),
        _ => Err(类型错误(format!("码位() 需要一个字符，而不是 {} 个", 文本.chars().count()))),
    }
}

fn 编译动态源码(来源: &str, 文件名: &str) -> Result<Rc<crate::字节码::代码对象>, 运行时错误> {
    let 语法树2 = crate::解析器::解析_源码(来源, 文件名)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))?;
    let 表 = crate::符号表::构建(&语法树2);
    crate::编译器::编译器对象::新建(表, 文件名)
        .编译源码(&语法树2)
        .map_err(|e| 运行时错误::新建("SyntaxError", format!("{}", e)))
}

fn 执行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "exec")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("执行() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<执行>")?;
    虚机.运行代码(代码值)?;
    Ok(值::空)
}

fn 求值(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = match 取实参(&实参, 0, "eval")? {
        值::文本(t) => t.to_string(),
        其他 => return Err(类型错误(format!("求值() 需要文本，不是「{}」", 其他.类型名()))),
    };
    let 代码值 = 编译动态源码(&来源, "<求值>")?;
    虚机.运行交互代码(代码值)
}

fn 转进制(mut n: u64, 基准: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let 数字集 = b"0123456789abcdef";
    let mut 缓冲: Vec<u8> = Vec::new();
    while n > 0 {
        缓冲.push(数字集[(n % 基准 as u64) as usize]);
        n /= 基准 as u64;
    }
    缓冲.reverse();
    String::from_utf8(缓冲).unwrap_or_default()
}

fn 整数进制文本(虚机: &mut 虚拟机, 实参: Vec<值>, 前缀: &str, 进制: u32, radix_base: &str) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, radix_base)? {
        值::整数(n) => *n,
        值::布尔(b) => *b as i64,
        其他 => return Err(类型错误(format!("{}()：不支持「{}」", radix_base, 其他.类型名()))),
    };
    let 负向值 = n < 0;
    let abs = if 负向值 { (n as i128).unsigned_abs() as u64 } else { n as u64 };
    let 文本2 = format!("{}{}{}", if 负向值 { "-" } else { "" }, 前缀, 转进制(abs, 进制));
    Ok(值::文本(Rc::from(文本2)))
}

fn 取十六进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0x", 16, "hex")
}

fn 取八进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0o", 8, "oct")
}

fn 取二进制文本(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    整数进制文本(虚机, 实参, "0b", 2, "bin")
}

fn 字符转码点(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    match 取实参(&实参, 0, "ord")? {
        值::文本(s) => {
            let mut 迭代项 = s.chars();
            match (迭代项.next(), 迭代项.next()) {
                (Some(c), None) => Ok(值::整数(c as i64)),
                _ => Err(类型错误("序号()：参数必须是单个字符")),
            }
        }
        其他 => Err(类型错误(format!("序号()：不支持「{}」", 其他.类型名()))),
    }
}

fn 码点转字符(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let n = match 取实参(&实参, 0, "chr")? {
        值::整数(n) => *n,
        其他 => return Err(类型错误(format!("字符()：不支持「{}」", 其他.类型名()))),
    };
    match char::from_u32(n as u32) {
        Some(c) => Ok(文本值(c.to_string())),
        None => Err(运行时错误::新建(
            "ValueError",
            format!("字符()：{} 不是合法的字符编码", n),
        )),
    }
}

// ———————————————————————————————————————————————————————————
// 文件与退出
// ———————————————————————————————————————————————————————————

fn 打开(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let path = match 取实参(&实参, 0, "open")? {
        值::文本(s) => s.to_string(),
        其他 => return Err(类型错误(format!("打开()：路径应当是文本，而得到「{}」", 其他.类型名()))),
    };
    let 内容 = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            return Err(运行时错误::新建(
                "FileNotFoundError",
                format!("打开()：无法读取「{}」：{}", path, e),
            ))
        }
    };
    Ok(文本值(内容))
}

fn 退出(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 虚机;
    let 代码值 = match 实参.first() {
        Some(值::整数(n)) => *n,
        _ => 0,
    };
    Err(运行时错误::新建(
        "SystemExit",
        format!("程序退出（退出码 {}）", 代码值),
    ))
}

/// 让 `类型种类` 在本模块被引用（避免未使用导入告警）。
#[allow(dead_code)]
fn _种类提示(_: 类型种类) {}

// ———————————————————————————————————————————————————————————
// 描述符：属性 / 类方法 / 静态方法 / 超级
// ———————————————————————————————————————————————————————————

/// 造一个内建函数值。
fn 按格式(中文值2: &str, 英文值: &str, 函数体: crate::值模块::原生函数) -> 值 {
    值::内建(crate::值模块::内建函数对象::新建(中文值2, 英文值, 函数体, ""))
}

/// 读描述符实例上的一个字段。
fn 属性字段(v: &值, 键值: &str) -> 值 {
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
fn 属性设置(v: &值, 键值: &str, 值项: 值) -> 值 {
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

fn 属性取(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 属性设(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 属性删除(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 对象 = 实参.get(1).cloned().unwrap_or(值::空);
    let 删除器 = 属性字段(&自身, "删");
    if matches!(删除器, 值::空) {
        return Err(虚机.构造运行时错误("AttributeError", "属性没有删除器，不能删除"));
    }
    虚机.调用值(&删除器, vec![对象], vec![])?;
    Ok(值::空)
}

fn 属性取器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "取", f))
}

fn 属性设器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "设", f))
}

fn 属性删器(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let f = 实参.get(1).cloned().unwrap_or(值::空);
    Ok(属性设置(&自身, "删", f))
}

fn 类方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 拥有者 = 实参.get(2).cloned().unwrap_or(值::空);
    let f = 属性字段(&自身, "函数");
    Ok(值::绑定方法(Rc::new(crate::值模块::绑定方法对象 {
        函数值: f,
        自身对象: 拥有者,
    })))
}

fn 静态方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    Ok(属性字段(&自身, "函数"))
}

/// `超级()`（零参，从当前帧推）与 `超级(类, 对象)`。
fn 父类型(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (类, 对象) = match 实参.len() {
        0 => {
            let (代码值, first_name) = {
                let f = match 虚机.帧列表.last() {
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
    let 超级类型 = match 虚机.内建表.borrow().get("__超级类型__").cloned() {
        Some(值::类型(t)) => t,
        _ => return Err(虚机.构造运行时错误("SystemError", "找不到 超级 类型")),
    };
    let mut d = HashMap::new();
    d.insert("类".to_string(), 类);
    d.insert("对象".to_string(), 对象);
    Ok(值::新建实例带字典(&超级类型, d))
}

/// `属性(获取器, 设置器?)`：把函数包装成数据描述符（property）。
fn 属性(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    if 实参.is_empty() {
        return Err(类型错误("属性() 至少需要一个获取器"));
    }
    let 位置二 = 虚机.内建类型表.属性类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("获取器".to_string(), 实参[0].clone());
    字典.insert(
        "设置器".to_string(),
        实参.get(1).cloned().unwrap_or(值::空),
    );
    Ok(值::新建实例(实例 {
        所属类: 位置二,
        字典字段: RefCell::new(字典),
        载荷: RefCell::new(None),
    }))
}

/// `类方法(函数)`：把函数包成绑定到类的描述符。
fn 类方法(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 实参.first().cloned().ok_or_else(|| 类型错误("类方法() 需要一个函数"))?;
    let t = 虚机.内建类型表.类方法类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("函数".to_string(), f);
    Ok(值::新建实例(实例 {
        所属类: t,
        字典字段: RefCell::new(字典),
        载荷: RefCell::new(None),
    }))
}

/// `静态方法(函数)`：把函数包成原样返回的描述符。
fn 静态方法(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 实参
        .first()
        .cloned()
        .ok_or_else(|| 类型错误("静态方法() 需要一个函数"))?;
    let t = 虚机.内建类型表.静态方法类型.clone();
    let mut 字典 = HashMap::new();
    字典.insert("函数".to_string(), f);
    Ok(值::新建实例(实例 {
        所属类: t,
        字典字段: RefCell::new(字典),
        载荷: RefCell::new(None),
    }))
}
