//! 内建类型与中文方法表 —— 对应 CPython 的 `Objects/*.c` 里的 `PyTypeObject`。
//!
//! 每个类型都向自己的 `dict` 里注册**中英双名**的方法：
//! `"大写" -> unicode_upper` 与 `"upper" -> unicode_upper` 指向同一个
//! `Value::Builtin`。这样 `"abc".大写()` 与 `"abc".upper()` 完全等价，
//! 而中文名只活在类型字典里，**永远不会与用户属性名冲突**。
//!
//! 这是本语言与「在 CPython 源码里改 `PyMethodDef` 数组」等价的机制，
//! 但没有任何源码改写：属性查找时按 MRO 先查中文名、再查英文名。

use std::collections::HashMap;
use std::rc::Rc;

use crate::错误::RuntimeError;
use crate::类型对象::{type_new, TypeKind, TypeObject};
use crate::虚拟机::Vm;
use crate::值::{BoundMethod, BuiltinFunc, NativeFn, PyDict, PyIterator, Value};

/// 内建类型集合。
pub struct BuiltinTypes {
    pub object_type: Rc<TypeObject>,
    pub none_type: Rc<TypeObject>,
    pub bool_type: Rc<TypeObject>,
    pub int_type: Rc<TypeObject>,
    pub float_type: Rc<TypeObject>,
    /// 复数。
    pub complex_type: Rc<TypeObject>,
    pub fraction_type: Rc<TypeObject>,
    pub decimal_type: Rc<TypeObject>,
    pub memoryview_type: Rc<TypeObject>,
    pub str_type: Rc<TypeObject>,
    pub bytes_type: Rc<TypeObject>,
    /// 字节数组（可变字节序列 `bytearray`）。
    pub bytearray_type: Rc<TypeObject>,
    pub list_type: Rc<TypeObject>,
    pub tuple_type: Rc<TypeObject>,
    pub dict_type: Rc<TypeObject>,
    pub dict_keys_type: Rc<TypeObject>,
    pub dict_values_type: Rc<TypeObject>,
    pub dict_items_type: Rc<TypeObject>,
    pub set_type: Rc<TypeObject>,
    /// 冻结集合（不可变集合 `frozenset`）。
    pub frozen_set_type: Rc<TypeObject>,
    pub range_type: Rc<TypeObject>,
    pub type_type: Rc<TypeObject>,
    pub function_type: Rc<TypeObject>,
    pub builtin_type: Rc<TypeObject>,
    pub method_type: Rc<TypeObject>,
    pub module_type: Rc<TypeObject>,
    pub iterator_type: Rc<TypeObject>,
    /// 生成器类型（`让出` 产生的惰性序列）。
    pub generator_type: Rc<TypeObject>,
    /// 协程（`异步 定义` 的函数调用结果）。
    pub coroutine_type: Rc<TypeObject>,
    /// 未来（事件循环里「还没完成的事情」）。
    pub future_type: Rc<TypeObject>,
    /// 回溯（异常实例的 `__回溯__` 链上的一层）。
    pub traceback_type: Rc<TypeObject>,
    /// 属性（property）：把获取器/设置器包装成描述符。
    pub property_type: Rc<TypeObject>,
    /// 类方法（classmethod）：描述符，把函数绑定到类。
    pub classmethod_type: Rc<TypeObject>,
    /// 静态方法（staticmethod）：描述符，原样返回函数。
    pub staticmethod_type: Rc<TypeObject>,
}

// ———————————————————————————————————————————————————————————
// 小工具
// ———————————————————————————————————————————————————————————

fn typo(en: &str, msg: impl Into<String>) -> RuntimeError {
    RuntimeError::new("TypeError", format!("{}：{}", en, msg.into()))
}

/// 取第 `i` 个实参。
fn arg<'a>(args: &'a [Value], i: usize, en: &str) -> Result<&'a Value, RuntimeError> {
    args.get(i)
        .ok_or_else(|| typo(en, format!("缺少第 {} 个参数", i + 1)))
}

