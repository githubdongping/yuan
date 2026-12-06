//! 内建类型与中文方法表 —— 对应 CPython 的 `Objects/*.c` 里的 `Py类型对象`。
//!
//! 每个类型都向自己的 `字典` 里注册**中英双名**的方法：
//! `"大写" -> unicode_upper` 与 `"upper" -> unicode_upper` 指向同一个
//! `值::内建`。这样 `"abc".大写()` 与 `"abc".upper()` 完全等价，
//! 而中文名只活在类型字典里，**永远不会与用户属性名冲突**。
//!
//! 这是本语言与「在 CPython 源码里改 `PyMethodDef` 数组」等价的机制，
//! 但没有任何源码改写：属性查找时按 MRO 先查中文名、再查英文名。

use std::collections::HashMap;
use std::rc::Rc;

use crate::错误::运行时错误;
use crate::类型对象::{新建类型, 类型种类, 类型对象};
use crate::虚拟机::虚拟机;
use crate::值模块::{绑定方法对象, 内建函数对象, 原生函数, 字典, 迭代器对象, 值};

/// 内建类型集合。
pub struct 内建类型表 {
    pub 对象类型: Rc<类型对象>,
    pub 空值类型: Rc<类型对象>,
    pub 布尔类型: Rc<类型对象>,
    pub 整数类型: Rc<类型对象>,
    pub 浮点类型: Rc<类型对象>,
    /// 复数。
    pub 复数类型: Rc<类型对象>,
    pub 分数类型: Rc<类型对象>,
    pub 十进制类型: Rc<类型对象>,
    pub 内存视图类型: Rc<类型对象>,
    pub 文本类型: Rc<类型对象>,
    pub 字节串类型: Rc<类型对象>,
    /// 字节数组（可变字节序列 `bytearray`）。
    pub 字节数组类型: Rc<类型对象>,
    pub 列表类型: Rc<类型对象>,
    pub 元组类型: Rc<类型对象>,
    pub 字典类型: Rc<类型对象>,
    pub 字典键视图类型: Rc<类型对象>,
    pub 字典值视图类型: Rc<类型对象>,
    pub 字典项视图类型: Rc<类型对象>,
    pub 集合类型: Rc<类型对象>,
    /// 冻结集合（不可变集合 `frozenset`）。
    pub 冻结集合类型: Rc<类型对象>,
    pub 范围类型: Rc<类型对象>,
    /// 切片（`slice`）：`甲[起:止:步]` 传给 `__获取项__` 的下标对象。
    pub 切片类型: Rc<类型对象>,
    pub 类型类型: Rc<类型对象>,
    pub 函数类型: Rc<类型对象>,
    pub 内建函数类型: Rc<类型对象>,
    pub 方法类型: Rc<类型对象>,
    pub 模块类型: Rc<类型对象>,
    pub 迭代器类型: Rc<类型对象>,
    /// 生成器类型（`让出` 产生的惰性序列）。
    pub 生成器类型: Rc<类型对象>,
    /// 协程（`异步 定义` 的函数调用结果）。
    pub 协程类型: Rc<类型对象>,
    /// 未来（事件循环里「还没完成的事情」）。
    pub 未来类型: Rc<类型对象>,
    /// 回溯（异常实例的 `__回溯__` 链上的一层）。
    pub 回溯类型: Rc<类型对象>,
    /// 属性（property）：把获取器/设置器包装成描述符。
    pub 属性类型: Rc<类型对象>,
    /// 类方法（classmethod）：描述符，把函数绑定到类。
    pub 类方法类型: Rc<类型对象>,
    /// 静态方法（staticmethod）：描述符，原样返回函数。
    pub 静态方法类型: Rc<类型对象>,
}

// ———————————————————————————————————————————————————————————
// 小工具
// ———————————————————————————————————————————————————————————

fn 类型错误(英文值: &str, 消息: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("TypeError", format!("{}：{}", 英文值, 消息.into()))
}

/// 取第 `i` 个实参。
fn 取实参<'a>(实参: &'a [值], i: usize, 英文值: &str) -> Result<&'a 值, 运行时错误> {
    实参.get(i)
        .ok_or_else(|| 类型错误(英文值, format!("缺少第 {} 个参数", i + 1)))
}

