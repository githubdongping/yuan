//! 内建命名空间 —— 对应 CPython 的 `Python/bltinmodule.c`。
//!
//! 所有内建函数都以**中文名**为主名注册，同时登记英文别名；
//! 异常类型则同时登记中文名与英文名（两者指向同一个类型对象）。
//! 于是 `长度(x)` 与 `len(x)`、`捕获 值错误:` 与 `捕获 ValueError:`
//! 走的是同一条查找路径。

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use crate::ast::CmpOp;
use crate::builtin_types::BuiltinTypes;
use crate::error::RuntimeError;
use crate::types::TypeKind;
use crate::value::{BuiltinFunc, Instance, NativeFn, PyDict, Value};
use crate::vm::Vm;

// ———————————————————————————————————————————————————————————
// 小工具
// ———————————————————————————————————————————————————————————

fn typo(msg: impl Into<String>) -> RuntimeError {
    RuntimeError::new("TypeError", msg.into())
}

fn arg<'a>(args: &'a [Value], i: usize, en: &str) -> Result<&'a Value, RuntimeError> {
    args.get(i)
        .ok_or_else(|| typo(format!("{}() 缺少第 {} 个参数", en, i + 1)))
}

fn text(s: impl Into<String>) -> Value {
    Value::Str(Rc::from(s.into().as_str()))
}

/// 遍历一个值（供内建函数使用）。
fn each(vm: &mut Vm, v: &Value) -> Result<Vec<Value>, RuntimeError> {
    vm.iterate_to_vec(v)
}

/// 注册一个内建函数（中文名 + 英文名）。
fn reg_func(
    map: &mut HashMap<String, Value>,
    cn: &str,
    en: &str,
    f: NativeFn,
) {
    crate::spec::register_chinese_alias(en, cn);
    let v = Value::Builtin(BuiltinFunc::new(cn, en, f, ""));
    map.entry(cn.to_string()).or_insert(v);
}

/// 注册一个类型对象（中文名 + 英文名）。
fn reg_type(map: &mut HashMap<String, Value>, cn: &str, en: &str, t: &Rc<crate::types::TypeObject>) {
    crate::spec::register_chinese_alias(en, cn);
    let v = Value::Type(t.clone());
    map.entry(cn.to_string()).or_insert(v);
}

// ———————————————————————————————————————————————————————————
// 安装
// ———————————————————————————————————————————————————————————

