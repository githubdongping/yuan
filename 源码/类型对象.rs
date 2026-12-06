//! 类型对象 —— 对应 CPython 的 `Objects/typeobject.c`、`Include/cpython/对象.h`。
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

use crate::错误::运行时错误;
use crate::值模块::值;

/// 类型种类 —— 对应 CPython 的 `Py类型对象` 中的固定槽位组合。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 类型种类 {
    对象,
    空值,
    布尔,
    整数,
    浮点,
    文本,
    字节,
    列表,
    元组,
    字典,
    集合,
    类型,
    函数对象,
    内建,
    方法,
    模块对象,
    异常,
}

impl 类型种类 {
    /// 该类型对应的内建数据承载方式。
    pub fn 载荷种类(self) -> Option<载荷种类> {
        match self {
            类型种类::文本 => Some(载荷种类::文本),
            类型种类::字节 => Some(载荷种类::字节),
            类型种类::列表 => Some(载荷种类::列表),
            类型种类::元组 => Some(载荷种类::元组),
            类型种类::字典 => Some(载荷种类::字典),
            类型种类::集合 => Some(载荷种类::集合),
            _ => None,
        }
    }
}

/// 内建类型的存储种类。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 载荷种类 {
    文本,
    字节,
    列表,
    元组,
    字典,
    集合,
}

macro_rules! 定义槽位 {
    ($($字段:ident => ($中文值2:literal, $英文值:literal)),* $(,)?) => {
        /// 特殊方法槽表 —— 对应 CPython 的 `slotdefs` + `Py类型对象` 各槽位。
        ///
        /// 每个槽记录该类型当前生效的特殊方法（Python 层函数或内建原生实现）。
        #[derive(Default, Clone, Debug)]
        pub struct 槽位表 {
            $(pub $字段: Option<值>,)*
        }

        impl 槽位表 {
            /// 依据 MRO 重新计算全部槽。
            ///
            /// 中文名优先于英文名：先在整个 MRO 里找中文名，找不到再找英文名。
            /// 这让 `class 我的列表(列表): def __长度__(self): ...` 之类的
            /// 重写自然生效（子类的字典在 MRO 中排前面）。
            pub fn 填充(&mut self, t: &Rc<类型对象>) {
                $(
                    self.$字段 = t.查特殊方法($中文值2, $英文值);
                )*
            }
        }
    };
}

定义槽位! {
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
    迭代器          => ("__迭代器__", "__iter__"),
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
    位置           => ("__正数__", "__pos__"),
    abs           => ("__绝对值__", "__abs__"),
    invert        => ("__取反__", "__invert__"),
    // —— 类型转换 ——
    整数实参           => ("__整数__", "__int__"),
    浮点值         => ("__浮点数__", "__float__"),
    complex       => ("__复数__", "__complex__"),
    下标2         => ("__索引__", "__index__"),
    // —— 上下文管理器 ——
    enter         => ("__进入__", "__enter__"),
    exit          => ("__退出__", "__exit__"),
    // —— 元类与模块属性 ——
    名称          => ("__名称__", "__name__"),
    qualname      => ("__限定名__", "__qualname__"),
    doc           => ("__文档__", "__doc__"),
    字典          => ("__字典__", "__dict__"),
    模块        => ("__模块__", "__module__"),
    // —— 异步协议 ——
    await_        => ("__等待__", "__await__"),
    aiter         => ("__异步迭代__", "__aiter__"),
    anext         => ("__异步下一个__", "__anext__"),
    aenter        => ("__异步进入__", "__aenter__"),
    aexit         => ("__异步退出__", "__aexit__"),
}

/// 类型对象 —— 对应 CPython 的 `Py类型对象`。
pub struct 类型对象 {
    /// 类型名（中文）。
    pub 名称: RefCell<String>,
    /// 直接基类。
    pub 基类: RefCell<Vec<Rc<类型对象>>>,
    /// 方法解析顺序（C3 线性化），第一个是自身。
    pub 方法解析顺序: RefCell<Vec<Rc<类型对象>>>,
    /// 类型自己的命名空间。
    pub 字典字段: RefCell<HashMap<String, 值>>,
    /// 特殊方法槽表。
    pub 槽位表: RefCell<槽位表>,
    /// 类型种类。
    pub 种类: 类型种类,
    /// 元类：创建本类型的那个类。`空` 表示内建 `类型`。
    pub 元类: RefCell<Option<Rc<类型对象>>>,
    /// 是否为用户用 `类` 语句定义的类。
    pub 是用户定义: bool,
    /// 是否为异常类。
    pub 是异常: bool,
}

impl 类型对象 {
    /// 在 MRO 中按名字查找（对应 `_PyType_Lookup`）。
    pub fn 在继承链查找(&self, 名称: &str) -> Option<值> {
        for t in self.方法解析顺序.borrow().iter() {
            if let Some(v) = t.字典字段.borrow().get(名称) {
                return Some(v.clone());
            }
        }
        None
    }