fn 取文本(实参: &[值], i: usize, 英文值: &str) -> Result<String, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::文本(s) => Ok(s.to_string()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是文本，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 取整数(实参: &[值], i: usize, 英文值: &str) -> Result<i64, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::整数(n) => Ok(*n),
        值::布尔(b) => Ok(if *b { 1 } else { 0 }),
        值::浮点(f) => Ok(*f as i64),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 取列表(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<Vec<值>>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::列表(l) => Ok(l.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是列表，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 文本值(s: impl Into<String>) -> 值 {
    值::文本(Rc::from(s.into().as_str()))
}

/// 浮点数转文本（与 CPython 的 `repr(float)` 对齐：整数值补 `.0`）。
pub fn 格式化浮点(f: f64) -> String {
    if f.is_nan() {
        return "非数值".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "正无穷".to_string() } else { "负无穷".to_string() };
    }
    let s = format!("{:?}", f);
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{}.0", s)
    }
}

fn 创建(
    名称: &str,
    基准: Option<Rc<类型对象>>,
    字典: HashMap<String, 值>,
    种类: 类型种类,
) -> Result<Rc<类型对象>, 运行时错误> {
    let 基类集: Vec<Rc<类型对象>> = match 基准 {
        Some(b) => vec![b],
        None => Vec::new(),
    };
    新建类型(名称, &基类集, 字典, 种类, false)
}

/// 把「中文名 / 英文名 / 函数」三元组同时注册进类型字典。
macro_rules! 方法表 {
    ($字典:ident, [ $( ($中文值2:literal, $英文值:literal, $f:path) ),* $(,)? ]) => {
        $(
            {
                crate::语法规范::登记中文别名($英文值, $中文值2);
                let f = 值::内建(内建函数对象::新建($中文值2, $英文值, $f as 原生函数, ""));
                $字典.entry($中文值2.to_string()).or_insert(f);
            }
        )*
    };
}

impl 内建类型表 {
    /// 构造全部内建类型。
    pub fn 新建() -> Result<Rc<内建类型表>, 运行时错误> {
        // 先造根类型，其它类型都以它为基类。
        let 对象值类型 = 创建("对象", None, HashMap::new(), 类型种类::对象)?;

        // —— 文本 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("大写", "upper", 文本_转大写),
            ("小写", "lower", 文本_转小写),
            ("首字母大写", "capitalize", 文本_首字母大写),
            ("标题化", "title", 文本_标题化),
            ("去除空白", "strip", 文本_去空白),
            ("去左空白", "lstrip", 文本_去左空白),
            ("去右空白", "rstrip", 文本_去右空白),
            ("分割", "split", 文本_分割),
            ("按行分割", "splitlines", 文本_分割行),
            ("拼接", "join", 文本_连接),
            ("开始于", "startswith", 文本_开始于),
            ("结束于", "endswith", 文本_结束于),
            ("查找", "find", 文本_查找),
            ("右查找", "rfind", 文本_右查找),
            ("右分割", "rsplit", 文本_右分割),
            ("右索引", "rindex", 文本_右索引),
            ("索引", "index", 文本_索引),
            ("计数", "count", 文本_计数),
            ("替换", "replace", 文本_替换),
            ("编码", "encode", 文本_编码),
            ("格式化", "format", 文本_格式化),
            ("交换大小写", "swapcase", 文本_交换大小写),
            ("大小写折叠", "casefold", 文本_大小写折叠),
            ("居中对齐", "center", 文本_居中),
            ("左对齐", "ljust", 文本_左对齐),
            ("右对齐", "rjust", 文本_右对齐),
            ("补零", "zfill", 文本_补零),
            ("展开制表符", "expandtabs", 文本_展开制表),
            ("分区", "partition", 文本_分区),
            ("右分区", "rpartition", 文本_右分区),
            ("移除前缀", "removeprefix", 文本_移除前缀),
            ("移除后缀", "removesuffix", 文本_移除后缀),
            ("是否为数值", "isnumeric", 文本_只含数字),
            ("是否为数字", "isdigit", 文本_只含数字),
            ("是否为十进制", "isdecimal", 文本_只含数字),
            ("是否为字母", "isalpha", 文本_只含字母),
            ("是否为字母数字", "isalnum", 文本_只含字母数字),
            ("是否为小写", "islower", 文本_小写),
            ("是否为大写", "isupper", 文本_大写),
            ("是否为空白字符", "isspace", 文本_只含空白),
            ("是否可打印", "isprintable", 文本_可打印),
            ("是否标识符", "isidentifier", 文本_是标识符),
            ("是否为标题", "istitle", 文本_是标题化),
            ("映射格式化", "format_map", 文本_映射格式化),
            ("转换表", "maketrans", 文本_转换表),
            ("是否为ASCII", "isascii", 文本_仅ascii),
            ("翻译", "translate", 文本_翻译),
            ("转为整数", "to_int", 文本_转整数),
            ("转为浮点数", "to_float", 文本_转浮点),
        ]);
        let 文本类型2 = 创建("文本", Some(对象值类型.clone()), d, 类型种类::文本)?;

        // —— 列表 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("添加", "append", 列表_添加),
            ("扩展", "extend", 列表_扩展),
            ("插入", "insert", 列表_插入),
            ("移除", "remove", 列表_移除),
            ("弹出", "pop", 列表_弹出),
            ("清空", "clear", 列表_清空),
            ("索引", "index", 列表_索引),
            ("计数", "count", 列表_计数),
            ("排序", "sort", 列表_排序),
            ("反转", "reverse", 列表_反转),
            ("复制", "copy", 列表_复制),
        ]);
        let 列表类型2 = 创建("列表", Some(对象值类型.clone()), d, 类型种类::列表)?;

        // —— 字典 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("获取", "get", 字典_获取),
            ("更新", "update", 字典_更新),
            ("弹出", "pop", 字典_弹出),
            ("弹出项", "popitem", 字典_弹出项),
            ("清空", "clear", 字典_清空),
            ("设置默认", "setdefault", 字典_设置默认),
            ("键视图", "keys", 字典_键),
            ("值视图", "values", 字典_值),
            ("项视图", "items", 字典_项目),
            ("复制", "copy", 字典_复制),
            ("从键创建", "fromkeys", 字典_从键),
        ]);
        let 字典类型2 = 创建("字典", Some(对象值类型.clone()), d, 类型种类::字典)?;
        let 字典键集类型 = 创建("字典键视图", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 字典值集类型 = 创建("字典值视图", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 字典条目集类型 = 创建("字典项视图", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;

        // —— 集合 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("添加", "add", 集合_添加),
            ("移除", "remove", 集合_移除),
            ("丢弃", "discard", 集合_丢弃),
            ("弹出", "pop", 集合_弹出),
            ("清空", "clear", 集合_清空),
            ("更新", "update", 集合_更新),
            ("交集更新", "intersection_update", 集合_交集更新),
            ("差集更新", "difference_update", 集合_差集更新),
            ("对称差集更新", "symmetric_difference_update", 集合_对称差集更新),
            ("是子集", "issubset", 集合_是子集),
            ("是超集", "issuperset", 集合_是超集),
            ("是否无交集", "isdisjoint", 集合_无交集),
            ("并集", "union", 集合_并集),
            ("交集", "intersection", 集合_交集),
            ("差集", "difference", 集合_差集),
            ("对称差集", "symmetric_difference", 集合_对称差集),
            ("复制", "copy", 集合_复制),
        ]);
        let 集合类型2 = 创建("集合", Some(对象值类型.clone()), d, 类型种类::集合)?;

        // —— 冻结集合 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("复制", "copy", 冻结集合_复制),
            ("并集", "union", 冻结集合_并集),
            ("交集", "intersection", 冻结集合_交集),
            ("差集", "difference", 冻结集合_差集),
            ("对称差集", "symmetric_difference", 冻结集合_对称差集),
            ("是子集", "issubset", 冻结集合_是子集),
            ("是超集", "issuperset", 冻结集合_是超集),
            ("是否无交集", "isdisjoint", 冻结集合_无交集),
        ]);
        let 冻结值集合类型 = 创建("冻结集合", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 元组 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("计数", "count", 元组_计数),
            ("索引", "index", 元组_索引),
        ]);
        let 元组类型2 = 创建("元组", Some(对象值类型.clone()), d, 类型种类::元组)?;

        // —— 字节串 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("解码", "decode", 字节串_解码),
            ("十六进制", "hex", 字节串_十六进制),
            ("分割", "split", 字节串_分割),
            ("右分割", "rsplit", 字节串_右分割),
            ("分区", "partition", 字节串_分区),
            ("右分区", "rpartition", 字节串_右分区),
            ("分割行", "splitlines", 字节串_分割行),
            ("移除前缀", "removeprefix", 字节串_移除前缀),
            ("移除后缀", "removesuffix", 字节串_移除后缀),
            ("居中", "center", 字节串_居中),
            ("左对齐", "ljust", 字节串_左对齐),
            ("右对齐", "rjust", 字节串_右对齐),
            ("补零", "zfill", 字节串_补零),
            ("展开制表符", "expandtabs", 字节串_展开制表),
            ("替换", "replace", 字节串_替换),
            ("去除空白", "strip", 字节串_去空白),
            ("左去除", "lstrip", 字节串_去左空白),
            ("右去除", "rstrip", 字节串_去右空白),
            ("开始于", "startswith", 字节串_开始于),
            ("结束于", "endswith", 字节串_结束于),
            ("查找", "find", 字节串_查找),
            ("右查找", "rfind", 字节串_右查找),
            ("计数", "count", 字节串_计数),
            ("大写", "upper", 字节串_转大写),
            ("小写", "lower", 字节串_转小写),
            ("是否为数字", "isdigit", 字节串_只含数字),
            ("是否为字母", "isalpha", 字节串_只含字母),
            ("是否为空白字符", "isspace", 字节串_只含空白),
            ("连接", "join", 字节串_连接),
        ]);
        let 字节集类型 = 创建("字节串", Some(对象值类型.clone()), d, 类型种类::字节)?;

        // —— 字节数组 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("添加", "append", 字节数组_添加),
            ("扩展", "extend", 字节数组_扩展),
            ("插入", "insert", 字节数组_插入),
            ("弹出", "pop", 字节数组_弹出),
            ("移除", "remove", 字节数组_移除),
            ("清空", "clear", 字节数组_清空),
            ("反转", "reverse", 字节数组_反转),
            ("排序", "sort", 字节数组_排序),
            ("复制", "copy", 字节数组_复制),
            ("计数", "count", 字节数组_计数),
            ("索引", "index", 字节数组_索引),
            ("解码", "decode", 字节数组_解码),
            ("十六进制", "hex", 字节数组_十六进制),
            ("分割", "split", 字节数组_分割),
            ("右分割", "rsplit", 字节数组_右分割),
            ("分区", "partition", 字节数组_分区),
            ("右分区", "rpartition", 字节数组_右分区),
            ("分割行", "splitlines", 字节数组_分割行),
            ("去除空白", "strip", 字节数组_去空白),
            ("替换", "replace", 字节数组_替换),
            ("查找", "find", 字节数组_查找),
            ("右查找", "rfind", 字节数组_右查找),
            ("开始于", "startswith", 字节数组_开始于),
            ("结束于", "endswith", 字节数组_结束于),
            ("连接", "join", 字节数组_连接),
        ]);
        let 字节数组值类型 = 创建("字节数组", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 整数 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("是否为偶数", "is_even", 整数_偶数),
            ("是否为奇数", "is_odd", 整数_奇数),
            ("转为文本", "to_string", 整数_转文本),
            ("绝对值", "abs", 整数_绝对值),
            ("位长", "bit_length", 整数_位长),
            ("是否整数", "is_integer", 整数_是整数),
            ("位数", "bit_count", 整数_位数),
            ("转字节", "to_bytes", 整数_转字节),
            ("从字节", "from_bytes", 整数_从字节),
        ]);
        let 整数类型2 = 创建("整数", Some(对象值类型.clone()), d, 类型种类::整数)?;

        // —— 浮点数 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("是否为有限", "is_finite", 浮点数_有限),
            ("是否为整数", "is_integer", 浮点数_是整数),
            ("是否为非数值", "is_nan", 浮点数_是非数值),
            ("转为文本", "to_string", 浮点数_转文本),
            ("十六进制", "hex", 浮点数_十六进制),
            ("整数比", "as_integer_ratio", 浮点数_整数比),
        ]);
        let 浮点类型2 = 创建("浮点数", Some(对象值类型.clone()), d, 类型种类::浮点)?;

        // —— 复数 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("共轭", "conjugate", 复数_共轭),
        ]);
        let 复数值类型 = 创建("复数", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 分数 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("向下取整", "floor", 分数_向下取整),
            ("向上取整", "ceil", 分数_向上取整),
        ]);
        let 分数值类型 = 创建("分数", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 十进制 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("量化", "quantize", 十进制_量化),
            ("向下取整", "floor", 十进制_向下取整),
            ("向上取整", "ceil", 十进制_向上取整),
        ]);
        let 十进制值类型 = 创建("十进制", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 内存视图 ——
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("转字节串", "tobytes", 内存视图_转字节串),
            ("转列表", "tolist", 内存视图_转列表),
            ("十六进制", "hex", 内存视图_十六进制),
            ("转换", "cast", 内存视图_转换),
            ("格式", "format", 内存视图_格式化),
            ("项目大小", "itemsize", 内存视图_项目大小),
            ("形状", "shape", 内存视图_形状),
            ("字节数", "nbytes", 内存视图_字节数),
        ]);
        let 内存视图值类型 = 创建("内存视图", Some(对象值类型.clone()), d, 类型种类::对象)?;

        // —— 其余无方法的类型 ——
        let 无值类型 = 创建("空类型", Some(对象值类型.clone()), HashMap::new(), 类型种类::空值)?;
        let 布尔类型2 = 创建("布尔值", Some(对象值类型.clone()), HashMap::new(), 类型种类::布尔)?;
        let 范围类型2 = 创建("整数范围", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 切片类型2 = 创建("切片", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 类型类型2 = 创建("类型", Some(对象值类型.clone()), HashMap::new(), 类型种类::类型)?;
        let 函数集类型 = 创建("函数", Some(对象值类型.clone()), HashMap::new(), 类型种类::函数对象)?;
        let 内建函数类型 = 创建("内建函数", Some(对象值类型.clone()), HashMap::new(), 类型种类::内建)?;
        let 方法类型 = 创建("方法", Some(对象值类型.clone()), HashMap::new(), 类型种类::方法)?;
        let 模块值类型 = 创建("模块", Some(对象值类型.clone()), HashMap::new(), 类型种类::模块对象)?;
        let 迭代器值类型 = 创建("迭代器", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let mut d: HashMap<String, 值> = HashMap::new();
        方法表!(d, [
            ("发送", "send", 生成器_发送),
            ("抛入", "throw", 生成器_抛出),
            ("关闭", "close", 生成器_关闭),
        ]);
        let 生成器值类型 = 创建("生成器", Some(对象值类型.clone()), d, 类型种类::对象)?;
        let 协程类型 = 创建("协程", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 未来类型 = 创建("未来", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        let 回溯类型 = 创建("回溯", Some(对象值类型.clone()), HashMap::new(), 类型种类::对象)?;
        // 属性（property）：描述符，`__获取描述器__`/`__设置描述器__` 调用保存的获取器/设置器。
        let mut 位置深度: HashMap<String, 值> = HashMap::new();
        方法表!(位置深度, [
            ("__获取描述器__", "__get__", 属性取),
            ("__设置描述器__", "__set__", 属性设),
        ]);
        let 属性值类型 = 创建("属性", Some(对象值类型.clone()), 位置深度, 类型种类::对象)?;
        let mut 代码段: HashMap<String, 值> = HashMap::new();
        方法表!(代码段, [("__获取描述器__", "__get__", 类方法取)]);
        let 类方法类型 = 创建("类方法", Some(对象值类型.clone()), 代码段, 类型种类::对象)?;
        let mut 标准差值: HashMap<String, 值> = HashMap::new();
        方法表!(标准差值, [("__获取描述器__", "__get__", 静态方法取)]);
        let 静态方法类型 = 创建("静态方法", Some(对象值类型.clone()), 标准差值, 类型种类::对象)?;

        Ok(Rc::new(内建类型表 {
            对象类型: 对象值类型,
            空值类型: 无值类型,
            布尔类型: 布尔类型2,
            整数类型: 整数类型2,
            浮点类型: 浮点类型2,
            复数类型: 复数值类型,
            分数类型: 分数值类型,
            十进制类型: 十进制值类型,
            内存视图类型: 内存视图值类型,
            文本类型: 文本类型2,
            字节串类型: 字节集类型,
            字节数组类型: 字节数组值类型,
            列表类型: 列表类型2,
            元组类型: 元组类型2,
            字典类型: 字典类型2,
            字典键视图类型: 字典键集类型,
            字典值视图类型: 字典值集类型,
            字典项视图类型: 字典条目集类型,
            集合类型: 集合类型2,
            冻结集合类型: 冻结值集合类型,
            范围类型: 范围类型2,
            切片类型: 切片类型2,
            类型类型: 类型类型2,
            函数类型: 函数集类型,
            内建函数类型,
            方法类型,
            模块类型: 模块值类型,
            迭代器类型: 迭代器值类型,
            生成器类型: 生成器值类型,
            协程类型,
            未来类型,
            回溯类型,
            属性类型: 属性值类型,
            类方法类型,
            静态方法类型,
        }))
    }
}

// ———————————————————————————————————————————————————————————
// 文本方法
// ———————————————————————————————————————————————————————————

fn 文本_转大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取文本(&实参, 0, "upper")?.to_uppercase()))
}
fn 文本_转小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取文本(&实参, 0, "lower")?.to_lowercase()))
}
fn 文本_大小写折叠(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // casefold：先小写，再做常见的一对多展开（ß→ss、ﬁ→fi、ﬄ→ffl 等拉丁连字）。
    // 完整 Unicode casefold 表暂未内置，已知差异只出现在少数连字/特殊字母上。
    let mut s = 取文本(&实参, 0, "casefold")?.to_lowercase();
    for (源, 替换) in [
        ('\u{00DF}', "ss"), // ß
        ('\u{00E6}', "ae"), // æ
        ('\u{0153}', "oe"), // œ
        ('\u{FB00}', "ff"),
        ('\u{FB01}', "fi"),
        ('\u{FB02}', "fl"),
        ('\u{FB03}', "ffi"),
        ('\u{FB04}', "ffl"),
    ] {
        if s.contains(源) {
            s = s.replace(源, 替换);
        }
    }
    Ok(文本值(s))
}
fn 文本_首字母大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "capitalize")?;
    let mut 迭代项 = s.chars();
    let 输出 = match 迭代项.next() {
        Some(c) => c.to_uppercase().collect::<String>() + &迭代项.as_str().to_lowercase(),
        None => String::new(),
    };
    Ok(文本值(输出))
}
fn 文本_标题化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "title")?;
    let mut 输出 = String::new();
    let mut 上一项值字母值 = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            if 上一项值字母值 {
                输出.extend(c.to_lowercase());
            } else {
                输出.extend(c.to_uppercase());
            }
            上一项值字母值 = true;
        } else {
            输出.push(c);
            上一项值字母值 = false;
        }
    }
    Ok(文本值(输出))
}
fn 文本_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "strip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "strip")?;
        Ok(文本值(s.trim_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim().to_string()))
    }
}
fn 文本_去左空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "lstrip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "lstrip")?;
        Ok(文本值(s.trim_start_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim_start().to_string()))
    }
}
fn 文本_去右空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rstrip")?;
    if 实参.len() > 1 {
        let 字符集 = 取文本(&实参, 1, "rstrip")?;
        Ok(文本值(s.trim_end_matches(|c| 字符集.contains(c)).to_string()))
    } else {
        Ok(文本值(s.trim_end().to_string()))
    }
}
fn 文本_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "split")?;
    let 片段: Vec<String> = if 实参.len() > 1 && !matches!(实参[1], 值::空) {
        let 分隔符 = 取文本(&实参, 1, "split")?;
        let 最大值集 = if 实参.len() > 2 && !matches!(实参[2], 值::空) {
            取整数(&实参, 2, "split")?
        } else {
            -1
        };
        if 分隔符.is_empty() {
            return Err(运行时错误::新建("ValueError", "分割：分隔符不能为空"));
        }
        if 最大值集 < 0 {
            s.split(分隔符.as_str()).map(|x| x.to_string()).collect()
        } else {
            s.splitn(最大值集 as usize + 1, 分隔符.as_str())
                .map(|x| x.to_string())
                .collect()
        }
    } else {
        s.split_whitespace().map(|x| x.to_string()).collect()
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        片段.into_iter().map(文本值).collect(),
    ))))
}
fn 文本_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rsplit")?;
    let 最大值集 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 合并值: Vec<String> = if 实参.len() > 1 && !matches!(实参[1], 值::空) {
        let 分隔符 = 取文本(&实参, 1, "rsplit")?;
        if 分隔符.is_empty() {
            return Err(运行时错误::新建("ValueError", "右分割：分隔符不能为空"));
        }
        let 片段集: Vec<String> = s.split(分隔符.as_str()).map(|x| x.to_string()).collect();
        if 最大值集 < 0 {
            片段集
        } else {
            let 保留值 = (最大值集 + 1) as usize;
            if 片段集.len() <= 保留值 {
                片段集
            } else {
                let 截断值 = 片段集.len() - 保留值;
                let 头部 = 片段集[..=截断值].join(分隔符.as_str());
                let mut 输出 = vec![头部];
                输出.extend(片段集[截断值 + 1..].iter().cloned());
                输出
            }
        }
    } else {
        let 片段集: Vec<String> = s.split_whitespace().map(|x| x.to_string()).collect();
        if 最大值集 < 0 {
            片段集
        } else {
            let 保留值 = (最大值集 + 1) as usize;
            if 片段集.len() <= 保留值 {
                片段集
            } else {
                let 截断值 = 片段集.len() - 保留值;
                let 头部 = 片段集[..=截断值].join(" ");
                let mut 输出 = vec![头部];
                输出.extend(片段集[截断值 + 1..].iter().cloned());
                输出
            }
        }
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(
        合并值.into_iter().map(文本值).collect(),
    ))))
}
fn 文本_右索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本_右查找(虚机, 实参.clone())? {
        值::整数(n) if n >= 0 => Ok(值::整数(n)),
        _ => Err(运行时错误::新建("ValueError", "子串未找到")),
    }
}
fn 文本_分割行(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "splitlines")?;
    let 片段: Vec<值> = s.lines().map(文本值).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(片段))))
}
fn 文本_连接(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取文本(&实参, 0, "join")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "join")?)?;
    let mut 输出: Vec<String> = Vec::with_capacity(项目.len());
    for 迭代项 in &项目 {
        match 迭代项 {
            值::文本(s) => 输出.push(s.to_string()),
            其他 => {
                return Err(类型错误(
                    "join",
                    format!("序列元素应当是文本，而得到「{}」", 其他.类型名()),
                ))
            }
        }
    }
    Ok(文本值(输出.join(分隔符.as_str())))
}
/// 取出 startswith/endswith 的「前缀参数」：单个文本或文本元组/列表。
fn 取文本群(实参: &[值], i: usize, 英文值: &str) -> Result<Vec<String>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::文本(s) => Ok(vec![s.to_string()]),
        值::元组(t) => t
            .iter()
            .map(|项| match 项 {
                值::文本(s) => Ok(s.to_string()),
                _ => Err(类型错误(
                    英文值,
                    "元组元素应当是文本".to_string(),
                )),
            })
            .collect(),
        值::列表(l) => l
            .borrow()
            .iter()
            .map(|项| match 项 {
                值::文本(s) => Ok(s.to_string()),
                _ => Err(类型错误(
                    英文值,
                    "列表元素应当是文本".to_string(),
                )),
            })
            .collect(),
        _ => Err(类型错误(
            英文值,
            "第 2 个参数应当是文本或文本元组".to_string(),
        )),
    }
}

/// 按码位切出 startswith/endswith 的搜索范围。
fn 文本范围(s: &str, 实参: &[值], 英文值: &str) -> Result<(String, usize, usize), 运行时错误> {
    let 码位: Vec<char> = s.chars().collect();
    let 总 = 码位.len();
    let mut 起 = 0i64;
    let mut 止 = 总 as i64;
    if let Some(值) = 实参.get(2) {
        match 值 {
            值::整数(n) => 起 = *n,
            值::布尔(b) => 起 = if *b { 1 } else { 0 },
            _ => return Err(类型错误(英文值, "起始位置应当是整数".to_string())),
        }
    }
    if let Some(值) = 实参.get(3) {
        match 值 {
            值::整数(n) => 止 = *n,
            值::布尔(b) => 止 = if *b { 1 } else { 0 },
            _ => return Err(类型错误(英文值, "结束位置应当是整数".to_string())),
        }
    }
    if 起 < 0 {
        起 += 总 as i64;
        if 起 < 0 {
            起 = 0;
        }
    }
    if 止 < 0 {
        止 += 总 as i64;
    }
    if 起 > 总 as i64 {
        起 = 总 as i64;
    }
    if 止 > 总 as i64 {
        止 = 总 as i64;
    }
    if 止 < 起 {
        止 = 起;
    }
    let 片: String = 码位[起 as usize..止 as usize].iter().collect();
    Ok((片, 起 as usize, 止 as usize))
}

fn 文本_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "startswith")?;
    let 群 = 取文本群(&实参, 1, "startswith")?;
    let (片, _, _) = 文本范围(&s, &实参, "startswith")?;
    Ok(值::布尔(群.iter().any(|p| 片.starts_with(p.as_str()))))
}
fn 文本_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "endswith")?;
    let 群 = 取文本群(&实参, 1, "endswith")?;
    let (片, _, _) = 文本范围(&s, &实参, "endswith")?;
    Ok(值::布尔(群.iter().any(|p| 片.ends_with(p.as_str()))))
}
/// 在 `[起, 止)` 码位区间里查找子串，返回相对于整个字符串的码位下标。
fn 文本区间查找(s: &str, 实参: &[值], 英文值: &str, 从右: bool) -> Result<Option<usize>, 运行时错误> {
    let (片, 起, _) = 文本范围(s, 实参, 英文值)?;
    let p = 取文本(实参, 1, 英文值)?;
    let 字节偏移 = if 从右 {
        片.rfind(p.as_str())
    } else {
        片.find(p.as_str())
    };
    Ok(字节偏移.map(|i| 起 + 片[..i].chars().count()))
}

