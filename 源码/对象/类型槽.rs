//! 类型槽表 —— 对应 CPython 的 `Objects/typeobject.c` 里的 `slotdefs` 与
//! `PyTypeObject` 的各 `tp_*` 槽。
//!
//! 这是「特殊方法分派」的唯一事实源：每个槽记录该类型当前生效的特殊方法
//! （中文名优先，英文名兜底），由 MRO 重新计算填充。
//!
//! 与 CPython 的差别：CPython 的槽是**函数指针**（`tp_as_number->nb_add`），
//! 这里是**槽 -> 值的映射**（槽里放的是 Python 层函数或内建原生实现），
//! 分派时按槽名取出再调用。形状不同，目的相同：把「多态」从
//! `match 值` 里挪到类型自己的表上。

use std::rc::Rc;

use crate::类型对象::类型对象;
use crate::值模块::值;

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