fn a_str(args: &[Value], i: usize, en: &str) -> Result<String, RuntimeError> {
    match arg(args, i, en)? {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是文本，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn a_int(args: &[Value], i: usize, en: &str) -> Result<i64, RuntimeError> {
    match arg(args, i, en)? {
        Value::Int(n) => Ok(*n),
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Float(f) => Ok(*f as i64),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn a_list(args: &[Value], i: usize, en: &str) -> Result<Rc<std::cell::RefCell<Vec<Value>>>, RuntimeError> {
    match arg(args, i, en)? {
        Value::List(l) => Ok(l.clone()),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是列表，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn text(s: impl Into<String>) -> Value {
    Value::Str(Rc::from(s.into().as_str()))
}

/// 浮点数转文本（与 CPython 的 `repr(float)` 对齐：整数值补 `.0`）。
pub fn fmt_float(f: f64) -> String {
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

fn make(
    name: &str,
    base: Option<Rc<TypeObject>>,
    dict: HashMap<String, Value>,
    kind: TypeKind,
) -> Result<Rc<TypeObject>, RuntimeError> {
    let bases: Vec<Rc<TypeObject>> = match base {
        Some(b) => vec![b],
        None => Vec::new(),
    };
    type_new(name, &bases, dict, kind, false)
}

/// 把「中文名 / 英文名 / 函数」三元组同时注册进类型字典。
macro_rules! methods {
    ($dict:ident, [ $( ($cn:literal, $en:literal, $f:path) ),* $(,)? ]) => {
        $(
            {
                crate::语法规范::register_chinese_alias($en, $cn);
                let f = Value::Builtin(BuiltinFunc::new($cn, $en, $f as NativeFn, ""));
                $dict.entry($cn.to_string()).or_insert(f);
            }
        )*
    };
}

impl BuiltinTypes {
    /// 构造全部内建类型。
    pub fn new() -> Result<Rc<BuiltinTypes>, RuntimeError> {
        // 先造根类型，其它类型都以它为基类。
        let object_type = make("对象", None, HashMap::new(), TypeKind::Object)?;

        // —— 文本 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("大写", "upper", str_upper),
            ("小写", "lower", str_lower),
            ("首字母大写", "capitalize", str_capitalize),
            ("标题化", "title", str_title),
            ("去除空白", "strip", str_strip),
            ("去左空白", "lstrip", str_lstrip),
            ("去右空白", "rstrip", str_rstrip),
            ("分割", "split", str_split),
            ("按行分割", "splitlines", str_splitlines),
            ("拼接", "join", str_join),
            ("开始于", "startswith", str_startswith),
            ("结束于", "endswith", str_endswith),
            ("查找", "find", str_find),
            ("右查找", "rfind", str_rfind),
            ("右分割", "rsplit", str_rsplit),
            ("右索引", "rindex", str_rindex),
            ("索引", "index", str_index),
            ("计数", "count", str_count),
            ("替换", "replace", str_replace),
            ("编码", "encode", str_encode),
            ("格式化", "format", str_format),
            ("交换大小写", "swapcase", str_swapcase),
            ("大小写折叠", "casefold", str_lower),
            ("居中对齐", "center", str_center),
            ("左对齐", "ljust", str_ljust),
            ("右对齐", "rjust", str_rjust),
            ("补零", "zfill", str_zfill),
            ("展开制表符", "expandtabs", str_expandtabs),
            ("分区", "partition", str_partition),
            ("右分区", "rpartition", str_rpartition),
            ("移除前缀", "removeprefix", str_removeprefix),
            ("移除后缀", "removesuffix", str_removesuffix),
            ("是否为数值", "isnumeric", str_isdigit),
            ("是否为数字", "isdigit", str_isdigit),
            ("是否为十进制", "isdecimal", str_isdigit),
            ("是否为字母", "isalpha", str_isalpha),
            ("是否为字母数字", "isalnum", str_isalnum),
            ("是否为小写", "islower", str_islower),
            ("是否为大写", "isupper", str_isupper),
            ("是否为空白字符", "isspace", str_isspace),
            ("是否可打印", "isprintable", str_isprintable),
            ("是否标识符", "isidentifier", str_isidentifier),
            ("是否为标题", "istitle", str_istitle),
            ("映射格式化", "format_map", str_format_map),
            ("转换表", "maketrans", str_maketrans),
            ("是否为ASCII", "isascii", str_isascii),
            ("翻译", "translate", str_translate),
            ("转为整数", "to_int", str_to_int),
            ("转为浮点数", "to_float", str_to_float),
        ]);
        let str_type = make("文本", Some(object_type.clone()), d, TypeKind::Str)?;

        // —— 列表 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("添加", "append", list_append),
            ("扩展", "extend", list_extend),
            ("插入", "insert", list_insert),
            ("移除", "remove", list_remove),
            ("弹出", "pop", list_pop),
            ("清空", "clear", list_clear),
            ("索引", "index", list_index),
            ("计数", "count", list_count),
            ("排序", "sort", list_sort),
            ("反转", "reverse", list_reverse),
            ("复制", "copy", list_copy),
        ]);
        let list_type = make("列表", Some(object_type.clone()), d, TypeKind::List)?;

        // —— 字典 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("获取", "get", dict_get),
            ("更新", "update", dict_update),
            ("弹出", "pop", dict_pop),
            ("弹出项", "popitem", dict_popitem),
            ("清空", "clear", dict_clear),
            ("设置默认", "setdefault", dict_setdefault),
            ("键视图", "keys", dict_keys),
            ("值视图", "values", dict_values),
            ("项视图", "items", dict_items),
            ("复制", "copy", dict_copy),
            ("从键创建", "fromkeys", dict_fromkeys),
        ]);
        let dict_type = make("字典", Some(object_type.clone()), d, TypeKind::Dict)?;
        let dict_keys_type = make("字典键视图", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let dict_values_type = make("字典值视图", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let dict_items_type = make("字典项视图", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;

        // —— 集合 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("添加", "add", set_add),
            ("移除", "remove", set_remove),
            ("丢弃", "discard", set_discard),
            ("弹出", "pop", set_pop),
            ("清空", "clear", set_clear),
            ("更新", "update", set_update),
            ("交集更新", "intersection_update", set_intersection_update),
            ("差集更新", "difference_update", set_difference_update),
            ("对称差集更新", "symmetric_difference_update", set_symmetric_difference_update),
            ("是子集", "issubset", set_issubset),
            ("是超集", "issuperset", set_issuperset),
            ("是否无交集", "isdisjoint", set_isdisjoint),
            ("并集", "union", set_union),
            ("交集", "intersection", set_intersection),
            ("差集", "difference", set_difference),
            ("对称差集", "symmetric_difference", set_symmetric_difference),
            ("复制", "copy", set_copy),
        ]);
        let set_type = make("集合", Some(object_type.clone()), d, TypeKind::Set)?;

        // —— 冻结集合 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("复制", "copy", fs_copy),
            ("并集", "union", fs_union),
            ("交集", "intersection", fs_intersection),
            ("差集", "difference", fs_difference),
            ("对称差集", "symmetric_difference", fs_symmetric_difference),
            ("是子集", "issubset", fs_issubset),
            ("是超集", "issuperset", fs_issuperset),
            ("是否无交集", "isdisjoint", fs_isdisjoint),
        ]);
        let frozen_set_type = make("冻结集合", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 元组 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("计数", "count", tuple_count),
            ("索引", "index", tuple_index),
        ]);
        let tuple_type = make("元组", Some(object_type.clone()), d, TypeKind::Tuple)?;

        // —— 字节串 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("解码", "decode", bytes_decode),
            ("十六进制", "hex", bytes_hex),
            ("分割", "split", bytes_split),
            ("右分割", "rsplit", bytes_rsplit),
            ("分区", "partition", bytes_partition),
            ("右分区", "rpartition", bytes_rpartition),
            ("分割行", "splitlines", bytes_splitlines),
            ("移除前缀", "removeprefix", bytes_removeprefix),
            ("移除后缀", "removesuffix", bytes_removesuffix),
            ("居中", "center", bytes_center),
            ("左对齐", "ljust", bytes_ljust),
            ("右对齐", "rjust", bytes_rjust),
            ("补零", "zfill", bytes_zfill),
            ("展开制表符", "expandtabs", bytes_expandtabs),
            ("替换", "replace", bytes_replace),
            ("去除空白", "strip", bytes_strip),
            ("左去除", "lstrip", bytes_lstrip),
            ("右去除", "rstrip", bytes_rstrip),
            ("开始于", "startswith", bytes_startswith),
            ("结束于", "endswith", bytes_endswith),
            ("查找", "find", bytes_find),
            ("右查找", "rfind", bytes_rfind),
            ("计数", "count", bytes_count),
            ("大写", "upper", bytes_upper),
            ("小写", "lower", bytes_lower),
            ("是否为数字", "isdigit", bytes_isdigit),
            ("是否为字母", "isalpha", bytes_isalpha),
            ("是否为空白字符", "isspace", bytes_isspace),
            ("连接", "join", bytes_join),
        ]);
        let bytes_type = make("字节串", Some(object_type.clone()), d, TypeKind::Bytes)?;

        // —— 字节数组 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("添加", "append", ba_append),
            ("扩展", "extend", ba_extend),
            ("插入", "insert", ba_insert),
            ("弹出", "pop", ba_pop),
            ("移除", "remove", ba_remove),
            ("清空", "clear", ba_clear),
            ("反转", "reverse", ba_reverse),
            ("排序", "sort", ba_sort),
            ("复制", "copy", ba_copy),
            ("计数", "count", ba_count),
            ("索引", "index", ba_index),
            ("解码", "decode", ba_decode),
            ("十六进制", "hex", ba_hex),
            ("分割", "split", ba_split),
            ("右分割", "rsplit", ba_rsplit),
            ("分区", "partition", ba_partition),
            ("右分区", "rpartition", ba_rpartition),
            ("分割行", "splitlines", ba_splitlines),
            ("去除空白", "strip", ba_strip),
            ("替换", "replace", ba_replace),
            ("查找", "find", ba_find),
            ("右查找", "rfind", ba_rfind),
            ("开始于", "startswith", ba_startswith),
            ("结束于", "endswith", ba_endswith),
            ("连接", "join", ba_join),
        ]);
        let bytearray_type = make("字节数组", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 整数 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("是否为偶数", "is_even", int_is_even),
            ("是否为奇数", "is_odd", int_is_odd),
            ("转为文本", "to_string", int_to_string),
            ("绝对值", "abs", int_abs),
            ("位长", "bit_length", int_bit_length),
            ("是否整数", "is_integer", int_is_integer),
            ("位数", "bit_count", int_bit_count),
            ("转字节", "to_bytes", int_to_bytes),
            ("从字节", "from_bytes", int_from_bytes),
        ]);
        let int_type = make("整数", Some(object_type.clone()), d, TypeKind::Int)?;

        // —— 浮点数 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("是否为有限", "is_finite", float_is_finite),
            ("是否为整数", "is_integer", float_is_integer),
            ("是否为非数值", "is_nan", float_is_nan),
            ("转为文本", "to_string", float_to_string),
            ("十六进制", "hex", float_hex),
            ("整数比", "as_integer_ratio", float_integer_ratio),
        ]);
        let float_type = make("浮点数", Some(object_type.clone()), d, TypeKind::Float)?;

        // —— 复数 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("共轭", "conjugate", complex_conjugate),
        ]);
        let complex_type = make("复数", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 分数 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("向下取整", "floor", fraction_floor),
            ("向上取整", "ceil", fraction_ceil),
        ]);
        let fraction_type = make("分数", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 十进制 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("量化", "quantize", decimal_quantize),
            ("向下取整", "floor", decimal_floor),
            ("向上取整", "ceil", decimal_ceil),
        ]);
        let decimal_type = make("十进制", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 内存视图 ——
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("转字节串", "tobytes", memoryview_tobytes),
            ("转列表", "tolist", memoryview_tolist),
            ("十六进制", "hex", memoryview_hex),
            ("转换", "cast", memoryview_cast),
            ("格式", "format", memoryview_format),
            ("项目大小", "itemsize", memoryview_itemsize),
            ("形状", "shape", memoryview_shape),
            ("字节数", "nbytes", memoryview_nbytes),
        ]);
        let memoryview_type = make("内存视图", Some(object_type.clone()), d, TypeKind::Object)?;

        // —— 其余无方法的类型 ——
        let none_type = make("空类型", Some(object_type.clone()), HashMap::new(), TypeKind::NoneType)?;
        let bool_type = make("布尔值", Some(object_type.clone()), HashMap::new(), TypeKind::Bool)?;
        let range_type = make("整数范围", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let type_type = make("类型", Some(object_type.clone()), HashMap::new(), TypeKind::Type)?;
        let function_type = make("函数", Some(object_type.clone()), HashMap::new(), TypeKind::Function)?;
        let builtin_type = make("内建函数", Some(object_type.clone()), HashMap::new(), TypeKind::Builtin)?;
        let method_type = make("方法", Some(object_type.clone()), HashMap::new(), TypeKind::Method)?;
        let module_type = make("模块", Some(object_type.clone()), HashMap::new(), TypeKind::Module)?;
        let iterator_type = make("迭代器", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let mut d: HashMap<String, Value> = HashMap::new();
        methods!(d, [
            ("发送", "send", gen_send),
            ("抛入", "throw", gen_throw),
            ("关闭", "close", gen_close),
        ]);
        let generator_type = make("生成器", Some(object_type.clone()), d, TypeKind::Object)?;
        let coroutine_type = make("协程", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let future_type = make("未来", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        let traceback_type = make("回溯", Some(object_type.clone()), HashMap::new(), TypeKind::Object)?;
        // 属性（property）：描述符，`__获取描述器__`/`__设置描述器__` 调用保存的获取器/设置器。
        let mut pd: HashMap<String, Value> = HashMap::new();
        methods!(pd, [
            ("__获取描述器__", "__get__", prop_get),
            ("__设置描述器__", "__set__", prop_set),
        ]);
        let property_type = make("属性", Some(object_type.clone()), pd, TypeKind::Object)?;
        let mut cd: HashMap<String, Value> = HashMap::new();
        methods!(cd, [("__获取描述器__", "__get__", cm_get)]);
        let classmethod_type = make("类方法", Some(object_type.clone()), cd, TypeKind::Object)?;
        let mut sd: HashMap<String, Value> = HashMap::new();
        methods!(sd, [("__获取描述器__", "__get__", sm_get)]);
        let staticmethod_type = make("静态方法", Some(object_type.clone()), sd, TypeKind::Object)?;

        Ok(Rc::new(BuiltinTypes {
            object_type,
            none_type,
            bool_type,
            int_type,
            float_type,
            complex_type,
            fraction_type,
            decimal_type,
            memoryview_type,
            str_type,
            bytes_type,
            bytearray_type,
            list_type,
            tuple_type,
            dict_type,
            dict_keys_type,
            dict_values_type,
            dict_items_type,
            set_type,
            frozen_set_type,
            range_type,
            type_type,
            function_type,
            builtin_type,
            method_type,
            module_type,
            iterator_type,
            generator_type,
            coroutine_type,
            future_type,
            traceback_type,
            property_type,
            classmethod_type,
            staticmethod_type,
        }))
    }
}

// ———————————————————————————————————————————————————————————
// 文本方法
// ———————————————————————————————————————————————————————————

fn str_upper(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(text(a_str(&args, 0, "upper")?.to_uppercase()))
}
fn str_lower(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(text(a_str(&args, 0, "lower")?.to_lowercase()))
}
fn str_capitalize(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "capitalize")?;
    let mut it = s.chars();
    let out = match it.next() {
        Some(c) => c.to_uppercase().collect::<String>() + &it.as_str().to_lowercase(),
        None => String::new(),
    };
    Ok(text(out))
}
fn str_title(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "title")?;
    let mut out = String::new();
    let mut prev_alpha = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            if prev_alpha {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            prev_alpha = true;
        } else {
            out.push(c);
            prev_alpha = false;
        }
    }
    Ok(text(out))
}
fn str_strip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "strip")?;
    if args.len() > 1 {
        let cs = a_str(&args, 1, "strip")?;
        Ok(text(s.trim_matches(|c| cs.contains(c)).to_string()))
    } else {
        Ok(text(s.trim().to_string()))
    }
}
fn str_lstrip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "lstrip")?;
    if args.len() > 1 {
        let cs = a_str(&args, 1, "lstrip")?;
        Ok(text(s.trim_start_matches(|c| cs.contains(c)).to_string()))
    } else {
        Ok(text(s.trim_start().to_string()))
    }
}
fn str_rstrip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "rstrip")?;
    if args.len() > 1 {
        let cs = a_str(&args, 1, "rstrip")?;
        Ok(text(s.trim_end_matches(|c| cs.contains(c)).to_string()))
    } else {
        Ok(text(s.trim_end().to_string()))
    }
}
fn str_split(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "split")?;
    let parts: Vec<String> = if args.len() > 1 && !matches!(args[1], Value::None) {
        let sep = a_str(&args, 1, "split")?;
        let maxs = if args.len() > 2 && !matches!(args[2], Value::None) {
            a_int(&args, 2, "split")?
        } else {
            -1
        };
        if sep.is_empty() {
            return Err(RuntimeError::new("ValueError", "分割：分隔符不能为空"));
        }
        if maxs < 0 {
            s.split(sep.as_str()).map(|x| x.to_string()).collect()
        } else {
            s.splitn(maxs as usize + 1, sep.as_str())
                .map(|x| x.to_string())
                .collect()
        }
    } else {
        s.split_whitespace().map(|x| x.to_string()).collect()
    };
    Ok(Value::List(Rc::new(std::cell::RefCell::new(
        parts.into_iter().map(text).collect(),
    ))))
}
fn str_rsplit(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "rsplit")?;
    let maxs = a_opt_int(&args, 2).unwrap_or(-1);
    let merged: Vec<String> = if args.len() > 1 && !matches!(args[1], Value::None) {
        let sep = a_str(&args, 1, "rsplit")?;
        if sep.is_empty() {
            return Err(RuntimeError::new("ValueError", "右分割：分隔符不能为空"));
        }
        let pieces: Vec<String> = s.split(sep.as_str()).map(|x| x.to_string()).collect();
        if maxs < 0 {
            pieces
        } else {
            let keep = (maxs + 1) as usize;
            if pieces.len() <= keep {
                pieces
            } else {
                let cut = pieces.len() - keep;
                let head = pieces[..=cut].join(sep.as_str());
                let mut out = vec![head];
                out.extend(pieces[cut + 1..].iter().cloned());
                out
            }
        }
    } else {
        let pieces: Vec<String> = s.split_whitespace().map(|x| x.to_string()).collect();
        if maxs < 0 {
            pieces
        } else {
            let keep = (maxs + 1) as usize;
            if pieces.len() <= keep {
                pieces
            } else {
                let cut = pieces.len() - keep;
                let head = pieces[..=cut].join(" ");
                let mut out = vec![head];
                out.extend(pieces[cut + 1..].iter().cloned());
                out
            }
        }
    };
    Ok(Value::List(Rc::new(std::cell::RefCell::new(
        merged.into_iter().map(text).collect(),
    ))))
}
fn str_rindex(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match str_rfind(vm, args.clone())? {
        Value::Int(n) if n >= 0 => Ok(Value::Int(n)),
        _ => Err(RuntimeError::new("ValueError", "子串未找到")),
    }
}
fn str_splitlines(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "splitlines")?;
    let parts: Vec<Value> = s.lines().map(text).collect();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(parts))))
}
fn str_join(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let sep = a_str(&args, 0, "join")?;
    let items = vm.iterate_to_vec(arg(&args, 1, "join")?)?;
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for it in &items {
        match it {
            Value::Str(s) => out.push(s.to_string()),
            other => {
                return Err(typo(
                    "join",
                    format!("序列元素应当是文本，而得到「{}」", other.type_name()),
                ))
            }
        }
    }
    Ok(text(out.join(sep.as_str())))
}
fn str_startswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "startswith")?;
    let p = a_str(&args, 1, "startswith")?;
    Ok(Value::Bool(s.starts_with(p.as_str())))
}
fn str_endswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "endswith")?;
    let p = a_str(&args, 1, "endswith")?;
    Ok(Value::Bool(s.ends_with(p.as_str())))
}
fn str_find(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "find")?;
    let p = a_str(&args, 1, "find")?;
    Ok(Value::Int(match s.find(p.as_str()) {
        Some(i) => s[..i].chars().count() as i64,
        None => -1,
    }))
}
fn str_rfind(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "rfind")?;
    let p = a_str(&args, 1, "rfind")?;
    Ok(Value::Int(match s.rfind(p.as_str()) {
        Some(i) => s[..i].chars().count() as i64,
        None => -1,
    }))
}
fn str_index(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "index")?;
    let p = a_str(&args, 1, "index")?;
    match s.find(p.as_str()) {
        Some(i) => Ok(Value::Int(s[..i].chars().count() as i64)),
        None => Err(RuntimeError::new("ValueError", "索引：子串未找到")),
    }
}
fn str_count(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "count")?;
    let p = a_str(&args, 1, "count")?;
    if p.is_empty() {
        return Ok(Value::Int(s.chars().count() as i64 + 1));
    }
    Ok(Value::Int(s.matches(p.as_str()).count() as i64))
}
fn str_replace(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "replace")?;
    let from = a_str(&args, 1, "replace")?;
    let to = a_str(&args, 2, "replace")?;
    if args.len() > 3 && !matches!(args[3], Value::None) {
        let n = a_int(&args, 3, "replace")?;
        if n < 0 {
            return Ok(text(s.replace(from.as_str(), to.as_str())));
        }
        Ok(text(s.replacen(from.as_str(), to.as_str(), n as usize)))
    } else {
        Ok(text(s.replace(from.as_str(), to.as_str())))
    }
}
fn str_encode(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "encode")?;
    Ok(Value::Bytes(Rc::new(s.into_bytes())))
}
fn str_format(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    // 支持 `{}`、`{0}`、`{0.属性}`、`{!r}`、`{:.2f}`、`{0:>8}` 等常见写法。
    let s = a_str(&args, 0, "format")?;
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    let mut auto = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut field = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                field.push(chars[j]);
                j += 1;
            }
            let mut conv: Option<char> = None;
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    conv = Some(chars[j]);
                    j += 1;
                }
            }
            let mut spec = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                while j < chars.len() && chars[j] != '}' {
                    spec.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() {
                return Err(RuntimeError::new("ValueError", "格式化：缺少右花括号"));
            }
            // `j` 现在指向 `}`。
            let (base, rest) = match field.find(|ch: char| ch == '.' || ch == '[') {
                Some(k) => (field[..k].to_string(), field[k..].to_string()),
                None => (field.clone(), String::new()),
            };
            let mut v = if base.is_empty() {
                auto += 1;
                arg(&args, auto, "format")?.clone()
            } else if let Ok(n) = base.parse::<usize>() {
                arg(&args, n + 1, "format")?.clone()
            } else {
                return Err(RuntimeError::new(
                    "KeyError",
                    format!("格式化：不支持的占位符「{}」", base),
                ));
            };
            // 属性与下标：`{0.名字}`、`{0[1]}`。
            if !rest.is_empty() {
                let rc: Vec<char> = rest.chars().collect();
                let mut k = 0usize;
                while k < rc.len() {
                    if rc[k] == '.' {
                        k += 1;
                        let mut name = String::new();
                        while k < rc.len() && rc[k] != '.' && rc[k] != '[' {
                            name.push(rc[k]);
                            k += 1;
                        }
                        v = vm.get_attr(&v, &name)?;
                    } else if rc[k] == '[' {
                        k += 1;
                        let mut key = String::new();
                        while k < rc.len() && rc[k] != ']' {
                            key.push(rc[k]);
                            k += 1;
                        }
                        if k < rc.len() {
                            k += 1;
                        }
                        let idx = if let Ok(n) = key.parse::<i64>() {
                            Value::Int(n)
                        } else {
                            Value::Str(Rc::from(key.as_str()))
                        };
                        v = vm.get_item(&v, &idx)?;
                    } else {
                        k += 1;
                    }
                }
            }
            if let Some(cv) = conv {
                let text = match cv {
                    'r' => vm.repr_of(&v)?,
                    's' => vm.to_str(&v)?,
                    'a' => vm.repr_of(&v)?,
                    other => {
                        return Err(RuntimeError::new(
                            "ValueError",
                            format!("格式化：不支持的转换符「!{}」", other),
                        ))
                    }
                };
                v = Value::Str(Rc::from(text.as_str()));
            }
            out.push_str(&apply_format_spec(vm, &v, &spec)?);
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                out.push('}');
                i += 2;
                continue;
            }
            return Err(RuntimeError::new("ValueError", "格式化：多余的右花括号"));
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(Value::Str(Rc::from(out.as_str())))
}