fn 文本_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "find")?, &实参, "find", false)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Ok(值::整数(-1)),
    }
}
fn 文本_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "rfind")?, &实参, "rfind", true)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Ok(值::整数(-1)),
    }
}
fn 文本_索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 文本区间查找(&取文本(&实参, 0, "index")?, &实参, "index", false)? {
        Some(i) => Ok(值::整数(i as i64)),
        None => Err(运行时错误::新建("ValueError", "索引：子串未找到")),
    }
}
fn 文本_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "count")?;
    let p = 取文本(&实参, 1, "count")?;
    let (片, _, _) = 文本范围(&s, &实参, "count")?;
    if p.is_empty() {
        return Ok(值::整数(片.chars().count() as i64 + 1));
    }
    Ok(值::整数(片.matches(p.as_str()).count() as i64))
}
fn 文本_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "replace")?;
    let from = 取文本(&实参, 1, "replace")?;
    let 终点 = 取文本(&实参, 2, "replace")?;
    if 实参.len() > 3 && !matches!(实参[3], 值::空) {
        let n = 取整数(&实参, 3, "replace")?;
        if n < 0 {
            return Ok(文本值(s.replace(from.as_str(), 终点.as_str())));
        }
        Ok(文本值(s.replacen(from.as_str(), 终点.as_str(), n as usize)))
    } else {
        Ok(文本值(s.replace(from.as_str(), 终点.as_str())))
    }
}
fn 文本_编码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "encode")?;
    let 编码 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None | Some(值::空) => "utf-8".to_string(),
        _ => "utf-8".to_string(),
    };
    let 字节 = 文本_编码按名(&s, &编码)?;
    Ok(值::字节串(Rc::new(字节)))
}
fn 编码名归一(名: &str) -> String {
    名.chars()
        .filter(|c| *c != '-' && *c != '_' && *c != ' ')
        .collect::<String>()
        .to_ascii_lowercase()
}
fn 文本_编码按名(s: &str, 编码: &str) -> Result<Vec<u8>, 运行时错误> {
    let 名 = 编码名归一(编码);
    match 名.as_str() {
        "utf8" | "u8" | "utf" => Ok(s.as_bytes().to_vec()),
        "ascii" | "usascii" | "646" => {
            if s.is_ascii() {
                Ok(s.as_bytes().to_vec())
            } else {
                Err(运行时错误::新建(
                    "Unicode编码错误",
                    "编码：字符不在 ASCII 范围内",
                ))
            }
        }
        "latin1" | "iso88591" | "8859" => {
            let mut 出: Vec<u8> = Vec::with_capacity(s.len());
            for 字 in s.chars() {
                let 码 = 字 as u32;
                if 码 > 255 {
                    return Err(运行时错误::新建(
                        "Unicode编码错误",
                        "编码：字符不在 Latin-1 范围内",
                    ));
                }
                出.push(码 as u8);
            }
            Ok(出)
        }
        "utf16le" => Ok(s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()),
        "utf16be" => Ok(s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()),
        _ => Err(运行时错误::新建(
            "查找错误",
            &format!("未知编码：{}", 编码),
        )),
    }
}
fn 字节_解码按名(b: &[u8], 编码: &str) -> Result<String, 运行时错误> {
    let 名 = 编码名归一(编码);
    match 名.as_str() {
        "utf8" | "u8" | "utf" => match std::str::from_utf8(b) {
            Ok(s) => Ok(s.to_string()),
            Err(_) => Err(运行时错误::新建(
                "Unicode解码错误",
                "解码：字节序列不是合法的 UTF-8",
            )),
        },
        "ascii" | "usascii" | "646" => {
            if b.is_ascii() {
                Ok(String::from_utf8_lossy(b).to_string())
            } else {
                Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：字节不在 ASCII 范围内",
                ))
            }
        }
        "latin1" | "iso88591" | "8859" => Ok(b.iter().map(|x| *x as char).collect()),
        "utf16le" | "utf16be" => {
            if b.len() % 2 != 0 {
                return Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：UTF-16 字节数必须是偶数",
                ));
            }
            let 单元: Vec<u16> = if 名 == "utf16le" {
                b.chunks(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect()
            } else {
                b.chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect()
            };
            match String::from_utf16(&单元) {
                Ok(s) => Ok(s),
                Err(_) => Err(运行时错误::新建(
                    "Unicode解码错误",
                    "解码：不是合法的 UTF-16",
                )),
            }
        }
        _ => Err(运行时错误::新建(
            "查找错误",
            &format!("未知编码：{}", 编码),
        )),
    }
}
/// 解析一个格式占位符的「字段」部分（`0`、`名`、`0.属性`、`0[键]`），返回取值。
fn 解析格式字段(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: &[值],
    关键字: &[(String, 值)],
    字段: &str,
    自动值: &mut usize,
) -> Result<值, 运行时错误> {
    let (基准, 其余) = match 字段.find(|字符: char| 字符 == '.' || 字符 == '[') {
        Some(k) => (&字段[..k], &字段[k..]),
        None => (字段, ""),
    };
    let mut v = if 基准.is_empty() {
        *自动值 += 1;
        取实参(实参, *自动值, "format")?.clone()
    } else if let Ok(n) = 基准.parse::<usize>() {
        取实参(实参, n + 1, "format")?.clone()
    } else if let Some((_, v)) = 关键字.iter().find(|(名, _)| 名 == 基准) {
        v.clone()
    } else {
        return Err(运行时错误::新建(
            "KeyError",
            format!("格式化：不支持的占位符「{}」", 基准),
        ));
    };
    // 属性与下标：`{0.名字}`、`{0[1]}`。
    let rc: Vec<char> = 其余.chars().collect();
    let mut k = 0usize;
    while k < rc.len() {
        if rc[k] == '.' {
            k += 1;
            let mut 名称 = String::new();
            while k < rc.len() && rc[k] != '.' && rc[k] != '[' {
                名称.push(rc[k]);
                k += 1;
            }
            v = 虚机.取属性(&v, &名称)?;
        } else if rc[k] == '[' {
            k += 1;
            let mut 键值 = String::new();
            while k < rc.len() && rc[k] != ']' {
                键值.push(rc[k]);
                k += 1;
            }
            if k < rc.len() {
                k += 1;
            }
            let 下标 = if let Ok(n) = 键值.parse::<i64>() {
                值::整数(n)
            } else {
                值::文本(Rc::from(键值.as_str()))
            };
            v = 虚机.取项(&v, &下标)?;
        } else {
            k += 1;
        }
    }
    Ok(v)
}

/// 把格式说明里的嵌套字段（`{0:>{1}}`）就地展开成文本。
fn 展开嵌套说明(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: &[值],
    关键字: &[(String, 值)],
    说明: &str,
    自动值: &mut usize,
) -> Result<String, 运行时错误> {
    if !说明.contains('{') {
        return Ok(说明.to_string());
    }
    let chars: Vec<char> = 说明.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' {
                字段.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return Err(运行时错误::新建("ValueError", "格式化：格式说明缺少右花括号"));
            }
            let v = 解析格式字段(虚机, 实参, 关键字, &字段, 自动值)?;
            输出.push_str(&虚机.转文本(&v)?);
            i = j + 1;
        } else {
            输出.push(chars[i]);
            i += 1;
        }
    }
    Ok(输出)
}

fn 文本_格式化(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 支持 `{}`、`{0}`、`{0.属性}`、`{!r}`、`{:.2f}`、`{0:>{1}}` 等常见写法。
    let s = 取文本(&实参, 0, "format")?;
    // 关键字占位符 `"{名}".格式化(名="值")` 走待定关键字。
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
    let chars: Vec<char> = s.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    let mut 自动值 = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                输出.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                字段.push(chars[j]);
                j += 1;
            }
            let mut 转换: Option<char> = None;
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    转换 = Some(chars[j]);
                    j += 1;
                }
            }
            let mut 说明 = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                let mut 嵌套 = 0usize;
                while j < chars.len() {
                    if chars[j] == '{' {
                        嵌套 += 1;
                    } else if chars[j] == '}' {
                        if 嵌套 == 0 {
                            break;
                        }
                        嵌套 -= 1;
                    }
                    说明.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() {
                return Err(运行时错误::新建("ValueError", "格式化：缺少右花括号"));
            }
            // `j` 现在指向 `}`。
            let mut v = 解析格式字段(虚机, &实参, &关键字, &字段, &mut 自动值)?;
            if let Some(cv) = 转换 {
                let 文本2 = match cv {
                    'r' => 虚机.表示(&v)?,
                    's' => 虚机.转文本(&v)?,
                    'a' => 虚机.表示(&v)?,
                    其他 => {
                        return Err(运行时错误::新建(
                            "ValueError",
                            format!("格式化：不支持的转换符「!{}」", 其他),
                        ))
                    }
                };
                v = 值::文本(Rc::from(文本2.as_str()));
            }
            let 说明 = 展开嵌套说明(虚机, &实参, &关键字, &说明, &mut 自动值)?;
            输出.push_str(&应用格式说明(虚机, &v, &说明)?);
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                输出.push('}');
                i += 2;
                continue;
            }
            return Err(运行时错误::新建("ValueError", "格式化：多余的右花括号"));
        } else {
            输出.push(c);
            i += 1;
        }
    }
    Ok(值::文本(Rc::from(输出.as_str())))
}

/// 按格式规格串渲染一个值。
///
/// 语法：`[[填充]对齐][符号][#][0][宽度][,][.精度][类型]`。
/// 把 Rust 的 `1.00e-5` 改写成 CPython 的 `1.00e-05`（指数至少两位，正数带 `+`）。
fn 指数格式(原: &str, 大写: bool) -> String {
    match 原.split_once(['e', 'E']) {
        Some((尾数, 指数)) => {
            let e: i32 = 指数.parse().unwrap_or(0);
            let (尾数, 指数符) = if 大写 {
                (尾数.to_uppercase(), 'E')
            } else {
                (尾数.to_string(), 'e')
            };
            format!(
                "{}{}{}{:02}",
                尾数,
                指数符,
                if e < 0 { '-' } else { '+' },
                e.abs()
            )
        }
        None => 原.to_string(),
    }
}

pub fn 应用格式说明(
    虚机: &mut crate::虚拟机::虚拟机,
    v: &值,
    说明: &str,
) -> Result<String, 运行时错误> {
    if 说明.is_empty() {
        return 虚机.转文本(v);
    }
    let 字符集: Vec<char> = 说明.chars().collect();
    let mut 下标 = 0usize;
    let mut 填充字符 = ' ';
    let mut 对齐值: Option<char> = None;
    if 字符集.len() - 下标 >= 2 && matches!(字符集[下标 + 1], '<' | '>' | '^' | '=') {
        填充字符 = 字符集[下标];
        对齐值 = Some(字符集[下标 + 1]);
        下标 += 2;
    } else if 字符集.len() - 下标 >= 1 && matches!(字符集[下标], '<' | '>' | '^' | '=') {
        对齐值 = Some(字符集[下标]);
        下标 += 1;
    }
    let mut 符号值: Option<char> = None;
    if 字符集.len() - 下标 >= 1 && matches!(字符集[下标], '+' | '-' | ' ') {
        符号值 = Some(字符集[下标]);
        下标 += 1;
    }
    let mut 备选 = false;
    if 字符集.len() - 下标 >= 1 && 字符集[下标] == '#' {
        备选 = true;
        下标 += 1;
    }
    let mut 零值 = false;
    if 字符集.len() - 下标 >= 1 && 字符集[下标] == '0' {
        零值 = true;
        下标 += 1;
    }
    let mut 宽度 = 0usize;
    while 字符集.len() - 下标 >= 1 && 字符集[下标].is_ascii_digit() {
        宽度 = 宽度 * 10 + (字符集[下标] as usize - '0' as usize);
        下标 += 1;
    }
    let mut 逗号 = false;
    if 字符集.len() - 下标 >= 1 && 字符集[下标] == ',' {
        逗号 = true;
        下标 += 1;
    }
    let mut 精度值: Option<usize> = None;
    if 字符集.len() - 下标 >= 1 && 字符集[下标] == '.' {
        下标 += 1;
        let mut p = 0usize;
        while 字符集.len() - 下标 >= 1 && 字符集[下标].is_ascii_digit() {
            p = p * 10 + (字符集[下标] as usize - '0' as usize);
            下标 += 1;
        }
        精度值 = Some(p);
    }
    let 类型值 = if 字符集.len() - 下标 >= 1 { 字符集[下标] } else { '\0' };

    let 数值值 = v.取数值();
    let mut 主体: String;
    let mut 负向值 = false;
    match 类型值 {
        'd' | 'b' | 'o' | 'x' | 'X' => {
            if let 值::大整数(大) = v {
                let 文本错误 = 大.到文本();
                负向值 = 文本错误.starts_with('-');
                主体 = 文本错误.trim_start_matches('-').to_string();
                if 逗号 {
                    主体 = 分组数字(&主体, ',');
                }
            } else {
            let n = match 数值值 {
                Some(n) => n.取整数(),
                None => {
                    return Err(运行时错误::新建(
                        "TypeError",
                        format!("格式化：{} 不能按整数格式化", v.类型名()),
                    ))
                }
            };
            负向值 = n < 0;
            let a = n.unsigned_abs();
            主体 = match 类型值 {
                'b' => format!("{:b}", a),
                'o' => format!("{:o}", a),
                'x' => format!("{:x}", a),
                'X' => format!("{:X}", a),
                _ => a.to_string(),
            };
            if 备选 {
                主体 = match 类型值 {
                    'b' => format!("0b{}", 主体),
                    'o' => format!("0o{}", 主体),
                    'x' => format!("0x{}", 主体),
                    'X' => format!("0X{}", 主体),
                    _ => 主体,
                };
            }
            if 逗号 {
                主体 = 分组数字(&主体, ',');
            }
            }
        }
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%' | 'n' => {
            if 类型值 == 'n' {
                // `n`：整数按十进制（C locale 无分位符），浮点按 `g`。
                let 整数文本 = match v {
                    值::大整数(_) => Some(虚机.转文本(v)?),
                    值::整数(_) | 值::布尔(_) => None,
                    _ => None,
                };
                if let Some(原) = 整数文本 {
                    负向值 = 原.starts_with('-');
                    主体 = 原.trim_start_matches('-').to_string();
                } else if 数值值.as_ref().map(|n| n.是整数值()).unwrap_or(false) {
                    let n = 数值值.map(|x| x.取整数()).unwrap_or(0);
                    负向值 = n < 0;
                    主体 = n.unsigned_abs().to_string();
                } else {
                    let x = 数值值.map(|n| n.取浮点()).unwrap_or(0.0);
                    负向值 = x.is_sign_negative() && x != 0.0;
                    主体 = crate::虚拟机::格式化通用(x.abs(), 精度值.unwrap_or(6).max(1), false);
                }
            } else {
                let x = 数值值.map(|n| n.取浮点()).unwrap_or(0.0);
            负向值 = x.is_sign_negative() && x != 0.0;
            let 轴值 = x.abs();
            let p = 精度值.unwrap_or(6);
            主体 = match 类型值 {
                'f' | 'F' => format!("{:.*}", p, 轴值),
                'e' | 'E' => 指数格式(&format!("{:.*e}", p, 轴值), 类型值 == 'E'),
                '%' => format!("{:.*}", p, 轴值 * 100.0) + "%",
                // `g`/`G`：按 CPython 的规则在定点与科学计数法之间切换，并去掉尾零。
                // `n` 在 C locale 下与 `g` 相同。
                _ => crate::虚拟机::格式化通用(轴值, p.max(1), 类型值 == 'G'),
            };
            if 逗号 {
                主体 = 分组数字(&主体, ',');
            }
            }
        }
        'c' => {
            let n = 数值值.map(|n| n.取整数()).unwrap_or(0);
            主体 = char::from_u32(n as u32).map(|c| c.to_string()).unwrap_or_default();
        }
        's' | '\0' => {
            if let 值::大整数(大) = v {
                let 文本错误 = 大.到文本();
                负向值 = 文本错误.starts_with('-');
                主体 = 文本错误.trim_start_matches('-').to_string();
                if 逗号 {
                    主体 = 分组数字(&主体, ',');
                }
            } else if 逗号 && 数值值.is_some() {
                // `{1234567:,}` 这类写法：按千分位分组。
                let n = 数值值.as_ref().map(|x| x.取整数()).unwrap_or(0);
                负向值 = n < 0;
                主体 = 分组数字(&n.unsigned_abs().to_string(), ',');
                if let Some(p) = 精度值 {
                    主体 = format!("{:.*}", p, n.unsigned_abs() as f64);
                }
            } else {
                主体 = 虚机.转文本(v)?;
                if let Some(p) = 精度值 {
                    主体 = 主体.chars().take(p).collect();
                }
            }
        }
        其他 => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("格式化：不支持的类型符「{}」", 其他),
            ))
        }
    }
    let 符号值前缀 = if 负向值 {
        "-".to_string()
    } else if 数值值.is_some() {
        match 符号值 {
            Some('+') => "+".to_string(),
            Some(' ') => " ".to_string(),
            _ => String::new(),
        }
    } else {
        String::new()
    };
    主体 = format!("{}{}", 符号值前缀, 主体);
    let len = 主体.chars().count();
    if len >= 宽度 {
        return Ok(主体);
    }
    let 填充值 = 宽度 - len;
    let 填充字符值 = if 零值 && 数值值.is_some() {
        // `0` 标志：数值一律用 `0` 填充；没有显式对齐时同时对符号后填充（`=`）。
        if 对齐值.is_none() {
            对齐值 = Some('=');
        }
        '0'
    } else {
        填充字符
    };
    let 对齐值 = 对齐值.unwrap_or_else(|| {
        if 数值值.is_some() {
            '>'
        } else {
            '<'
        }
    });
    let 已填充 = match 对齐值 {
        '<' => format!("{}{}", 主体, 填充字符值.to_string().repeat(填充值)),
        '^' => {
            let 左侧值 = 填充值 / 2;
            let 右侧值 = 填充值 - 左侧值;
            format!(
                "{}{}{}",
                填充字符值.to_string().repeat(左侧值),
                主体,
                填充字符值.to_string().repeat(右侧值)
            )
        }
        '=' => {
            // 符号后面补零。
            if let Some(其余) = 主体.strip_prefix('-').or_else(|| 主体.strip_prefix('+')) {
                let s = 主体.chars().next().unwrap();
                format!("{}{}{}", s, 填充字符值.to_string().repeat(填充值), 其余)
            } else {
                format!("{}{}", 填充字符值.to_string().repeat(填充值), 主体)
            }
        }
        _ => format!("{}{}", 填充字符值.to_string().repeat(填充值), 主体),
    };
    Ok(已填充)
}

