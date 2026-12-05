//! 类型对象 —— 对应 CPython 的 `Objects/typeobject.c`、`Include/cpython/object.h`。
//!
//! 核心设计（这是整套方案成立的关键）：
//! CPython 的 `__add__` 通过 `slotdefs` 表映射到类型字典里的 `__add__`；
//! 用户改过的 CPython fork 因为只能做字符串替换，只能把中文写进 AST，
//! 于是 `矩形.长度` 会被无条件改写成 `矩形.__len__`（见 fork 的
//! `ast_opt.c:987`），这是属性名冲突的根源。
//!
//! 本实现**不做任何标识符改写**：特殊方法的分派完全依赖「运行时按中文名
//! 在 MRO 中查找槽」。中文名 `__加法__` 只在**槽查找**这一层出现，
//! 永远不会污染用户的属性名空间，因此 `矩形.长度` 与 `矩形.__长度__`
//! 互不干扰。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::RuntimeError;
use crate::value::Value;

/// 类型种类 —— 对应 CPython 的 `PyTypeObject` 中的固定槽位组合。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeKind {
    Object,
    NoneType,
    Bool,
    Int,
    Float,
    Str,
    Bytes,
    List,
    Tuple,
    Dict,
    Set,
    Type,
    Function,
    Builtin,
    Method,
    Module,
    Exception,
}

impl TypeKind {
    /// 该类型对应的内建数据承载方式。
    pub fn payload_kind(self) -> Option<PayloadKind> {
        match self {
            TypeKind::Str => Some(PayloadKind::Str),
            TypeKind::Bytes => Some(PayloadKind::Bytes),
            TypeKind::List => Some(PayloadKind::List),
            TypeKind::Tuple => Some(PayloadKind::Tuple),
            TypeKind::Dict => Some(PayloadKind::Dict),
            TypeKind::Set => Some(PayloadKind::Set),
            _ => None,
        }
    }
}

/// 内建类型的存储种类。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PayloadKind {
    Str,
    Bytes,
    List,
    Tuple,
    Dict,
    Set,
}

macro_rules! define_slots {
    ($($field:ident => ($cn:literal, $en:literal)),* $(,)?) => {
        /// 特殊方法槽表 —— 对应 CPython 的 `slotdefs` + `PyTypeObject` 各槽位。
        ///
        /// 每个槽记录该类型当前生效的特殊方法（Python 层函数或内建原生实现）。
        #[derive(Default, Clone, Debug)]
        pub struct Slots {
            $(pub $field: Option<Value>,)*
        }

        impl Slots {
            /// 依据 MRO 重新计算全部槽。
            ///
            /// 中文名优先于英文名：先在整个 MRO 里找中文名，找不到再找英文名。
            /// 这让 `class 我的列表(列表): def __长度__(self): ...` 之类的
            /// 重写自然生效（子类的字典在 MRO 中排前面）。
            pub fn fill(&mut self, t: &Rc<TypeObject>) {
                $(
                    self.$field = t.lookup_special($cn, $en);
                )*
            }
        }
    };
}