/// 按格式规格串渲染一个值。
///
/// 语法：`[[填充]对齐][符号][#][0][宽度][,][.精度][类型]`。
pub fn apply_format_spec(
    vm: &mut crate::虚拟机::Vm,
    v: &Value,
    spec: &str,
) -> Result<String, RuntimeError> {
    if spec.is_empty() {
        return vm.to_str(v);
    }
    let cs: Vec<char> = spec.chars().collect();
    let mut idx = 0usize;
    let mut fill = ' ';
    let mut align: Option<char> = None;
    if cs.len() - idx >= 2 && matches!(cs[idx + 1], '<' | '>' | '^' | '=') {
        fill = cs[idx];
        align = Some(cs[idx + 1]);
        idx += 2;
    } else if cs.len() - idx >= 1 && matches!(cs[idx], '<' | '>' | '^' | '=') {
        align = Some(cs[idx]);
        idx += 1;
    }
    let mut sign: Option<char> = None;
    if cs.len() - idx >= 1 && matches!(cs[idx], '+' | '-' | ' ') {
        sign = Some(cs[idx]);
        idx += 1;
    }
    let mut alt = false;
    if cs.len() - idx >= 1 && cs[idx] == '#' {
        alt = true;
        idx += 1;
    }
    let mut zero = false;
    if cs.len() - idx >= 1 && cs[idx] == '0' {
        zero = true;
        idx += 1;
    }
    let mut width = 0usize;
    while cs.len() - idx >= 1 && cs[idx].is_ascii_digit() {
        width = width * 10 + (cs[idx] as usize - '0' as usize);
        idx += 1;
    }
    let mut comma = false;
    if cs.len() - idx >= 1 && cs[idx] == ',' {
        comma = true;
        idx += 1;
    }
    let mut prec: Option<usize> = None;
    if cs.len() - idx >= 1 && cs[idx] == '.' {
        idx += 1;
        let mut p = 0usize;
        while cs.len() - idx >= 1 && cs[idx].is_ascii_digit() {
            p = p * 10 + (cs[idx] as usize - '0' as usize);
            idx += 1;
        }
        prec = Some(p);
    }
    let ty = if cs.len() - idx >= 1 { cs[idx] } else { '\0' };

    let numeric = v.as_number();
    let mut body: String;
    let mut negative = false;
    match ty {
        'd' | 'b' | 'o' | 'x' | 'X' => {
            let n = match numeric {
                Some(n) => n.as_i64(),
                None => {
                    return Err(RuntimeError::new(
                        "TypeError",
                        format!("格式化：{} 不能按整数格式化", v.type_name()),
                    ))
                }
            };
            negative = n < 0;
            let a = n.unsigned_abs();
            body = match ty {
                'b' => format!("{:b}", a),
                'o' => format!("{:o}", a),
                'x' => format!("{:x}", a),
                'X' => format!("{:X}", a),
                _ => a.to_string(),
            };
            if alt {
                body = match ty {
                    'b' => format!("0b{}", body),
                    'o' => format!("0o{}", body),
                    'x' => format!("0x{}", body),
                    'X' => format!("0X{}", body),
                    _ => body,
                };
            }
            if comma {
                body = group_digits(&body, ',');
            }
        }
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%' => {
            let x = numeric.map(|n| n.as_f64()).unwrap_or(0.0);
            negative = x.is_sign_negative() && x != 0.0;
            let ax = x.abs();
            let p = prec.unwrap_or(6);
            body = match ty {
                'f' | 'F' => format!("{:.*}", p, ax),
                'e' => format!("{:.*e}", p, ax),
                'E' => format!("{:.*E}", p, ax),
                '%' => format!("{:.*}", p, ax * 100.0) + "%",
                _ => {
                    if prec.is_some() {
                        let t = format!("{:.*}", p, ax);
                        trim_zeros(&t)
                    } else {
                        crate::内建类型::fmt_float(ax)
                    }
                }
            };
            if comma {
                body = group_digits(&body, ',');
            }
        }
        'c' => {
            let n = numeric.map(|n| n.as_i64()).unwrap_or(0);
            body = char::from_u32(n as u32).map(|c| c.to_string()).unwrap_or_default();
        }
        's' | '\0' => {
            if comma && numeric.is_some() {
                // `{1234567:,}` 这类写法：按千分位分组。
                let n = numeric.as_ref().map(|x| x.as_i64()).unwrap_or(0);
                negative = n < 0;
                body = group_digits(&n.unsigned_abs().to_string(), ',');
                if let Some(p) = prec {
                    body = format!("{:.*}", p, n.unsigned_abs() as f64);
                }
            } else {
                body = vm.to_str(v)?;
                if let Some(p) = prec {
                    body = body.chars().take(p).collect();
                }
            }
        }
        other => {
            return Err(RuntimeError::new(
                "ValueError",
                format!("格式化：不支持的类型符「{}」", other),
            ))
        }
    }
    let sign_prefix = if negative {
        "-".to_string()
    } else if numeric.is_some() {
        match sign {
            Some('+') => "+".to_string(),
            Some(' ') => " ".to_string(),
            _ => String::new(),
        }
    } else {
        String::new()
    };
    body = format!("{}{}", sign_prefix, body);
    let len = body.chars().count();
    if len >= width {
        return Ok(body);
    }
    let pad = width - len;
    let fillc = if zero && numeric.is_some() && align.is_none() {
        align = Some('=');
        '0'
    } else {
        fill
    };
    let al = align.unwrap_or_else(|| {
        if numeric.is_some() {
            '>'
        } else {
            '<'
        }
    });
    let padded = match al {
        '<' => format!("{}{}", body, fillc.to_string().repeat(pad)),
        '^' => {
            let left = pad / 2;
            let right = pad - left;
            format!(
                "{}{}{}",
                fillc.to_string().repeat(left),
                body,
                fillc.to_string().repeat(right)
            )
        }
        '=' => {
            // 符号后面补零。
            if let Some(rest) = body.strip_prefix('-').or_else(|| body.strip_prefix('+')) {
                let s = body.chars().next().unwrap();
                format!("{}{}{}", s, fillc.to_string().repeat(pad), rest)
            } else {
                format!("{}{}", fillc.to_string().repeat(pad), body)
            }
        }
        _ => format!("{}{}", fillc.to_string().repeat(pad), body),
    };
    Ok(padded)
}

fn trim_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let t = s.trim_end_matches('0');
    let t = t.trim_end_matches('.');
    t.to_string()
}

fn group_digits(s: &str, sep: char) -> String {
    let (int_part, rest) = match s.find(|c: char| c == '.' || c == 'e' || c == 'E') {
        Some(k) => (&s[..k], &s[k..]),
        None => (s, ""),
    };
    let digits: Vec<char> = int_part.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut out = String::new();
    let n = digits.len();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(*c);
    }
    format!("{}{}", out, rest)
}

fn str_swapcase(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "swapcase")?;
    let out: String = s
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
    Ok(text(out))
}
fn str_center(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "center")?;
    let w = a_int(&args, 1, "center")?.max(0) as usize;
    let fill = if args.len() > 2 {
        a_str(&args, 2, "center")?
    } else {
        " ".to_string()
    };
    let cur = s.chars().count();
    if cur >= w {
        return Ok(text(s));
    }
    let total = w - cur;
    let left = total / 2;
    let right = total - left;
    let fc: String = fill.chars().take(1).collect();
    let fc = if fc.is_empty() { " ".to_string() } else { fc };
    Ok(text(format!(
        "{}{}{}",
        fc.repeat(left),
        s,
        fc.repeat(right)
    )))
}
fn str_ljust(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "ljust")?;
    let w = a_int(&args, 1, "ljust")?.max(0) as usize;
    let cur = s.chars().count();
    if cur >= w {
        return Ok(text(s));
    }
    Ok(text(format!("{}{}", s, " ".repeat(w - cur))))
}
fn str_rjust(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "rjust")?;
    let w = a_int(&args, 1, "rjust")?.max(0) as usize;
    let cur = s.chars().count();
    if cur >= w {
        return Ok(text(s));
    }
    Ok(text(format!("{}{}", " ".repeat(w - cur), s)))
}
fn str_zfill(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "zfill")?;
    let w = a_int(&args, 1, "zfill")?.max(0) as usize;
    let cur = s.chars().count();
    if cur >= w {
        return Ok(text(s));
    }
    let (sign, body) = match s.chars().next() {
        Some(c) if c == '+' || c == '-' => (c.to_string(), s[c.len_utf8()..].to_string()),
        _ => (String::new(), s.clone()),
    };
    Ok(text(format!("{}{}{}", sign, "0".repeat(w - cur), body)))
}
fn str_expandtabs(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "expandtabs")?;
    let n = if args.len() > 1 {
        a_int(&args, 1, "expandtabs")?.max(1) as usize
    } else {
        8
    };
    let mut out = String::new();
    let mut col = 0usize;
    for c in s.chars() {
        if c == '\t' {
            let pad = n - (col % n);
            out.push_str(&" ".repeat(pad));
            col += pad;
        } else if c == '\n' || c == '\r' {
            out.push(c);
            col = 0;
        } else {
            out.push(c);
            col += 1;
        }
    }
    Ok(text(out))
}
fn str_partition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "partition")?;
    let sep = a_str(&args, 1, "partition")?;
    let parts: Vec<Value> = match s.find(sep.as_str()) {
        Some(i) => vec![
            text(s[..i].to_string()),
            text(sep.clone()),
            text(s[i + sep.len()..].to_string()),
        ],
        None => vec![text(s), text(""), text("")],
    };
    Ok(Value::Tuple(Rc::new(parts)))
}
fn str_rpartition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "rpartition")?;
    let sep = a_str(&args, 1, "rpartition")?;
    let parts: Vec<Value> = match s.rfind(sep.as_str()) {
        Some(i) => vec![
            text(s[..i].to_string()),
            text(sep.clone()),
            text(s[i + sep.len()..].to_string()),
        ],
        None => vec![text(""), text(""), text(s)],
    };
    Ok(Value::Tuple(Rc::new(parts)))
}
fn str_removeprefix(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "removeprefix")?;
    let p = a_str(&args, 1, "removeprefix")?;
    Ok(text(s.strip_prefix(p.as_str()).unwrap_or(&s).to_string()))
}
fn str_removesuffix(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "removesuffix")?;
    let p = a_str(&args, 1, "removesuffix")?;
    Ok(text(s.strip_suffix(p.as_str()).unwrap_or(&s).to_string()))
}
fn str_isdigit(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isdigit")?;
    Ok(Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_numeric())))
}
fn str_isalpha(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isalpha")?;
    Ok(Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_alphabetic())))
}
fn str_isalnum(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isalnum")?;
    Ok(Value::Bool(
        !s.is_empty() && s.chars().all(|c| c.is_alphanumeric()),
    ))
}
fn str_islower(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "islower")?;
    Ok(Value::Bool(!s.is_empty() && s.chars().any(|c| c.is_lowercase()) && s == s.to_lowercase()))
}
fn str_isupper(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isupper")?;
    Ok(Value::Bool(!s.is_empty() && s.chars().any(|c| c.is_uppercase()) && s == s.to_uppercase()))
}
fn str_isspace(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isspace")?;
    Ok(Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_whitespace())))
}
fn str_isprintable(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isprintable")?;
    Ok(Value::Bool(!s.chars().any(|c| c.is_control())))
}
fn str_isidentifier(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isidentifier")?;
    let mut it = s.chars();
    let ok = match it.next() {
        Some(c) => (c.is_alphabetic() || c == '_')
            && it.all(|c| c.is_alphanumeric() || c == '_')
            && crate::语法规范::kw_of(&s).is_none(),
        None => false,
    };
    Ok(Value::Bool(ok))
}
fn str_isascii(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "isascii")?;
    Ok(Value::Bool(s.is_ascii()))
}
fn str_translate(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "translate")?;
    let table = arg(&args, 1, "translate")?;
    let mut out = String::new();
    for c in s.chars() {
        let key = Value::Int(c as i64);
        let mapped = match table {
            Value::Dict(d) => d.borrow().get(&key).cloned(),
            _ => None,
        };
        match mapped {
            Some(Value::None) => {}
            Some(Value::Str(t)) => out.push_str(&t),
            Some(Value::Int(n)) => {
                if let Some(ch) = char::from_u32(n as u32) {
                    out.push(ch);
                }
            }
            Some(_) | None => out.push(c),
        }
    }
    Ok(text(out))
}
fn str_istitle(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "istitle")?;
    let mut prev_cased = false;
    let mut seen_cased = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            seen_cased = true;
            if prev_cased {
                if !c.is_lowercase() {
                    return Ok(Value::Bool(false));
                }
            } else if !c.is_uppercase() {
                return Ok(Value::Bool(false));
            }
            prev_cased = true;
        } else {
            prev_cased = false;
        }
    }
    Ok(Value::Bool(seen_cased))
}
fn str_maketrans(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    // 实例调用时 args[0] 是 self，跳过它；`x` 是第一个真正的参数。
    let mut d = crate::值::PyDict::new();
    let x = if args.len() > 1 {
        arg(&args, 1, "maketrans")?
    } else {
        return Err(typo("maketrans", "至少需要一个参数"));
    };
    match x {
        Value::Dict(src) => {
            for (k, v) in src.borrow().items() {
                d.insert(k, v);
            }
        }
        Value::Str(s1) => {
            let c1: Vec<char> = s1.chars().collect();
            if args.len() > 2 {
                let s2 = a_str(&args, 2, "maketrans")?;
                let c2: Vec<char> = s2.chars().collect();
                if c1.len() != c2.len() {
                    return Err(RuntimeError::new(
                        "ValueError",
                        "转换表：两个字符串长度必须相同",
                    ));
                }
                for (a, b) in c1.iter().zip(c2.iter()) {
                    d.insert(Value::Int(*a as i64), Value::Int(*b as i64));
                }
            } else {
                for c in c1 {
                    d.insert(Value::Int(c as i64), Value::Int(c as i64));
                }
            }
            if args.len() > 3 {
                let s3 = a_str(&args, 3, "maketrans")?;
                for c in s3.chars() {
                    d.insert(Value::Int(c as i64), Value::None);
                }
            }
        }
        _ => return Err(typo("maketrans", "参数应当是字符串或字典")),
    }
    Ok(Value::new_dict(d))
}
fn str_format_map(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "format_map")?;
    let mapping = match arg(&args, 1, "format_map")? {
        Value::Dict(d) => d.clone(),
        other => {
            return Err(typo(
                "format_map",
                format!("应当传入字典，而得到「{}」", other.type_name()),
            ))
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut field = String::new();
            while j < chars.len() && chars[j] != '}' && chars[j] != ':' && chars[j] != '!' {
                field.push(chars[j]);
                j += 1;
            }
            let mut conv = 's';
            if j < chars.len() && chars[j] == '!' {
                j += 1;
                if j < chars.len() {
                    conv = chars[j];
                    j += 1;
                }
            }
            let mut spec = String::new();
            if j < chars.len() && chars[j] == ':' {
                j += 1;
                while j < chars.len() && chars[j] != '}' {
                    spec.push(chars[j]);
                    j += 1;
                }
            }
            if j >= chars.len() || chars[j] != '}' {
                return Err(RuntimeError::new("ValueError", "映射格式化：花括号不配对"));
            }
            if field.is_empty() {
                return Err(RuntimeError::new(
                    "IndexError",
                    "映射格式化不支持位置参数，请写字段名",
                ));
            }
            let key = Value::Str(std::rc::Rc::from(field.as_str()));
            let v = match mapping.borrow().get(&key) {
                Some(v) => v.clone(),
                None => {
                    return Err(RuntimeError::new("KeyError", format!("键 “{}” 不存在", field)))
                }
            };
            let v = match conv {
                'r' => text(vm.repr_of(&v)?),
                'a' => text(vm.repr_of(&v)?),
                _ => v,
            };
            if spec.is_empty() {
                out.push_str(&vm.to_str(&v)?);
            } else {
                out.push_str(&crate::内建类型::apply_format_spec(vm, &v, &spec)?);
            }
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                out.push('}');
                i += 2;
                continue;
            }
            return Err(RuntimeError::new("ValueError", "映射格式化：花括号不配对"));
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(text(out))
}
fn str_to_int(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "to_int")?;
    let base = if args.len() > 1 { a_int(&args, 1, "to_int")? } else { 10 };
    match i64::from_str_radix(s.trim(), base as u32) {
        Ok(n) => Ok(Value::Int(n)),
        Err(_) => Err(RuntimeError::new(
            "ValueError",
            format!("无法把「{}」转换成整数", s),
        )),
    }
}
fn str_to_float(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_str(&args, 0, "to_float")?;
    match s.trim().parse::<f64>() {
        Ok(f) => Ok(Value::Float(f)),
        Err(_) => Err(RuntimeError::new(
            "ValueError",
            format!("无法把「{}」转换成浮点数", s),
        )),
    }
}