fn 去尾零(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let t = s.trim_end_matches('0');
    let t = t.trim_end_matches('.');
    t.to_string()
}

fn 分组数字(s: &str, 分隔符: char) -> String {
    let (int_part, 其余) = match s.find(|c: char| c == '.' || c == 'e' || c == 'E') {
        Some(k) => (&s[..k], &s[k..]),
        None => (s, ""),
    };
    let 数字集: Vec<char> = int_part.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut 输出 = String::new();
    let n = 数字集.len();
    for (i, c) in 数字集.iter().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            输出.push(分隔符);
        }
        输出.push(*c);
    }
    format!("{}{}", 输出, 其余)
}

fn 文本_交换大小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "swapcase")?;
    let 输出: String = s
        .chars()
        .map(|c| {
            if c.is_uppercase() {
                c.to_lowercase().collect::<String>()
            } else if c.is_lowercase() {
                c.to_uppercase().collect::<String>()
            } else {
                c.to_string()
            }
        })
        .collect();
    Ok(文本值(输出))
}
fn 文本_居中(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "center")?;
    let w = 取整数(&实参, 1, "center")?.max(0) as usize;
    let 填充字符 = if 实参.len() > 2 {
        取文本(&实参, 2, "center")?
    } else {
        " ".to_string()
    };
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 合计 = w - 当前;
    // CPython：left = 合计/2 + (合计 & w & 1)，右侧取剩余
    let 左侧值 = 合计 / 2 + ((合计 & w) & 1);
    let 右侧值 = 合计 - 左侧值;
    let 文件计数: String = 填充字符.chars().take(1).collect();
    let 文件计数 = if 文件计数.is_empty() { " ".to_string() } else { 文件计数 };
    Ok(文本值(format!(
        "{}{}{}",
        文件计数.repeat(左侧值),
        s,
        文件计数.repeat(右侧值)
    )))
}
fn 文本_左对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "ljust")?;
    let w = 取整数(&实参, 1, "ljust")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 填充 = if 实参.len() > 2 {
        取文本(&实参, 2, "ljust")?
    } else {
        " ".to_string()
    };
    let 填充字符: String = 填充.chars().take(1).collect();
    let 填充字符 = if 填充字符.is_empty() { " ".to_string() } else { 填充字符 };
    Ok(文本值(format!("{}{}", s, 填充字符.repeat(w - 当前))))
}
fn 文本_右对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rjust")?;
    let w = 取整数(&实参, 1, "rjust")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let 填充 = if 实参.len() > 2 {
        取文本(&实参, 2, "rjust")?
    } else {
        " ".to_string()
    };
    let 填充字符: String = 填充.chars().take(1).collect();
    let 填充字符 = if 填充字符.is_empty() { " ".to_string() } else { 填充字符 };
    Ok(文本值(format!("{}{}", 填充字符.repeat(w - 当前), s)))
}
fn 文本_补零(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "zfill")?;
    let w = 取整数(&实参, 1, "zfill")?.max(0) as usize;
    let 当前 = s.chars().count();
    if 当前 >= w {
        return Ok(文本值(s));
    }
    let (符号值, 主体) = match s.chars().next() {
        Some(c) if c == '+' || c == '-' => (c.to_string(), s[c.len_utf8()..].to_string()),
        _ => (String::new(), s.clone()),
    };
    Ok(文本值(format!("{}{}{}", 符号值, "0".repeat(w - 当前), 主体)))
}
fn 文本_展开制表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "expandtabs")?;
    let n = if 实参.len() > 1 {
        取整数(&实参, 1, "expandtabs")?.max(1) as usize
    } else {
        8
    };
    let mut 输出 = String::new();
    let mut 列 = 0usize;
    for c in s.chars() {
        if c == '\t' {
            let 填充值 = n - (列 % n);
            输出.push_str(&" ".repeat(填充值));
            列 += 填充值;
        } else if c == '\n' || c == '\r' {
            输出.push(c);
            列 = 0;
        } else {
            输出.push(c);
            列 += 1;
        }
    }
    Ok(文本值(输出))
}
fn 文本_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "partition")?;
    let 分隔符 = 取文本(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：空的分隔符"));
    }
    let 片段: Vec<值> = match s.find(分隔符.as_str()) {
        Some(i) => vec![
            文本值(s[..i].to_string()),
            文本值(分隔符.clone()),
            文本值(s[i + 分隔符.len()..].to_string()),
        ],
        None => vec![文本值(s), 文本值(""), 文本值("")],
    };
    Ok(值::元组(Rc::new(片段)))
}
fn 文本_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "rpartition")?;
    let 分隔符 = 取文本(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：空的分隔符"));
    }
    let 片段: Vec<值> = match s.rfind(分隔符.as_str()) {
        Some(i) => vec![
            文本值(s[..i].to_string()),
            文本值(分隔符.clone()),
            文本值(s[i + 分隔符.len()..].to_string()),
        ],
        None => vec![文本值(""), 文本值(""), 文本值(s)],
    };
    Ok(值::元组(Rc::new(片段)))
}
fn 文本_移除前缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "removeprefix")?;
    let p = 取文本(&实参, 1, "removeprefix")?;
    Ok(文本值(s.strip_prefix(p.as_str()).unwrap_or(&s).to_string()))
}
fn 文本_移除后缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "removesuffix")?;
    let p = 取文本(&实参, 1, "removesuffix")?;
    Ok(文本值(s.strip_suffix(p.as_str()).unwrap_or(&s).to_string()))
}
fn 文本_只含数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isdigit")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(|c| c.is_numeric())))
}
fn 文本_只含字母(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isalpha")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(|c| c.is_alphabetic())))
}
fn 文本_只含字母数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isalnum")?;
    Ok(值::布尔(
        !s.is_empty() && s.chars().all(|c| c.is_alphanumeric()),
    ))
}
fn 文本_小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "islower")?;
    Ok(值::布尔(!s.is_empty() && s.chars().any(|c| c.is_lowercase()) && s == s.to_lowercase()))
}
fn 文本_大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isupper")?;
    Ok(值::布尔(!s.is_empty() && s.chars().any(|c| c.is_uppercase()) && s == s.to_uppercase()))
}
fn 文本_只含空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isspace")?;
    Ok(值::布尔(!s.is_empty() && s.chars().all(|c| c.is_whitespace())))
}
fn 文本_可打印(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isprintable")?;
    Ok(值::布尔(!s.chars().any(|c| c.is_control())))
}
fn 文本_是标识符(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isidentifier")?;
    let mut 迭代项 = s.chars();
    let 成功值 = match 迭代项.next() {
        Some(c) => (c.is_alphabetic() || c == '_')
            && 迭代项.all(|c| c.is_alphanumeric() || c == '_')
            && crate::语法规范::关键字自(&s).is_none(),
        None => false,
    };
    Ok(值::布尔(成功值))
}
fn 文本_仅ascii(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "isascii")?;
    Ok(值::布尔(s.is_ascii()))
}
fn 文本_翻译(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "translate")?;
    let 表 = 取实参(&实参, 1, "translate")?;
    let mut 输出 = String::new();
    for c in s.chars() {
        let 键值 = 值::整数(c as i64);
        let 已映射 = match 表 {
            值::字典(d) => d.borrow().取(&键值).cloned(),
            _ => None,
        };
        match 已映射 {
            Some(值::空) => {}
            Some(值::文本(t)) => 输出.push_str(&t),
            Some(值::整数(n)) => {
                if let Some(字符) = char::from_u32(n as u32) {
                    输出.push(字符);
                }
            }
            Some(_) | None => 输出.push(c),
        }
    }
    Ok(文本值(输出))
}
fn 文本_是标题化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "istitle")?;
    let mut 上一项值大小写值 = false;
    let mut 已见大小写值 = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            已见大小写值 = true;
            if 上一项值大小写值 {
                if !c.is_lowercase() {
                    return Ok(值::布尔(false));
                }
            } else if !c.is_uppercase() {
                return Ok(值::布尔(false));
            }
            上一项值大小写值 = true;
        } else {
            上一项值大小写值 = false;
        }
    }
    Ok(值::布尔(已见大小写值))
}
fn 文本_转换表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 实例调用时 args[0] 是 self，跳过它；`x` 是第一个真正的参数。
    let mut d = crate::值模块::字典::新建();
    let x = if 实参.len() > 1 {
        取实参(&实参, 1, "maketrans")?
    } else {
        return Err(类型错误("maketrans", "至少需要一个参数"));
    };
    match x {
        值::字典(src) => {
            for (k, v) in src.borrow().项() {
                d.插入(k, v);
            }
        }
        值::文本(s1) => {
            let 计数一: Vec<char> = s1.chars().collect();
            if 实参.len() > 2 {
                let 序列值2 = 取文本(&实参, 2, "maketrans")?;
                let 计数二: Vec<char> = 序列值2.chars().collect();
                if 计数一.len() != 计数二.len() {
                    return Err(运行时错误::新建(
                        "ValueError",
                        "转换表：两个字符串长度必须相同",
                    ));
                }
                for (a, b) in 计数一.iter().zip(计数二.iter()) {
                    d.插入(值::整数(*a as i64), 值::整数(*b as i64));
                }
            } else {
                for c in 计数一 {
                    d.插入(值::整数(c as i64), 值::整数(c as i64));
                }
            }
            if 实参.len() > 3 {
                let 序列三 = 取文本(&实参, 3, "maketrans")?;
                for c in 序列三.chars() {
                    d.插入(值::整数(c as i64), 值::空);
                }
            }
        }
        _ => return Err(类型错误("maketrans", "参数应当是字符串或字典")),
    }
    Ok(值::新建字典(d))
}
fn 文本_映射格式化(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "format_map")?;
    let 映射值2 = match 取实参(&实参, 1, "format_map")? {
        值::字典(d) => d.clone(),
        其他 => {
            return Err(类型错误(
                "format_map",
                format!("应当传入字典，而得到「{}」", 其他.类型名()),
            ))
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut 输出 = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                输出.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut 字段 = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                字段.push(chars[j]);
                j += 1;
            }
            let mut 转换 = 's';
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    转换 = chars[j];
                    j += 1;
                }
            }
            let mut 说明 = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                while j < chars.len() && chars[j] != '}' {
                    说明.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() || chars[j] != '}' {
                return Err(运行时错误::新建("ValueError", "映射格式化：花括号不配对"));
            }
            if 字段.is_empty() {
                return Err(运行时错误::新建(
                    "IndexError",
                    "映射格式化不支持位置参数，请写字段名",
                ));
            }
            let 键值 = 值::文本(std::rc::Rc::from(字段.as_str()));
            let v = match 映射值2.borrow().取(&键值) {
                Some(v) => v.clone(),
                None => {
                    return Err(运行时错误::新建("KeyError", format!("键 “{}” 不存在", 字段)))
                }
            };
            let v = match 转换 {
                'r' => 文本值(虚机.表示(&v)?),
                'a' => 文本值(虚机.表示(&v)?),
                _ => v,
            };
            if 说明.is_empty() {
                输出.push_str(&虚机.转文本(&v)?);
            } else {
                输出.push_str(&crate::内建类型::应用格式说明(虚机, &v, &说明)?);
            }
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                输出.push('}');
                i += 2;
                continue;
            }
            return Err(运行时错误::新建("ValueError", "映射格式化：花括号不配对"));
        } else {
            输出.push(c);
            i += 1;
        }
    }
    Ok(文本值(输出))
}
fn 文本_转整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "to_int")?;
    let 基准 = if 实参.len() > 1 { 取整数(&实参, 1, "to_int")? } else { 10 };
    match i64::from_str_radix(s.trim(), 基准 as u32) {
        Ok(n) => Ok(值::整数(n)),
        Err(_) => Err(运行时错误::新建(
            "ValueError",
            format!("无法把「{}」转换成整数", s),
        )),
    }
}
fn 文本_转浮点(虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取文本(&实参, 0, "to_float")?;
    虚拟机.取浮点(&值::文本(std::rc::Rc::from(s))).map(值::浮点)
}

// ———————————————————————————————————————————————————————————
// 列表方法
// ———————————————————————————————————————————————————————————