/// 把内建函数与内建类型装入 `vm.builtins`。
pub fn install(vm: &mut Vm) -> Result<(), RuntimeError> {
    crate::spec::seed_chinese_aliases();
    let bt: Rc<BuiltinTypes> = vm.btypes.clone();
    let mut b: HashMap<String, Value> = HashMap::new();

    // —— 内建函数 ——
    reg_func(&mut b, "打印", "print", bi_print);
    reg_func(&mut b, "长度", "len", bi_len);
    reg_func(&mut b, "范围", "range", bi_range);
    reg_func(&mut b, "输入", "input", bi_input);
    reg_func(&mut b, "列表", "list", bi_list);
    reg_func(&mut b, "元组", "tuple", bi_tuple);
    reg_func(&mut b, "字典", "dict", bi_dict);
    reg_func(&mut b, "集合", "set", bi_set);
    reg_func(&mut b, "是否实例", "isinstance", bi_isinstance);
    reg_func(&mut b, "属性", "property", bi_property);
    reg_func(&mut b, "类方法", "classmethod", bi_classmethod);
    reg_func(&mut b, "静态方法", "staticmethod", bi_staticmethod);
    reg_func(&mut b, "是否子类", "issubclass", bi_issubclass);
    reg_func(&mut b, "绝对值", "abs", bi_abs);
    reg_func(&mut b, "最大", "max", bi_max);
    reg_func(&mut b, "最小", "min", bi_min);
    reg_func(&mut b, "求和", "sum", bi_sum);
    reg_func(&mut b, "排序", "sorted", bi_sorted);
    reg_func(&mut b, "枚举", "enumerate", bi_enumerate);
    reg_func(&mut b, "压缩", "zip", bi_zip);
    reg_func(&mut b, "映射", "map", bi_map);
    reg_func(&mut b, "过滤", "filter", bi_filter);
    reg_func(&mut b, "反转", "reversed", bi_reversed);
    reg_func(&mut b, "全局变量", "globals", bi_globals);
    reg_func(&mut b, "局部变量", "locals", bi_locals);
    reg_func(&mut b, "目录", "dir", bi_dir);
    reg_func(&mut b, "变量", "vars", bi_vars);
    reg_func(&mut b, "商余", "divmod", bi_divmod);
    reg_func(&mut b, "幂", "pow", bi_pow);
    reg_func(&mut b, "格式", "format", bi_format);
    reg_func(&mut b, "切片", "slice", bi_slice);
    reg_func(&mut b, "标识", "id", bi_id);
    reg_func(&mut b, "全部", "all", bi_all);
    reg_func(&mut b, "任意", "any", bi_any);
    reg_func(&mut b, "表示", "repr", bi_repr);
    reg_func(&mut b, "迭代", "iter", bi_iter);
    reg_func(&mut b, "下一个", "next", bi_next);
    reg_func(&mut b, "序号", "ord", bi_ord);
    reg_func(&mut b, "字符", "chr", bi_chr);
    reg_func(&mut b, "舍入", "round", bi_round);
    reg_func(&mut b, "哈希", "hash", bi_hash);
    reg_func(&mut b, "调用", "callable", bi_callable);
    reg_func(&mut b, "获取属性", "getattr", bi_getattr);
    reg_func(&mut b, "设置属性", "setattr", bi_setattr);
    reg_func(&mut b, "有属性", "hasattr", bi_hasattr);
    reg_func(&mut b, "十六进制文本", "hex", bi_hex);
    reg_func(&mut b, "八进制文本", "oct", bi_oct);
    reg_func(&mut b, "二进制文本", "bin", bi_bin);
    reg_func(&mut b, "打开", "open", bi_open);
    reg_func(&mut b, "退出", "exit", bi_exit);
    reg_func(&mut b, "垃圾回收", "collect", bi_collect);
    // —— 事件循环 ——
    reg_func(&mut b, "睡眠", "sleep", bi_sleep);
    reg_func(&mut b, "运行", "run", bi_run);
    reg_func(&mut b, "创建任务", "create_task", bi_create_task);
    reg_func(&mut b, "新建未来", "new_future", bi_new_future);
    reg_func(&mut b, "完成", "complete", bi_complete);

    // —— 内建类型（中文名 + 英文名）——
    // 注意：`整数`/`文本` 这些名字**只**绑类型对象，调用时由 `Vm::instantiate`
    // 负责转换。注册用的是 `or_insert`（先到先得），所以这里不能再有同名的
    // `reg_func`，否则类型名会被转换函数占住，`是否实例(x, 整数)` 就会报错。
    reg_type(&mut b, "对象", "object", &bt.object_type);
    reg_type(&mut b, "整数", "int", &bt.int_type);
    reg_type(&mut b, "浮点数", "float", &bt.float_type);
    reg_type(&mut b, "复数", "complex", &bt.complex_type);
    reg_type(&mut b, "分数", "fractions", &bt.fraction_type);
    reg_type(&mut b, "十进制", "decimal", &bt.decimal_type);
    reg_type(&mut b, "内存视图", "memoryview", &bt.memoryview_type);
    reg_type(&mut b, "布尔值", "bool", &bt.bool_type);
    reg_type(&mut b, "文本", "str", &bt.str_type);
    reg_type(&mut b, "字节串", "bytes", &bt.bytes_type);
    reg_type(&mut b, "字节数组", "bytearray", &bt.bytearray_type);
    reg_type(&mut b, "列表", "list", &bt.list_type);
    reg_type(&mut b, "元组", "tuple", &bt.tuple_type);
    reg_type(&mut b, "字典", "dict", &bt.dict_type);
    reg_type(&mut b, "集合", "set", &bt.set_type);
    reg_type(&mut b, "冻结集合", "frozenset", &bt.frozen_set_type);
    reg_type(&mut b, "类型", "type", &bt.type_type);
    reg_type(&mut b, "函数", "function", &bt.function_type);
    reg_type(&mut b, "模块", "module", &bt.module_type);

    // —— 建类与建实例的默认实现 ——
    // `类型.__新建__` 既处理 `类型(x)`，也处理 `类 名(...)` 的类创建；
    // `对象.__新建__` 是所有普通类的默认实例构造。
    let type_t = bt.type_type.clone();
    {
        let mut d = type_t.dict.borrow_mut();
        let new = bf("__新建__", "__new__", bi_type_new);
        d.insert("__新建__".to_string(), new.clone());
        let init = bf("__初始化__", "__init__", bi_type_init);
        d.insert("__初始化__".to_string(), init.clone());
    }
    type_t.slots.borrow_mut().fill(&type_t);
    let object_t = bt.object_type.clone();
    {
        let mut d = object_t.dict.borrow_mut();
        let new = bf("__新建__", "__new__", bi_object_new);
        d.insert("__新建__".to_string(), new.clone());
        let hook = bf("__初始化子类__", "__init_subclass__", bi_object_init_subclass);
        d.insert("__初始化子类__".to_string(), hook.clone());
    }
    object_t.slots.borrow_mut().fill(&object_t);

    // —— 常量 ——
    b.insert("真".to_string(), Value::Bool(true));
    b.insert("假".to_string(), Value::Bool(false));
    b.insert("空".to_string(), Value::None);
    b.insert("未实现".to_string(), Value::NotImplemented);

    // —— 异常类型（中文名与英文名指向同一类型对象）——
    for en in vm.exceptions.names() {
        if let Some(t) = vm.exceptions.get(&en) {
            let cn = crate::spec::exception_chinese(&en)
                .map(|s| s.to_string())
                .unwrap_or_else(|| en.clone());
            b.entry(cn).or_insert_with(|| Value::Type(t.clone()));
        }
    }

    // —— 模块自身的元信息 ——
    b.insert("__名称__".to_string(), text("内建"));

    // —— 描述符与 super ——
    let obj_type = bt.object_type.clone();
    let mut 属性字典: HashMap<String, Value> = HashMap::new();
    for (cn, en, f) in [
        ("__获取描述器__", "__get__", prop_get as crate::value::NativeFn),
        ("__设置描述器__", "__set__", prop_set as crate::value::NativeFn),
        ("__删除描述器__", "__delete__", prop_del as crate::value::NativeFn),
        ("获取器", "getter", prop_getter as crate::value::NativeFn),
        ("设置器", "setter", prop_setter as crate::value::NativeFn),
        ("删除器", "deleter", prop_deleter as crate::value::NativeFn),
    ] {
        属性字典.insert(cn.to_string(), bf(cn, en, f));
    }
    let 属性类型 = crate::types::type_new(
        "属性",
        std::slice::from_ref(&obj_type),
        属性字典,
        crate::types::TypeKind::Object,
        false,
    )?;
    reg_type(&mut b, "属性", "property", &属性类型);

    let mut 类方法字典: HashMap<String, Value> = HashMap::new();
    for (cn, en, f) in [
        ("__获取描述器__", "__get__", cm_get as crate::value::NativeFn),
    ] {
        类方法字典.insert(cn.to_string(), bf(cn, en, f));
    }
    let 类方法类型 = crate::types::type_new(
        "类方法",
        std::slice::from_ref(&obj_type),
        类方法字典,
        crate::types::TypeKind::Object,
        false,
    )?;
    reg_type(&mut b, "类方法", "classmethod", &类方法类型);

    let mut 静态方法字典: HashMap<String, Value> = HashMap::new();
    for (cn, en, f) in [
        ("__获取描述器__", "__get__", sm_get as crate::value::NativeFn),
    ] {
        静态方法字典.insert(cn.to_string(), bf(cn, en, f));
    }
    let 静态方法类型 = crate::types::type_new(
        "静态方法",
        std::slice::from_ref(&obj_type),
        静态方法字典,
        crate::types::TypeKind::Object,
        false,
    )?;
    reg_type(&mut b, "静态方法", "staticmethod", &静态方法类型);

    let 超级类型 = crate::types::type_new(
        "超级",
        std::slice::from_ref(&obj_type),
        HashMap::new(),
        crate::types::TypeKind::Object,
        false,
    )?;
    // 注意：`超级` 这个名字绑给**函数**而不是类型 —— 类型注册在先会把它占住，
    // 于是 `超级()` 变成 `instantiate`，拿不到当前帧的定义类。
    // 用一个内部名字记下类型对象，`bi_super` 要用它当实例的类。
    b.insert("__超级类型__".to_string(), Value::Type(超级类型.clone()));
    reg_func(&mut b, "超级", "super", bi_super);

    *vm.builtins.borrow_mut() = b;
    // 用源语言写的内建模块：启动时执行一遍，登记成模块对象。
    vm.install_source_module("异常组", include_str!("异常组.y"))?;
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
fn bi_sleep(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let secs = match args.first() {
        Some(v) => match v.as_number() {
            Some(n) => n.as_f64(),
            None => {
                return Err(vm.runtime_error(
                    "TypeError",
                    format!("睡眠 需要数字，得到 {}", v.type_name()),
                ))
            }
        },
        None => 0.0,
    };
    if secs.is_nan() || secs < 0.0 {
        return Err(vm.runtime_error("ValueError", "睡眠 的秒数不能是负数或 NaN"));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(secs);
    let f = crate::eventloop::Future::pending(crate::eventloop::PendingOp::Sleep(deadline));
    // 任务运行期间 `vm.evloop` 正被借出去跑，先暂存，循环下一步会收走。
    vm.pending_timers.push((deadline, f.clone()));
    Ok(Value::Future(f))
}

/// `运行(协程)` —— 提交一个任务，跑到底，返回它的返回值。
fn bi_run(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let coro = match args.first() {
        Some(Value::Generator(g)) if g.borrow().is_coroutine => g.clone(),
        Some(other) => {
            return Err(vm.runtime_error(
                "TypeError",
                format!("运行 需要一个协程（异步定义的函数），得到 {}", other.type_name()),
            ))
        }
        None => return Err(vm.runtime_error("TypeError", "运行 需要一个协程")),
    };
    let handle = vm.evloop.submit(&coro)?;
    // 循环需要 `&mut Vm`，而它自己也是 `Vm` 的字段 —— 先搬出来再还给回去。
    let mut lp = std::mem::take(&mut vm.evloop);
    let r = lp.run(vm);
    vm.evloop = lp;
    r?;
    let out = handle.borrow().result();
    Ok(out.unwrap_or(Value::None))
}

/// `创建任务(协程)` —— 提交一个任务但**不**等它，返回一个代表它的未来。
fn bi_create_task(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let coro = match args.first() {
        Some(Value::Generator(g)) if g.borrow().is_coroutine => g.clone(),
        Some(other) => {
            return Err(vm.runtime_error(
                "TypeError",
                format!("创建任务 需要一个协程，得到 {}", other.type_name()),
            ))
        }
        None => return Err(vm.runtime_error("TypeError", "创建任务 需要一个协程")),
    };
    let handle = crate::eventloop::Future::pending(crate::eventloop::PendingOp::Manual);
    vm.pending_submits.push((coro, handle.clone()));
    Ok(Value::Future(handle))
}

/// `新建未来()` —— 一个手工完成的未来（配合 `完成()` 用）。
fn bi_new_future(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    Ok(Value::Future(crate::eventloop::Future::pending(
        crate::eventloop::PendingOp::Manual,
    )))
}

/// `完成(未来, 值)` —— 把未来置成就绪，并唤醒等它的任务。
fn bi_complete(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = match args.first() {
        Some(Value::Future(f)) => f.clone(),
        Some(other) => {
            return Err(vm.runtime_error(
                "TypeError",
                format!("完成 需要未来对象，得到 {}", other.type_name()),
            ))
        }
        None => return Err(vm.runtime_error("TypeError", "完成 需要一个未来对象")),
    };
    let v = args.get(1).cloned().unwrap_or(Value::None);
    let waiters = f.borrow_mut().complete(v);
    vm.pending_wake.extend(waiters);
    Ok(Value::None)
}

fn bi_collect(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if let Some(Value::Int(t)) = args.first() {
        let t = *t;
        crate::gc::configure(t > 0, if t > 0 { t as usize } else { 0 });
    }
    let n = vm.collect_garbage();
    Ok(Value::Int(n as i64))
}

fn bi_print(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let sep = " ".to_string();
    let end = "\n".to_string();
    let mut parts: Vec<String> = Vec::with_capacity(args.len());
    for a in &args {
        parts.push(vm.to_str(a)?);
    }
    print!("{}{}", parts.join(&sep), end);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Ok(Value::None)
}

fn bi_input(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let prompt = if let Some(p) = args.first() {
        vm.to_str(p)?
    } else {
        String::new()
    };
    print!("{}", prompt);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) => Err(RuntimeError::new("EOFError", "输入：读到文件末尾")),
        Ok(_) => {
            while line.ends_with('\n') || line.ends_with('\r') {
                line.pop();
            }
            Ok(text(line))
        }
        Err(e) => Err(RuntimeError::new("OSError", format!("输入失败：{}", e))),
    }
}