// ———————————————————————————————————————————————————————————
// 列表方法
// ———————————————————————————————————————————————————————————

fn list_append(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "append")?;
    l.borrow_mut().push(arg(&args, 1, "append")?.clone());
    Ok(Value::None)
}
fn list_extend(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "extend")?;
    let items = vm.iterate_to_vec(arg(&args, 1, "extend")?)?;
    l.borrow_mut().extend(items);
    Ok(Value::None)
}
fn list_insert(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "insert")?;
    let mut i = a_int(&args, 1, "insert")?;
    let n = l.borrow().len() as i64;
    if i < 0 {
        i += n;
    }
    let i = i.clamp(0, n) as usize;
    l.borrow_mut().insert(i, arg(&args, 2, "insert")?.clone());
    Ok(Value::None)
}
fn list_remove(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "remove")?;
    let target = arg(&args, 1, "remove")?;
    let items = l.borrow().clone();
    for (i, it) in items.iter().enumerate() {
        if vm.compare(crate::语法树::CmpOp::Eq, it, target)?.is_truthy() {
            l.borrow_mut().remove(i);
            return Ok(Value::None);
        }
    }
    Err(RuntimeError::new("ValueError", "移除：元素不在列表中"))
}
fn list_pop(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "pop")?;
    let n = l.borrow().len() as i64;
    if n == 0 {
        return Err(RuntimeError::new("IndexError", "从空列表弹出"));
    }
    let mut i = if args.len() > 1 {
        a_int(&args, 1, "pop")?
    } else {
        -1
    };
    if i < 0 {
        i += n;
    }
    if i < 0 || i >= n {
        return Err(RuntimeError::new("IndexError", "弹出：索引超出范围"));
    }
    let v = l.borrow_mut().remove(i as usize);
    Ok(v)
}
fn list_clear(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "clear")?;
    l.borrow_mut().clear();
    Ok(Value::None)
}
fn list_index(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "index")?;
    let target = arg(&args, 1, "index")?;
    let items = l.borrow().clone();
    for (i, it) in items.iter().enumerate() {
        if vm.compare(crate::语法树::CmpOp::Eq, it, target)?.is_truthy() {
            return Ok(Value::Int(i as i64));
        }
    }
    Err(RuntimeError::new("ValueError", "索引：元素不在列表中"))
}
fn list_count(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "count")?;
    let target = arg(&args, 1, "count")?;
    let items = l.borrow().clone();
    let mut n = 0i64;
    for it in &items {
        if vm.compare(crate::语法树::CmpOp::Eq, it, target)?.is_truthy() {
            n += 1;
        }
    }
    Ok(Value::Int(n))
}
fn list_sort(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "sort")?;
    let mut reverse = if args.len() > 1 {
        vm.is_truthy(arg(&args, 1, "sort")?)?
    } else {
        false
    };
    let kw = std::mem::take(&mut vm.pending_kwargs);
    let mut key_fn: Option<Value> = None;
    for (k, v) in kw {
        match k.as_str() {
            "逆序" | "reverse" => reverse = vm.is_truthy(&v)?,
            "键" | "key" => key_fn = Some(v),
            _ => {}
        }
    }
    let items = l.borrow().clone();
    let n = items.len();
    // 待排序的 (键值, 原值) 对；键函数只调用一次，与 CPython 一致。
    let mut pairs: Vec<(Value, Value)> = Vec::with_capacity(n);
    for it in items.iter() {
        let key = match &key_fn {
            Some(f) => vm.call_value(f, vec![it.clone()], vec![])?,
            None => it.clone(),
        };
        pairs.push((key, it.clone()));
    }
    // 插入排序（错误无法从闭包里传播，所以手写）。
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            let less = vm.compare(crate::语法树::CmpOp::Lt, &pairs[j].0, &pairs[j - 1].0)?;
            let lt = less.is_truthy();
            let swap = if reverse { !lt } else { lt };
            if swap {
                pairs.swap(j, j - 1);
                j -= 1;
            } else {
                break;
            }
        }
    }
    let sorted: Vec<Value> = pairs.into_iter().map(|(_, v)| v).collect();
    *l.borrow_mut() = sorted;
    Ok(Value::None)
}
fn list_reverse(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "reverse")?;
    l.borrow_mut().reverse();
    Ok(Value::None)
}
fn list_copy(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let l = a_list(&args, 0, "copy")?;
    let items = l.borrow().clone();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(items))))
}

// ———————————————————————————————————————————————————————————
// 字典方法
// ———————————————————————————————————————————————————————————

fn a_dict(args: &[Value], i: usize, en: &str) -> Result<Rc<std::cell::RefCell<PyDict>>, RuntimeError> {
    match arg(args, i, en)? {
        Value::Dict(d) => Ok(d.clone()),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是字典，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn dict_get(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "get")?;
    let k = arg(&args, 1, "get")?;
    let found = d.borrow().get(k).cloned();
    Ok(found.unwrap_or_else(|| args.get(2).cloned().unwrap_or(Value::None)))
}
fn dict_update(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "update")?;
    match arg(&args, 1, "update")? {
        Value::Dict(other) => {
            let items = other.borrow().items();
            for (k, v) in items {
                d.borrow_mut().insert(k, v);
            }
        }
        Value::List(_) | Value::Tuple(_) | Value::Set(_) => {
            let items = vm.iterate_to_vec(arg(&args, 1, "update")?)?;
            for it in items {
                let pair = vm.iterate_to_vec(&it)?;
                if pair.len() != 2 {
                    return Err(RuntimeError::new("ValueError", "更新：元素不是键值对"));
                }
                d.borrow_mut().insert(pair[0].clone(), pair[1].clone());
            }
        }
        other => {
            return Err(typo(
                "update",
                format!("参数应当是字典或键值对序列，而得到「{}」", other.type_name()),
            ))
        }
    }
    Ok(Value::None)
}
fn dict_pop(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "pop")?;
    let k = arg(&args, 1, "pop")?;
    let r = d.borrow_mut().remove(k);
    match r {
        Some(v) => Ok(v),
        None => match args.get(2) {
            Some(dflt) => Ok(dflt.clone()),
            None => Err(RuntimeError::new("KeyError", "弹出：键不存在")),
        },
    }
}
fn dict_popitem(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "popitem")?;
    let first = d.borrow().keys().first().cloned();
    match first {
        Some(k) => {
            let v = d.borrow_mut().remove(&k).unwrap_or(Value::None);
            Ok(Value::Tuple(Rc::new(vec![k, v])))
        }
        None => Err(RuntimeError::new("KeyError", "弹出项：字典是空的")),
    }
}
fn dict_clear(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "clear")?;
    d.borrow_mut().clear();
    Ok(Value::None)
}
fn dict_setdefault(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "setdefault")?;
    let k = arg(&args, 1, "setdefault")?.clone();
    if let Some(v) = d.borrow().get(&k).cloned() {
        return Ok(v);
    }
    let dflt = args.get(2).cloned().unwrap_or(Value::None);
    d.borrow_mut().insert(k, dflt.clone());
    Ok(dflt)
}
fn dict_keys(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "keys")?;
    Ok(Value::DictView(Rc::clone(&d), 0))
}
fn dict_values(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "values")?;
    Ok(Value::DictView(Rc::clone(&d), 1))
}
fn dict_items(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "items")?;
    Ok(Value::DictView(Rc::clone(&d), 2))
}
fn dict_copy(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = a_dict(&args, 0, "copy")?;
    let mut out = PyDict::new();
    for (k, v) in d.borrow().items() {
        out.insert(k, v);
    }
    Ok(Value::Dict(Rc::new(std::cell::RefCell::new(out))))
}
fn dict_fromkeys(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let keys = vm.iterate_to_vec(arg(&args, 1, "fromkeys")?)?;
    let dflt = args.get(2).cloned().unwrap_or(Value::None);
    let mut out = PyDict::new();
    for k in keys {
        out.insert(k, dflt.clone());
    }
    Ok(Value::Dict(Rc::new(std::cell::RefCell::new(out))))
}

// ———————————————————————————————————————————————————————————
// 集合方法
// ———————————————————————————————————————————————————————————