fn 列表_添加(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "append")?;
    l.borrow_mut().push(取实参(&实参, 1, "append")?.clone());
    Ok(值::空)
}
fn 列表_扩展(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "extend")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "extend")?)?;
    l.borrow_mut().extend(项目);
    Ok(值::空)
}
fn 列表_插入(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "insert")?;
    let mut i = 取整数(&实参, 1, "insert")?;
    let n = l.borrow().len() as i64;
    if i < 0 {
        i += n;
    }
    let i = i.clamp(0, n) as usize;
    l.borrow_mut().insert(i, 取实参(&实参, 2, "insert")?.clone());
    Ok(值::空)
}
fn 列表_移除(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "remove")?;
    let 目标 = 取实参(&实参, 1, "remove")?;
    let 项目 = l.borrow().clone();
    for (i, 迭代项) in 项目.iter().enumerate() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            l.borrow_mut().remove(i);
            return Ok(值::空);
        }
    }
    Err(运行时错误::新建("ValueError", "移除：元素不在列表中"))
}
fn 列表_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "pop")?;
    let n = l.borrow().len() as i64;
    if n == 0 {
        return Err(运行时错误::新建("IndexError", "从空列表弹出"));
    }
    let mut i = if 实参.len() > 1 {
        取整数(&实参, 1, "pop")?
    } else {
        -1
    };
    if i < 0 {
        i += n;
    }
    if i < 0 || i >= n {
        return Err(运行时错误::新建("IndexError", "弹出：索引超出范围"));
    }
    let v = l.borrow_mut().remove(i as usize);
    Ok(v)
}
fn 列表_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "clear")?;
    l.borrow_mut().clear();
    Ok(值::空)
}
fn 列表_索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "index")?;
    let 目标 = 取实参(&实参, 1, "index")?;
    let 项目 = l.borrow().clone();
    let 总 = 项目.len() as i64;
    let mut 起 = 0i64;
    let mut 止 = 总;
    if let Some(值) = 实参.get(2) {
        match 值 {
            值::整数(n) => 起 = *n,
            值::布尔(b) => 起 = if *b { 1 } else { 0 },
            _ => return Err(运行时错误::新建("TypeError", "索引：起始位置应当是整数")),
        }
    }
    if let Some(值) = 实参.get(3) {
        match 值 {
            值::整数(n) => 止 = *n,
            值::布尔(b) => 止 = if *b { 1 } else { 0 },
            _ => return Err(运行时错误::新建("TypeError", "索引：结束位置应当是整数")),
        }
    }
    if 起 < 0 {
        起 += 总;
        if 起 < 0 {
            起 = 0;
        }
    }
    if 止 < 0 {
        止 += 总;
    }
    if 起 > 总 {
        起 = 总;
    }
    if 止 > 总 {
        止 = 总;
    }
    if 止 < 起 {
        止 = 起;
    }
    for i in 起 as usize..止 as usize {
        if 虚机.比较(crate::语法树::比较运算::相等, &项目[i], 目标)?.为真() {
            return Ok(值::整数(i as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "索引：元素不在列表中"))
}
fn 列表_计数(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "count")?;
    let 目标 = 取实参(&实参, 1, "count")?;
    let 项目 = l.borrow().clone();
    let mut n = 0i64;
    for 迭代项 in &项目 {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            n += 1;
        }
    }
    Ok(值::整数(n))
}
fn 列表_排序(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "sort")?;
    let mut 反转值 = if 实参.len() > 1 {
        虚机.为真(取实参(&实参, 1, "sort")?)?
    } else {
        false
    };
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
    let mut 键值函数: Option<值> = None;
    for (k, v) in 关键字 {
        match k.as_str() {
            "逆序" | "reverse" => 反转值 = 虚机.为真(&v)?,
            "键" | "key" => 键值函数 = Some(v),
            _ => {}
        }
    }
    let 项目 = l.borrow().clone();
    let n = 项目.len();
    // 待排序的 (键值, 原值) 对；键函数只调用一次，与 CPython 一致。
    let mut 对组: Vec<(值, 值)> = Vec::with_capacity(n);
    for 迭代项 in 项目.iter() {
        let 键值 = match &键值函数 {
            Some(f) => 虚机.调用值(f, vec![迭代项.clone()], vec![])?,
            None => 迭代项.clone(),
        };
        对组.push((键值, 迭代项.clone()));
    }
    // 插入排序（错误无法从闭包里传播，所以手写）。
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            // 逆序时比较方向反过来，但相等键不交换——保持稳定。
            let 交换值 = if 反转值 {
                虚机
                    .比较(crate::语法树::比较运算::小于, &对组[j - 1].0, &对组[j].0)?
                    .为真()
            } else {
                虚机
                    .比较(crate::语法树::比较运算::小于, &对组[j].0, &对组[j - 1].0)?
                    .为真()
            };
            if !交换值 {
                break;
            }
            对组.swap(j, j - 1);
            j -= 1;
        }
    }
    let 已排序: Vec<值> = 对组.into_iter().map(|(_, v)| v).collect();
    *l.borrow_mut() = 已排序;
    Ok(值::空)
}
fn 列表_反转(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "reverse")?;
    l.borrow_mut().reverse();
    Ok(值::空)
}
fn 列表_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let l = 取列表(&实参, 0, "copy")?;
    let 项目 = l.borrow().clone();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(项目))))
}

// ———————————————————————————————————————————————————————————
// 字典方法
// ———————————————————————————————————————————————————————————

fn 取字典(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<字典>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::字典(d) => Ok(d.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字典，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 字典_获取(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "get")?;
    let k = 取实参(&实参, 1, "get")?;
    let 已找到 = d.borrow().取(k).cloned();
    Ok(已找到.unwrap_or_else(|| 实参.get(2).cloned().unwrap_or(值::空)))
}
fn 字典_更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "update")?;
    // `d.update()` 允许零个参数（空操作）；`d.update(x)` 与 `d.update(**k)` 都走这里。
    let Some(源) = 实参.get(1) else {
        for (k, v) in std::mem::take(&mut 虚机.待定关键字) {
            d.borrow_mut().插入(值::文本(k.into()), v);
        }
        return Ok(值::空);
    };
    match 源 {
        值::字典(其他) => {
            let 项目 = 其他.borrow().项();
            for (k, v) in 项目 {
                d.borrow_mut().插入(k, v);
            }
        }
        值::列表(_) | 值::元组(_) | 值::集合(_) => {
            let 项目 = 虚机.迭代为列表(源)?;
            for 迭代项 in 项目 {
                let 对 = 虚机.迭代为列表(&迭代项)?;
                if 对.len() != 2 {
                    return Err(运行时错误::新建("ValueError", "更新：元素不是键值对"));
                }
                d.borrow_mut().插入(对[0].clone(), 对[1].clone());
            }
        }
        其他 => {
            return Err(类型错误(
                "update",
                format!("参数应当是字典或键值对序列，而得到「{}」", 其他.类型名()),
            ))
        }
    }
    for (k, v) in std::mem::take(&mut 虚机.待定关键字) {
        d.borrow_mut().插入(值::文本(k.into()), v);
    }
    Ok(值::空)
}
fn 字典_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "pop")?;
    let k = 取实参(&实参, 1, "pop")?;
    let r = d.borrow_mut().移除(k);
    match r {
        Some(v) => Ok(v),
        None => match 实参.get(2) {
            Some(默认值) => Ok(默认值.clone()),
            None => Err(运行时错误::新建("KeyError", "弹出：键不存在")),
        },
    }
}
fn 字典_弹出项(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "popitem")?;
    let first = d.borrow().键().last().cloned();
    match first {
        Some(k) => {
            let v = d.borrow_mut().移除(&k).unwrap_or(值::空);
            Ok(值::元组(Rc::new(vec![k, v])))
        }
        None => Err(运行时错误::新建("KeyError", "弹出项：字典是空的")),
    }
}
fn 字典_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "clear")?;
    d.borrow_mut().清空();
    Ok(值::空)
}
fn 字典_设置默认(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "setdefault")?;
    let k = 取实参(&实参, 1, "setdefault")?.clone();
    if let Some(v) = d.borrow().取(&k).cloned() {
        return Ok(v);
    }
    let 默认值 = 实参.get(2).cloned().unwrap_or(值::空);
    d.borrow_mut().插入(k, 默认值.clone());
    Ok(默认值)
}
fn 字典_键(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "keys")?;
    Ok(值::字典视图(Rc::clone(&d), 0))
}
fn 字典_值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "values")?;
    Ok(值::字典视图(Rc::clone(&d), 1))
}
fn 字典_项目(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "项目")?;
    Ok(值::字典视图(Rc::clone(&d), 2))
}
fn 字典_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let d = 取字典(&实参, 0, "copy")?;
    let mut 输出 = 字典::新建();
    for (k, v) in d.borrow().项() {
        输出.插入(k, v);
    }
    Ok(值::字典(Rc::new(std::cell::RefCell::new(输出))))
}
fn 字典_从键(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let keys = 虚机.迭代为列表(取实参(&实参, 1, "fromkeys")?)?;
    let 默认值 = 实参.get(2).cloned().unwrap_or(值::空);
    let mut 输出 = 字典::新建();
    for k in keys {
        输出.插入(k, 默认值.clone());
    }
    Ok(值::字典(Rc::new(std::cell::RefCell::new(输出))))
}

// ———————————————————————————————————————————————————————————
// 集合方法
// ———————————————————————————————————————————————————————————

fn 取集合(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<std::cell::RefCell<crate::值模块::集合值>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::集合(s) => Ok(s.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是集合，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 集合_包含(列表项: &[值], v: &值) -> bool {
    列表项.iter().any(|x| x == v)
}

fn 集合_添加(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "add")?;
    let v = 取实参(&实参, 1, "add")?.clone();
    s.borrow_mut().插入(v);
    Ok(值::空)
}
fn 集合_移除(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "remove")?;
    let v = 取实参(&实参, 1, "remove")?;
    let r = s.borrow_mut().移除(v);
    match r {
        Some(_) => Ok(值::空),
        None => Err(运行时错误::新建("KeyError", "移除：元素不在集合中")),
    }
}
fn 集合_丢弃(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "discard")?;
    let v = 取实参(&实参, 1, "discard")?;
    s.borrow_mut().丢弃(v);
    Ok(值::空)
}
fn 集合_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "pop")?;
    let first = s.borrow().条目.first().cloned();
    match first {
        Some(v) => {
            s.borrow_mut().移除(&v);
            Ok(v)
        }
        None => Err(运行时错误::新建("KeyError", "从空集合弹出")),
    }
}
fn 集合_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "clear")?;
    s.borrow_mut().清空();
    Ok(值::空)
}
fn 集合_更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "update")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "update")?)?;
    let mut b = s.borrow_mut();
    for v in 项目 {
        b.插入(v);
    }
    Ok(值::空)
}
fn 集合_交集更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "intersection_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection_update")?)?;
    s.borrow_mut().保留(|x| 集合_包含(&其他, x));
    Ok(值::空)
}
fn 集合_差集更新(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "difference_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference_update")?)?;
    s.borrow_mut().保留(|x| !集合_包含(&其他, x));
    Ok(值::空)
}
fn 集合_对称差集更新(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "symmetric_difference_update")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference_update")?)?;
    let 输出 = 对称差集(&s.borrow().转向量(), &其他);
    s.borrow_mut().替换(输出);
    Ok(值::空)
}
fn 对称差集(a: &[值], b: &[值]) -> Vec<值> {
    let mut 输出: Vec<值> = Vec::new();
    for x in a {
        if !集合_包含(b, x) {
            输出.push(x.clone());
        }
    }
    for y in b {
        if !集合_包含(a, y) {
            输出.push(y.clone());
        }
    }
    输出
}
fn 集合_是子集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "issubset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issubset")?)?;
    let b = s.borrow();
    Ok(值::布尔(b.迭代().all(|x| 集合_包含(&其他, x))))
}
fn 集合_是超集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "issuperset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issuperset")?)?;
    let b = s.borrow();
    Ok(值::布尔(其他.iter().all(|x| b.包含(x))))
}
fn 集合_无交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "isdisjoint")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "isdisjoint")?)?;
    let b = s.borrow();
    Ok(值::布尔(其他.iter().all(|x| !b.包含(x))))
}
fn 集合_并集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "union")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "union")?)?;
    let mut 输出 = s.borrow().转向量();
    for v in 其他 {
        if !集合_包含(&输出, &v) {
            输出.push(v);
        }
    }
    Ok(值::新建集合(输出))
}
fn 集合_交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "intersection")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection")?)?;
    let b = s.borrow();
    let 输出: Vec<值> = b.迭代().filter(|x| 集合_包含(&其他, x)).cloned().collect();
    Ok(值::新建集合(输出))
}
fn 集合_差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference")?)?;
    let b = s.borrow();
    let 输出: Vec<值> = b.迭代().filter(|x| !集合_包含(&其他, x)).cloned().collect();
    Ok(值::新建集合(输出))
}
fn 集合_对称差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "symmetric_difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference")?)?;
    let 输出 = 对称差集(&s.borrow().转向量(), &其他);
    Ok(值::新建集合(输出))
}
fn 集合_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取集合(&实参, 0, "copy")?;
    let b = s.borrow().转向量();
    Ok(值::新建集合(b))
}

// ———————————————————————————————————————————————————————————
// 元组方法
// ———————————————————————————————————————————————————————————

fn 取元组(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<Vec<值>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::元组(t) => Ok(t.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是元组，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 元组_计数(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 取元组(&实参, 0, "count")?;
    let 目标 = 取实参(&实参, 1, "count")?;
    let mut n = 0i64;
    for 迭代项 in t.iter() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            n += 1;
        }
    }
    Ok(值::整数(n))
}
fn 元组_索引(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let t = 取元组(&实参, 0, "index")?;
    let 目标 = 取实参(&实参, 1, "index")?;
    for (i, 迭代项) in t.iter().enumerate() {
        if 虚机.比较(crate::语法树::比较运算::相等, 迭代项, 目标)?.为真() {
            return Ok(值::整数(i as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "索引：元素不在元组中"))
}

// ———————————————————————————————————————————————————————————
// 字节串方法
// ———————————————————————————————————————————————————————————

fn 取字节串(实参: &[值], i: usize, 英文值: &str) -> Result<Rc<Vec<u8>>, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::字节串(b) => Ok(b.clone()),
        值::字节数组(b) => Ok(Rc::new(b.borrow().clone())),
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

/// 可选的第二个字节串参数（缺省或 `空` 都当作「没有」）。
fn 取可选字节串(实参: &[值], i: usize, 英文值: &str) -> Result<Option<Vec<u8>>, 运行时错误> {
    match 实参.get(i) {
        None | Some(值::空) => Ok(None),
        Some(值::字节串(b)) => Ok(Some(b.as_ref().clone())),
        Some(其他) => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

/// 可选的整数参数（缺省或 `空` 都当作「没有」）。
fn 取可选整数(实参: &[值], i: usize) -> Option<i64> {
    match 实参.get(i) {
        Some(值::整数(n)) => Some(*n),
        Some(值::布尔(b)) => Some(*b as i64),
        _ => None,
    }
}

/// 把可能为负的起止下标规整到 `[0, len]` 区间。
fn 限制范围(len: usize, 起点: Option<i64>, 结束: Option<i64>) -> (usize, usize) {
    let n = len as i64;
    let mut s = 起点.unwrap_or(0);
    let mut e = 结束.unwrap_or(n);
    if s < 0 {
        s += n;
    }
    if e < 0 {
        e += n;
    }
    let s = s.clamp(0, n) as usize;
    let e = e.clamp(0, n) as usize;
    (s, e.max(s))
}

/// 在 `hay[start..end]` 里找 `needle`，返回相对 `hay` 的绝对下标。
fn 在范围内查找(hay: &[u8], needle: &[u8], 起点: usize, 结束: usize, rev: bool) -> Option<usize> {
    if 起点 > 结束 || 结束 > hay.len() {
        return None;
    }
    let 窗口值 = &hay[起点..结束];
    let 位置 = if rev {
        if needle.is_empty() {
            Some(窗口值.len())
        } else if 窗口值.len() >= needle.len() {
            (0..=窗口值.len() - needle.len())
                .rev()
                .find(|&i| &窗口值[i..i + needle.len()] == needle)
        } else {
            None
        }
    } else {
        查找字节(窗口值, needle)
    };
    位置.map(|p| 起点 + p)
}

fn 字节串_解码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "decode")?;
    let 编码 = match 实参.get(1) {
        Some(值::文本(t)) => t.to_string(),
        None | Some(值::空) => "utf-8".to_string(),
        _ => "utf-8".to_string(),
    };
    Ok(文本值(字节_解码按名(&b, &编码)?))
}
fn 字节串_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "hex")?;
    let mut s = String::with_capacity(b.len() * 2);
    for x in b.iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(文本值(s))
}
fn 按空白分割(b: &[u8], 最大分割数: i64) -> Vec<Vec<u8>> {
    let mut 输出: Vec<Vec<u8>> = Vec::new();
    let mut i = 0usize;
    if 最大分割数 < 0 {
        while i < b.len() {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let 起点 = i;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            输出.push(b[起点..i].to_vec());
        }
        return 输出;
    }
    while i < b.len() && 输出.len() < 最大分割数 as usize {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            return 输出;
        }
        let 起点 = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        输出.push(b[起点..i].to_vec());
    }
    let 其余 = 去空白边界(&b[i..], &None, true, false);
    let 尾部值 = &b[i + 其余.0..];
    if !尾部值.is_empty() {
        输出.push(尾部值.to_vec());
    }
    输出
}