// ———————————————————————————————————————————————————————————
// 长度 / 范围 / 转换
// ———————————————————————————————————————————————————————————

fn bi_len(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = arg(&args, 0, "len")?;
    let r = match v {
        // 惰性范围的长度用算术算出来，不materialize。
        Value::Iterator(it) => {
            let borrowed = it.borrow();
            match borrowed.source {
                crate::value::IteratorSource::Range { current, end, step } => {
                    range_len(current, end, step)
                }
                _ => return Err(typo("长度()：迭代器没有长度")),
            }
        }
        Value::Str(s) => s.chars().count() as i64,
        Value::Bytes(b) => b.len() as i64,
        Value::ByteArray(b) => b.borrow().len() as i64,
        Value::MemoryView(m) => m.len() as i64,
        Value::List(l) => l.borrow().len() as i64,
        Value::Tuple(t) => t.len() as i64,
        Value::Dict(d) => d.borrow().len() as i64,
        Value::DictView(d, _) => d.borrow().len() as i64,
        Value::Set(s) => s.borrow().len() as i64,
        Value::FrozenSet(s) => s.len() as i64,
        Value::Instance(i) => {
            let t = i.borrow().class.clone();
            match t.lookup_special("__长度__", "__len__") {
                Some(f) => {
                    let r = vm.call_value(&f, vec![v.clone()], vec![])?;
                    match r {
                        Value::Int(n) => n,
                        _ => return Err(typo("长度：__长度__ 应当返回整数")),
                    }
                }
                None => return Err(typo("长度：对象不支持长度")),
            }
        }
        other => return Err(typo(format!("长度：不支持「{}」", other.type_name()))),
    };
    Ok(Value::Int(r))
}

/// 惰性范围的元素个数（不materialize）。
fn range_len(start: i64, stop: i64, step: i64) -> i64 {
    if step > 0 {
        if stop <= start { 0 } else { (stop - start + step - 1) / step }
    } else {
        if stop >= start { 0 } else { (start - stop + (-step) - 1) / (-step) }
    }
}

fn bi_range(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let n = args.len();
    if n == 0 {
        return Err(typo("范围() 至少需要一个参数"));
    }
    let get = |i: usize| -> i64 {
        match &args[i] {
            Value::Int(x) => *x,
            Value::Bool(x) => *x as i64,
            Value::Float(f) => *f as i64,
            _ => 0,
        }
    };
    let (start, stop, step) = match n {
        1 => (0, get(0), 1),
        2 => (get(0), get(1), 1),
        _ => (get(0), get(1), get(2)),
    };
    if step == 0 {
        return Err(RuntimeError::new("ValueError", "范围：步长不能为零"));
    }
    // 惰性：只记下边界，不预先造出元素。
    // `范围(10 ** 9)` 因此是常数级内存，和 CPython 的 `range` 一致。
    Ok(Value::Iterator(Rc::new(RefCell::new(crate::value::PyIterator {
        source: crate::value::IteratorSource::Range {
            current: start,
            end: stop,
            step,
        },
    }))))
}

fn bi_list(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = match args.first() {
        None => Vec::new(),
        Some(v) => each(vm, v)?,
    };
    Ok(Value::new_list(items))
}