define_slots! {
    // —— 构造与调用 ——
    new           => ("__新建__", "__new__"),
    init          => ("__初始化__", "__init__"),
    call          => ("__调用__", "__call__"),
    // —— 表示 ——
    str           => ("__字符串__", "__str__"),
    repr          => ("__表示__", "__repr__"),
    bytes         => ("__字节串__", "__bytes__"),
    format        => ("__格式化__", "__format__"),
    hash          => ("__哈希__", "__hash__"),
    bool          => ("__布尔__", "__bool__"),
    len           => ("__长度__", "__len__"),
    // —— 容器协议 ——
    getitem       => ("__获取项__", "__getitem__"),
    setitem       => ("__设置项__", "__setitem__"),
    delitem       => ("__删除项__", "__delitem__"),
    contains      => ("__包含__", "__contains__"),
    iter          => ("__迭代器__", "__iter__"),
    next          => ("__下一个__", "__next__"),
    reversed      => ("__反向迭代器__", "__reversed__"),
    missing       => ("__缺失__", "__missing__"),
    // —— 属性与描述符 ——
    getattr       => ("__获取属性__", "__getattr__"),
    getattribute  => ("__获取所有属性__", "__getattribute__"),
    setattr       => ("__设置属性__", "__setattr__"),
    delattr       => ("__删除属性__", "__delattr__"),
    get           => ("__获取描述器__", "__get__"),
    set           => ("__设置描述器__", "__set__"),
    delete         => ("__删除描述器__", "__delete__"),
    // —— 比较 ——
    eq            => ("__等于__", "__eq__"),
    ne            => ("__不等于__", "__ne__"),
    lt            => ("__小于__", "__lt__"),
    le            => ("__小于等于__", "__le__"),
    gt            => ("__大于__", "__gt__"),
    ge            => ("__大于等于__", "__ge__"),
    // —— 二元运算 ——
    add           => ("__加法__", "__add__"),
    sub           => ("__减法__", "__sub__"),
    mul           => ("__乘法__", "__mul__"),
    matmul        => ("__矩阵乘法__", "__matmul__"),
    truediv       => ("__真除法__", "__truediv__"),
    floordiv      => ("__整除__", "__floordiv__"),
    rem           => ("__取模__", "__mod__"),
    pow           => ("__乘方__", "__pow__"),
    lshift        => ("__左移__", "__lshift__"),
    rshift        => ("__右移__", "__rshift__"),
    bitor         => ("__按位或__", "__or__"),
    bitxor        => ("__按位异或__", "__xor__"),
    bitand        => ("__按位与__", "__and__"),
    // —— 反向二元运算 ——
    radd          => ("__反向加法__", "__radd__"),
    rsub          => ("__反向减法__", "__rsub__"),
    rmul          => ("__反向乘法__", "__rmul__"),
    rmatmul       => ("__反向矩阵乘法__", "__rmatmul__"),
    rtruediv      => ("__反向真除法__", "__rtruediv__"),
    rfloordiv     => ("__反向整除__", "__rfloordiv__"),
    rrem          => ("__反向取模__", "__rmod__"),
    rpow          => ("__反向乘方__", "__rpow__"),
    rlshift       => ("__反向左移__", "__rlshift__"),
    rrshift       => ("__反向右移__", "__rrshift__"),
    rbitor        => ("__反向按位或__", "__ror__"),
    rbitxor       => ("__反向按位异或__", "__rxor__"),
    rbitand       => ("__反向按位与__", "__rand__"),
    // —— 原地二元运算 ——
    iadd          => ("__原地加法__", "__iadd__"),
    isub          => ("__原地减法__", "__isub__"),
    imul          => ("__原地乘法__", "__imul__"),
    imatmul       => ("__原地矩阵乘法__", "__imatmul__"),
    itruediv      => ("__原地真除法__", "__itruediv__"),
    ifloordiv     => ("__原地整除__", "__ifloordiv__"),
    irem          => ("__原地取模__", "__imod__"),
    ipow          => ("__原地乘方__", "__ipow__"),
    ilshift       => ("__原地左移__", "__ilshift__"),
    irshift       => ("__原地右移__", "__irshift__"),
    ibitor        => ("__原地按位或__", "__ior__"),
    ibitxor       => ("__原地按位异或__", "__ixor__"),
    ibitand       => ("__原地按位与__", "__iand__"),
    // —— 一元运算 ——
    neg           => ("__负数__", "__neg__"),
    pos           => ("__正数__", "__pos__"),
    abs           => ("__绝对值__", "__abs__"),
    invert        => ("__取反__", "__invert__"),
    // —— 类型转换 ——
    int           => ("__整数__", "__int__"),
    float         => ("__浮点数__", "__float__"),
    complex       => ("__复数__", "__complex__"),
    index         => ("__索引__", "__index__"),
    // —— 上下文管理器 ——
    enter         => ("__进入__", "__enter__"),
    exit          => ("__退出__", "__exit__"),
    // —— 元类与模块属性 ——
    name          => ("__名称__", "__name__"),
    qualname      => ("__限定名__", "__qualname__"),
    doc           => ("__文档__", "__doc__"),
    dict          => ("__字典__", "__dict__"),
    module        => ("__模块__", "__module__"),
    // —— 异步协议 ——
    await_        => ("__等待__", "__await__"),
    aiter         => ("__异步迭代__", "__aiter__"),
    anext         => ("__异步下一个__", "__anext__"),
    aenter        => ("__异步进入__", "__aenter__"),
    aexit         => ("__异步退出__", "__aexit__"),
}

/// 类型对象 —— 对应 CPython 的 `PyTypeObject`。
pub struct TypeObject {
    /// 类型名（中文）。
    pub name: RefCell<String>,
    /// 直接基类。
    pub bases: RefCell<Vec<Rc<TypeObject>>>,
    /// 方法解析顺序（C3 线性化），第一个是自身。
    pub mro: RefCell<Vec<Rc<TypeObject>>>,
    /// 类型自己的命名空间。
    pub dict: RefCell<HashMap<String, Value>>,
    /// 特殊方法槽表。
    pub slots: RefCell<Slots>,
    /// 类型种类。
    pub kind: TypeKind,
    /// 元类：创建本类型的那个类。`空` 表示内建 `类型`。
    pub metaclass: RefCell<Option<Rc<TypeObject>>>,
    /// 是否为用户用 `类` 语句定义的类。
    pub is_user_defined: bool,
    /// 是否为异常类。
    pub is_exception: bool,
}