fn 分割片段(b: &[u8], 分隔符: &Option<Vec<u8>>, 最大分割数: i64) -> Result<Vec<Vec<u8>>, 运行时错误> {
    let 片段集 = match 分隔符 {
        None => 按空白分割(b, 最大分割数),
        Some(分隔符) => {
            if 分隔符.is_empty() {
                return Err(运行时错误::新建("ValueError", "分割：分隔符不能为空"));
            }
            let mut 输出: Vec<Vec<u8>> = Vec::new();
            let mut 当前: Vec<u8> = Vec::new();
            let mut i = 0usize;
            let mut 分割集 = 0i64;
            while i < b.len() {
                if 最大分割数 >= 0
                    && 分割集 >= 最大分割数
                    && i + 分隔符.len() <= b.len()
                    && &b[i..i + 分隔符.len()] == 分隔符.as_slice()
                {
                    当前.extend_from_slice(&b[i..]);
                    i = b.len();
                    break;
                }
                if i + 分隔符.len() <= b.len() && &b[i..i + 分隔符.len()] == 分隔符.as_slice() {
                    输出.push(std::mem::take(&mut 当前));
                    分割集 += 1;
                    i += 分隔符.len();
                } else {
                    当前.push(b[i]);
                    i += 1;
                }
            }
            输出.push(当前);
            输出
        }
    };
    Ok(片段集)
}

fn 字节串_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "split")?;
    let 分隔符 = 取可选字节串(&实参, 1, "split")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&b, &分隔符, 最大分割数)?;
    let 列表项: Vec<值> = 片段集.into_iter().map(|p| 值::字节串(Rc::new(p))).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}
fn 字节串_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "replace")?;
    let from = 取字节串(&实参, 1, "replace")?;
    let 终点 = 取字节串(&实参, 2, "replace")?;
    let 计数 = 取可选整数(&实参, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(值::字节串(b));
    }
    let mut 输出: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut 完成值 = 0i64;
    while i < b.len() {
        if (计数 < 0 || 完成值 < 计数)
            && i + from.len() <= b.len()
            && &b[i..i + from.len()] == from.as_slice()
        {
            输出.extend_from_slice(&终点);
            完成值 += 1;
            i += from.len();
        } else {
            输出.push(b[i]);
            i += 1;
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}
fn 去空白字节(c: u8, 集合值2: &Option<Vec<u8>>) -> bool {
    match 集合值2 {
        Some(s) => s.contains(&c),
        None => c.is_ascii_whitespace(),
    }
}
fn 去空白边界(b: &[u8], 集合值2: &Option<Vec<u8>>, 左侧值: bool, 右侧值: bool) -> (usize, usize) {
    let mut 起点 = 0usize;
    let mut 结束 = b.len();
    if 左侧值 {
        while 起点 < 结束 && 去空白字节(b[起点], 集合值2) {
            起点 += 1;
        }
    }
    if 右侧值 {
        while 结束 > 起点 && 去空白字节(b[结束 - 1], 集合值2) {
            结束 -= 1;
        }
    }
    (起点, 结束)
}
fn 字节串_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "strip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "strip")?;
    let (s, e) = 去空白边界(&b, &集合值2, true, true);
    Ok(值::字节串(Rc::new(b[s..e].to_vec())))
}
fn 字节串_去左空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "lstrip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "lstrip")?;
    let (s, _) = 去空白边界(&b, &集合值2, true, false);
    Ok(值::字节串(Rc::new(b[s..].to_vec())))
}
fn 字节串_去右空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rstrip")?;
    let 集合值2 = 取可选字节串(&实参, 1, "rstrip")?;
    let (_, e) = 去空白边界(&b, &集合值2, false, true);
    Ok(值::字节串(Rc::new(b[..e].to_vec())))
}
fn 字节串_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "startswith")?;
    let p = 取字节串(&实参, 1, "startswith")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(
        e - s >= p.len() && &b[s..s + p.len()] == p.as_slice(),
    ))
}
fn 字节串_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "endswith")?;
    let p = 取字节串(&实参, 1, "endswith")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(
        e - s >= p.len() && &b[e - p.len()..e] == p.as_slice(),
    ))
}
fn 查找字节(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}
fn 字节串_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "find")?;
    let p = 取字节串(&实参, 1, "find")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(
        在范围内查找(&b, &p, s, e, false).map(|i| i as i64).unwrap_or(-1),
    ))
}
fn 字节串_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rfind")?;
    let p = 取字节串(&实参, 1, "rfind")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(
        在范围内查找(&b, &p, s, e, true).map(|i| i as i64).unwrap_or(-1),
    ))
}
fn 字节串_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "count")?;
    let p = 取字节串(&实参, 1, "count")?;
    let (s, e) = 限制范围(b.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    let 窗口值 = &b[s..e];
    if p.is_empty() {
        return Ok(值::整数(窗口值.len() as i64 + 1));
    }
    let mut n = 0i64;
    let mut i = 0usize;
    while i + p.len() <= 窗口值.len() {
        if &窗口值[i..i + p.len()] == p.as_slice() {
            n += 1;
            i += p.len();
        } else {
            i += 1;
        }
    }
    Ok(值::整数(n))
}
fn 字节串_转大写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "upper")?;
    Ok(值::字节串(Rc::new(b.iter().map(|x| x.to_ascii_uppercase()).collect())))
}
fn 字节串_转小写(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "lower")?;
    Ok(值::字节串(Rc::new(b.iter().map(|x| x.to_ascii_lowercase()).collect())))
}
fn 字节串_只含数字(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isdigit")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_digit())))
}
fn 字节串_只含字母(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isalpha")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_alphabetic())))
}
fn 字节串_只含空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "isspace")?;
    Ok(值::布尔(!b.is_empty() && b.iter().all(|x| x.is_ascii_whitespace())))
}
fn 字节串_连接(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取字节串(&实参, 0, "join")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "join")?)?;
    let mut 输出: Vec<u8> = Vec::new();
    for (i, 迭代项) in 项目.iter().enumerate() {
        if i > 0 {
            输出.extend_from_slice(&分隔符);
        }
        match 迭代项 {
            值::字节串(b) => 输出.extend_from_slice(b),
            其他 => {
                return Err(类型错误(
                    "join",
                    format!("序列元素应当是字节串，而得到「{}」", 其他.类型名()),
                ))
            }
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

fn 合并前段(mut 片段集: Vec<Vec<u8>>, 保留值: usize, 分隔符: &[u8]) -> Vec<Vec<u8>> {
    if 片段集.len() <= 保留值 {
        return 片段集;
    }
    let n = 片段集.len() - 保留值 + 1;
    let mut 头部: Vec<u8> = Vec::new();
    for (i, p) in 片段集.drain(..n).enumerate() {
        if i > 0 {
            头部.extend_from_slice(分隔符);
        }
        头部.extend_from_slice(&p);
    }
    let mut 输出 = vec![头部];
    输出.extend(片段集);
    输出
}

fn 字节串_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rsplit")?;
    let 分隔符选项值 = 取可选字节串(&实参, 1, "rsplit")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = match &分隔符选项值 {
        None => 按空白分割(&b, -1),
        Some(分隔符) => {
            if 分隔符.is_empty() {
                return Err(运行时错误::新建("ValueError", "右分割：分隔符不能为空"));
            }
            let mut 输出: Vec<Vec<u8>> = Vec::new();
            let mut 当前: Vec<u8> = Vec::new();
            let mut i = 0usize;
            while i < b.len() {
                if i + 分隔符.len() <= b.len() && &b[i..i + 分隔符.len()] == 分隔符.as_slice() {
                    输出.push(std::mem::take(&mut 当前));
                    i += 分隔符.len();
                } else {
                    当前.push(b[i]);
                    i += 1;
                }
            }
            输出.push(当前);
            输出
        }
    };
    let 合并值 = if 最大分割数 < 0 {
        片段集
    } else {
        let 分隔符: &[u8] = 分隔符选项值.as_deref().unwrap_or(b" ");
        合并前段(片段集, (最大分割数 + 1) as usize, 分隔符)
    };
    let 列表项: Vec<值> = 合并值.into_iter().map(|p| 值::字节串(Rc::new(p))).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

fn 分区(b: &[u8], 分隔符: &[u8], rev: bool) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let 位置 = if rev {
        在范围内查找(b, 分隔符, 0, b.len(), true)
    } else {
        查找字节(b, 分隔符)
    };
    match 位置 {
        Some(i) => (
            b[..i].to_vec(),
            分隔符.to_vec(),
            b[i + 分隔符.len()..].to_vec(),
        ),
        None => {
            if rev {
                (Vec::new(), Vec::new(), b.to_vec())
            } else {
                (b.to_vec(), Vec::new(), Vec::new())
            }
        }
    }
}
fn 字节串_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "partition")?;
    let 分隔符 = 取字节串(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&b, &分隔符, false);
    Ok(值::元组(Rc::new(vec![
        值::字节串(Rc::new(x)),
        值::字节串(Rc::new(y)),
        值::字节串(Rc::new(z)),
    ])))
}
fn 字节串_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rpartition")?;
    let 分隔符 = 取字节串(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&b, &分隔符, true);
    Ok(值::元组(Rc::new(vec![
        值::字节串(Rc::new(x)),
        值::字节串(Rc::new(y)),
        值::字节串(Rc::new(z)),
    ])))
}

fn 字节串_分割行(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "splitlines")?;
    let 保留结尾 = matches!(实参.get(1), Some(值::布尔(true)));
    let mut 输出: Vec<值> = Vec::new();
    let mut 当前: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' || c == b'\r' {
            if 保留结尾 {
                当前.push(c);
            }
            if c == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                if 保留结尾 {
                    当前.push(b'\n');
                }
                i += 1;
            }
            输出.push(值::字节串(Rc::new(std::mem::take(&mut 当前))));
            i += 1;
        } else {
            当前.push(c);
            i += 1;
        }
    }
    if !当前.is_empty() {
        输出.push(值::字节串(Rc::new(当前)));
    }
    Ok(值::列表(Rc::new(std::cell::RefCell::new(输出))))
}

fn 字节串_移除前缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "removeprefix")?;
    let p = 取字节串(&实参, 1, "removeprefix")?;
    let 其余 = if !p.is_empty() && b.starts_with(&p) { b[p.len()..].to_vec() } else { b.as_ref().clone() };
    Ok(值::字节串(Rc::new(其余)))
}
fn 字节串_移除后缀(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "removesuffix")?;
    let p = 取字节串(&实参, 1, "removesuffix")?;
    let 其余 = if !p.is_empty() && b.ends_with(&p) { b[..b.len() - p.len()].to_vec() } else { b.as_ref().clone() };
    Ok(值::字节串(Rc::new(其余)))
}

fn 填充(实参: &[值], 英文值: &str) -> Result<(usize, u8), 运行时错误> {
    let 宽度 = 取整数(实参, 1, 英文值)?;
    let 填充字符 = match 实参.get(2) {
        None => b' ',
        Some(值::字节串(f)) => {
            if f.len() != 1 {
                return Err(运行时错误::新建("TypeError", "填充字符必须恰好一个字节"));
            }
            f[0]
        }
        Some(其他) => {
            return Err(类型错误(英文值, format!("填充物应当是字节串，而得到「{}」", 其他.类型名())))
        }
    };
    Ok((宽度.max(0) as usize, 填充字符))
}
fn 字节串_居中(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "center")?;
    let (w, 填充字符) = 填充(&实参, "center")?;
    let n = b.len();
    if w <= n {
        return Ok(值::字节串(b));
    }
    let 左侧值 = (w - n) / 2;
    let 右侧值 = w - n - 左侧值;
    let mut 输出 = vec![填充字符; 左侧值];
    输出.extend_from_slice(&b);
    输出.extend(std::iter::repeat(填充字符).take(右侧值));
    Ok(值::字节串(Rc::new(输出)))
}
fn 字节串_左对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "ljust")?;
    let (w, 填充字符) = 填充(&实参, "ljust")?;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let mut 输出 = b.as_ref().clone();
    输出.extend(std::iter::repeat(填充字符).take(w - b.len()));
    Ok(值::字节串(Rc::new(输出)))
}
fn 字节串_右对齐(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "rjust")?;
    let (w, 填充字符) = 填充(&实参, "rjust")?;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let mut 输出 = vec![填充字符; w - b.len()];
    输出.extend_from_slice(&b);
    Ok(值::字节串(Rc::new(输出)))
}
fn 字节串_补零(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "zfill")?;
    let w = 取整数(&实参, 1, "zfill")?.max(0) as usize;
    if w <= b.len() {
        return Ok(值::字节串(b));
    }
    let 填充值 = w - b.len();
    let (符号值, 主体) = match b.first() {
        Some(&c) if c == b'+' || c == b'-' => (vec![c], b[1..].to_vec()),
        _ => (Vec::new(), b.as_ref().clone()),
    };
    let mut 输出 = 符号值;
    输出.extend(std::iter::repeat(b'0').take(填充值));
    输出.extend_from_slice(&主体);
    Ok(值::字节串(Rc::new(输出)))
}
fn 字节串_展开制表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节串(&实参, 0, "expandtabs")?;
    let 制表符 = 取可选整数(&实参, 1).unwrap_or(8).max(1) as usize;
    let mut 输出: Vec<u8> = Vec::new();
    let mut 列 = 0usize;
    for &c in b.iter() {
        match c {
            b'\n' | b'\r' => {
                输出.push(c);
                列 = 0;
            }
            b'\t' => {
                let n = 制表符 - (列 % 制表符);
                输出.extend(std::iter::repeat(b' ').take(n));
                列 += n;
            }
            _ => {
                输出.push(c);
                列 += 1;
            }
        }
    }
    Ok(值::字节串(Rc::new(输出)))
}

// ———————————————————————————————————————————————————————————
// 字节数组（bytearray）方法
// ———————————————————————————————————————————————————————————

fn 取字节数组(实参: &[值], 英文值: &str) -> Result<Rc<std::cell::RefCell<Vec<u8>>>, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::字节数组(b) => Ok(b.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第一个参数应当是字节数组，而得到「{}」", 其他.类型名()),
        )),
    }
}

fn 取字节数组字节(实参: &[值], i: usize, 英文值: &str) -> Result<u8, 运行时错误> {
    match 取实参(实参, i, 英文值)? {
        值::整数(n) => {
            if *n < 0 || *n > 255 {
                Err(运行时错误::新建(
                    "ValueError",
                    format!("{}：字节必须在 0..256 之间，得到 {}", 英文值, n),
                ))
            } else {
                Ok(*n as u8)
            }
        }
        其他 => Err(类型错误(
            英文值,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, 其他.类型名()),
        )),
    }
}

fn 字节数组_添加(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "append")?;
    let x = 取字节数组字节(&实参, 1, "append")?;
    b.borrow_mut().push(x);
    Ok(值::空)
}

fn 字节数组_扩展(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "extend")?;
    let 项目 = 虚机.迭代为列表(取实参(&实参, 1, "extend")?)?;
    let mut 输出: Vec<u8> = Vec::with_capacity(项目.len());
    for 迭代项 in 项目 {
        输出.push(虚机.取字节(&迭代项)?);
    }
    b.borrow_mut().extend_from_slice(&输出);
    Ok(值::空)
}

fn 字节数组_插入(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "insert")?;
    let 下标 = 取整数(&实参, 1, "insert")?;
    let x = 取字节数组字节(&实参, 2, "insert")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    let 位置值 = if 下标 < 0 { (下标 + n).max(0) } else { 下标.min(n) };
    v.insert(位置值 as usize, x);
    Ok(值::空)
}

fn 字节数组_弹出(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "pop")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    if n == 0 {
        return Err(运行时错误::新建("IndexError", "pop 从空字节数组弹出"));
    }
    let 下标 = match 实参.get(1) {
        Some(值::整数(i)) => *i,
        Some(其他) => {
            return Err(类型错误(
                "pop",
                format!("索引应当是整数，而得到「{}」", 其他.类型名()),
            ))
        }
        None => -1,
    };
    let 位置值 = if 下标 < 0 { 下标 + n } else { 下标 };
    if 位置值 < 0 || 位置值 >= n {
        return Err(运行时错误::新建("IndexError", format!("pop 索引越界：{}", 下标)));
    }
    let x = v.remove(位置值 as usize);
    Ok(值::整数(x as i64))
}