fn a_set(args: &[Value], i: usize, en: &str) -> Result<Rc<std::cell::RefCell<crate::值::PySet>>, RuntimeError> {
    match arg(args, i, en)? {
        Value::Set(s) => Ok(s.clone()),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是集合，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn set_contains(list: &[Value], v: &Value) -> bool {
    list.iter().any(|x| x == v)
}

fn set_add(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "add")?;
    let v = arg(&args, 1, "add")?.clone();
    s.borrow_mut().insert(v);
    Ok(Value::None)
}
fn set_remove(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "remove")?;
    let v = arg(&args, 1, "remove")?;
    let r = s.borrow_mut().remove(v);
    match r {
        Some(_) => Ok(Value::None),
        None => Err(RuntimeError::new("KeyError", "移除：元素不在集合中")),
    }
}
fn set_discard(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "discard")?;
    let v = arg(&args, 1, "discard")?;
    s.borrow_mut().discard(v);
    Ok(Value::None)
}
fn set_pop(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "pop")?;
    let first = s.borrow().entries.first().cloned();
    match first {
        Some(v) => {
            s.borrow_mut().remove(&v);
            Ok(v)
        }
        None => Err(RuntimeError::new("KeyError", "从空集合弹出")),
    }
}
fn set_clear(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "clear")?;
    s.borrow_mut().clear();
    Ok(Value::None)
}
fn set_update(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "update")?;
    let items = vm.iterate_to_vec(arg(&args, 1, "update")?)?;
    let mut b = s.borrow_mut();
    for v in items {
        b.insert(v);
    }
    Ok(Value::None)
}
fn set_intersection_update(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "intersection_update")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "intersection_update")?)?;
    s.borrow_mut().retain(|x| set_contains(&other, x));
    Ok(Value::None)
}
fn set_difference_update(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "difference_update")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "difference_update")?)?;
    s.borrow_mut().retain(|x| !set_contains(&other, x));
    Ok(Value::None)
}
fn set_symmetric_difference_update(
    vm: &mut crate::虚拟机::Vm,
    args: Vec<Value>,
) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "symmetric_difference_update")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "symmetric_difference_update")?)?;
    let out = sym_diff(&s.borrow().to_vec(), &other);
    s.borrow_mut().replace(out);
    Ok(Value::None)
}
fn sym_diff(a: &[Value], b: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for x in a {
        if !set_contains(b, x) {
            out.push(x.clone());
        }
    }
    for y in b {
        if !set_contains(a, y) {
            out.push(y.clone());
        }
    }
    out
}
fn set_issubset(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "issubset")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "issubset")?)?;
    let b = s.borrow();
    Ok(Value::Bool(b.iter().all(|x| set_contains(&other, x))))
}
fn set_issuperset(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "issuperset")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "issuperset")?)?;
    let b = s.borrow();
    Ok(Value::Bool(other.iter().all(|x| b.contains(x))))
}
fn set_isdisjoint(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "isdisjoint")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "isdisjoint")?)?;
    let b = s.borrow();
    Ok(Value::Bool(other.iter().all(|x| !b.contains(x))))
}
fn set_union(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "union")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "union")?)?;
    let mut out = s.borrow().to_vec();
    for v in other {
        if !set_contains(&out, &v) {
            out.push(v);
        }
    }
    Ok(Value::new_set(out))
}
fn set_intersection(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "intersection")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "intersection")?)?;
    let b = s.borrow();
    let out: Vec<Value> = b.iter().filter(|x| set_contains(&other, x)).cloned().collect();
    Ok(Value::new_set(out))
}
fn set_difference(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "difference")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "difference")?)?;
    let b = s.borrow();
    let out: Vec<Value> = b.iter().filter(|x| !set_contains(&other, x)).cloned().collect();
    Ok(Value::new_set(out))
}
fn set_symmetric_difference(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "symmetric_difference")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "symmetric_difference")?)?;
    let out = sym_diff(&s.borrow().to_vec(), &other);
    Ok(Value::new_set(out))
}
fn set_copy(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_set(&args, 0, "copy")?;
    let b = s.borrow().to_vec();
    Ok(Value::new_set(b))
}

// ———————————————————————————————————————————————————————————
// 元组方法
// ———————————————————————————————————————————————————————————

fn a_tuple(args: &[Value], i: usize, en: &str) -> Result<Rc<Vec<Value>>, RuntimeError> {
    match arg(args, i, en)? {
        Value::Tuple(t) => Ok(t.clone()),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是元组，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn tuple_count(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let t = a_tuple(&args, 0, "count")?;
    let target = arg(&args, 1, "count")?;
    let mut n = 0i64;
    for it in t.iter() {
        if vm.compare(crate::语法树::CmpOp::Eq, it, target)?.is_truthy() {
            n += 1;
        }
    }
    Ok(Value::Int(n))
}
fn tuple_index(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let t = a_tuple(&args, 0, "index")?;
    let target = arg(&args, 1, "index")?;
    for (i, it) in t.iter().enumerate() {
        if vm.compare(crate::语法树::CmpOp::Eq, it, target)?.is_truthy() {
            return Ok(Value::Int(i as i64));
        }
    }
    Err(RuntimeError::new("ValueError", "索引：元素不在元组中"))
}

// ———————————————————————————————————————————————————————————
// 字节串方法
// ———————————————————————————————————————————————————————————

fn a_bytes(args: &[Value], i: usize, en: &str) -> Result<Rc<Vec<u8>>, RuntimeError> {
    match arg(args, i, en)? {
        Value::Bytes(b) => Ok(b.clone()),
        Value::ByteArray(b) => Ok(Rc::new(b.borrow().clone())),
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

/// 可选的第二个字节串参数（缺省或 `空` 都当作「没有」）。
fn a_opt_bytes(args: &[Value], i: usize, en: &str) -> Result<Option<Vec<u8>>, RuntimeError> {
    match args.get(i) {
        None | Some(Value::None) => Ok(None),
        Some(Value::Bytes(b)) => Ok(Some(b.as_ref().clone())),
        Some(other) => Err(typo(
            en,
            format!("第 {} 个参数应当是字节串，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

/// 可选的整数参数（缺省或 `空` 都当作「没有」）。
fn a_opt_int(args: &[Value], i: usize) -> Option<i64> {
    match args.get(i) {
        Some(Value::Int(n)) => Some(*n),
        Some(Value::Bool(b)) => Some(*b as i64),
        _ => None,
    }
}

/// 把可能为负的起止下标规整到 `[0, len]` 区间。
fn clamp_range(len: usize, start: Option<i64>, end: Option<i64>) -> (usize, usize) {
    let n = len as i64;
    let mut s = start.unwrap_or(0);
    let mut e = end.unwrap_or(n);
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
fn find_in(hay: &[u8], needle: &[u8], start: usize, end: usize, rev: bool) -> Option<usize> {
    if start > end || end > hay.len() {
        return None;
    }
    let window = &hay[start..end];
    let pos = if rev {
        if needle.is_empty() {
            Some(window.len())
        } else if window.len() >= needle.len() {
            (0..=window.len() - needle.len())
                .rev()
                .find(|&i| &window[i..i + needle.len()] == needle)
        } else {
            None
        }
    } else {
        find_bytes(window, needle)
    };
    pos.map(|p| start + p)
}

fn bytes_decode(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "decode")?;
    match std::str::from_utf8(&b) {
        Ok(s) => Ok(text(s.to_string())),
        Err(_) => Err(RuntimeError::new(
            "UnicodeDecodeError",
            "解码：字节序列不是合法的 UTF-8",
        )),
    }
}
fn bytes_hex(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "hex")?;
    let mut s = String::with_capacity(b.len() * 2);
    for x in b.iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(text(s))
}
fn split_ws(b: &[u8], maxsplit: i64) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut i = 0usize;
    if maxsplit < 0 {
        while i < b.len() {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let start = i;
            while i < b.len() && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push(b[start..i].to_vec());
        }
        return out;
    }
    while i < b.len() && out.len() < maxsplit as usize {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            return out;
        }
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        out.push(b[start..i].to_vec());
    }
    let rest = strip_bounds(&b[i..], &None, true, false);
    let tail = &b[i + rest.0..];
    if !tail.is_empty() {
        out.push(tail.to_vec());
    }
    out
}

fn split_pieces(b: &[u8], sep: &Option<Vec<u8>>, maxsplit: i64) -> Result<Vec<Vec<u8>>, RuntimeError> {
    let pieces = match sep {
        None => split_ws(b, maxsplit),
        Some(sep) => {
            if sep.is_empty() {
                return Err(RuntimeError::new("ValueError", "分割：分隔符不能为空"));
            }
            let mut out: Vec<Vec<u8>> = Vec::new();
            let mut cur: Vec<u8> = Vec::new();
            let mut i = 0usize;
            let mut splits = 0i64;
            while i < b.len() {
                if maxsplit >= 0
                    && splits >= maxsplit
                    && i + sep.len() <= b.len()
                    && &b[i..i + sep.len()] == sep.as_slice()
                {
                    cur.extend_from_slice(&b[i..]);
                    i = b.len();
                    break;
                }
                if i + sep.len() <= b.len() && &b[i..i + sep.len()] == sep.as_slice() {
                    out.push(std::mem::take(&mut cur));
                    splits += 1;
                    i += sep.len();
                } else {
                    cur.push(b[i]);
                    i += 1;
                }
            }
            out.push(cur);
            out
        }
    };
    Ok(pieces)
}

fn bytes_split(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "split")?;
    let sep = a_opt_bytes(&args, 1, "split")?;
    let maxsplit = a_opt_int(&args, 2).unwrap_or(-1);
    let pieces = split_pieces(&b, &sep, maxsplit)?;
    let list: Vec<Value> = pieces.into_iter().map(|p| Value::Bytes(Rc::new(p))).collect();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(list))))
}
fn bytes_replace(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "replace")?;
    let from = a_bytes(&args, 1, "replace")?;
    let to = a_bytes(&args, 2, "replace")?;
    let count = a_opt_int(&args, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(Value::Bytes(b));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut done = 0i64;
    while i < b.len() {
        if (count < 0 || done < count)
            && i + from.len() <= b.len()
            && &b[i..i + from.len()] == from.as_slice()
        {
            out.extend_from_slice(&to);
            done += 1;
            i += from.len();
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Ok(Value::Bytes(Rc::new(out)))
}
fn strip_byte(c: u8, set: &Option<Vec<u8>>) -> bool {
    match set {
        Some(s) => s.contains(&c),
        None => c.is_ascii_whitespace(),
    }
}
fn strip_bounds(b: &[u8], set: &Option<Vec<u8>>, left: bool, right: bool) -> (usize, usize) {
    let mut start = 0usize;
    let mut end = b.len();
    if left {
        while start < end && strip_byte(b[start], set) {
            start += 1;
        }
    }
    if right {
        while end > start && strip_byte(b[end - 1], set) {
            end -= 1;
        }
    }
    (start, end)
}
fn bytes_strip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "strip")?;
    let set = a_opt_bytes(&args, 1, "strip")?;
    let (s, e) = strip_bounds(&b, &set, true, true);
    Ok(Value::Bytes(Rc::new(b[s..e].to_vec())))
}
fn bytes_lstrip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "lstrip")?;
    let set = a_opt_bytes(&args, 1, "lstrip")?;
    let (s, _) = strip_bounds(&b, &set, true, false);
    Ok(Value::Bytes(Rc::new(b[s..].to_vec())))
}
fn bytes_rstrip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "rstrip")?;
    let set = a_opt_bytes(&args, 1, "rstrip")?;
    let (_, e) = strip_bounds(&b, &set, false, true);
    Ok(Value::Bytes(Rc::new(b[..e].to_vec())))
}
fn bytes_startswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "startswith")?;
    let p = a_bytes(&args, 1, "startswith")?;
    let (s, e) = clamp_range(b.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Bool(
        e - s >= p.len() && &b[s..s + p.len()] == p.as_slice(),
    ))
}
fn bytes_endswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "endswith")?;
    let p = a_bytes(&args, 1, "endswith")?;
    let (s, e) = clamp_range(b.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Bool(
        e - s >= p.len() && &b[e - p.len()..e] == p.as_slice(),
    ))
}
fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}
fn bytes_find(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "find")?;
    let p = a_bytes(&args, 1, "find")?;
    let (s, e) = clamp_range(b.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Int(
        find_in(&b, &p, s, e, false).map(|i| i as i64).unwrap_or(-1),
    ))
}
fn bytes_rfind(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "rfind")?;
    let p = a_bytes(&args, 1, "rfind")?;
    let (s, e) = clamp_range(b.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Int(
        find_in(&b, &p, s, e, true).map(|i| i as i64).unwrap_or(-1),
    ))
}
fn bytes_count(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "count")?;
    let p = a_bytes(&args, 1, "count")?;
    let (s, e) = clamp_range(b.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    let window = &b[s..e];
    if p.is_empty() {
        return Ok(Value::Int(window.len() as i64 + 1));
    }
    let mut n = 0i64;
    let mut i = 0usize;
    while i + p.len() <= window.len() {
        if &window[i..i + p.len()] == p.as_slice() {
            n += 1;
            i += p.len();
        } else {
            i += 1;
        }
    }
    Ok(Value::Int(n))
}
fn bytes_upper(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "upper")?;
    Ok(Value::Bytes(Rc::new(b.iter().map(|x| x.to_ascii_uppercase()).collect())))
}
fn bytes_lower(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "lower")?;
    Ok(Value::Bytes(Rc::new(b.iter().map(|x| x.to_ascii_lowercase()).collect())))
}
fn bytes_isdigit(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "isdigit")?;
    Ok(Value::Bool(!b.is_empty() && b.iter().all(|x| x.is_ascii_digit())))
}
fn bytes_isalpha(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "isalpha")?;
    Ok(Value::Bool(!b.is_empty() && b.iter().all(|x| x.is_ascii_alphabetic())))
}
fn bytes_isspace(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "isspace")?;
    Ok(Value::Bool(!b.is_empty() && b.iter().all(|x| x.is_ascii_whitespace())))
}
fn bytes_join(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let sep = a_bytes(&args, 0, "join")?;
    let items = vm.iterate_to_vec(arg(&args, 1, "join")?)?;
    let mut out: Vec<u8> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(&sep);
        }
        match it {
            Value::Bytes(b) => out.extend_from_slice(b),
            other => {
                return Err(typo(
                    "join",
                    format!("序列元素应当是字节串，而得到「{}」", other.type_name()),
                ))
            }
        }
    }
    Ok(Value::Bytes(Rc::new(out)))
}