    /// 查找特殊方法：只认中文名（运行时 API 只保留中文）。
    ///
    /// 这是全语言唯一把中文放进「名字查找」的地方，因此不会与
    /// 用户自定义的属性名冲突。
    pub fn 查特殊方法(&self, 中文值2: &str, _en: &str) -> Option<值> {
        if let Some(v) = self.在继承链查找(中文值2) {
            return Some(v);
        }
        // 常用别名：让「直觉写法」与标准槽名互通（双向生效）。
        // 例：用户写 `定义 __文本__(自身)`、`定义 __相等__(自身, 其他)`，
        // 而槽位表按 `__字符串__`、`__等于__` 查找。
        const 别名表: &[(&str, &str)] = &[
            ("__文本__", "__字符串__"),
            ("__相等__", "__等于__"),
            ("__不等__", "__不等于__"),
        ];
        for (甲, 乙) in 别名表 {
            let 另一 = if *甲 == 中文值2 {
                乙
            } else if *乙 == 中文值2 {
                甲
            } else {
                continue;
            };
            if let Some(v) = self.在继承链查找(另一) {
                return Some(v);
            }
        }
        None
    }

    /// 自身在 MRO 中的位置（0 表示自身）。
    pub fn 方法解析下标(&self) -> Option<usize> {
        let 自身值 = self as *const 类型对象;
        self.方法解析顺序
            .borrow()
            .iter()
            .position(|t| std::ptr::eq(Rc::as_ptr(t), 自身值))
    }
}

/// 计算 C3 线性化 —— 对应 CPython 的 `新建类型` 中的 `mro_implementation` / `mro_internal`。
pub fn 线性化合并(序列集: Vec<Vec<Rc<类型对象>>>) -> Option<Vec<Rc<类型对象>>> {
    let mut 序列集: Vec<Vec<Rc<类型对象>>> = 序列集.into_iter().filter(|s| !s.is_empty()).collect();
    let mut 结果: Vec<Rc<类型对象>> = Vec::new();
    loop {
        序列集.retain(|s| !s.is_empty());
        if 序列集.is_empty() {
            break;
        }
        // 选取「不出现在任何其它序列尾部」的首元素。
        let mut 候选值: Option<Rc<类型对象>> = None;
        '外部值: for 序列值 in &序列集 {
            let 头部 = &序列值[0];
            let 在尾部 = 序列集.iter().any(|s| {
                s[1..]
                    .iter()
                    .any(|t| Rc::ptr_eq(t, 头部))
            });
            if !在尾部 {
                候选值 = Some(头部.clone());
                break '外部值;
            }
        }
        let c = 候选值?;
        结果.push(c.clone());
        for 序列值 in 序列集.iter_mut() {
            if Rc::ptr_eq(&序列值[0], &c) {
                序列值.remove(0);
            }
        }
    }
    Some(结果)
}

/// 创建一个类型对象并计算 MRO。
pub fn 新建类型(
    名称: &str,
    基类表: &[Rc<类型对象>],
    字典: HashMap<String, 值>,
    种类: 类型种类,
    用户定义: bool,
) -> Result<Rc<类型对象>, 运行时错误> {
    let t = Rc::new(类型对象 {
        名称: RefCell::new(名称.to_string()),
        基类: RefCell::new(基类表.to_vec()),
        方法解析顺序: RefCell::new(Vec::new()),
        字典字段: RefCell::new(字典),
        槽位表: RefCell::new(槽位表::default()),
        种类: 种类,
        元类: RefCell::new(None),
        是用户定义: 用户定义,
        是异常: 种类 == 类型种类::异常,
    });

    // MRO = [自身] + C3(bases 的 MRO 序列)
    let mut 序列集: Vec<Vec<Rc<类型对象>>> = Vec::new();
    for b in 基类表 {
        序列集.push(b.方法解析顺序.borrow().clone());
    }
    序列集.push(基类表.to_vec());
    let 方法序 = 线性化合并(序列集).ok_or_else(|| {
        crate::错误::运行时错误::新建(
            "TypeError",
            format!("无法为类 “{}” 计算方法解析顺序：基类顺序不一致", 名称),
        )
    })?;
    let mut 完整值 = vec![t.clone()];
    完整值.extend(方法序);
    *t.方法解析顺序.borrow_mut() = 完整值;

    t.槽位表.borrow_mut().填充(&t);
    Ok(t)
}

/// 判断一个值是否为「数据描述符」（有 `__设置__` 或 `__删除__`）。
///
/// 对应 CPython 的 `_PyObject_HasLen` 判定与 `tp_descr_set` 存在性检查。
pub fn 是数据描述符(v: &值) -> bool {
    if let 值::实例(实例) = v {
        let t = &实例.borrow().所属类;
        return t.查特殊方法("__设置描述器__", "__set__").is_some()
            || t.查特殊方法("__删除描述器__", "__delete__").is_some();
    }
    false
}

/// 判断一个值是否为「描述符」（会在实例访问时被绑定）。
pub fn 是描述符(v: &值) -> bool {
    matches!(v, 值::函数(_) | 值::内建(_)) || 是数据描述符(v)
}

impl std::fmt::Debug for 类型对象 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<类型 {}>", self.名称.borrow())
    }
}