fn bi_tuple(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = match args.first() {
        None => Vec::new(),
        Some(v) => each(vm, v)?,
    };
    Ok(Value::Tuple(Rc::new(items)))
}

fn bi_dict(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = PyDict::new();
    if let Some(v) = args.first() {
        match v {
            Value::Dict(other) => {
                for (k, v) in other.borrow().items() {
                    d.insert(k, v);
                }
            }
            _ => {
                let items = each(vm, v)?;
                for it in items {
                    let pair = each(vm, &it)?;
                    if pair.len() != 2 {
                        return Err(RuntimeError::new("ValueError", "字典()：元素不是键值对"));
                    }
                    d.insert(pair[0].clone(), pair[1].clone());
                }
            }
        }
    }
    Ok(Value::new_dict(d))
}

fn bi_set(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut out: Vec<Value> = Vec::new();
    if let Some(v) = args.first() {
        for it in each(vm, v)? {
            if !out.contains(&it) {
                out.push(it);
            }
        }
    }
    Ok(Value::new_set(out))
}

// ———————————————————————————————————————————————————————————
// 类型
// ———————————————————————————————————————————————————————————

/// `类型.__新建__`：单参数时返回类型；三个参数时创建类。
///
/// 兼容两种写法：`超级().__新建__(名, 基, 命名空间)`（方法式，3 个实参），
/// 以及 CPython 惯例 `超级().__新建__(本元类, 名, 基, 命名空间)`（4 个实参）。
pub(crate) fn bi_type_new(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if args.len() == 2 {
        return Ok(Value::Type(vm.type_of(&args[1])));
    }
    let (cls, rest) = match args.len() {
        4 => (args[0].clone(), &args[1..]),
        5 => (args[1].clone(), &args[2..]),
        _ => {
            return Err(typo(
                "类型.__新建__() 需要 3 个参数：名字、基类元组、命名空间",
            ))
        }
    };
    let cls = match cls {
        Value::Type(t) => t,
        _ => return Err(typo("类型.__新建__() 的第一个参数必须是类型")),
    };
    let kwargs = std::mem::take(&mut vm.pending_kwargs);
    vm.create_class_value(&cls, rest, &kwargs)
}

/// `类型.__初始化__`：类创建完成后什么也不做（占位，供元类 `超级()` 链使用）。
fn bi_type_init(_vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::None)
}

/// `对象.__初始化子类__`：默认实现不接受任何类关键字，与 CPython 一致。
fn bi_object_init_subclass(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let kw = std::mem::take(&mut vm.pending_kwargs);
    if !kw.is_empty() {
        return Err(typo("对象.__初始化子类__() 不接受关键字参数"));
    }
    let _ = args;
    Ok(Value::None)
}

/// `对象.__新建__`：造一个空实例。
fn bi_object_new(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cls = match args.first() {
        Some(Value::Type(t)) => t.clone(),
        _ => return Err(typo("对象.__新建__() 的第一个参数必须是类型")),
    };
    Ok(Value::new_instance(crate::value::Instance {
        class: cls,
        dict: RefCell::new(HashMap::new()),
        payload: RefCell::new(None),
    }))
}

fn as_type(v: &Value) -> Option<Rc<crate::types::TypeObject>> {
    match v {
        Value::Type(t) => Some(t.clone()),
        _ => None,
    }
}