fn merge_front(mut pieces: Vec<Vec<u8>>, keep: usize, sep: &[u8]) -> Vec<Vec<u8>> {
    if pieces.len() <= keep {
        return pieces;
    }
    let n = pieces.len() - keep + 1;
    let mut head: Vec<u8> = Vec::new();
    for (i, p) in pieces.drain(..n).enumerate() {
        if i > 0 {
            head.extend_from_slice(sep);
        }
        head.extend_from_slice(&p);
    }
    let mut out = vec![head];
    out.extend(pieces);
    out
}

fn bytes_rsplit(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "rsplit")?;
    let sep_opt = a_opt_bytes(&args, 1, "rsplit")?;
    let maxsplit = a_opt_int(&args, 2).unwrap_or(-1);
    let pieces = match &sep_opt {
        None => split_ws(&b, -1),
        Some(sep) => {
            if sep.is_empty() {
                return Err(RuntimeError::new("ValueError", "右分割：分隔符不能为空"));
            }
            let mut out: Vec<Vec<u8>> = Vec::new();
            let mut cur: Vec<u8> = Vec::new();
            let mut i = 0usize;
            while i < b.len() {
                if i + sep.len() <= b.len() && &b[i..i + sep.len()] == sep.as_slice() {
                    out.push(std::mem::take(&mut cur));
                    i += sep.len();
                } else {
                    cur.push(b[i]);
                    i += 1;
                }
            }
            out.push(cur);
            out
        }
    };
    let merged = if maxsplit < 0 {
        pieces
    } else {
        let sep: &[u8] = sep_opt.as_deref().unwrap_or(b" ");
        merge_front(pieces, (maxsplit + 1) as usize, sep)
    };
    let list: Vec<Value> = merged.into_iter().map(|p| Value::Bytes(Rc::new(p))).collect();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(list))))
}

fn partition_with(b: &[u8], sep: &[u8], rev: bool) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let pos = if rev {
        find_in(b, sep, 0, b.len(), true)
    } else {
        find_bytes(b, sep)
    };
    match pos {
        Some(i) => (
            b[..i].to_vec(),
            sep.to_vec(),
            b[i + sep.len()..].to_vec(),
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
fn bytes_partition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "partition")?;
    let sep = a_bytes(&args, 1, "partition")?;
    if sep.is_empty() {
        return Err(RuntimeError::new("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = partition_with(&b, &sep, false);
    Ok(Value::Tuple(Rc::new(vec![
        Value::Bytes(Rc::new(x)),
        Value::Bytes(Rc::new(y)),
        Value::Bytes(Rc::new(z)),
    ])))
}
fn bytes_rpartition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "rpartition")?;
    let sep = a_bytes(&args, 1, "rpartition")?;
    if sep.is_empty() {
        return Err(RuntimeError::new("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = partition_with(&b, &sep, true);
    Ok(Value::Tuple(Rc::new(vec![
        Value::Bytes(Rc::new(x)),
        Value::Bytes(Rc::new(y)),
        Value::Bytes(Rc::new(z)),
    ])))
}

fn bytes_splitlines(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "splitlines")?;
    let keepends = matches!(args.get(1), Some(Value::Bool(true)));
    let mut out: Vec<Value> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' || c == b'\r' {
            if keepends {
                cur.push(c);
            }
            if c == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                if keepends {
                    cur.push(b'\n');
                }
                i += 1;
            }
            out.push(Value::Bytes(Rc::new(std::mem::take(&mut cur))));
            i += 1;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    if !cur.is_empty() {
        out.push(Value::Bytes(Rc::new(cur)));
    }
    Ok(Value::List(Rc::new(std::cell::RefCell::new(out))))
}

fn bytes_removeprefix(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "removeprefix")?;
    let p = a_bytes(&args, 1, "removeprefix")?;
    let rest = if !p.is_empty() && b.starts_with(&p) { b[p.len()..].to_vec() } else { b.as_ref().clone() };
    Ok(Value::Bytes(Rc::new(rest)))
}
fn bytes_removesuffix(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "removesuffix")?;
    let p = a_bytes(&args, 1, "removesuffix")?;
    let rest = if !p.is_empty() && b.ends_with(&p) { b[..b.len() - p.len()].to_vec() } else { b.as_ref().clone() };
    Ok(Value::Bytes(Rc::new(rest)))
}

fn pad_fill(args: &[Value], en: &str) -> Result<(usize, u8), RuntimeError> {
    let width = a_int(args, 1, en)?;
    let fill = match args.get(2) {
        None => b' ',
        Some(Value::Bytes(f)) => {
            if f.len() != 1 {
                return Err(RuntimeError::new("TypeError", "填充字符必须恰好一个字节"));
            }
            f[0]
        }
        Some(other) => {
            return Err(typo(en, format!("填充物应当是字节串，而得到「{}」", other.type_name())))
        }
    };
    Ok((width.max(0) as usize, fill))
}
fn bytes_center(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "center")?;
    let (w, fill) = pad_fill(&args, "center")?;
    let n = b.len();
    if w <= n {
        return Ok(Value::Bytes(b));
    }
    let left = (w - n) / 2;
    let right = w - n - left;
    let mut out = vec![fill; left];
    out.extend_from_slice(&b);
    out.extend(std::iter::repeat(fill).take(right));
    Ok(Value::Bytes(Rc::new(out)))
}
fn bytes_ljust(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "ljust")?;
    let (w, fill) = pad_fill(&args, "ljust")?;
    if w <= b.len() {
        return Ok(Value::Bytes(b));
    }
    let mut out = b.as_ref().clone();
    out.extend(std::iter::repeat(fill).take(w - b.len()));
    Ok(Value::Bytes(Rc::new(out)))
}
fn bytes_rjust(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "rjust")?;
    let (w, fill) = pad_fill(&args, "rjust")?;
    if w <= b.len() {
        return Ok(Value::Bytes(b));
    }
    let mut out = vec![fill; w - b.len()];
    out.extend_from_slice(&b);
    Ok(Value::Bytes(Rc::new(out)))
}
fn bytes_zfill(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "zfill")?;
    let w = a_int(&args, 1, "zfill")?.max(0) as usize;
    if w <= b.len() {
        return Ok(Value::Bytes(b));
    }
    let pad = w - b.len();
    let (sign, body) = match b.first() {
        Some(&c) if c == b'+' || c == b'-' => (vec![c], b[1..].to_vec()),
        _ => (Vec::new(), b.as_ref().clone()),
    };
    let mut out = sign;
    out.extend(std::iter::repeat(b'0').take(pad));
    out.extend_from_slice(&body);
    Ok(Value::Bytes(Rc::new(out)))
}
fn bytes_expandtabs(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_bytes(&args, 0, "expandtabs")?;
    let tab = a_opt_int(&args, 1).unwrap_or(8).max(1) as usize;
    let mut out: Vec<u8> = Vec::new();
    let mut col = 0usize;
    for &c in b.iter() {
        match c {
            b'\n' | b'\r' => {
                out.push(c);
                col = 0;
            }
            b'\t' => {
                let n = tab - (col % tab);
                out.extend(std::iter::repeat(b' ').take(n));
                col += n;
            }
            _ => {
                out.push(c);
                col += 1;
            }
        }
    }
    Ok(Value::Bytes(Rc::new(out)))
}

// ———————————————————————————————————————————————————————————
// 字节数组（bytearray）方法
// ———————————————————————————————————————————————————————————

fn a_ba(args: &[Value], en: &str) -> Result<Rc<std::cell::RefCell<Vec<u8>>>, RuntimeError> {
    match arg(args, 0, en)? {
        Value::ByteArray(b) => Ok(b.clone()),
        other => Err(typo(
            en,
            format!("第一个参数应当是字节数组，而得到「{}」", other.type_name()),
        )),
    }
}

fn a_ba_byte(args: &[Value], i: usize, en: &str) -> Result<u8, RuntimeError> {
    match arg(args, i, en)? {
        Value::Int(n) => {
            if *n < 0 || *n > 255 {
                Err(RuntimeError::new(
                    "ValueError",
                    format!("{}：字节必须在 0..256 之间，得到 {}", en, n),
                ))
            } else {
                Ok(*n as u8)
            }
        }
        other => Err(typo(
            en,
            format!("第 {} 个参数应当是整数，而得到「{}」", i + 1, other.type_name()),
        )),
    }
}

fn ba_append(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "append")?;
    let x = a_ba_byte(&args, 1, "append")?;
    b.borrow_mut().push(x);
    Ok(Value::None)
}

fn ba_extend(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "extend")?;
    let items = vm.iterate_to_vec(arg(&args, 1, "extend")?)?;
    let mut out: Vec<u8> = Vec::with_capacity(items.len());
    for it in items {
        out.push(vm.byte_from_value(&it)?);
    }
    b.borrow_mut().extend_from_slice(&out);
    Ok(Value::None)
}

fn ba_insert(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "insert")?;
    let idx = a_int(&args, 1, "insert")?;
    let x = a_ba_byte(&args, 2, "insert")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    let at = if idx < 0 { (idx + n).max(0) } else { idx.min(n) };
    v.insert(at as usize, x);
    Ok(Value::None)
}

fn ba_pop(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "pop")?;
    let mut v = b.borrow_mut();
    let n = v.len() as i64;
    if n == 0 {
        return Err(RuntimeError::new("IndexError", "pop 从空字节数组弹出"));
    }
    let idx = match args.get(1) {
        Some(Value::Int(i)) => *i,
        Some(other) => {
            return Err(typo(
                "pop",
                format!("索引应当是整数，而得到「{}」", other.type_name()),
            ))
        }
        None => -1,
    };
    let at = if idx < 0 { idx + n } else { idx };
    if at < 0 || at >= n {
        return Err(RuntimeError::new("IndexError", format!("pop 索引越界：{}", idx)));
    }
    let x = v.remove(at as usize);
    Ok(Value::Int(x as i64))
}

fn ba_remove(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "remove")?;
    let x = a_ba_byte(&args, 1, "remove")?;
    let mut v = b.borrow_mut();
    match v.iter().position(|&c| c == x) {
        Some(i) => {
            v.remove(i);
            Ok(Value::None)
        }
        None => Err(RuntimeError::new("ValueError", "remove：字节数组里没有这个值")),
    }
}

fn ba_clear(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    a_ba(&args, "clear")?.borrow_mut().clear();
    Ok(Value::None)
}

fn ba_reverse(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    a_ba(&args, "reverse")?.borrow_mut().reverse();
    Ok(Value::None)
}

fn ba_sort(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "sort")?;
    let kw = std::mem::take(&mut vm.pending_kwargs);
    let mut reverse = false;
    for (k, v) in kw {
        if k == "负序" {
            reverse = matches!(v, Value::Bool(true));
        } else if k == "键" || k == "逆" {
            return Err(typo("sort", format!("尚不支持关键字参数 “{}”", k)));
        }
    }
    b.borrow_mut().sort();
    if reverse {
        b.borrow_mut().reverse();
    }
    Ok(Value::None)
}

fn ba_copy(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "copy")?;
    let out = b.borrow().clone();
    Ok(Value::ByteArray(Rc::new(std::cell::RefCell::new(out))))
}

fn ba_count(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "count")?;
    let x = a_ba_byte(&args, 1, "count")?;
    let n = b.borrow().iter().filter(|&&c| c == x).count() as i64;
    Ok(Value::Int(n))
}

fn ba_index(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "index")?;
    let x = a_ba_byte(&args, 1, "index")?;
    let v = b.borrow();
    let n = v.len() as i64;
    let mut start = args.get(2).map(|_| a_int(&args, 2, "index")).transpose()?.unwrap_or(0);
    let mut end = args.get(3).map(|_| a_int(&args, 3, "index")).transpose()?.unwrap_or(n);
    if start < 0 {
        start += n;
    }
    if end < 0 {
        end += n;
    }
    let start = start.max(0) as usize;
    let end = (end.max(0) as usize).min(v.len());
    if start < end {
        if let Some(i) = v[start..end].iter().position(|&c| c == x) {
            return Ok(Value::Int((start + i) as i64));
        }
    }
    Err(RuntimeError::new("ValueError", "index：字节数组里没有这个值"))
}

fn ba_decode(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "decode")?;
    let r = match std::str::from_utf8(&b.borrow()) {
        Ok(s) => Ok(text(s.to_string())),
        Err(_) => Err(RuntimeError::new(
            "UnicodeDecodeError",
            "解码：字节序列不是合法的 UTF-8",
        )),
    };
    r
}

fn ba_hex(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let b = a_ba(&args, "hex")?;
    let mut s = String::with_capacity(b.borrow().len() * 2);
    for x in b.borrow().iter() {
        s.push_str(&format!("{:02x}", x));
    }
    Ok(text(s))
}

fn ba_wrap(v: Vec<u8>) -> Value {
    Value::ByteArray(Rc::new(std::cell::RefCell::new(v)))
}

fn ba_split(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "split")?.borrow().clone();
    let sep = a_opt_bytes(&args, 1, "split")?;
    let maxsplit = a_opt_int(&args, 2).unwrap_or(-1);
    let pieces = split_pieces(&bv, &sep, maxsplit)?;
    let list: Vec<Value> = pieces.into_iter().map(ba_wrap).collect();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(list))))
}

fn ba_rsplit(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "rsplit")?.borrow().clone();
    let sep_opt = a_opt_bytes(&args, 1, "rsplit")?;
    let maxsplit = a_opt_int(&args, 2).unwrap_or(-1);
    let pieces = split_pieces(&bv, &sep_opt, -1)?;
    let merged = if maxsplit < 0 {
        pieces
    } else {
        merge_front(pieces, (maxsplit + 1) as usize, sep_opt.as_deref().unwrap_or(b" "))
    };
    let list: Vec<Value> = merged.into_iter().map(ba_wrap).collect();
    Ok(Value::List(Rc::new(std::cell::RefCell::new(list))))
}