fn 字节数组_移除(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "remove")?;
    let x = 取字节数组字节(&实参, 1, "remove")?;
    let mut v = b.borrow_mut();
    match v.iter().position(|&c| c == x) {
        Some(i) => {
            v.remove(i);
            Ok(值::空)
        }
        None => Err(运行时错误::新建("ValueError", "remove：字节数组里没有这个值")),
    }
}

fn 字节数组_清空(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取字节数组(&实参, "clear")?.borrow_mut().clear();
    Ok(值::空)
}

fn 字节数组_反转(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    取字节数组(&实参, "reverse")?.borrow_mut().reverse();
    Ok(值::空)
}

fn 字节数组_排序(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "sort")?;
    let 关键字 = std::mem::take(&mut 虚机.待定关键字);
    let mut 反转值 = false;
    for (k, v) in 关键字 {
        if k == "负序" {
            反转值 = matches!(v, 值::布尔(true));
        } else if k == "键" || k == "逆" {
            return Err(类型错误("sort", format!("尚不支持关键字参数 “{}”", k)));
        }
    }
    b.borrow_mut().sort();
    if 反转值 {
        b.borrow_mut().reverse();
    }
    Ok(值::空)
}

fn 字节数组_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "copy")?;
    let 输出 = b.borrow().clone();
    Ok(值::字节数组(Rc::new(std::cell::RefCell::new(输出))))
}

fn 字节数组_计数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "count")?;
    let x = 取字节数组字节(&实参, 1, "count")?;
    let n = b.borrow().iter().filter(|&&c| c == x).count() as i64;
    Ok(值::整数(n))
}

fn 字节数组_索引(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "index")?;
    let x = 取字节数组字节(&实参, 1, "index")?;
    let v = b.borrow();
    let n = v.len() as i64;
    let mut 起点 = 实参.get(2).map(|_| 取整数(&实参, 2, "index")).transpose()?.unwrap_or(0);
    let mut 结束 = 实参.get(3).map(|_| 取整数(&实参, 3, "index")).transpose()?.unwrap_or(n);
    if 起点 < 0 {
        起点 += n;
    }
    if 结束 < 0 {
        结束 += n;
    }
    let 起点 = 起点.max(0) as usize;
    let 结束 = (结束.max(0) as usize).min(v.len());
    if 起点 < 结束 {
        if let Some(i) = v[起点..结束].iter().position(|&c| c == x) {
            return Ok(值::整数((起点 + i) as i64));
        }
    }
    Err(运行时错误::新建("ValueError", "index：字节数组里没有这个值"))
}

fn 字节数组_解码(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "decode")?;
    let r = match std::str::from_utf8(&b.borrow()) {
        Ok(s) => Ok(文本值(s.to_string())),
        Err(_) => Err(运行时错误::新建(
            "UnicodeDecodeError",
            "解码：字节序列不是合法的 UTF-8",
        )),
    };
    r
}

fn 字节数组_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let b = 取字节数组(&实参, "hex")?;
    let mut s = String::with_capacity(b.borrow().len() * 2);
    for x in b.borrow().iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(文本值(s))
}

fn 字节数组_包装(v: Vec<u8>) -> 值 {
    值::字节数组(Rc::new(std::cell::RefCell::new(v)))
}

fn 字节数组_分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "split")?.borrow().clone();
    let 分隔符 = 取可选字节串(&实参, 1, "split")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&字节值, &分隔符, 最大分割数)?;
    let 列表项: Vec<值> = 片段集.into_iter().map(字节数组_包装).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

fn 字节数组_右分割(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rsplit")?.borrow().clone();
    let 分隔符选项值 = 取可选字节串(&实参, 1, "rsplit")?;
    let 最大分割数 = 取可选整数(&实参, 2).unwrap_or(-1);
    let 片段集 = 分割片段(&字节值, &分隔符选项值, -1)?;
    let 合并值 = if 最大分割数 < 0 {
        片段集
    } else {
        合并前段(片段集, (最大分割数 + 1) as usize, 分隔符选项值.as_deref().unwrap_or(b" "))
    };
    let 列表项: Vec<值> = 合并值.into_iter().map(字节数组_包装).collect();
    Ok(值::列表(Rc::new(std::cell::RefCell::new(列表项))))
}

fn 字节数组_分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "partition")?.borrow().clone();
    let 分隔符 = 取字节串(&实参, 1, "partition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&字节值, &分隔符, false);
    Ok(值::元组(Rc::new(vec![字节数组_包装(x), 字节数组_包装(y), 字节数组_包装(z)])))
}

fn 字节数组_右分区(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rpartition")?.borrow().clone();
    let 分隔符 = 取字节串(&实参, 1, "rpartition")?;
    if 分隔符.is_empty() {
        return Err(运行时错误::新建("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = 分区(&字节值, &分隔符, true);
    Ok(值::元组(Rc::new(vec![字节数组_包装(x), 字节数组_包装(y), 字节数组_包装(z)])))
}

fn 字节数组_分割行(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "splitlines")?.borrow().clone();
    let 保留结尾 = matches!(实参.get(1), Some(值::布尔(true)));
    let mut 输出: Vec<值> = Vec::new();
    let mut 当前: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < 字节值.len() {
        let c = 字节值[i];
        if c == b'\n' || c == b'\r' {
            if 保留结尾 {
                当前.push(c);
            }
            if c == b'\r' && i + 1 < 字节值.len() && 字节值[i + 1] == b'\n' {
                if 保留结尾 {
                    当前.push(b'\n');
                }
                i += 1;
            }
            输出.push(字节数组_包装(std::mem::take(&mut 当前)));
            i += 1;
        } else {
            当前.push(c);
            i += 1;
        }
    }
    if !当前.is_empty() {
        输出.push(字节数组_包装(当前));
    }
    Ok(值::列表(Rc::new(std::cell::RefCell::new(输出))))
}

fn 字节数组_去空白(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "strip")?.borrow().clone();
    let 集合值2 = 取可选字节串(&实参, 1, "strip")?;
    let (s, e) = 去空白边界(&字节值, &集合值2, true, true);
    Ok(字节数组_包装(字节值[s..e].to_vec()))
}

fn 字节数组_替换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "replace")?.borrow().clone();
    let from = 取字节串(&实参, 1, "replace")?;
    let 终点 = 取字节串(&实参, 2, "replace")?;
    let 计数 = 取可选整数(&实参, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(字节数组_包装(字节值));
    }
    let mut 输出: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut 完成值 = 0i64;
    while i < 字节值.len() {
        if (计数 < 0 || 完成值 < 计数) && i + from.len() <= 字节值.len() && &字节值[i..i + from.len()] == from.as_slice() {
            输出.extend_from_slice(&终点);
            i += from.len();
            完成值 += 1;
        } else {
            输出.push(字节值[i]);
            i += 1;
        }
    }
    Ok(字节数组_包装(输出))
}

fn 字节数组_查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "find")?.borrow().clone();
    let p = 取字节串(&实参, 1, "find")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(在范围内查找(&字节值, &p, s, e, false).map(|i| i as i64).unwrap_or(-1)))
}

fn 字节数组_右查找(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "rfind")?.borrow().clone();
    let p = 取字节串(&实参, 1, "rfind")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::整数(在范围内查找(&字节值, &p, s, e, true).map(|i| i as i64).unwrap_or(-1)))
}

fn 字节数组_开始于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "startswith")?.borrow().clone();
    let p = 取字节串(&实参, 1, "startswith")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(e - s >= p.len() && &字节值[s..s + p.len()] == p.as_slice()))
}

fn 字节数组_结束于(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 字节值 = 取字节数组(&实参, "endswith")?.borrow().clone();
    let p = 取字节串(&实参, 1, "endswith")?;
    let (s, e) = 限制范围(字节值.len(), 取可选整数(&实参, 2), 取可选整数(&实参, 3));
    Ok(值::布尔(e - s >= p.len() && &字节值[e - p.len()..e] == p.as_slice()))
}

fn 字节数组_连接(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 分隔符 = 取字节数组(&实参, "join")?.borrow().clone();
    let 项目 = match 取实参(&实参, 1, "join")? {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        其他 => {
            return Err(类型错误(
                "join",
                format!("连接的第二参数应当是列表或元组，而得到「{}」", 其他.类型名()),
            ))
        }
    };
    let mut 输出: Vec<u8> = Vec::new();
    for (i, item) in 项目.iter().enumerate() {
        if i > 0 {
            输出.extend_from_slice(&分隔符);
        }
        输出.extend_from_slice(&取字节串(std::slice::from_ref(item), 0, "join")?);
    }
    Ok(字节数组_包装(输出))
}

// ———————————————————————————————————————————————————————————
// 冻结集合（frozenset）方法
// ———————————————————————————————————————————————————————————

fn 取冻结集合(实参: &[值], 英文值: &str) -> Result<Rc<Vec<值>>, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::冻结集合(s) => Ok(s.clone()),
        其他 => Err(类型错误(
            英文值,
            format!("第一个参数应当是冻结集合，而得到「{}」", 其他.类型名()),
        )),
    }
}

fn 冻结集合_复制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "copy")?;
    Ok(值::冻结集合(Rc::new(s.as_ref().clone())))
}

fn 冻结集合_并集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "union")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "union")?)?;
    let mut 输出: Vec<值> = s.as_ref().clone();
    for 迭代项 in 其他 {
        if !输出.contains(&迭代项) {
            输出.push(迭代项);
        }
    }
    Ok(值::冻结集合(Rc::new(输出)))
}

fn 冻结集合_交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "intersection")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "intersection")?)?;
    let 输出: Vec<值> = s.iter().filter(|x| 其他.contains(x)).cloned().collect();
    Ok(值::冻结集合(Rc::new(输出)))
}

fn 冻结集合_差集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "difference")?)?;
    let 输出: Vec<值> = s.iter().filter(|x| !其他.contains(x)).cloned().collect();
    Ok(值::冻结集合(Rc::new(输出)))
}

fn 冻结集合_对称差集(
    虚机: &mut crate::虚拟机::虚拟机,
    实参: Vec<值>,
) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "symmetric_difference")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "symmetric_difference")?)?;
    let mut 输出: Vec<值> = s.iter().filter(|x| !其他.contains(x)).cloned().collect();
    for 迭代项 in 其他 {
        if !s.contains(&迭代项) && !输出.contains(&迭代项) {
            输出.push(迭代项);
        }
    }
    Ok(值::冻结集合(Rc::new(输出)))
}

fn 冻结集合_是子集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "issubset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issubset")?)?;
    Ok(值::布尔(s.iter().all(|x| 其他.contains(x))))
}

fn 冻结集合_是超集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "issuperset")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "issuperset")?)?;
    Ok(值::布尔(其他.iter().all(|x| s.contains(x))))
}

fn 冻结集合_无交集(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let s = 取冻结集合(&实参, "isdisjoint")?;
    let 其他 = 虚机.迭代为列表(取实参(&实参, 1, "isdisjoint")?)?;
    Ok(值::布尔(!其他.iter().any(|x| s.contains(x))))
}

// ———————————————————————————————————————————————————————————
// 整数 / 浮点数方法
// ———————————————————————————————————————————————————————————

fn 取整数参数(实参: &[值], 英文值: &str) -> Result<i64, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::整数(n) => Ok(*n),
        值::布尔(b) => Ok(if *b { 1 } else { 0 }),
        其他 => Err(类型错误(英文值, format!("应当是整数，而得到「{}」", 其他.类型名()))),
    }
}
fn 整数_偶数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取整数参数(&实参, "is_even")? % 2 == 0))
}
fn 整数_奇数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取整数参数(&实参, "is_odd")? % 2 != 0))
}
fn 整数_转文本(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(文本值(取整数参数(&实参, "to_string")?.to_string()))
}
fn 整数_绝对值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::整数(取整数参数(&实参, "abs")?.abs()))
}
fn 整数_位长(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "bit_length")?;
    let v = (n as i128).abs();
    Ok(值::整数(if v == 0 { 0 } else { v.ilog2() as i64 + 1 }))
}
fn 整数_是整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let _ = 取整数参数(&实参, "is_integer")?;
    Ok(值::布尔(true))
}

fn 整数_位数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "bit_count")?;
    Ok(值::整数((n as i128).abs().count_ones() as i64))
}

fn 字节序参数(实参: &[值], i: usize) -> Result<bool, 运行时错误> {
    match 实参.get(i) {
        None => Ok(false),
        Some(值::文本(s)) => match s.as_ref() {
            "big" | "大端" => Ok(false),
            "little" | "小端" => Ok(true),
            其他 => Err(运行时错误::新建(
                "ValueError",
                &format!("字节序必须是 big/little，收到 “{}”", 其他),
            )),
        },
        Some(_) => Err(运行时错误::新建("ValueError", "字节序必须是 big/little")),
    }
}

fn 整数_转字节(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let n = 取整数参数(&实参, "to_bytes")?;
    let 小端值 = 字节序参数(&实参, 2)?;
    let mut 有符号 = matches!(实参.get(3), Some(值::布尔(true)));
    // 关键字形式 `转字节(n, "大端", 有符号=真)`（CPython 里 signed 也是关键字专用）。
    for (键, 值) in std::mem::take(&mut 虚机.待定关键字) {
        if 键 == "有符号" || 键 == "signed" {
            有符号 = matches!(值, 值::布尔(true));
        }
    }
    let 宽度 = match 实参.get(1) {
        Some(值::整数(w)) if *w > 0 => *w as usize,
        Some(值::整数(_)) => {
            return Err(运行时错误::新建("ValueError", "转字节 的长度必须是正整数"))
        }
        Some(_) => return Err(运行时错误::新建("TypeError", "转字节 的长度必须是整数")),
        None => {
            let 需要 = if n == 0 { 1 } else { ((n as i128).abs().ilog2() as usize / 8) + 1 };
            需要 + if n < 0 { 1 } else { 0 }
        }
    };
    if 宽度 > 8 {
        return Err(运行时错误::新建("OverflowError", "转字节 暂支持最多 8 字节"));
    }
    let min: i128 = if 有符号 { -(1i128 << (宽度 * 8 - 1)) } else { 0 };
    let max: i128 = if 有符号 { (1i128 << (宽度 * 8 - 1)) - 1 } else { (1i128 << (宽度 * 8)) - 1 };
    if (n as i128) < min || (n as i128) > max {
        return Err(运行时错误::新建("OverflowError", &format!("整数 {} 放不进 {} 个字节", n, 宽度)));
    }
    let 原文 = (n as i128) & ((1i128 << (宽度 * 8)) - 1);
    let mut 输出 = Vec::with_capacity(宽度);
    for k in 0..宽度 {
        let 移位值 = if 小端值 { k * 8 } else { (宽度 - 1 - k) * 8 };
        输出.push(((原文 >> 移位值) & 0xff) as u8);
    }
    Ok(值::字节串(std::rc::Rc::new(输出)))
}

