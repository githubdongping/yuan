//! 内建函数：内建函数与内建类型的注册表。
//!
//! 本文件是「内建函数」按职责拆出的一部分。

use super::*;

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
    注册函数(&mut b, "编译", "compile", 编译);
    注册函数(&mut b, "版权", "copyright", 版权);
    注册函数(&mut b, "致谢", "credits", 致谢);
    注册函数(&mut b, "许可", "license", 许可);
    注册函数(&mut b, "异步迭代", "aiter", 异步迭代);
    注册函数(&mut b, "异步下一个", "anext", 异步下一个);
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
    // 英文别名与 CPython 完全同名，便于对照与翻译。
    crate::语法规范::登记中文别名("NotImplemented", "未实现");
    b.insert("NotImplemented".to_string(), 值::未实现);
    // 省略号（CPython 的 `Ellipsis`）：专用类型的单例实例。
    crate::语法规范::登记中文别名("Ellipsis", "省略号");
    let 省略号值 = 值::新建实例带字典(&基础表.省略号类型, std::iter::empty::<(String, 值)>());
    b.insert("省略号".to_string(), 省略号值.clone());
    b.insert("Ellipsis".to_string(), 省略号值);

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
    虚机.安装源模块("抽象基类", include_str!("抽象基类.y"))?;
    虚机.安装源模块("枚举", include_str!("枚举.y"))?;
    虚机.安装源模块("类型", include_str!("类型.y"))?;
    Ok(())
}