fn ba_partition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "partition")?.borrow().clone();
    let sep = a_bytes(&args, 1, "partition")?;
    if sep.is_empty() {
        return Err(RuntimeError::new("ValueError", "分区：分隔符不能为空"));
    }
    let (x, y, z) = partition_with(&bv, &sep, false);
    Ok(Value::Tuple(Rc::new(vec![ba_wrap(x), ba_wrap(y), ba_wrap(z)])))
}

fn ba_rpartition(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "rpartition")?.borrow().clone();
    let sep = a_bytes(&args, 1, "rpartition")?;
    if sep.is_empty() {
        return Err(RuntimeError::new("ValueError", "右分区：分隔符不能为空"));
    }
    let (x, y, z) = partition_with(&bv, &sep, true);
    Ok(Value::Tuple(Rc::new(vec![ba_wrap(x), ba_wrap(y), ba_wrap(z)])))
}

fn ba_splitlines(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "splitlines")?.borrow().clone();
    let keepends = matches!(args.get(1), Some(Value::Bool(true)));
    let mut out: Vec<Value> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < bv.len() {
        let c = bv[i];
        if c == b'\n' || c == b'\r' {
            if keepends {
                cur.push(c);
            }
            if c == b'\r' && i + 1 < bv.len() && bv[i + 1] == b'\n' {
                if keepends {
                    cur.push(b'\n');
                }
                i += 1;
            }
            out.push(ba_wrap(std::mem::take(&mut cur)));
            i += 1;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    if !cur.is_empty() {
        out.push(ba_wrap(cur));
    }
    Ok(Value::List(Rc::new(std::cell::RefCell::new(out))))
}

fn ba_strip(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "strip")?.borrow().clone();
    let set = a_opt_bytes(&args, 1, "strip")?;
    let (s, e) = strip_bounds(&bv, &set, true, true);
    Ok(ba_wrap(bv[s..e].to_vec()))
}

fn ba_replace(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "replace")?.borrow().clone();
    let from = a_bytes(&args, 1, "replace")?;
    let to = a_bytes(&args, 2, "replace")?;
    let count = a_opt_int(&args, 3).unwrap_or(-1);
    if from.is_empty() {
        return Ok(ba_wrap(bv));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut done = 0i64;
    while i < bv.len() {
        if (count < 0 || done < count) && i + from.len() <= bv.len() && &bv[i..i + from.len()] == from.as_slice() {
            out.extend_from_slice(&to);
            i += from.len();
            done += 1;
        } else {
            out.push(bv[i]);
            i += 1;
        }
    }
    Ok(ba_wrap(out))
}

fn ba_find(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "find")?.borrow().clone();
    let p = a_bytes(&args, 1, "find")?;
    let (s, e) = clamp_range(bv.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Int(find_in(&bv, &p, s, e, false).map(|i| i as i64).unwrap_or(-1)))
}

fn ba_rfind(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "rfind")?.borrow().clone();
    let p = a_bytes(&args, 1, "rfind")?;
    let (s, e) = clamp_range(bv.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Int(find_in(&bv, &p, s, e, true).map(|i| i as i64).unwrap_or(-1)))
}

fn ba_startswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "startswith")?.borrow().clone();
    let p = a_bytes(&args, 1, "startswith")?;
    let (s, e) = clamp_range(bv.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Bool(e - s >= p.len() && &bv[s..s + p.len()] == p.as_slice()))
}

fn ba_endswith(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bv = a_ba(&args, "endswith")?.borrow().clone();
    let p = a_bytes(&args, 1, "endswith")?;
    let (s, e) = clamp_range(bv.len(), a_opt_int(&args, 2), a_opt_int(&args, 3));
    Ok(Value::Bool(e - s >= p.len() && &bv[e - p.len()..e] == p.as_slice()))
}

fn ba_join(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let sep = a_ba(&args, "join")?.borrow().clone();
    let items = match arg(&args, 1, "join")? {
        Value::List(l) => l.borrow().clone(),
        Value::Tuple(t) => t.as_ref().clone(),
        other => {
            return Err(typo(
                "join",
                format!("连接的第二参数应当是列表或元组，而得到「{}」", other.type_name()),
            ))
        }
    };
    let mut out: Vec<u8> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(&sep);
        }
        out.extend_from_slice(&a_bytes(std::slice::from_ref(item), 0, "join")?);
    }
    Ok(ba_wrap(out))
}

// ———————————————————————————————————————————————————————————
// 冻结集合（frozenset）方法
// ———————————————————————————————————————————————————————————

fn a_fs(args: &[Value], en: &str) -> Result<Rc<Vec<Value>>, RuntimeError> {
    match arg(args, 0, en)? {
        Value::FrozenSet(s) => Ok(s.clone()),
        other => Err(typo(
            en,
            format!("第一个参数应当是冻结集合，而得到「{}」", other.type_name()),
        )),
    }
}

fn fs_copy(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "copy")?;
    Ok(Value::FrozenSet(Rc::new(s.as_ref().clone())))
}

fn fs_union(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "union")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "union")?)?;
    let mut out: Vec<Value> = s.as_ref().clone();
    for it in other {
        if !out.contains(&it) {
            out.push(it);
        }
    }
    Ok(Value::FrozenSet(Rc::new(out)))
}

fn fs_intersection(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "intersection")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "intersection")?)?;
    let out: Vec<Value> = s.iter().filter(|x| other.contains(x)).cloned().collect();
    Ok(Value::FrozenSet(Rc::new(out)))
}

fn fs_difference(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "difference")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "difference")?)?;
    let out: Vec<Value> = s.iter().filter(|x| !other.contains(x)).cloned().collect();
    Ok(Value::FrozenSet(Rc::new(out)))
}

fn fs_symmetric_difference(
    vm: &mut crate::虚拟机::Vm,
    args: Vec<Value>,
) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "symmetric_difference")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "symmetric_difference")?)?;
    let mut out: Vec<Value> = s.iter().filter(|x| !other.contains(x)).cloned().collect();
    for it in other {
        if !s.contains(&it) && !out.contains(&it) {
            out.push(it);
        }
    }
    Ok(Value::FrozenSet(Rc::new(out)))
}

fn fs_issubset(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "issubset")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "issubset")?)?;
    Ok(Value::Bool(s.iter().all(|x| other.contains(x))))
}

fn fs_issuperset(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "issuperset")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "issuperset")?)?;
    Ok(Value::Bool(other.iter().all(|x| s.contains(x))))
}

fn fs_isdisjoint(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = a_fs(&args, "isdisjoint")?;
    let other = vm.iterate_to_vec(arg(&args, 1, "isdisjoint")?)?;
    Ok(Value::Bool(!other.iter().any(|x| s.contains(x))))
}

// ———————————————————————————————————————————————————————————
// 整数 / 浮点数方法
// ———————————————————————————————————————————————————————————

fn an_int(args: &[Value], en: &str) -> Result<i64, RuntimeError> {
    match arg(args, 0, en)? {
        Value::Int(n) => Ok(*n),
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        other => Err(typo(en, format!("应当是整数，而得到「{}」", other.type_name()))),
    }
}
fn int_is_even(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(an_int(&args, "is_even")? % 2 == 0))
}
fn int_is_odd(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(an_int(&args, "is_odd")? % 2 != 0))
}
fn int_to_string(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(text(an_int(&args, "to_string")?.to_string()))
}
fn int_abs(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(an_int(&args, "abs")?.abs()))
}
fn int_bit_length(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = an_int(&args, "bit_length")?;
    let v = (n as i128).abs();
    Ok(Value::Int(if v == 0 { 0 } else { v.ilog2() as i64 + 1 }))
}
fn int_is_integer(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = an_int(&args, "is_integer")?;
    Ok(Value::Bool(true))
}

fn int_bit_count(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = an_int(&args, "bit_count")?;
    Ok(Value::Int((n as i128).abs().count_ones() as i64))
}

fn 字节序参数(args: &[Value], i: usize) -> Result<bool, RuntimeError> {
    match args.get(i) {
        None => Ok(false),
        Some(Value::Str(s)) => match s.as_ref() {
            "big" | "大端" => Ok(false),
            "little" | "小端" => Ok(true),
            other => Err(RuntimeError::new(
                "ValueError",
                &format!("字节序必须是 big/little，收到 “{}”", other),
            )),
        },
        Some(_) => Err(RuntimeError::new("ValueError", "字节序必须是 big/little")),
    }
}

fn int_to_bytes(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = an_int(&args, "to_bytes")?;
    let little = 字节序参数(&args, 2)?;
    let signed = matches!(args.get(3), Some(Value::Bool(true)));
    let width = match args.get(1) {
        Some(Value::Int(w)) if *w > 0 => *w as usize,
        Some(Value::Int(_)) => {
            return Err(RuntimeError::new("ValueError", "转字节 的长度必须是正整数"))
        }
        Some(_) => return Err(RuntimeError::new("TypeError", "转字节 的长度必须是整数")),
        None => {
            let need = if n == 0 { 1 } else { ((n as i128).abs().ilog2() as usize / 8) + 1 };
            need + if n < 0 { 1 } else { 0 }
        }
    };
    if width > 8 {
        return Err(RuntimeError::new("OverflowError", "转字节 暂支持最多 8 字节"));
    }
    let min: i128 = if signed { -(1i128 << (width * 8 - 1)) } else { 0 };
    let max: i128 = if signed { (1i128 << (width * 8 - 1)) - 1 } else { (1i128 << (width * 8)) - 1 };
    if (n as i128) < min || (n as i128) > max {
        return Err(RuntimeError::new("OverflowError", &format!("整数 {} 放不进 {} 个字节", n, width)));
    }
    let raw = (n as i128) & ((1i128 << (width * 8)) - 1);
    let mut out = Vec::with_capacity(width);
    for k in 0..width {
        let shift = if little { k * 8 } else { (width - 1 - k) * 8 };
        out.push(((raw >> shift) & 0xff) as u8);
    }
    Ok(Value::Bytes(std::rc::Rc::new(out)))
}

fn int_from_bytes(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    // `整数.从字节(...)` 是类方法：第一个实参是类型，真正的数据在 args[1]。
    let off = if matches!(args.get(0), Some(Value::Bytes(_)) | Some(Value::ByteArray(_))) {
        0
    } else {
        1
    };
    let bytes = match args.get(off) {
        Some(Value::Bytes(b)) => b.clone(),
        Some(Value::ByteArray(b)) => std::rc::Rc::new(b.borrow().clone()),
        Some(_) => return Err(RuntimeError::new("TypeError", "从字节 需要一个字节串")),
        None => return Err(RuntimeError::new("TypeError", "从字节 需要一个字节串")),
    };
    if bytes.len() > 8 {
        return Err(RuntimeError::new("OverflowError", "从字节 暂支持最多 8 字节"));
    }
    let little = 字节序参数(&args, off + 1)?;
    let signed = matches!(args.get(off + 2), Some(Value::Bool(true)));
    let mut raw: i128 = 0;
    for (k, b) in bytes.iter().enumerate() {
        let shift = if little { k * 8 } else { (bytes.len() - 1 - k) * 8 };
        raw |= (*b as i128) << shift;
    }
    if signed && !bytes.is_empty() && (bytes[if little { bytes.len() - 1 } else { 0 }] & 0x80) != 0 {
        raw -= 1i128 << (bytes.len() * 8);
    }
    Ok(Value::Int(raw as i64))
}
fn a_float(args: &[Value], en: &str) -> Result<f64, RuntimeError> {
    match arg(args, 0, en)? {
        Value::Float(f) => Ok(*f),
        Value::Int(n) => Ok(*n as f64),
        other => Err(typo(en, format!("应当是浮点数，而得到「{}」", other.type_name()))),
    }
}
fn float_is_finite(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(a_float(&args, "is_finite")?.is_finite()))
}
fn float_is_integer(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(a_float(&args, "is_integer")?.fract() == 0.0))
}
fn float_is_nan(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = a_float(&args, "is_nan")?;
    Ok(Value::Bool(f.is_nan()))
}