fn 整数_从字节(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // `整数.从字节(...)` 是类方法：第一个实参是类型，真正的数据在 args[1]。
    let 偏移2 = if matches!(实参.get(0), Some(值::字节串(_)) | Some(值::字节数组(_))) {
        0
    } else {
        1
    };
    let bytes = match 实参.get(偏移2) {
        Some(值::字节串(b)) => b.clone(),
        Some(值::字节数组(b)) => std::rc::Rc::new(b.borrow().clone()),
        Some(_) => return Err(运行时错误::新建("TypeError", "从字节 需要一个字节串")),
        None => return Err(运行时错误::新建("TypeError", "从字节 需要一个字节串")),
    };
    if bytes.len() > 8 {
        return Err(运行时错误::新建("OverflowError", "从字节 暂支持最多 8 字节"));
    }
    let 小端值 = 字节序参数(&实参, 偏移2 + 1)?;
    let 有符号 = matches!(实参.get(偏移2 + 2), Some(值::布尔(true)));
    let mut 原文: i128 = 0;
    for (k, b) in bytes.iter().enumerate() {
        let 移位值 = if 小端值 { k * 8 } else { (bytes.len() - 1 - k) * 8 };
        原文 |= (*b as i128) << 移位值;
    }
    if 有符号 && !bytes.is_empty() && (bytes[if 小端值 { bytes.len() - 1 } else { 0 }] & 0x80) != 0 {
        原文 -= 1i128 << (bytes.len() * 8);
    }
    Ok(值::整数(原文 as i64))
}
fn 取浮点数(实参: &[值], 英文值: &str) -> Result<f64, 运行时错误> {
    match 取实参(实参, 0, 英文值)? {
        值::浮点(f) => Ok(*f),
        值::整数(n) => Ok(*n as f64),
        其他 => Err(类型错误(英文值, format!("应当是浮点数，而得到「{}」", 其他.类型名()))),
    }
}
fn 浮点数_有限(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取浮点数(&实参, "is_finite")?.is_finite()))
}
fn 浮点数_是整数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    Ok(值::布尔(取浮点数(&实参, "is_integer")?.fract() == 0.0))
}
fn 浮点数_是非数值(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "is_nan")?;
    Ok(值::布尔(f.is_nan()))
}

fn 浮点数_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "hex")?;
    if !f.is_finite() {
        return Ok(值::文本(
            if f.is_nan() {
                "nan"
            } else if f > 0.0 {
                "inf"
            } else {
                "-inf"
            }
            .into(),
        ));
    }
    // 与 CPython 的 float.hex 一致：0x1.<尾数>p±<指数>，尾数去掉末尾 0。
    let 符号值 = if f.is_sign_negative() { "-" } else { "" };
    let 位集 = f.abs().to_bits();
    let exp = ((位集 >> 52) & 0x7ff) as i64;
    let 尾数 = 位集 & ((1u64 << 52) - 1);
    if f == 0.0 {
        return Ok(值::文本(format!("{}0x0.0p+0", 符号值).into()));
    }
    let (lead, e) = if exp == 0 {
        (0u64, -1022i64)
    } else {
        (1u64, exp - 1023)
    };
    let mut 分数值 = format!("{:013x}", 尾数);
    if 尾数 == 0 && lead == 0 {
        分数值 = "0".to_string();
    }
    Ok(值::文本(format!("{}0x{}.{}p{}{}", 符号值, lead, 分数值, if e < 0 { "-" } else { "+" }, e.abs()).into()))
}

fn 浮点数_整数比(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "as_integer_ratio")?;
    if !f.is_finite() {
        return Err(运行时错误::新建("OverflowError", "不能把无穷大或非数值转换为整数比"));
    }
    let mut num = f;
    let mut 分母 = 1.0f64;
    while num.fract() != 0.0 && 分母 < 1e18 {
        num *= 2.0;
        分母 *= 2.0;
    }
    let n = num as i64;
    let mut d = 分母 as i64;
    let mut a = n.abs();
    let mut b = d;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let g = if a == 0 { 1 } else { a };
    Ok(值::元组(std::rc::Rc::new(vec![
        值::整数(n / g),
        值::整数(d / g),
    ])))
}

fn 浮点数_转文本(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let f = 取浮点数(&实参, "to_string")?;
    Ok(文本值(格式化浮点(f)))
}

// 让迭代器的类型在 `type_of` 里可用。
#[allow(dead_code)]
fn _迭代器提示(_: &迭代器对象) {}

// ———————————————————————————————————————————————————————————
// 生成器方法（`发送` / `抛入` / `关闭`）
// ———————————————————————————————————————————————————————————

/// 取第一个实参里的生成器。
fn 取生成器(实参: &[值], 英文值: &str) -> Result<Rc<std::cell::RefCell<crate::虚拟机::生成器对象>>, 运行时错误> {
    match 实参.first() {
        Some(值::生成器(g)) => Ok(g.clone()),
        _ => Err(类型错误(英文值, "只能对生成器调用")),
    }
}

fn 生成器_发送(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 生成器_抛出(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 生成器_关闭(虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let g = 取生成器(&实参, "close")?;
    if g.borrow().已完成 {
        return Ok(值::空);
    }
    let 异常 = 虚机.异常项.创建实例("GeneratorExit", "")?;
    match 虚机.恢复生成器扩展(&g, None, Some(异常)) {
        // 生成器接住 GeneratorExit 之后还继续让出：CPython 报 运行时错误。
        Ok(Some(_)) => Err(虚机.构造运行时错误("RuntimeError", "生成器忽略了 GeneratorExit")),
        Ok(None) => Ok(值::空),
        Err(e) if e.异常类型.as_ref() == "GeneratorExit" => Ok(值::空),
        Err(e) => Err(e),
    }
}

// ———————————————————————————————————————————————————————————
// 复数方法
// ———————————————————————————————————————————————————————————

fn 复数_共轭(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    match 取实参(&实参, 0, "conjugate")? {
        值::复数(re, im) => Ok(值::复数(*re, -*im)),
        其他 => Err(类型错误(
            "conjugate",
            format!("对象应当是复数，而得到「{}」", 其他.类型名()),
        )),
    }
}

fn 分数_向下取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (num, 分母) = match 实参.first() {
        Some(值::分数(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“向下取整”需要分数实参",
            ))
        }
    };
    let q = num.div_euclid(分母);
    match i64::try_from(q) {
        Ok(v) => Ok(值::整数(v)),
        Err(_) => Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围")),
    }
}

fn 分数_向上取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (num, 分母) = match 实参.first() {
        Some(值::分数(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“向上取整”需要分数实参",
            ))
        }
    };
    // ceil(num/den) = -floor(-num/den)
    let q = -(-num).div_euclid(分母);
    match i64::try_from(q) {
        Ok(v) => Ok(值::整数(v)),
        Err(_) => Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围")),
    }
}

fn 十进制_部分(v: &值) -> Result<(i128, u32), 运行时错误> {
    match v {
        值::十进制(n, s) => Ok((*n, *s)),
        _ => Err(运行时错误::新建("TypeError", "需要十进制实参")),
    }
}

fn 十进制十的幂(k: u32) -> Option<i128> {
    let mut v: i128 = 1;
    let mut i = k;
    while i > 0 {
        v = v.checked_mul(10)?;
        i -= 1;
    }
    Some(v)
}

/// 四舍五入到目标小数位数（银行家舍入，与 CPython `ROUND_HALF_EVEN` 一致）。
fn 十进制_舍入到(值: i128, 比例值: u32, 目标: u32) -> Option<i128> {
    if 目标 >= 比例值 {
        let k = 目标 - 比例值;
        let p = 十进制十的幂(k)?;
        return 值.checked_mul(p);
    }
    let k = 比例值 - 目标;
    let p = 十进制十的幂(k)?;
    let q = 值 / p;
    let r = 值 % p;
    let 两倍值 = (r.unsigned_abs()).checked_mul(2)?;
    let 绝对值指针值 = p.unsigned_abs();
    let 已舍入 = if 两倍值 > 绝对值指针值
        || (两倍值 == 绝对值指针值 && q % 2 != 0)
    {
        q + if 值 >= 0 { 1 } else { -1 }
    } else {
        q
    };
    Some(已舍入)
}

fn 十进制_量化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let (_, 目标) = match 实参.get(1) {
        Some(值::十进制(_, t)) => (v, *t),
        Some(值::整数(t)) => (v, *t as u32),
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“量化”需要十进制或整数作为目标位数",
            ))
        }
    };
    match 十进制_舍入到(v, s, 目标) {
        Some(n) => Ok(值::十进制(n, 目标)),
        None => Err(运行时错误::新建("OverflowError", "量化结果超出范围")),
    }
}

fn 十进制_向下取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let p = match 十进制十的幂(s) {
        Some(p) => p,
        None => return Err(运行时错误::新建("OverflowError", "十进制小数位数过大")),
    };
    let q = v.div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(值::整数(q as i64))
}

fn 十进制_向上取整(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let (v, s) = 十进制_部分(&实参[0])?;
    let p = match 十进制十的幂(s) {
        Some(p) => p,
        None => return Err(运行时错误::新建("OverflowError", "十进制小数位数过大")),
    };
    // ceil(v/p) = -floor(-v/p)
    let q = -(-v).div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(运行时错误::新建("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(值::整数(q as i64))
}

fn 内存视图_对象(v: &值) -> Result<Rc<crate::值模块::内存视图对象>, 运行时错误> {
    match v {
        值::内存视图(m) => Ok(m.clone()),
        _ => Err(运行时错误::新建("TypeError", "需要内存视图实参")),
    }
}

/// 解析格式字符串（`B`、`<H`、`>i` 等），返回（归一化格式, 元素大小）。
fn 解析_内存视图格式(fmt: &str) -> Result<(Rc<str>, usize), 运行时错误> {
    let mut 迭代项 = fmt.chars();
    let mut 前缀: Option<char> = None;
    let c = match 迭代项.next() {
        Some(p @ ('<' | '>' | '!' | '=' | '@')) => {
            前缀 = Some(p);
            迭代项.next()
        }
        Some(c) => Some(c),
        None => None,
    };
    let c = match c {
        Some(c) => c,
        None => return Err(运行时错误::新建("ValueError", "内存视图格式不能为空")),
    };
    let 大小 = match c {
        'b' | 'B' | 'c' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'l' | 'L' | 'f' => 4,
        'q' | 'Q' | 'd' => 8,
        _ => {
            return Err(运行时错误::新建(
                "ValueError",
                format!("内存视图不支持格式字符 “{}”", c),
            ))
        }
    };
    let 已规范 = match 前缀 {
        Some(p) if p != '=' && p != '@' => format!("{}{}", p, c),
        _ => c.to_string(),
    };
    Ok((Rc::from(已规范.as_str()), 大小))
}

fn 内存视图_转字节串(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let bytes = m.转字节串();
    Ok(值::字节串(Rc::new(bytes)))
}

fn 内存视图_嵌套(项目: &[值], 维度集: &[usize], 位置: &mut usize) -> 值 {
    if 维度集.is_empty() {
        let v = 项目.get(*位置).cloned().unwrap_or(值::空);
        *位置 += 1;
        return v;
    }
    let mut 输出 = Vec::with_capacity(维度集[0]);
    for _ in 0..维度集[0] {
        输出.push(内存视图_嵌套(项目, &维度集[1..], 位置));
    }
    值::列表(Rc::new(std::cell::RefCell::new(输出)))
}

fn 内存视图_转列表(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(m.转列表())
}

/// `内存视图.转换(格式, 形状?)`：返回**新的内存视图**（带 format/itemsize/shape）。
fn 内存视图_转换(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let fmt = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => return Err(运行时错误::新建("TypeError", "“转换”需要格式字符串")),
    };
    let (format, itemsize) = 解析_内存视图格式(&fmt)?;
    let 元素数 = m.字节数 / itemsize;
    if 元素数 * itemsize != m.字节数 {
        return Err(运行时错误::新建(
            "ValueError",
            "“转换”的字节长度不是元素大小的整数倍",
        ));
    }
    let 形状2: Vec<usize> = match 实参.get(2) {
        Some(值::列表(l)) => {
            let l = l.borrow();
            let mut 维度集 = Vec::with_capacity(l.len());
            for d in l.iter() {
                match d.取整数() {
                    Some(n) if n >= 0 => 维度集.push(n as usize),
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            维度集
        }
        Some(值::元组(tup)) => {
            let mut 维度集 = Vec::with_capacity(tup.len());
            for d in tup.iter() {
                match d.取整数() {
                    Some(n) if n >= 0 => 维度集.push(n as usize),
                    _ => {
                        return Err(运行时错误::新建(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            维度集
        }
        Some(值::空) | None => vec![元素数],
        _ => {
            return Err(运行时错误::新建(
                "TypeError",
                "“转换”的形状必须是正整数列表",
            ))
        }
    };
    let 合计: usize = 形状2.iter().product();
    if 合计 * itemsize != m.字节数 {
        return Err(运行时错误::新建(
            "ValueError",
            "“转换”的形状与字节长度不匹配",
        ));
    }
    Ok(值::内存视图(Rc::new(crate::值模块::内存视图对象::连续(
        m.缓冲.clone(),
        m.偏移,
        format,
        itemsize,
        形状2,
    ))))
}

fn 内存视图_格式化(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::文本(m.格式.clone()))
}

fn 内存视图_项目大小(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::整数(m.项大小 as i64))
}

fn 内存视图_形状(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let 形状2: Vec<值> = if m.形状.is_empty() {
        vec![值::整数(m.长度() as i64)]
    } else {
        m.形状.iter().map(|d| 值::整数(*d as i64)).collect()
    };
    Ok(值::列表(Rc::new(std::cell::RefCell::new(形状2))))
}

fn 内存视图_字节数(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    Ok(值::整数(m.字节数 as i64))
}

fn 内存视图_十六进制(_虚拟机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let m = 内存视图_对象(&实参[0])?;
    let mut 输出 = String::with_capacity(m.字节数 * 2);
    for x in m.缓冲.borrow()[m.偏移..m.偏移 + m.字节数].iter() {
        输出.push_str(&format!("{:02x}", x));
    }
    Ok(值::文本(Rc::from(输出.as_str())))
}

// ———————————————————————————————————————————————————————————
// 属性（property）
// ———————————————————————————————————————————————————————————

/// `属性.__获取描述器__(自身, 实例, 所有者)`：调用 `获取器(实例)`。
pub fn 属性取(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 实例 = 实参.get(1).cloned().unwrap_or(值::空);
    let 取值器 = match &自身 {
        值::实例(i) => i.borrow().字典字段.borrow().get("获取器").cloned(),
        _ => None,
    };
    match 取值器 {
        Some(g) if !matches!(g, 值::空) => 虚机.调用值(&g, vec![实例], vec![]),
        _ => Err(运行时错误::新建("AttributeError", "属性没有获取器".to_string())),
    }
}

/// `属性.__设置描述器__(自身, 实例, 值)`：调用 `设置器(实例, 值)`。
pub fn 属性设(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 实例 = 实参.get(1).cloned().unwrap_or(值::空);
    let 值 = 实参.get(2).cloned().unwrap_or(值::空);
    let 设值器 = match &自身 {
        值::实例(i) => i.borrow().字典字段.borrow().get("设置器").cloned(),
        _ => None,
    };
    match 设值器 {
        Some(s) if !matches!(s, 值::空) => {
            虚机.调用值(&s, vec![实例, 值], vec![])
        }
        _ => Err(运行时错误::新建(
            "AttributeError",
            "属性不可设置（没有设置器）".to_string(),
        )),
    }
}

/// 取出描述符实例字典里保存的「函数」。
fn 描述符函数(v: &值) -> Option<值> {
    match v {
        值::实例(i) => i.borrow().字典字段.borrow().get("函数").cloned(),
        _ => None,
    }
}

/// `类方法.__获取描述器__(自身, 实例, 所有类)`：把函数绑定到类。
pub fn 类方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    let 拥有者 = 实参.get(2).cloned().unwrap_or(值::空);
    match 描述符函数(&自身) {
        Some(f) if !matches!(f, 值::空) => Ok(值::绑定方法(Rc::new(绑定方法对象 {
            函数值: f,
            自身对象: 拥有者,
        }))),
        _ => Err(运行时错误::新建(
            "AttributeError",
            "类方法没有函数".to_string(),
        )),
    }
}

/// `静态方法.__获取描述器__(自身, 实例, 所有类)`：原样返回函数。
pub fn 静态方法取(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 自身 = 实参.first().cloned().unwrap_or(值::空);
    match 描述符函数(&自身) {
        Some(f) if !matches!(f, 值::空) => Ok(f),
        _ => Err(运行时错误::新建(
            "AttributeError",
            "静态方法没有函数".to_string(),
        )),
    }
}