fn bi_isinstance(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = arg(&args, 0, "isinstance")?;
    let cls = arg(&args, 1, "isinstance")?;
    let targets: Vec<Rc<crate::types::TypeObject>> = match cls {
        Value::Tuple(t) => t.iter().filter_map(as_type).collect(),
        other => match as_type(other) {
            Some(t) => vec![t],
            None => return Err(typo("isinstance()：第二个参数必须是类型或类型元组")),
        },
    };
    let actual = vm.type_of(obj);
    for t in &targets {
        if Rc::ptr_eq(&actual, t)
            || actual
                .mro
                .borrow()
                .iter()
                .any(|x| Rc::ptr_eq(x, t))
        {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

fn bi_issubclass(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = arg(&args, 0, "issubclass")?;
    let b = arg(&args, 1, "issubclass")?;
    let (ta, tb) = match (as_type(a), as_type(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(typo("issubclass()：参数必须是类型")),
    };
    let _ = vm;
    Ok(Value::Bool(
        Rc::ptr_eq(&ta, &tb) || ta.mro.borrow().iter().any(|x| Rc::ptr_eq(x, &tb)),
    ))
}

fn bi_callable(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let v = arg(&args, 0, "callable")?;
    let ok = matches!(
        v,
        Value::Function(_) | Value::Builtin(_) | Value::BoundMethod(_) | Value::Type(_)
    ) || matches!(v, Value::Instance(i) if i.borrow().class.lookup_special("__调用__", "__call__").is_some());
    Ok(Value::Bool(ok))
}

// ———————————————————————————————————————————————————————————
// 数值
// ———————————————————————————————————————————————————————————

fn bi_abs(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = arg(&args, 0, "abs")?;
    match v {
        Value::Int(n) => Ok(Value::Int(n.abs())),
        Value::Float(f) => Ok(Value::Float(f.abs())),
        Value::Complex(re, im) => Ok(Value::Float(re.hypot(*im))),
        Value::Big(b) => Ok(if b.负 { Value::整数(b.取负()) } else { Value::Big(b.clone()) }),
        Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
        Value::Instance(_) => {
            let t = vm.type_of(v);
            match t.lookup_special("__绝对值__", "__abs__") {
                Some(f) => vm.call_value(&f, vec![v.clone()], vec![]),
                None => Err(typo("绝对值()：对象不支持")),
            }
        }
        other => Err(typo(format!("绝对值()：不支持「{}」", other.type_name()))),
    }
}

/// 收集 `最大`/`最小` 的比较对象。
fn collect_candidates(vm: &mut Vm, args: &[Value]) -> Result<Vec<Value>, RuntimeError> {
    if args.len() == 1 {
        each(vm, &args[0])
    } else {
        Ok(args.to_vec())
    }
}

fn extremum(vm: &mut Vm, args: Vec<Value>, want_max: bool, en: &str) -> Result<Value, RuntimeError> {
    let cands = collect_candidates(vm, &args)?;
    if cands.is_empty() {
        return Err(RuntimeError::new(
            "ValueError",
            format!("{}()：参数为空", en),
        ));
    }
    // 关键字 `键=`/`key=`：先映射再比较（与 CPython 的 key= 一致）。
    let kw = std::mem::take(&mut vm.pending_kwargs);
    let mut key: Option<Value> = None;
    for (k, v) in kw {
        match k.as_str() {
            "键" | "key" => key = Some(v),
            _ => return Err(typo(format!("{}() 不支持关键字参数 “{}”", en, k))),
        }
    }
    let keyof = |vm: &mut Vm, v: &Value| -> Result<Value, RuntimeError> {
        match &key {
            Some(f) => vm.call_value(f, vec![v.clone()], vec![]),
            None => Ok(v.clone()),
        }
    };
    let mut best = cands[0].clone();
    let mut best_key = keyof(vm, &best)?;
    for c in cands.iter().skip(1) {
        let ck = keyof(vm, c)?;
        let op = if want_max { CmpOp::Gt } else { CmpOp::Lt };
        if vm.compare(op, &ck, &best_key)?.is_truthy() {
            best = c.clone();
            best_key = ck;
        }
    }
    Ok(best)
}

fn bi_max(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    extremum(vm, args, true, "max")
}
fn bi_min(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    extremum(vm, args, false, "min")
}

fn bi_sum(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = each(vm, arg(&args, 0, "sum")?)?;
    let start = args.get(1).cloned().unwrap_or(Value::Int(0));
    // 整数相加保持精确整数（CPython 3.12+ 对整数仍是精确累加）。
    let all_int = matches!(start, Value::Int(_)) && items.iter().all(|v| matches!(v, Value::Int(_)));
    if all_int {
        let mut acc: i128 = match start {
            Value::Int(n) => n as i128,
            _ => 0,
        };
        for it in &items {
            if let Value::Int(n) = it {
                acc += *n as i128;
            }
        }
        if let Ok(v) = i64::try_from(acc) {
            return Ok(Value::Int(v));
        }
    }
    // 浮点情形用 Neumaier 补偿求和，匹配 CPython 3.12+ 的 `sum([0.1, 0.2, 0.3]) == 0.6`。
    let all_num = matches!(start, Value::Int(_) | Value::Float(_))
        && items.iter().all(|v| matches!(v, Value::Int(_) | Value::Float(_)));
    if all_num {
        let any_float = matches!(start, Value::Float(_)) || items.iter().any(|v| matches!(v, Value::Float(_)));
        let mut s = match start {
            Value::Int(n) => n as f64,
            Value::Float(f) => f,
            _ => 0.0,
        };
        let mut c = 0.0f64;
        for it in &items {
            let x = match it.as_number() {
                Some(n) => n.as_f64(),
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
        let total = s + c;
        if !any_float {
            let r = total.round();
            if (total - r).abs() <= 1e-9 * total.abs().max(1.0) {
                return Ok(Value::Float(r));
            }
        }
        return Ok(Value::Float(total));
    }
    let mut acc = start;
    for it in &items {
        acc = vm.binary_op(crate::ast::BinOp::Add, &acc, it)?;
    }
    Ok(acc)
}

fn bi_sorted(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut items = each(vm, arg(&args, 0, "sorted")?)?;
    let mut reverse = if args.len() > 2 {
        vm.is_truthy(&args[2])?
    } else {
        false
    };
    // 第二参数是「键函数」，第三参数是「是否倒序」；也接受关键字 `键=`/`key=`、`逆序=`/`reverse=`。
    let mut key = args.get(1).cloned().filter(|v| !matches!(v, Value::None));
    let kw = std::mem::take(&mut vm.pending_kwargs);
    for (k, v) in kw {
        match k.as_str() {
            "键" | "key" => key = Some(v),
            "逆序" | "reverse" => reverse = vm.is_truthy(&v)?,
            _ => return Err(typo(format!("排序() 不支持关键字参数 “{}”", k))),
        }
    }
    let mut keyed: Vec<(Value, Value)> = Vec::with_capacity(items.len());
    for it in items {
        let k = match &key {
            Some(f) => vm.call_value(f, vec![it.clone()], vec![])?,
            None => it.clone(),
        };
        keyed.push((k, it));
    }
    let n = keyed.len();
    for i in 1..n {
        let mut j = i;
        while j > 0 {
            let lt = vm.compare(CmpOp::Lt, &keyed[j].0, &keyed[j - 1].0)?.is_truthy();
            let swap = if reverse { !lt } else { lt };
            if swap {
                keyed.swap(j, j - 1);
                j -= 1;
            } else {
                break;
            }
        }
    }
    Ok(Value::new_list(keyed.into_iter().map(|(_, v)| v).collect()))
}

fn bi_all(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    for it in each(vm, arg(&args, 0, "all")?)? {
        if !vm.is_truthy(&it)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

fn bi_any(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    for it in each(vm, arg(&args, 0, "any")?)? {
        if vm.is_truthy(&it)? {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}

fn bi_round(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = arg(&args, 0, "round")?;
    let nd = match args.get(1) {
        None | Some(Value::None) => None,
        Some(Value::Int(n)) => Some(*n),
        Some(other) => {
            return Err(typo(format!(
                "舍入() 的位数必须是整数，收到「{}」",
                other.type_name()
            )))
        }
    };
    let _ = vm;
    match v {
        Value::Int(n) => match nd {
            None => Ok(Value::Int(*n)),
            Some(d) if d >= 0 => Ok(Value::Int(*n)),
            Some(d) => {
                let m = 10i64.checked_pow((-d).min(18) as u32);
                match m {
                    Some(m) => {
                        let q = (*n as f64) / (m as f64);
                        Ok(Value::Int(q.round_ties_even() as i64 * m))
                    }
                    None => Ok(Value::Int(0)),
                }
            }
        },
        Value::Float(f) => Ok(match nd {
            None => Value::Int(f.round_ties_even() as i64),
            Some(d) if d >= 0 => {
                let p = d.min(17) as usize;
                let s = format!("{:.*}", p, f);
                match s.parse::<f64>() {
                    Ok(x) => Value::Float(x),
                    Err(_) => Value::Float(*f),
                }
            }
            Some(d) => {
                let m = 10f64.powi((-d).min(308) as i32);
                Value::Int((f / m).round_ties_even() as i64 * m as i64)
            }
        }),
        other => Err(typo(format!("舍入()：不支持「{}」", other.type_name()))),
    }
}

fn bi_hash(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    use std::hash::{Hash, Hasher};
    let v = arg(&args, 0, "hash")?;
    // 自定义对象的哈希走 `__哈希__` 槽；其余按值本身。
    if let Value::Instance(i) = v {
        let t = i.borrow().class.clone();
        if let Some(f) = t.lookup_special("__哈希__", "__hash__") {
            let r = vm.call_value(&f, vec![v.clone()], vec![])?;
            return match r {
                Value::Int(n) => Ok(Value::Int(n)),
                Value::Bool(b) => Ok(Value::Int(b as i64)),
                Value::Float(x) => Ok(Value::Int(x as i64)),
                other => Err(RuntimeError::new(
                    "TypeError",
                    format!(
                        "__哈希__ 必须返回整数，却返回了 {}",
                        other.type_name()
                    ),
                )),
            };
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    Ok(Value::Int(h.finish() as i64))
}

// ———————————————————————————————————————————————————————————
// 序列 / 迭代
// ———————————————————————————————————————————————————————————

fn bi_enumerate(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let items = each(vm, arg(&args, 0, "enumerate")?)?;
    let start = if args.len() > 1 {
        match &args[1] {
            Value::Int(n) => *n,
            _ => 0,
        }
    } else {
        0
    };
    let mut out: Vec<Value> = Vec::with_capacity(items.len());
    for (i, it) in items.into_iter().enumerate() {
        out.push(Value::Tuple(Rc::new(vec![Value::Int(start + i as i64), it])));
    }
    Ok(Value::new_list(out))
}

fn bi_zip(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut seqs: Vec<Vec<Value>> = Vec::with_capacity(args.len());
    for a in &args {
        seqs.push(each(vm, a)?);
    }
    let n = seqs.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut out: Vec<Value> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row: Vec<Value> = Vec::with_capacity(seqs.len());
        for s in &seqs {
            row.push(s[i].clone());
        }
        out.push(Value::Tuple(Rc::new(row)));
    }
    Ok(Value::new_list(out))
}

fn bi_map(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = arg(&args, 0, "map")?.clone();
    let mut seqs: Vec<Vec<Value>> = Vec::with_capacity(args.len() - 1);
    for a in &args[1..] {
        seqs.push(each(vm, a)?);
    }
    let n = seqs.iter().map(|s| s.len()).min().unwrap_or(0);
    let mut out: Vec<Value> = Vec::with_capacity(n);
    for i in 0..n {
        let row: Vec<Value> = seqs.iter().map(|s| s[i].clone()).collect();
        out.push(vm.call_value(&f, row, vec![])?);
    }
    Ok(Value::new_list(out))
}

fn bi_filter(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = arg(&args, 0, "filter")?.clone();
    let items = each(vm, arg(&args, 1, "filter")?)?;
    let mut out: Vec<Value> = Vec::new();
    for it in items {
        let keep = match f {
            Value::None => vm.is_truthy(&it)?,
            _ => {
                let r = vm.call_value(&f, vec![it.clone()], vec![])?;
                vm.is_truthy(&r)?
            }
        };
        if keep {
            out.push(it);
        }
    }
    Ok(Value::new_list(out))
}

fn bi_format(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = args
        .first()
        .cloned()
        .ok_or_else(|| typo("格式() 需要至少一个参数"))?;
    let spec = match args.get(1) {
        Some(Value::Str(s)) => s.to_string(),
        None => String::new(),
        Some(other) => {
            return Err(typo(format!(
                "格式() 的格式说明符必须是文本，得到「{}」",
                other.type_name()
            )))
        }
    };
    let out = crate::builtin_types::apply_format_spec(vm, &v, &spec)?;
    Ok(Value::Str(Rc::from(out)))
}

fn bi_divmod(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(typo("商余() 需要两个参数"));
    }
    let a = vm.binary_op(crate::ast::BinOp::FloorDiv, &args[0], &args[1])?;
    let b = vm.binary_op(crate::ast::BinOp::Mod, &args[0], &args[1])?;
    Ok(Value::Tuple(Rc::new(vec![a, b])))
}

fn pow_mod(mut base: i128, mut exp: i128, m: i128) -> i128 {
    let mut result: i128 = 1 % m;
    base %= m;
    while exp > 0 {
        if exp & 1 == 1 {
            result = (result * base) % m;
        }
        base = (base * base) % m;
        exp >>= 1;
    }
    result
}

fn bi_pow(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(typo("幂() 需要 2 或 3 个参数"));
    }
    if args.len() == 2 {
        return vm.binary_op(crate::ast::BinOp::Pow, &args[0], &args[1]);
    }
    let to_i = |v: &Value| -> Result<i128, RuntimeError> {
        match v {
            Value::Int(i) => Ok(*i as i128),
            _ => Err(typo("幂() 的三参数形式只支持整数")),
        }
    };
    let base = to_i(&args[0])?;
    let exp = to_i(&args[1])?;
    let m = to_i(&args[2])?;
    if m == 0 {
        return Err(RuntimeError::new("ValueError", "幂() 的模不能为零".to_string()));
    }
    let r = pow_mod(base, exp, m);
    Ok(Value::Int(r as i64))
}

fn bi_vars(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match args.first() {
        None => bi_locals(vm, args),
        Some(Value::Dict(d)) => Ok(Value::Dict(d.clone())),
        Some(Value::Instance(inst)) => {
            let mut out = PyDict::new();
            let pairs: Vec<(String, Value)> = inst
                .borrow()
                .dict
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in pairs {
                out.insert(Value::Str(Rc::from(k)), v);
            }
            Ok(Value::Dict(Rc::new(RefCell::new(out))))
        }
        Some(Value::Type(t)) => {
            let mut out = PyDict::new();
            let pairs: Vec<(String, Value)> = t
                .dict
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (k, v) in pairs {
                out.insert(Value::Str(Rc::from(k)), v);
            }
            Ok(Value::Dict(Rc::new(RefCell::new(out))))
        }
        Some(other) => Err(typo(format!(
            "变量() 不支持「{}」",
            other.type_name()
        ))),
    }
}

/// 对象的标识：能拿到 `Rc` 指针的就用指针地址，其余用内容哈希。
fn 标识值(v: &Value) -> i64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let thin = |p: *const u8| p as usize as i64;
    match v {
        Value::Big(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::MemoryView(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Partial(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Str(r) => thin(r.as_ptr()),
        Value::Bytes(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::ByteArray(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::List(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Tuple(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Dict(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::DictView(r, _) => thin(Rc::as_ptr(r) as *const u8),
        Value::Set(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::FrozenSet(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Instance(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Type(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Function(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Builtin(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::BoundMethod(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Module(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Iterator(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Generator(r) => thin(Rc::as_ptr(r) as *const u8),
        Value::Future(r) => thin(Rc::as_ptr(r) as *const u8),
        _ => {
            let mut h = DefaultHasher::new();
            v.hash(&mut h);
            h.finish() as i64
        }
    }
}

fn bi_id(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let v = args
        .first()
        .ok_or_else(|| typo("标识() 需要一个参数"))?;
    Ok(Value::Int(标识值(v)))
}

fn bi_slice(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let opt = |v: Option<&Value>| -> Option<Box<Value>> {
        match v {
            None | Some(Value::None) => None,
            Some(v) => Some(Box::new(v.clone())),
        }
    };
    if args.len() > 3 {
        return Err(typo("切片() 最多三个参数"));
    }
    Ok(Value::Slice {
        lower: opt(args.first()),
        upper: opt(args.get(1)),
        step: opt(args.get(2)),
    })
}

fn bi_globals(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = PyDict::new();
    let pairs: Vec<(String, Value)> = vm
        .globals
        .borrow()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (k, v) in pairs {
        d.insert(Value::Str(Rc::from(k)), v);
    }
    Ok(Value::Dict(Rc::new(RefCell::new(d))))
}

fn bi_locals(vm: &mut Vm, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut d = PyDict::new();
    let pairs: Vec<(String, Value)> = match vm.frames.last() {
        Some(f) => f
            .code
            .varnames
            .iter()
            .cloned()
            .zip(f.locals.iter().cloned())
            .collect(),
        None => Vec::new(),
    };
    for (k, v) in pairs {
        d.insert(Value::Str(Rc::from(k)), v);
    }
    Ok(Value::Dict(Rc::new(RefCell::new(d))))
}

fn 收集类名(cls: &Rc<crate::types::TypeObject>, out: &mut Vec<String>) {
    for t in cls.mro.borrow().iter() {
        out.extend(t.dict.borrow().keys().cloned());
    }
}

fn 目录项(对象: &Value) -> Vec<String> {
    match 对象 {
        Value::Instance(inst) => {
            let (cls, keys) = {
                let i = inst.borrow();
                let keys: Vec<String> = i.dict.borrow().keys().cloned().collect();
                (i.class.clone(), keys)
            };
            let mut out = keys;
            收集类名(&cls, &mut out);
            out
        }
        Value::Type(t) => {
            let mut out = Vec::new();
            收集类名(t, &mut out);
            out
        }
        Value::Dict(d) => d
            .borrow()
            .keys()
            .into_iter()
            .map(|k| match k {
                Value::Str(s) => s.to_string(),
                other => format!("{:?}", other),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn bi_dir(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut names: Vec<String> = match args.first() {
        None => {
            let mut out: Vec<String> = Vec::new();
            if let Some(f) = vm.frames.last() {
                out.extend(f.code.varnames.iter().cloned());
            }
            out.extend(vm.globals.borrow().keys().cloned());
            out
        }
        Some(v) => {
            let mut out = 目录项(v);
            let t = vm.type_of(v);
            收集类名(&t, &mut out);
            out
        }
    };
    names.sort();
    names.dedup();
    let items: Vec<Value> = names.into_iter().map(|n| Value::Str(Rc::from(n))).collect();
    Ok(Value::new_list(items))
}

fn bi_reversed(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut items = each(vm, arg(&args, 0, "reversed")?)?;
    items.reverse();
    Ok(Value::new_list(items))
}

fn bi_iter(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    vm.get_iter(arg(&args, 0, "iter")?)
}

fn bi_next(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let it = arg(&args, 0, "next")?;
    let step = match it {
        Value::Generator(g) => vm.resume_generator(&g.clone())?,
        _ => vm.iter_next(it)?,
    };
    match step {
        Some(v) => Ok(v),
        None => match args.get(1) {
            Some(d) => Ok(d.clone()),
            None => Err(RuntimeError::new("StopIteration", "迭代结束")),
        },
    }
}

fn bi_repr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(text(vm.repr_of(arg(&args, 0, "repr")?)?))
}

fn bi_getattr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = arg(&args, 0, "getattr")?;
    let name = match arg(&args, 1, "getattr")? {
        Value::Str(s) => s.to_string(),
        other => return Err(typo(format!("获取属性()：属性名必须是文本，不是「{}」", other.type_name()))),
    };
    match vm.get_attr(obj, &name) {
        Ok(v) => Ok(v),
        Err(e) => {
            if args.len() >= 3 {
                Ok(args[2].clone())
            } else {
                Err(e)
            }
        }
    }
}

fn bi_setattr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = arg(&args, 0, "setattr")?;
    let name = match arg(&args, 1, "setattr")? {
        Value::Str(s) => s.to_string(),
        other => return Err(typo(format!("设置属性()：属性名必须是文本，不是「{}」", other.type_name()))),
    };
    let value = arg(&args, 2, "setattr")?.clone();
    vm.set_attr(obj, &name, value)?;
    Ok(Value::None)
}

fn bi_hasattr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let obj = arg(&args, 0, "hasattr")?;
    let name = match arg(&args, 1, "hasattr")? {
        Value::Str(s) => s.to_string(),
        other => return Err(typo(format!("有属性()：属性名必须是文本，不是「{}」", other.type_name()))),
    };
    Ok(Value::Bool(vm.get_attr(obj, &name).is_ok()))
}

fn to_radix(mut n: u64, base: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let digits = b"0123456789abcdef";
    let mut buf: Vec<u8> = Vec::new();
    while n > 0 {
        buf.push(digits[(n % base as u64) as usize]);
        n /= base as u64;
    }
    buf.reverse();
    String::from_utf8(buf).unwrap_or_default()
}

fn int_radix_text(vm: &mut Vm, args: Vec<Value>, prefix: &str, radix: u32, radix_base: &str) -> Result<Value, RuntimeError> {
    let _ = vm;
    let n = match arg(&args, 0, radix_base)? {
        Value::Int(n) => *n,
        Value::Bool(b) => *b as i64,
        other => return Err(typo(format!("{}()：不支持「{}」", radix_base, other.type_name()))),
    };
    let negative = n < 0;
    let abs = if negative { (n as i128).unsigned_abs() as u64 } else { n as u64 };
    let text = format!("{}{}{}", if negative { "-" } else { "" }, prefix, to_radix(abs, radix));
    Ok(Value::Str(Rc::from(text)))
}

fn bi_hex(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    int_radix_text(vm, args, "0x", 16, "hex")
}

fn bi_oct(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    int_radix_text(vm, args, "0o", 8, "oct")
}

fn bi_bin(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    int_radix_text(vm, args, "0b", 2, "bin")
}

fn bi_ord(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    match arg(&args, 0, "ord")? {
        Value::Str(s) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Ok(Value::Int(c as i64)),
                _ => Err(typo("序号()：参数必须是单个字符")),
            }
        }
        other => Err(typo(format!("序号()：不支持「{}」", other.type_name()))),
    }
}

fn bi_chr(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let n = match arg(&args, 0, "chr")? {
        Value::Int(n) => *n,
        other => return Err(typo(format!("字符()：不支持「{}」", other.type_name()))),
    };
    match char::from_u32(n as u32) {
        Some(c) => Ok(text(c.to_string())),
        None => Err(RuntimeError::new(
            "ValueError",
            format!("字符()：{} 不是合法的字符编码", n),
        )),
    }
}

// ———————————————————————————————————————————————————————————
// 文件与退出
// ———————————————————————————————————————————————————————————

fn bi_open(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let path = match arg(&args, 0, "open")? {
        Value::Str(s) => s.to_string(),
        other => return Err(typo(format!("打开()：路径应当是文本，而得到「{}」", other.type_name()))),
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => {
            return Err(RuntimeError::new(
                "FileNotFoundError",
                format!("打开()：无法读取「{}」：{}", path, e),
            ))
        }
    };
    Ok(text(content))
}

fn bi_exit(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let _ = vm;
    let code = match args.first() {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    Err(RuntimeError::new(
        "SystemExit",
        format!("程序退出（退出码 {}）", code),
    ))
}

/// 让 `TypeKind` 在本模块被引用（避免未使用导入告警）。
#[allow(dead_code)]
fn _kind_hint(_: TypeKind) {}

// ———————————————————————————————————————————————————————————
// 描述符：属性 / 类方法 / 静态方法 / 超级
// ———————————————————————————————————————————————————————————

/// 造一个内建函数值。
fn bf(cn: &str, en: &str, f: crate::value::NativeFn) -> Value {
    Value::Builtin(crate::value::BuiltinFunc::new(cn, en, f, ""))
}

/// 读描述符实例上的一个字段。
fn prop_field(v: &Value, key: &str) -> Value {
    match v {
        Value::Instance(i) => i
            .borrow()
            .dict
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or(Value::None),
        _ => Value::None,
    }
}

/// 复制描述符实例并替换一个字段（`.设置器(...)` 这种链式用法）。
fn prop_with(v: &Value, key: &str, val: Value) -> Value {
    match v {
        Value::Instance(i) => {
            let class = i.borrow().class.clone();
            let mut d = i.borrow().dict.borrow().clone();
            d.insert(key.to_string(), val);
            Value::new_instance_with(&class, d)
        }
        _ => v.clone(),
    }
}

fn prop_get(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let obj = args.get(1).cloned().unwrap_or(Value::None);
    // 类上访问（`类.属性`）返回属性对象本身，与 Python 一致。
    if matches!(obj, Value::None) {
        return Ok(this);
    }
    let getter = prop_field(&this, "取");
    if matches!(getter, Value::None) {
        return Err(vm.runtime_error("AttributeError", "属性不可读"));
    }
    vm.call_value(&getter, vec![obj], vec![])
}

fn prop_set(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let obj = args.get(1).cloned().unwrap_or(Value::None);
    let val = args.get(2).cloned().unwrap_or(Value::None);
    let setter = prop_field(&this, "设");
    if matches!(setter, Value::None) {
        return Err(vm.runtime_error("AttributeError", "属性没有设置器，不能赋值"));
    }
    vm.call_value(&setter, vec![obj, val], vec![])?;
    Ok(Value::None)
}

fn prop_del(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let obj = args.get(1).cloned().unwrap_or(Value::None);
    let deleter = prop_field(&this, "删");
    if matches!(deleter, Value::None) {
        return Err(vm.runtime_error("AttributeError", "属性没有删除器，不能删除"));
    }
    vm.call_value(&deleter, vec![obj], vec![])?;
    Ok(Value::None)
}

fn prop_getter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let f = args.get(1).cloned().unwrap_or(Value::None);
    Ok(prop_with(&this, "取", f))
}

fn prop_setter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let f = args.get(1).cloned().unwrap_or(Value::None);
    Ok(prop_with(&this, "设", f))
}

fn prop_deleter(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let f = args.get(1).cloned().unwrap_or(Value::None);
    Ok(prop_with(&this, "删", f))
}

fn cm_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    let owner = args.get(2).cloned().unwrap_or(Value::None);
    let f = prop_field(&this, "函数");
    Ok(Value::BoundMethod(Rc::new(crate::value::BoundMethod {
        func: f,
        self_obj: owner,
    })))
}

fn sm_get(_vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let this = args.first().cloned().unwrap_or(Value::None);
    Ok(prop_field(&this, "函数"))
}

/// `超级()`（零参，从当前帧推）与 `超级(类, 对象)`。
fn bi_super(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (cls, obj) = match args.len() {
        0 => {
            let (code, first_name) = {
                let f = match vm.frames.last() {
                    Some(f) => f,
                    None => {
                        return Err(vm.runtime_error("RuntimeError", "超级() 只能在方法里调用"))
                    }
                };
                let first = match f.code.argnames.first() {
                    Some(n) => n.clone(),
                    None => {
                        return Err(vm.runtime_error("RuntimeError", "超级() 只能在方法里调用"))
                    }
                };
                (f.code.clone(), first)
            };
            let t = match code.defining_class.borrow().clone() {
                Some(t) => t,
                None => {
                    return Err(
                        vm.runtime_error("RuntimeError", "超级() 只能用在类体里定义的方法中")
                    )
                }
            };
            let obj = vm.frame_local(&code, &first_name)?;
            (Value::Type(t), obj)
        }
        2 => (args[0].clone(), args[1].clone()),
        _ => {
            return Err(vm.runtime_error(
                "TypeError",
                format!("超级() 接受 0 个或 2 个参数，却给了 {} 个", args.len()),
            ))
        }
    };
    if !matches!(&cls, Value::Type(_)) {
        return Err(vm.runtime_error(
            "TypeError",
            format!("超级 的第一个参数必须是类，得到的是{}", cls.type_name()),
        ));
    }
    // 实例的类是「超级」类型，而不是传进来的那个类（传进来的类只是查找起点）。
    let 超级类型 = match vm.builtins.borrow().get("__超级类型__").cloned() {
        Some(Value::Type(t)) => t,
        _ => return Err(vm.runtime_error("SystemError", "找不到 超级 类型")),
    };
    let mut d = HashMap::new();
    d.insert("类".to_string(), cls);
    d.insert("对象".to_string(), obj);
    Ok(Value::new_instance_with(&超级类型, d))
}

/// `属性(获取器, 设置器?)`：把函数包装成数据描述符（property）。
fn bi_property(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if args.is_empty() {
        return Err(typo("属性() 至少需要一个获取器"));
    }
    let pt = vm.btypes.property_type.clone();
    let mut dict = HashMap::new();
    dict.insert("获取器".to_string(), args[0].clone());
    dict.insert(
        "设置器".to_string(),
        args.get(1).cloned().unwrap_or(Value::None),
    );
    Ok(Value::new_instance(Instance {
        class: pt,
        dict: RefCell::new(dict),
        payload: RefCell::new(None),
    }))
}

/// `类方法(函数)`：把函数包成绑定到类的描述符。
fn bi_classmethod(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = args.first().cloned().ok_or_else(|| typo("类方法() 需要一个函数"))?;
    let t = vm.btypes.classmethod_type.clone();
    let mut dict = HashMap::new();
    dict.insert("函数".to_string(), f);
    Ok(Value::new_instance(Instance {
        class: t,
        dict: RefCell::new(dict),
        payload: RefCell::new(None),
    }))
}

/// `静态方法(函数)`：把函数包成原样返回的描述符。
fn bi_staticmethod(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = args
        .first()
        .cloned()
        .ok_or_else(|| typo("静态方法() 需要一个函数"))?;
    let t = vm.btypes.staticmethod_type.clone();
    let mut dict = HashMap::new();
    dict.insert("函数".to_string(), f);
    Ok(Value::new_instance(Instance {
        class: t,
        dict: RefCell::new(dict),
        payload: RefCell::new(None),
    }))
}