fn float_hex(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = a_float(&args, "hex")?;
    if !f.is_finite() {
        return Ok(Value::Str(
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
    let sign = if f.is_sign_negative() { "-" } else { "" };
    let bits = f.abs().to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let mant = bits & ((1u64 << 52) - 1);
    if f == 0.0 {
        return Ok(Value::Str(format!("{}0x0.0p+0", sign).into()));
    }
    let (lead, e) = if exp == 0 {
        (0u64, -1022i64)
    } else {
        (1u64, exp - 1023)
    };
    let mut frac = format!("{:013x}", mant);
    if mant == 0 && lead == 0 {
        frac = "0".to_string();
    }
    Ok(Value::Str(format!("{}0x{}.{}p{}{}", sign, lead, frac, if e < 0 { "-" } else { "+" }, e.abs()).into()))
}

fn float_integer_ratio(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = a_float(&args, "as_integer_ratio")?;
    if !f.is_finite() {
        return Err(RuntimeError::new("OverflowError", "不能把无穷大或非数值转换为整数比"));
    }
    let mut num = f;
    let mut den = 1.0f64;
    while num.fract() != 0.0 && den < 1e18 {
        num *= 2.0;
        den *= 2.0;
    }
    let n = num as i64;
    let mut d = den as i64;
    let mut a = n.abs();
    let mut b = d;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let g = if a == 0 { 1 } else { a };
    Ok(Value::Tuple(std::rc::Rc::new(vec![
        Value::Int(n / g),
        Value::Int(d / g),
    ])))
}

fn float_to_string(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = a_float(&args, "to_string")?;
    Ok(text(fmt_float(f)))
}

// 让迭代器的类型在 `type_of` 里可用。
#[allow(dead_code)]
fn _iterator_hint(_: &PyIterator) {}

// ———————————————————————————————————————————————————————————
// 生成器方法（`发送` / `抛入` / `关闭`）
// ———————————————————————————————————————————————————————————

/// 取第一个实参里的生成器。
fn a_generator(args: &[Value], en: &str) -> Result<Rc<std::cell::RefCell<crate::虚拟机::Generator>>, RuntimeError> {
    match args.first() {
        Some(Value::Generator(g)) => Ok(g.clone()),
        _ => Err(typo(en, "只能对生成器调用")),
    }
}

fn gen_send(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let g = a_generator(&args, "send")?;
    let sent = args.get(1).cloned().unwrap_or(Value::None);
    if !g.borrow().started && !matches!(sent, Value::None) {
        return Err(typo("send", "不能向刚创建的生成器发送非空值"));
    }
    match vm.resume_generator_ex(&g, Some(sent), None)? {
        Some(v) => Ok(v),
        None => Err(vm.runtime_error("StopIteration", "生成器已经结束")),
    }
}

fn gen_throw(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let g = a_generator(&args, "throw")?;
    let exc = match args.get(1).cloned().unwrap_or(Value::None) {
        Value::Type(t) if t.is_exception => vm.call_value(&Value::Type(t), vec![], vec![])?,
        other => other,
    };
    match vm.resume_generator_ex(&g, None, Some(exc))? {
        Some(v) => Ok(v),
        None => Err(vm.runtime_error("StopIteration", "生成器已经结束")),
    }
}

fn gen_close(vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let g = a_generator(&args, "close")?;
    if g.borrow().done {
        return Ok(Value::None);
    }
    let exc = vm.exceptions.make_instance("GeneratorExit", "")?;
    match vm.resume_generator_ex(&g, None, Some(exc)) {
        // 生成器接住 GeneratorExit 之后还继续让出：CPython 报 RuntimeError。
        Ok(Some(_)) => Err(vm.runtime_error("RuntimeError", "生成器忽略了 GeneratorExit")),
        Ok(None) => Ok(Value::None),
        Err(e) if e.exc_type.as_ref() == "GeneratorExit" => Ok(Value::None),
        Err(e) => Err(e),
    }
}

// ———————————————————————————————————————————————————————————
// 复数方法
// ———————————————————————————————————————————————————————————

fn complex_conjugate(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match arg(&args, 0, "conjugate")? {
        Value::Complex(re, im) => Ok(Value::Complex(*re, -*im)),
        other => Err(typo(
            "conjugate",
            format!("对象应当是复数，而得到「{}」", other.type_name()),
        )),
    }
}

fn fraction_floor(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (num, den) = match args.first() {
        Some(Value::Fraction(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(RuntimeError::new(
                "TypeError",
                "“向下取整”需要分数实参",
            ))
        }
    };
    let q = num.div_euclid(den);
    match i64::try_from(q) {
        Ok(v) => Ok(Value::Int(v)),
        Err(_) => Err(RuntimeError::new("OverflowError", "结果超出 64 位整数范围")),
    }
}

fn fraction_ceil(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (num, den) = match args.first() {
        Some(Value::Fraction(n, d)) => (*n as i128, *d as i128),
        _ => {
            return Err(RuntimeError::new(
                "TypeError",
                "“向上取整”需要分数实参",
            ))
        }
    };
    // ceil(num/den) = -floor(-num/den)
    let q = -(-num).div_euclid(den);
    match i64::try_from(q) {
        Ok(v) => Ok(Value::Int(v)),
        Err(_) => Err(RuntimeError::new("OverflowError", "结果超出 64 位整数范围")),
    }
}

fn decimal_parts(v: &Value) -> Result<(i128, u32), RuntimeError> {
    match v {
        Value::Decimal(n, s) => Ok((*n, *s)),
        _ => Err(RuntimeError::new("TypeError", "需要十进制实参")),
    }
}

fn dec_pow10(k: u32) -> Option<i128> {
    let mut v: i128 = 1;
    let mut i = k;
    while i > 0 {
        v = v.checked_mul(10)?;
        i -= 1;
    }
    Some(v)
}

/// 四舍五入到目标小数位数（银行家舍入，与 CPython `ROUND_HALF_EVEN` 一致）。
fn decimal_round_to(value: i128, scale: u32, target: u32) -> Option<i128> {
    if target >= scale {
        let k = target - scale;
        let p = dec_pow10(k)?;
        return value.checked_mul(p);
    }
    let k = scale - target;
    let p = dec_pow10(k)?;
    let q = value / p;
    let r = value % p;
    let twice = (r.unsigned_abs()).checked_mul(2)?;
    let abs_p = p.unsigned_abs();
    let rounded = if twice > abs_p
        || (twice == abs_p && q % 2 != 0)
    {
        q + if value >= 0 { 1 } else { -1 }
    } else {
        q
    };
    Some(rounded)
}

fn decimal_quantize(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (v, s) = decimal_parts(&args[0])?;
    let (_, target) = match args.get(1) {
        Some(Value::Decimal(_, t)) => (v, *t),
        Some(Value::Int(t)) => (v, *t as u32),
        _ => {
            return Err(RuntimeError::new(
                "TypeError",
                "“量化”需要十进制或整数作为目标位数",
            ))
        }
    };
    match decimal_round_to(v, s, target) {
        Some(n) => Ok(Value::Decimal(n, target)),
        None => Err(RuntimeError::new("OverflowError", "量化结果超出范围")),
    }
}

fn decimal_floor(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (v, s) = decimal_parts(&args[0])?;
    let p = match dec_pow10(s) {
        Some(p) => p,
        None => return Err(RuntimeError::new("OverflowError", "十进制小数位数过大")),
    };
    let q = v.div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(RuntimeError::new("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(Value::Int(q as i64))
}

fn decimal_ceil(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (v, s) = decimal_parts(&args[0])?;
    let p = match dec_pow10(s) {
        Some(p) => p,
        None => return Err(RuntimeError::new("OverflowError", "十进制小数位数过大")),
    };
    // ceil(v/p) = -floor(-v/p)
    let q = -(-v).div_euclid(p);
    if q < i64::MIN as i128 || q > i64::MAX as i128 {
        return Err(RuntimeError::new("OverflowError", "结果超出 64 位整数范围"));
    }
    Ok(Value::Int(q as i64))
}

fn mv_obj(v: &Value) -> Result<Rc<crate::值::MemoryViewObj>, RuntimeError> {
    match v {
        Value::MemoryView(m) => Ok(m.clone()),
        _ => Err(RuntimeError::new("TypeError", "需要内存视图实参")),
    }
}

/// 解析格式字符串（`B`、`<H`、`>i` 等），返回（归一化格式, 元素大小）。
fn parse_mv_format(fmt: &str) -> Result<(Rc<str>, usize), RuntimeError> {
    let mut it = fmt.chars();
    let mut prefix: Option<char> = None;
    let c = match it.next() {
        Some(p @ ('<' | '>' | '!' | '=' | '@')) => {
            prefix = Some(p);
            it.next()
        }
        Some(c) => Some(c),
        None => None,
    };
    let c = match c {
        Some(c) => c,
        None => return Err(RuntimeError::new("ValueError", "内存视图格式不能为空")),
    };
    let size = match c {
        'b' | 'B' | 'c' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'l' | 'L' | 'f' => 4,
        'q' | 'Q' | 'd' => 8,
        _ => {
            return Err(RuntimeError::new(
                "ValueError",
                format!("内存视图不支持格式字符 “{}”", c),
            ))
        }
    };
    let normalized = match prefix {
        Some(p) if p != '=' && p != '@' => format!("{}{}", p, c),
        _ => c.to_string(),
    };
    Ok((Rc::from(normalized.as_str()), size))
}

fn memoryview_tobytes(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    let bytes = m.tobytes();
    Ok(Value::Bytes(Rc::new(bytes)))
}

fn mv_nest(items: &[Value], dims: &[usize], pos: &mut usize) -> Value {
    if dims.is_empty() {
        let v = items.get(*pos).cloned().unwrap_or(Value::None);
        *pos += 1;
        return v;
    }
    let mut out = Vec::with_capacity(dims[0]);
    for _ in 0..dims[0] {
        out.push(mv_nest(items, &dims[1..], pos));
    }
    Value::List(Rc::new(std::cell::RefCell::new(out)))
}

fn memoryview_tolist(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    Ok(m.tolist())
}

/// `内存视图.转换(格式, 形状?)`：返回**新的内存视图**（带 format/itemsize/shape）。
fn memoryview_cast(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    let fmt = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        _ => return Err(RuntimeError::new("TypeError", "“转换”需要格式字符串")),
    };
    let (format, itemsize) = parse_mv_format(&fmt)?;
    let elem_count = m.nbytes / itemsize;
    if elem_count * itemsize != m.nbytes {
        return Err(RuntimeError::new(
            "ValueError",
            "“转换”的字节长度不是元素大小的整数倍",
        ));
    }
    let shape: Vec<usize> = match args.get(2) {
        Some(Value::List(l)) => {
            let l = l.borrow();
            let mut dims = Vec::with_capacity(l.len());
            for d in l.iter() {
                match d.as_int() {
                    Some(n) if n >= 0 => dims.push(n as usize),
                    _ => {
                        return Err(RuntimeError::new(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            dims
        }
        Some(Value::Tuple(tup)) => {
            let mut dims = Vec::with_capacity(tup.len());
            for d in tup.iter() {
                match d.as_int() {
                    Some(n) if n >= 0 => dims.push(n as usize),
                    _ => {
                        return Err(RuntimeError::new(
                            "TypeError",
                            "“转换”的形状必须是正整数列表",
                        ))
                    }
                }
            }
            dims
        }
        Some(Value::None) | None => vec![elem_count],
        _ => {
            return Err(RuntimeError::new(
                "TypeError",
                "“转换”的形状必须是正整数列表",
            ))
        }
    };
    let total: usize = shape.iter().product();
    if total * itemsize != m.nbytes {
        return Err(RuntimeError::new(
            "ValueError",
            "“转换”的形状与字节长度不匹配",
        ));
    }
    Ok(Value::MemoryView(Rc::new(crate::值::MemoryViewObj::contiguous(
        m.buf.clone(),
        m.off,
        format,
        itemsize,
        shape,
    ))))
}

fn memoryview_format(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    Ok(Value::Str(m.format.clone()))
}

fn memoryview_itemsize(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    Ok(Value::Int(m.itemsize as i64))
}

fn memoryview_shape(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    let shape: Vec<Value> = if m.shape.is_empty() {
        vec![Value::Int(m.len() as i64)]
    } else {
        m.shape.iter().map(|d| Value::Int(*d as i64)).collect()
    };
    Ok(Value::List(Rc::new(std::cell::RefCell::new(shape))))
}

fn memoryview_nbytes(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    Ok(Value::Int(m.nbytes as i64))
}

fn memoryview_hex(_vm: &mut crate::虚拟机::Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let m = mv_obj(&args[0])?;
    let mut out = String::with_capacity(m.nbytes * 2);
    for x in m.buf.borrow()[m.off..m.off + m.nbytes].iter() {
        out.push_str(&format!("{:02x}", x));
    }
    Ok(Value::Str(Rc::from(out.as_str())))
}

// ———————————————————————————————————————————————————————————
// 属性（property）
// ———————————————————————————————————————————————————————————

/// `属性.__获取描述器__(自身, 实例, 所有者)`：调用 `获取器(实例)`。
pub fn prop_get(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let inst = args.get(1).cloned().unwrap_or(Value::None);
    let getter = match &this {
        Value::Instance(i) => i.borrow().dict.borrow().get("获取器").cloned(),
        _ => None,
    };
    match getter {
        Some(g) if !matches!(g, Value::None) => vm.call_value(&g, vec![inst], vec![]),
        _ => Err(RuntimeError::new("AttributeError", "属性没有获取器".to_string())),
    }
}

/// `属性.__设置描述器__(自身, 实例, 值)`：调用 `设置器(实例, 值)`。
pub fn prop_set(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let inst = args.get(1).cloned().unwrap_or(Value::None);
    let value = args.get(2).cloned().unwrap_or(Value::None);
    let setter = match &this {
        Value::Instance(i) => i.borrow().dict.borrow().get("设置器").cloned(),
        _ => None,
    };
    match setter {
        Some(s) if !matches!(s, Value::None) => {
            vm.call_value(&s, vec![inst, value], vec![])
        }
        _ => Err(RuntimeError::new(
            "AttributeError",
            "属性不可设置（没有设置器）".to_string(),
        )),
    }
}

/// 取出描述符实例字典里保存的「函数」。
fn descriptor_func(v: &Value) -> Option<Value> {
    match v {
        Value::Instance(i) => i.borrow().dict.borrow().get("函数").cloned(),
        _ => None,
    }
}

/// `类方法.__获取描述器__(自身, 实例, 所有类)`：把函数绑定到类。
pub fn cm_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let owner = args.get(2).cloned().unwrap_or(Value::None);
    match descriptor_func(&this) {
        Some(f) if !matches!(f, Value::None) => Ok(Value::BoundMethod(Rc::new(BoundMethod {
            func: f,
            self_obj: owner,
        }))),
        _ => Err(RuntimeError::new(
            "AttributeError",
            "类方法没有函数".to_string(),
        )),
    }
}

/// `静态方法.__获取描述器__(自身, 实例, 所有类)`：原样返回函数。
pub fn sm_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    match descriptor_func(&this) {
        Some(f) if !matches!(f, Value::None) => Ok(f),
        _ => Err(RuntimeError::new(
            "AttributeError",
            "静态方法没有函数".to_string(),
        )),
    }
}