impl TypeObject {
    /// 在 MRO 中按名字查找（对应 `_PyType_Lookup`）。
    pub fn lookup_in_mro(&self, name: &str) -> Option<Value> {
        for t in self.mro.borrow().iter() {
            if let Some(v) = t.dict.borrow().get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    /// 查找特殊方法：只认中文名（运行时 API 只保留中文）。
    ///
    /// 这是全语言唯一把中文放进「名字查找」的地方，因此不会与
    /// 用户自定义的属性名冲突。
    pub fn lookup_special(&self, cn: &str, _en: &str) -> Option<Value> {
        self.lookup_in_mro(cn)
    }

    /// 自身在 MRO 中的位置（0 表示自身）。
    pub fn mro_index(&self) -> Option<usize> {
        let me = self as *const TypeObject;
        self.mro
            .borrow()
            .iter()
            .position(|t| std::ptr::eq(Rc::as_ptr(t), me))
    }
}

/// 计算 C3 线性化 —— 对应 CPython 的 `type_new` 中的 `mro_implementation` / `mro_internal`。
pub fn c3_merge(seqs: Vec<Vec<Rc<TypeObject>>>) -> Option<Vec<Rc<TypeObject>>> {
    let mut seqs: Vec<Vec<Rc<TypeObject>>> = seqs.into_iter().filter(|s| !s.is_empty()).collect();
    let mut result: Vec<Rc<TypeObject>> = Vec::new();
    loop {
        seqs.retain(|s| !s.is_empty());
        if seqs.is_empty() {
            break;
        }
        // 选取「不出现在任何其它序列尾部」的首元素。
        let mut candidate: Option<Rc<TypeObject>> = None;
        'outer: for seq in &seqs {
            let head = &seq[0];
            let in_tail = seqs.iter().any(|s| {
                s[1..]
                    .iter()
                    .any(|t| Rc::ptr_eq(t, head))
            });
            if !in_tail {
                candidate = Some(head.clone());
                break 'outer;
            }
        }
        let c = candidate?;
        result.push(c.clone());
        for seq in seqs.iter_mut() {
            if Rc::ptr_eq(&seq[0], &c) {
                seq.remove(0);
            }
        }
    }
    Some(result)
}

/// 创建一个类型对象并计算 MRO。
pub fn type_new(
    name: &str,
    bases: &[Rc<TypeObject>],
    dict: HashMap<String, Value>,
    kind: TypeKind,
    is_user_defined: bool,
) -> Result<Rc<TypeObject>, RuntimeError> {
    let t = Rc::new(TypeObject {
        name: RefCell::new(name.to_string()),
        bases: RefCell::new(bases.to_vec()),
        mro: RefCell::new(Vec::new()),
        dict: RefCell::new(dict),
        slots: RefCell::new(Slots::default()),
        kind,
        metaclass: RefCell::new(None),
        is_user_defined,
        is_exception: kind == TypeKind::Exception,
    });

    // MRO = [自身] + C3(bases 的 MRO 序列)
    let mut seqs: Vec<Vec<Rc<TypeObject>>> = Vec::new();
    for b in bases {
        seqs.push(b.mro.borrow().clone());
    }
    seqs.push(bases.to_vec());
    let mro = c3_merge(seqs).ok_or_else(|| {
        crate::error::RuntimeError::new(
            "TypeError",
            format!("无法为类 “{}” 计算方法解析顺序：基类顺序不一致", name),
        )
    })?;
    let mut full = vec![t.clone()];
    full.extend(mro);
    *t.mro.borrow_mut() = full;

    t.slots.borrow_mut().fill(&t);
    Ok(t)
}

/// 判断一个值是否为「数据描述符」（有 `__设置__` 或 `__删除__`）。
///
/// 对应 CPython 的 `_PyObject_HasLen` 判定与 `tp_descr_set` 存在性检查。
pub fn is_data_descriptor(v: &Value) -> bool {
    if let Value::Instance(inst) = v {
        let t = &inst.borrow().class;
        return t.lookup_special("__设置描述器__", "__set__").is_some()
            || t.lookup_special("__删除描述器__", "__delete__").is_some();
    }
    false
}

/// 判断一个值是否为「描述符」（会在实例访问时被绑定）。
pub fn is_descriptor(v: &Value) -> bool {
    matches!(v, Value::Function(_) | Value::Builtin(_)) || is_data_descriptor(v)
}

impl std::fmt::Debug for TypeObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<类型 {}>", self.name.borrow())
    }
}
