//! 值与对象模型 —— 对应 CPython 的 `Include/object.h`、`Objects/object.c`。
//!
//! 设计取舍：
//! - **不使用引用计数 + 循环 GC**，改用 `Rc` + `RefCell`。这让实现复杂度
//!   下降一个量级；代价是暂时无法回收循环引用（`Rc` 泄漏）。循环 GC 列入
//!   路线图（对应 CPython 的 `Modules/gcmodule.c`）。
//! - 数值类型遵循 CPython 的**数值塔**语义：`True == 1`、`1 == 1.0`，
//!   因此 `PartialEq` 与 `Hash` 需要跨数值类型统一。

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::code::CodeObject;
use crate::error::RuntimeError;
use crate::types::TypeObject;

/// 内建函数与内建方法的统一调用约定：**第一个实参是 `self`**。
///
/// 这与 Python 层 `__初始化__(self, ...)` 的约定一致，因此槽表里的
/// 每一项——无论是 C 层实现还是 Python 层重写——都能用同一条路径调用。
pub type NativeFn = fn(&mut crate::vm::Vm, Vec<Value>) -> Result<Value, RuntimeError>;

/// 内存视图对象：共享字节缓冲 + 可见区间 + 格式 + 形状。
///
/// 对应 CPython 的 `memoryview`：`format` 决定如何按元素解释字节（如 `H`、
/// `>i`），`shape` 为形状（空表示一维、长度由 `nbytes / itemsize` 得到）。
#[derive(Clone, Debug)]
pub struct MemoryViewObj {
    pub buf: Rc<RefCell<Vec<u8>>>,
    pub off: usize,
    /// 元素总数 × itemsize（形状各维乘积 × 元素大小）。
    pub nbytes: usize,
    pub format: Rc<str>,
    pub itemsize: usize,
    pub shape: Vec<usize>,
    /// 每一维前进一个元素跨过的字节数（可为负）。
    pub strides: Vec<isize>,
}

impl MemoryViewObj {
    /// 字节视图（格式 `B`、一维、连续）。
    pub fn new(buf: Rc<RefCell<Vec<u8>>>, off: usize, nbytes: usize) -> Self {
        MemoryViewObj {
            buf,
            off,
            nbytes,
            format: Rc::from("B"),
            itemsize: 1,
            shape: vec![nbytes],
            strides: vec![1],
        }
    }

    /// 按 C 顺序排布的连续视图（`转换` 用）。
    pub fn contiguous(
        buf: Rc<RefCell<Vec<u8>>>,
        off: usize,
        format: Rc<str>,
        itemsize: usize,
        shape: Vec<usize>,
    ) -> Self {
        let total: usize = shape.iter().product();
        let nbytes = total * itemsize;
        let mut strides = vec![0isize; shape.len().max(1)];
        let mut acc = itemsize as isize;
        for i in (0..shape.len()).rev() {
            strides[i] = acc;
            acc *= shape[i] as isize;
        }
        let shape = if shape.is_empty() { vec![total] } else { shape };
        MemoryViewObj {
            buf,
            off,
            nbytes,
            format,
            itemsize,
            shape,
            strides,
        }
    }

    fn little_endian(&self) -> bool {
        !(self.format.starts_with('>') || self.format.starts_with('!'))
    }

    fn fmt_char(&self) -> char {
        self.format.chars().last().unwrap_or('B')
    }

    /// 第一维长度（`len(memoryview)`）。
    pub fn len(&self) -> usize {
        self.shape.first().copied().unwrap_or(0)
    }

    /// 元素总数（形状各维乘积）。
    pub fn elem_count(&self) -> usize {
        let n: usize = self.shape.iter().product();
        n.max(self.len())
    }

    /// 第 `i` 个元素的**物理字节偏移**（第一维上按 stride 前进）。
    fn byte_of(&self, i: usize) -> usize {
        let stride = self.strides.first().copied().unwrap_or(1);
        (self.off as isize + i as isize * stride).max(0) as usize
    }

    /// 解出第 `i` 个元素。
    pub fn decode(&self, i: usize) -> Option<Value> {
        if i >= self.len() {
            return None;
        }
        self.decode_at(self.byte_of(i))
    }

    /// 解出第一个维度（不看形状，供 `转列表`/迭代使用）。
    pub fn decode_elem(&self, i: usize) -> Option<Value> {
        if i >= self.len() {
            return None;
        }
        self.decode_at(self.byte_of(i))
    }

    fn decode_at(&self, start: usize) -> Option<Value> {
        let end = start + self.itemsize;
        if end > self.buf.borrow().len() {
            return None;
        }
        let buf = self.buf.borrow();
        let le = self.little_endian();
        let b = |k: usize| buf[start + k];
        Some(match (self.fmt_char(), self.itemsize) {
            ('b', 1) => Value::Int(b(0) as i8 as i64),
            ('B', 1) | ('c', 1) => Value::Int(b(0) as i64),
            ('h', 2) => Value::Int(if le {
                i16::from_le_bytes([b(0), b(1)]) as i64
            } else {
                i16::from_be_bytes([b(0), b(1)]) as i64
            }),
            ('H', 2) => Value::Int(if le {
                u16::from_le_bytes([b(0), b(1)]) as i64
            } else {
                u16::from_be_bytes([b(0), b(1)]) as i64
            }),
            ('i' | 'l', 4) => Value::Int(if le {
                i32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64
            } else {
                i32::from_be_bytes([b(0), b(1), b(2), b(3)]) as i64
            }),
            ('I' | 'L', 4) => Value::Int(if le {
                u32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64
            } else {
                u32::from_be_bytes([b(0), b(1), b(2), b(3)]) as i64
            }),
            ('q', 8) => Value::Int(if le {
                i64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            } else {
                i64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            }),
            ('Q', 8) => Value::Int(if le {
                u64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)]) as i64
            } else {
                u64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)]) as i64
            }),
            ('f', 4) => Value::Float(if le {
                f32::from_le_bytes([b(0), b(1), b(2), b(3)]) as f64
            } else {
                f32::from_be_bytes([b(0), b(1), b(2), b(3)]) as f64
            }),
            ('d', 8) => Value::Float(if le {
                f64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            } else {
                f64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            }),
            _ => return None,
        })
    }

    /// 把 `v` 写进第 `i` 个元素。
    pub fn encode(&self, i: usize, v: &Value) -> bool {
        if i >= self.len() {
            return false;
        }
        self.encode_at(self.byte_of(i), v)
    }

    fn encode_at(&self, start: usize, v: &Value) -> bool {
        let end = start + self.itemsize;
        if end > self.buf.borrow().len() {
            return false;
        }
        let le = self.little_endian();
        let n = match v.as_int() {
            Some(n) => n,
            None => match v {
                Value::Float(f) => {
                    let mut buf = self.buf.borrow_mut();
                    if self.fmt_char() == 'f' && self.itemsize == 4 {
                        let b = (*f as f32).to_le_bytes();
                        if le { buf[start..end].copy_from_slice(&b[..4]); } else { buf[start..end].copy_from_slice(&(*f as f32).to_be_bytes()[..4]); }
                    } else if self.fmt_char() == 'd' && self.itemsize == 8 {
                        if le { buf[start..end].copy_from_slice(&f.to_le_bytes()); } else { buf[start..end].copy_from_slice(&f.to_be_bytes()); }
                    } else {
                        return false;
                    }
                    return true;
                }
                _ => return false,
            },
        };
        let mut buf = self.buf.borrow_mut();
        match (self.fmt_char(), self.itemsize) {
            ('b', 1) | ('B', 1) | ('c', 1) => buf[start] = n as u8,
            ('h', 2) => { let b = (n as i16).to_le_bytes(); if le { buf[start..end].copy_from_slice(&b); } else { buf[start..end].copy_from_slice(&(n as i16).to_be_bytes()); } }
            ('H', 2) => { if le { buf[start..end].copy_from_slice(&(n as u16).to_le_bytes()); } else { buf[start..end].copy_from_slice(&(n as u16).to_be_bytes()); } }
            ('i' | 'l', 4) => { if le { buf[start..end].copy_from_slice(&(n as i32).to_le_bytes()); } else { buf[start..end].copy_from_slice(&(n as i32).to_be_bytes()); } }
            ('I' | 'L', 4) => { if le { buf[start..end].copy_from_slice(&(n as u32).to_le_bytes()); } else { buf[start..end].copy_from_slice(&(n as u32).to_be_bytes()); } }
            ('q', 8) => { if le { buf[start..end].copy_from_slice(&n.to_le_bytes()); } else { buf[start..end].copy_from_slice(&n.to_be_bytes()); } }
            ('Q', 8) => { if le { buf[start..end].copy_from_slice(&(n as u64).to_le_bytes()); } else { buf[start..end].copy_from_slice(&(n as u64).to_be_bytes()); } }
            _ => return false,
        }
        true
    }

    /// 取第 `i` 个一维子视图（多维下标用）。
    pub fn child(&self, i: usize) -> MemoryViewObj {
        let stride = self.strides.first().copied().unwrap_or(1);
        let off = (self.off as isize + i as isize * stride).max(0) as usize;
        let shape = if self.shape.len() > 1 { self.shape[1..].to_vec() } else { vec![1] };
        let strides = if self.strides.len() > 1 { self.strides[1..].to_vec() } else { vec![self.itemsize as isize] };
        let nbytes = shape.iter().product::<usize>() * self.itemsize;
        MemoryViewObj {
            buf: self.buf.clone(),
            off,
            nbytes,
            format: self.format.clone(),
            itemsize: self.itemsize,
            shape,
            strides,
        }
    }

    /// 对第一维做切片（`step` 可为负），产生带 stride 的新视图。
    pub fn slice_first(&self, start: usize, stop: isize, step: isize) -> MemoryViewObj {
        let stride0 = self.strides.first().copied().unwrap_or(1);
        let off = (self.off as isize + start as isize * stride0).max(0) as usize;
        let mut shape = self.shape.clone();
        if shape.is_empty() {
            shape.push(0);
        }
        let mut count = 0usize;
        if step > 0 {
            let mut i = start as isize;
            while i < stop {
                count += 1;
                i += step;
            }
        } else if step < 0 {
            let mut i = start as isize;
            while i > stop {
                count += 1;
                i += step;
            }
        }
        shape[0] = count;
        let mut strides = self.strides.clone();
        if strides.is_empty() {
            strides.push(self.itemsize as isize);
        }
        strides[0] *= step;
        let nbytes = shape.iter().product::<usize>() * self.itemsize;
        MemoryViewObj {
            buf: self.buf.clone(),
            off,
            nbytes,
            format: self.format.clone(),
            itemsize: self.itemsize,
            shape,
            strides,
        }
    }

    /// 转成嵌套列表（与 `tolist()` 一致）。
    pub fn tolist(&self) -> Value {
        if self.shape.len() <= 1 {
            let mut items = Vec::with_capacity(self.len());
            for i in 0..self.len() {
                if let Some(v) = self.decode(i) {
                    items.push(v);
                }
            }
            return Value::List(Rc::new(RefCell::new(items)));
        }
        let mut items = Vec::with_capacity(self.shape[0]);
        for i in 0..self.shape[0] {
            items.push(self.child(i).tolist());
        }
        Value::List(Rc::new(RefCell::new(items)))
    }

    /// 按元素顺序收集原始字节（非连续视图会逐元素收集）。
    pub fn tobytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.nbytes);
        if self.shape.len() <= 1 {
            let buf = self.buf.borrow();
            for i in 0..self.len() {
                let s = self.byte_of(i);
                out.extend_from_slice(&buf[s..s + self.itemsize]);
            }
        } else {
            for i in 0..self.shape[0] {
                out.extend(self.child(i).tobytes());
            }
        }
        out
    }
}


#[derive(Default)]
/// 集合的存储：保序的条目表 + 哈希索引（成员判断 O(1)）。
/// 集合的存储：保序的条目表 + 哈希索引（成员判断 O(1)）。
pub struct PySet {
    pub entries: Vec<Value>,
    pub index: std::collections::HashSet<Value>,
}

impl PySet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn from_vec(items: Vec<Value>) -> Self {
        let mut s = Self::new();
        for v in items {
            s.insert(v);
        }
        s
    }
    pub fn insert(&mut self, v: Value) -> bool {
        if self.index.insert(v.clone()) {
            self.entries.push(v);
            true
        } else {
            false
        }
    }
    pub fn remove(&mut self, v: &Value) -> Option<Value> {
        if self.index.remove(v) {
            if let Some(i) = self.entries.iter().position(|x| x == v) {
                return Some(self.entries.remove(i));
            }
        }
        None
    }
    pub fn discard(&mut self, v: &Value) -> bool {
        self.remove(v).is_some()
    }
    pub fn contains(&self, v: &Value) -> bool {
        self.index.contains(v)
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn iter(&self) -> std::slice::Iter<'_, Value> {
        self.entries.iter()
    }
    pub fn to_vec(&self) -> Vec<Value> {
        self.entries.clone()
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
    }
    pub fn pop(&mut self) -> Option<Value> {
        let v = self.entries.pop()?;
        self.index.remove(&v);
        Some(v)
    }
    pub fn replace(&mut self, items: Vec<Value>) {
        self.clear();
        for v in items {
            self.insert(v);
        }
    }
    pub fn retain<F: FnMut(&Value) -> bool>(&mut self, mut f: F) {
        let mut new = Vec::with_capacity(self.entries.len());
        for v in self.entries.drain(..) {
            if f(&v) {
                new.push(v);
            }
        }
        self.index.clear();
        for v in &new {
            self.index.insert(v.clone());
        }
        self.entries = new;
    }
}

/// 运行期的值。
#[derive(Clone)]
pub enum Value {
    /// `空` —— `None`。
    None,
    /// `未实现` —— 二元运算回退用的哨兵，对应 CPython 的 `NotImplemented`。
    NotImplemented,
    /// 布尔。
    Bool(bool),
    /// 整数。
    Int(i64),
    /// 任意精度整数（超出 64 位范围时使用）。
    ///
    /// 不变式：能被 `i64` 表示的数**永远**以 `Int` 形式存在，
    /// 所以 `大整数` 与 `Int` 之间只有「不相等」一种关系。
    Big(Rc<crate::bigint::大整数>),
    /// 浮点数。
    Float(f64),
    /// 复数（实部、虚部）。
    Complex(f64, f64),
    /// 分数（已约分，`den > 0`）。
    Fraction(i64, i64),
    /// 十进制（系数, 小数位数）。
    Decimal(i128, u32),
    /// 内存视图（共享字节缓冲、起始偏移、长度）。
    MemoryView(Rc<MemoryViewObj>),
    /// 部分应用函数（`functools.partial`）。
    Partial(Rc<Partial>),
    /// 文本（不可变）。
    Str(Rc<str>),
    /// 字节串（不可变）。
    Bytes(Rc<Vec<u8>>),
    /// 字节数组（可变，`bytearray`）。
    ByteArray(Rc<RefCell<Vec<u8>>>),
    /// 列表（可变）。
    List(Rc<RefCell<Vec<Value>>>),
    /// 元组（不可变）。
    Tuple(Rc<Vec<Value>>),
    /// 字典（可变，保持插入顺序）。
    Dict(Rc<RefCell<PyDict>>),
    /// 字典视图（`d.键视图()` / `值视图` / `项视图`；第二项 0 键 1 值 2 项）。
    DictView(Rc<RefCell<PyDict>>, u8),
    /// 集合（可变，保持插入顺序）。
    Set(Rc<RefCell<PySet>>),
    /// 冻结集合（不可变集合 `frozenset`）。
    FrozenSet(Rc<Vec<Value>>),
    /// 用户定义类的实例。
    Instance(Rc<RefCell<Instance>>),
    /// 类对象本身。
    Type(Rc<TypeObject>),
    /// 函数。
    Function(Rc<Function>),
    /// 内建函数或内建方法。
    Builtin(Rc<BuiltinFunc>),
    /// 绑定方法（方法 + 绑定的 `self`）。
    BoundMethod(Rc<BoundMethod>),
    /// 模块。
    Module(Rc<RefCell<Module>>),
    /// 迭代器。
    Iterator(Rc<RefCell<PyIterator>>),
    /// 生成器对象（`让出` 产生的惰性序列）。
    Generator(Rc<RefCell<crate::vm::Generator>>),
    /// 未来对象（`睡眠` 之类「还没完成的事情」，事件循环等它）。
    Future(Rc<RefCell<crate::eventloop::Future>>),
    /// 切片（`a[1:2]` 的下标部分）。
    Slice {
        /// 下界。
        lower: Option<Box<Value>>,
        /// 上界。
        upper: Option<Box<Value>>,
        /// 步长。
        step: Option<Box<Value>>,
    },
}

/// 迭代器的数据来源。
#[derive(Debug)]
pub enum IteratorSource {
    /// 序列：列表、元组等。
    Seq { items: Vec<Value>, index: usize },
    /// 整数区间。
    Range { current: i64, end: i64, step: i64 },
    /// 字典：产出键。
    Dict { items: Vec<Value>, index: usize },
    /// 文本：产出字符。
    Str { chars: Vec<char>, index: usize },
    /// 自定义：走对象的 `__下一个__`。
    Custom { obj: Value },
    /// 生成器：每次迭代都恢复它的帧。
    Gen { value: Value },
}

/// 迭代器对象。
#[derive(Debug)]
pub struct PyIterator {
    /// 数据来源。
    pub source: IteratorSource,
}

/// 用户定义类的实例。
#[derive(Debug)]
pub struct Instance {
    /// 所属类。
    pub class: Rc<TypeObject>,
    /// 实例属性字典，对应 CPython 的 `tp_dictoffset` 指向的 `__dict__`。
    pub dict: RefCell<HashMap<String, Value>>,
    /// 内建基类的存储（继承自 列表/文本/字典/集合 时使用）。
    ///
    /// CPython 里内建类型的子类通过 `tp_basicsize` 共享基类布局；
    /// 这里改为显式携带一份基类数据，语义等价但省去了布局计算。
    pub payload: RefCell<Option<Value>>,
}

/// 函数对象。
#[derive(Debug)]
pub struct Function {
    /// 函数名。
    pub name: String,
    /// 限定名（`类.方法`）。
    pub qualname: String,
    /// 编译产物。
    pub code: Rc<CodeObject>,
    /// 定义处的全局命名空间。
    pub globals: Rc<RefCell<HashMap<String, Value>>>,
    /// 闭包捕获的自由变量单元（对应 CPython 的 cell 数组）。
    pub closure: Vec<Rc<RefCell<Value>>>,
    /// 位置参数默认值。
    pub defaults: Vec<Value>,
    /// 仅关键字参数的默认值。
    pub kwdefaults: Vec<(String, Value)>,
    /// 文档字符串。
    pub doc: Option<String>,
}

/// 绑定方法。
#[derive(Debug)]
pub struct BoundMethod {
    /// 被绑定的函数或内建方法。
    pub func: Value,
    /// 绑定的 `self`。
    pub self_obj: Value,
}

/// 内建函数 / 内建方法 —— 对应 CPython 的 `PyCFunction`。
///
/// 内建方法与普通函数共用同一个调用约定：**第一个实参是 `self`**。
/// 这样类型字典里注册的方法与 Python 层定义的 `__初始化__(self, ...)`
/// 走完全相同的调用路径，槽表分派不必区分两者。
#[derive(Debug)]
pub struct BuiltinFunc {
    /// 中文名字，例如 `大写`。
    pub name: String,
    /// 英文名字（用于对照与英文名兼容），可为空串。
    pub en_name: String,
    /// 实现。
    pub func: NativeFn,
    /// 文档字符串。
    pub doc: Option<String>,
}

impl BuiltinFunc {
    pub fn new(name: &str, en_name: &str, func: NativeFn, doc: &str) -> Rc<BuiltinFunc> {
        Rc::new(BuiltinFunc {
            name: name.to_string(),
            en_name: en_name.to_string(),
            func,
            doc: Some(doc.to_string()),
        })
    }
}

/// 模块对象。
#[derive(Debug)]
pub struct Module {
    /// 模块名。
    pub name: String,
    /// 模块命名空间。
    pub dict: RefCell<HashMap<String, Value>>,
}

/// 保持插入顺序的字典。
///
/// CPython 3.7+ 的字典保证插入顺序，这里用「哈希表 + 顺序表」复刻：
/// 查找走哈希表，遍历走顺序表。
#[derive(Default, Debug)]
pub struct PyDict {
    entries: Vec<(Value, Value)>,
    index: HashMap<Value, usize>,
}

impl PyDict {
    pub fn new() -> Self {
        PyDict::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }

    pub fn contains_key(&self, key: &Value) -> bool {
        self.index.contains_key(key)
    }

    /// 插入或覆盖。返回 `true` 表示是新键。
    pub fn insert(&mut self, key: Value, value: Value) -> bool {
        match self.index.get(&key) {
            Some(&i) => {
                self.entries[i].1 = value;
                false
            }
            None => {
                self.index.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
                true
            }
        }
    }

    /// 删除。返回被删除的值。
    pub fn remove(&mut self, key: &Value) -> Option<Value> {
        let i = self.index.remove(key)?;
        let (_, v) = self.entries.remove(i);
        // 删除后所有后续下标前移，重建索引。
        self.index.clear();
        for (n, (k, _)) in self.entries.iter().enumerate() {
            self.index.insert(k.clone(), n);
        }
        Some(v)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
    }

    pub fn keys(&self) -> Vec<Value> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }

    pub fn values(&self) -> Vec<Value> {
        self.entries.iter().map(|(_, v)| v.clone()).collect()
    }

    pub fn items(&self) -> Vec<(Value, Value)> {
        self.entries.clone()
    }
}

impl Value {

    // —— 带垃圾回收登记的构造器 ——
    //
    // 所有**新分配**的容器都必须走这四个函数，否则循环垃圾收集器看不到它，
    // 环状引用就漏了。读代码时看到 `Value::List(Rc::new(...))` 直接新建的，
    // 一律应当改写成 `Value::new_list(...)`。

    /// 新建列表（会登记进垃圾回收器）。
    pub fn new_list(items: Vec<Value>) -> Value {
        let rc = Rc::new(RefCell::new(items));
        crate::gc::register_list(&rc);
        Value::List(rc)
    }

    /// 新建集合（会登记进垃圾回收器）。
    pub fn new_set(items: Vec<Value>) -> Value {
        let rc = Rc::new(RefCell::new(PySet::from_vec(items)));
        crate::gc::register_set(&rc);
        Value::Set(rc)
    }

    /// 新建字典（会登记进垃圾回收器）。
    pub fn new_dict(d: PyDict) -> Value {
        let rc = Rc::new(RefCell::new(d));
        crate::gc::register_dict(&rc);
        Value::Dict(rc)
    }

    /// 造一个实例并直接带上初始字段（描述符、super 这类内建对象用）。
    pub fn new_instance_with(
        class: &Rc<TypeObject>,
        dict: std::collections::HashMap<String, Value>,
    ) -> Value {
        Value::new_instance(Instance {
            class: class.clone(),
            dict: std::cell::RefCell::new(dict),
            payload: std::cell::RefCell::new(None),
        })
    }

    /// 新建实例（会登记进垃圾回收器）。
    pub fn new_instance(i: Instance) -> Value {
        let rc = Rc::new(RefCell::new(i));
        crate::gc::register_instance(&rc);
        Value::Instance(rc)
    }
    /// 真值判定，对应 CPython 的 `PyObject_IsTrue`。
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::None => false,
            Value::NotImplemented => true,
            Value::Bool(b) => *b,
            Value::Int(i) => *i != 0,
            Value::Big(b) => !b.是否为零(),
            Value::Float(f) => *f != 0.0,
            Value::Complex(re, im) => *re != 0.0 || *im != 0.0,
            Value::Fraction(num, _) => *num != 0,
            Value::Decimal(v, _) => *v != 0,
            Value::MemoryView(m) => m.nbytes != 0,
            Value::Str(s) => !s.is_empty(),
            Value::Bytes(b) => !b.is_empty(),
            Value::ByteArray(b) => !b.borrow().is_empty(),
            Value::List(l) => !l.borrow().is_empty(),
            Value::Tuple(t) => !t.is_empty(),
            Value::Dict(d) => !d.borrow().is_empty(),
            Value::DictView(d, _) => !d.borrow().is_empty(),
            Value::Set(s) => !s.borrow().is_empty(),
            Value::FrozenSet(s) => !s.is_empty(),
            // 自定义对象的真值由 `__布尔__` 槽决定；这里拿不到虚拟机，
            // 交由 `vm::Vm::is_truthy` 处理，此处只做保守判断。
            Value::Instance(_) => true,
            _ => true,
        }
    }

    /// 中文类型名，对应 `类型(x).__名称__`。
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::None => "空值",
            Value::NotImplemented => "未实现",
            Value::Bool(_) => "布尔值",
            Value::Int(_) => "整数",
            Value::Big(_) => "整数",
            Value::Float(_) => "浮点数",
            Value::Complex(_, _) => "复数",
            Value::Fraction(_, _) => "分数",
            Value::Decimal(_, _) => "十进制",
            Value::MemoryView(_) => "内存视图",
            Value::Partial(_) => "部分函数",
            Value::Str(_) => "文本",
            Value::Bytes(_) => "字节串",
            Value::ByteArray(_) => "字节数组",
            Value::List(_) => "列表",
            Value::Tuple(_) => "元组",
            Value::Dict(_) => "字典",
            Value::DictView(_, 0) => "字典键视图",
            Value::DictView(_, 1) => "字典值视图",
            Value::DictView(_, _) => "字典项视图",
            Value::Set(_) => "集合",
            Value::FrozenSet(_) => "冻结集合",
            Value::Instance(_) => "对象",
            Value::Type(_) => "类型",
            Value::Function(_) => "函数",
            Value::Builtin(_) => "内建函数",
            Value::BoundMethod(_) => "方法",
            Value::Module(_) => "模块",
            Value::Iterator(_) => "迭代器",
            Value::Generator(g) => {
                if g.borrow().is_coroutine {
                    "协程"
                } else {
                    "生成器"
                }
            }
            Value::Future(_) => "未来",
            Value::Slice { .. } => "切片",
        }
    }

    /// 取文本内容。
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s.as_ref()),
            _ => None,
        }
    }

    /// 用任意精度整数造一个数值：能塞进 `i64` 就退回 `Int`。
    pub fn 整数(v: crate::bigint::大整数) -> Value {
        match v.到_i64() {
            Some(i) => Value::Int(i),
            None => Value::Big(Rc::new(v)),
        }
    }

    /// 取这个值的任意精度整数形式（布尔按 0/1）；不是整数则返回 `None`。
    pub fn 大整数值(&self) -> Option<crate::bigint::大整数> {
        match self {
            Value::Bool(b) => Some(crate::bigint::大整数::从_i64(*b as i64)),
            Value::Int(i) => Some(crate::bigint::大整数::从_i64(*i)),
            Value::Big(b) => Some((**b).clone()),
            _ => None,
        }
    }

    /// 取整数值（布尔按 0/1）。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Bool(b) => Some(*b as i64),
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// 数值塔：整数与浮点数互转。
    pub fn as_number(&self) -> Option<Number> {
        match self {
            Value::Bool(b) => Some(Number::Int(*b as i64)),
            Value::Int(i) => Some(Number::Int(*i)),
            Value::Float(f) => Some(Number::Float(*f)),
            _ => None,
        }
    }

    /// 是否为可哈希值（能否作为字典键）。
    pub fn is_hashable(&self) -> bool {
        !matches!(
            self,
            Value::List(_) | Value::Dict(_) | Value::DictView(_, _) | Value::Set(_) | Value::Instance(_)
        )
    }
}


/// 字典视图的内容：0 键、1 值、2 （键, 值）元组。
pub fn dict_view_items(d: &Rc<RefCell<PyDict>>, kind: u8) -> Vec<Value> {
    let d = d.borrow();
    match kind {
        0 => d.keys(),
        1 => d.values(),
        _ => d
            .items()
            .into_iter()
            .map(|(k, v)| Value::Tuple(Rc::new(vec![k, v])))
            .collect(),
    }
}

/// 数值：整数或浮点数。
#[derive(Clone, Copy, Debug)]
pub enum Number {
    Int(i64),
    Float(f64),
}

impl Number {
    pub fn as_f64(&self) -> f64 {
        match self {
            Number::Int(i) => *i as f64,
            Number::Float(f) => *f,
        }
    }

    pub fn is_int(&self) -> bool {
        matches!(self, Number::Int(_))
    }

    /// 取整数值（浮点数截断）。
    pub fn as_i64(&self) -> i64 {
        match self {
            Number::Int(i) => *i,
            Number::Float(f) => *f as i64,
        }
    }
}

/// 数值相等：跨类型统一（`1 == 1.0 == True`）。
fn numeric_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Bool(x), Value::Int(y)) => (*x as i64) == *y,
        (Value::Int(x), Value::Bool(y)) => *x == (*y as i64),
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(x), Value::Float(y)) => (*x as f64) == *y,
        (Value::Float(x), Value::Int(y)) => *x == (*y as f64),
        _ => false,
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        // 任意精度整数：与自身精确比较；按不变式不会与 `Int`/`Bool` 相等；
        // 与浮点数按 `到_f64` 比较（超过 53 位有效位时是已知偏差）。
        match (self, other) {
            (Value::Big(a), Value::Big(b)) => return a == b,
            (Value::Big(a), Value::Float(f)) | (Value::Float(f), Value::Big(a)) => {
                return a.到_f64() == *f;
            }
            (Value::Big(_), _) | (_, Value::Big(_)) => return false,
            _ => {}
        }
        match (self, other) {
            (Value::None, Value::None) => true,
            (Value::NotImplemented, Value::NotImplemented) => true,
            _ if matches!(
                (self, other),
                (Value::Bool(_), Value::Bool(_))
                    | (Value::Bool(_), Value::Int(_))
                    | (Value::Int(_), Value::Bool(_))
                    | (Value::Int(_), Value::Int(_))
                    | (Value::Float(_), Value::Float(_))
                    | (Value::Int(_), Value::Float(_))
                    | (Value::Float(_), Value::Int(_))
            ) => numeric_eq(self, other),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Complex(re, im), Value::Complex(re2, im2)) => re == re2 && im == im2,
            (Value::Complex(re, im), Value::Float(f)) | (Value::Float(f), Value::Complex(re, im)) => {
                *im == 0.0 && *re == *f
            }
            (Value::Complex(re, im), Value::Int(i)) | (Value::Int(i), Value::Complex(re, im)) => {
                *im == 0.0 && *re == *i as f64
            }
            (Value::Complex(re, im), Value::Bool(b)) | (Value::Bool(b), Value::Complex(re, im)) => {
                *im == 0.0 && *re == (*b as i64) as f64
            }
            (Value::Fraction(a, b), Value::Fraction(c, d)) => a == c && b == d,
            (Value::Fraction(a, b), Value::Int(i)) | (Value::Int(i), Value::Fraction(a, b)) => {
                *b == 1 && *a == *i
            }
            (Value::Fraction(a, b), Value::Bool(v)) | (Value::Bool(v), Value::Fraction(a, b)) => {
                *b == 1 && *a == (*v as i64)
            }
            (Value::Decimal(a, sa), Value::Decimal(b, sb)) => {
                crate::value::decimal_cmp_parts(*a, *sa, *b, *sb) == Some(std::cmp::Ordering::Equal)
            }
            (Value::MemoryView(a), Value::MemoryView(b)) => {
                Rc::ptr_eq(&a.buf, &b.buf)
                    && a.off == b.off
                    && a.nbytes == b.nbytes
                    && a.format == b.format
                    && a.shape == b.shape
            }
            (Value::Partial(a), Value::Partial(b)) => Rc::ptr_eq(a, b),
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            (Value::ByteArray(a), Value::ByteArray(b)) => Rc::ptr_eq(a, b),
            (Value::Bytes(a), Value::ByteArray(b)) | (Value::ByteArray(b), Value::Bytes(a)) => {
                a.as_slice() == b.borrow().as_slice()
            }
            (Value::List(a), Value::List(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y)
            }
            (Value::Tuple(a), Value::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y)
            }
            (Value::Dict(a), Value::Dict(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len()
                    && a.entries
                        .iter()
                        .all(|(k, v)| b.get(k).map(|o| o == v).unwrap_or(false))
            }
            (Value::Set(a), Value::Set(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len() && a.iter().all(|x| b.contains(x))
            }
            // 字典视图：同类视图按内容（顺序无关）比较；键视图与集合/冻结集合也按内容比。
            (Value::DictView(a, ka), Value::DictView(b, kb)) => {
                if ka != kb {
                    return false;
                }
                let (va, vb) = (dict_view_items(a, *ka), dict_view_items(b, *kb));
                va.len() == vb.len() && va.iter().all(|x| vb.iter().any(|y| x == y))
            }
            (Value::DictView(a, 0), Value::Set(s)) | (Value::Set(s), Value::DictView(a, 0)) => {
                let va = dict_view_items(a, 0);
                let vb = s.borrow();
                va.len() == vb.len() && va.iter().all(|x| vb.contains(x))
            }
            (Value::DictView(a, 0), Value::FrozenSet(s)) | (Value::FrozenSet(s), Value::DictView(a, 0)) => {
                let va = dict_view_items(a, 0);
                va.len() == s.len() && va.iter().all(|x| s.contains(x))
            }
            (Value::FrozenSet(a), Value::FrozenSet(b)) => {
                a.len() == b.len() && a.iter().all(|x| b.contains(x))
            }
            (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
            (Value::Type(a), Value::Type(b)) => Rc::ptr_eq(a, b),
            (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
            (Value::Builtin(a), Value::Builtin(b)) => Rc::ptr_eq(a, b),
            (Value::BoundMethod(a), Value::BoundMethod(b)) => Rc::ptr_eq(a, b),
            (Value::Module(a), Value::Module(b)) => Rc::ptr_eq(a, b),
            (Value::Iterator(a), Value::Iterator(b)) => Rc::ptr_eq(a, b),
            (Value::Generator(a), Value::Generator(b)) => Rc::ptr_eq(a, b),
            (Value::Future(a), Value::Future(b)) => Rc::ptr_eq(a, b),
            (Value::Slice { lower: l1, upper: u1, step: s1 }, Value::Slice { lower: l2, upper: u2, step: s2 }) => {
                let opt_eq = |a: &Option<Box<Value>>, b: &Option<Box<Value>>| match (a, b) {
                    (None, None) => true,
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                };
                opt_eq(l1, l2) && opt_eq(u1, u2) && opt_eq(s1, s2)
            }
            _ => false,
        }
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // 数值统一：整数 1、浮点 1.0、布尔 True 必须得到相同的哈希。
        match self {
            Value::Bool(b) => {
                state.write_u8(0);
                state.write_i64(*b as i64);
            }
            Value::Int(i) => {
                state.write_u8(0);
                state.write_i64(*i);
            }
            Value::Big(b) => {
                // 标记 2 与整数的 0 区分开；因为超出 `i64` 的数永远不以 `Int` 存在，
                // 两者不可能代表同一个值，也就不需要哈希一致。
                state.write_u8(2);
                state.write_u8(b.负 as u8);
                for d in &b.位 {
                    state.write_u32(*d);
                }
            }
            Value::Float(f) => {
                state.write_u8(0);
                if f.fract() == 0.0 && f.is_finite() && *f >= i64::MIN as f64 && *f <= i64::MAX as f64
                {
                    state.write_i64(*f as i64);
                } else {
                    state.write_u64(f.to_bits());
                }
            }
            Value::None => {
                state.write_u8(1);
            }
            Value::NotImplemented => {
                state.write_u8(2);
            }
            Value::Str(s) => {
                state.write_u8(3);
                state.write(s.as_bytes());
            }
            Value::Bytes(b) => {
                state.write_u8(4);
                state.write(b);
            }
            Value::ByteArray(b) => {
                state.write_u8(17);
                state.write_usize(Rc::as_ptr(b) as usize);
            }
            Value::Complex(re, im) => {
                state.write_u8(19);
                state.write_u64(re.to_bits());
                state.write_u64(im.to_bits());
            }
            Value::Fraction(num, den) => {
                state.write_u8(20);
                state.write_i64(*num);
                state.write_i64(*den);
            }
            Value::Decimal(v, s) => {
                state.write_u8(21);
                let (v, s) = decimal_strip(*v, *s);
                state.write_i128(v);
                state.write_u32(s);
            }
            Value::MemoryView(m) => {
                state.write_u8(22);
                state.write_usize(Rc::as_ptr(&m.buf) as usize);
                state.write_usize(m.off);
                state.write_usize(m.nbytes);
            }
            Value::Partial(p) => {
                state.write_u8(23);
                state.write_usize(Rc::as_ptr(p) as usize);
            }
            Value::Tuple(t) => {
                state.write_u8(5);
                state.write_usize(t.len());
                for v in t.iter() {
                    v.hash(state);
                }
            }
            Value::List(l) => {
                state.write_u8(6);
                state.write_usize(l.borrow().len());
            }
            Value::Dict(d) => {
                state.write_u8(7);
                state.write_usize(d.borrow().len());
            }
            Value::DictView(d, k) => {
                state.write_u8(24);
                state.write_u8(*k);
                state.write_usize(d.borrow().len());
            }
            Value::Set(s) => {
                state.write_u8(8);
                state.write_usize(s.borrow().len());
            }
            Value::FrozenSet(s) => {
                state.write_u8(18);
                state.write_usize(s.len());
                for v in s.iter() {
                    v.hash(state);
                }
            }
            Value::Instance(i) => {
                state.write_u8(9);
                state.write_usize(Rc::as_ptr(i) as usize);
            }
            Value::Type(t) => {
                state.write_u8(10);
                state.write_usize(Rc::as_ptr(t) as usize);
            }
            Value::Function(f) => {
                state.write_u8(11);
                state.write_usize(Rc::as_ptr(f) as usize);
            }
            Value::Builtin(f) => {
                state.write_u8(12);
                state.write_usize(Rc::as_ptr(f) as usize);
            }
            Value::BoundMethod(m) => {
                state.write_u8(13);
                state.write_usize(Rc::as_ptr(m) as usize);
            }
            Value::Module(m) => {
                state.write_u8(14);
                state.write_usize(Rc::as_ptr(m) as usize);
            }
            Value::Generator(g) => {
                std::ptr::hash(Rc::as_ptr(g), state);
            }
            Value::Future(f) => {
                state.write_u8(16);
                std::ptr::hash(Rc::as_ptr(f), state);
            }
            Value::Iterator(i) => {
                state.write_u8(15);
                state.write_usize(Rc::as_ptr(i) as usize);
            }
            Value::Slice { .. } => {
                state.write_u8(16);
                state.write_u8(0);
            }
        }
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::None => write!(fmt, "空"),
            Value::NotImplemented => write!(fmt, "未实现"),
            Value::Bool(b) => write!(fmt, "{}", b),
            Value::Int(i) => write!(fmt, "{}", i),
            Value::Big(b) => write!(fmt, "{}", b),
            Value::Float(x) => write!(fmt, "{}", x),
            Value::Complex(re, im) => write!(fmt, "复数({:?},{:?})", re, im),
            Value::Fraction(num, den) => write!(fmt, "分数({}/{})", num, den),
            Value::Decimal(v, s) => write!(fmt, "十进制({:?}E-{})", v, s),
            Value::MemoryView(m) => {
                write!(fmt, "内存视图({}..{})", m.off, m.off + m.nbytes)
            }
            Value::Partial(p) => write!(fmt, "部分函数({:?}, {:?})", p.func, p.args),
            Value::Str(s) => write!(fmt, "{:?}", s),
            Value::Bytes(b) => write!(fmt, "{:?}", b),
            Value::ByteArray(b) => write!(fmt, "bytearray({:?})", b.borrow()),
            Value::List(l) => write!(fmt, "列表({:?})", l.borrow()),
            Value::Tuple(t) => write!(fmt, "元组({:?})", t),
            Value::Dict(d) => write!(fmt, "字典({:?})", d.borrow().entries),
            Value::DictView(d, k) => {
                write!(fmt, "字典视图({}, {} 项)", k, d.borrow().len())
            }
            Value::Set(s) => write!(fmt, "集合({:?})", s.borrow().entries),
            Value::FrozenSet(s) => write!(fmt, "冻结集合({:?})", s),
            Value::Instance(i) => {
                write!(fmt, "实例<{}>", i.borrow().class.name.borrow())
            }
            Value::Type(t) => write!(fmt, "<类型 {}>", t.name.borrow()),
            Value::Function(func) => write!(fmt, "<函数 {}>", func.name),
            Value::Builtin(bf) => write!(fmt, "<内建函数 {}>", bf.name),
            Value::BoundMethod(m) => write!(fmt, "<方法 {:?}>", m.func),
            Value::Module(m) => write!(fmt, "<模块 {}>", m.borrow().name),
            Value::Iterator(i) => write!(fmt, "<迭代器 {:?}>", i.borrow().source),
            Value::Generator(g) => write!(
                fmt,
                "<生成器 {}{}>",
                g.borrow().name,
                if g.borrow().done { "（已结束）" } else { "" }
            ),
            Value::Future(f) => {
                if f.borrow().is_pending() {
                    write!(fmt, "<未来（等待中）>")
                } else {
                    write!(fmt, "<未来（已完成）>")
                }
            }
            Value::Slice { lower, upper, step } => write!(
                fmt,
                "切片({:?},{:?},{:?})",
                lower.as_deref(),
                upper.as_deref(),
                step.as_deref()
            ),
        }
    }
}


/// 去掉小数部分的尾随零（`1.50` → `1.5`），用于哈希与比较。
pub fn decimal_strip(value: i128, scale: u32) -> (i128, u32) {
    if value == 0 {
        return (0, 0);
    }
    let mut v = value;
    let mut s = scale;
    while s > 0 && v % 10 == 0 {
        v /= 10;
        s -= 1;
    }
    (v, s)
}

/// 比较两个十进制数的大小（按数值对齐后比较）。
pub fn decimal_cmp_parts(
    a: i128,
    sa: u32,
    b: i128,
    sb: u32,
) -> Option<std::cmp::Ordering> {
    let (x, y, _) = decimal_align(a, sa, b, sb)?;
    Some(x.cmp(&y))
}

/// 对齐两个十进制数到公共小数位数，返回 `(系数甲, 系数乙, 小数位数)`。
pub fn decimal_align(a: i128, sa: u32, b: i128, sb: u32) -> Option<(i128, i128, u32)> {
    let target = sa.max(sb);
    let x = decimal_rescale(a, sa, target)?;
    let y = decimal_rescale(b, sb, target)?;
    Some((x, y, target))
}

/// 把十进制数重新缩放到目标小数位数（只放大）。
pub fn decimal_rescale(value: i128, scale: u32, target: u32) -> Option<i128> {
    if target < scale {
        return None;
    }
    let mut v = value;
    let mut k = target - scale;
    while k > 0 {
        v = v.checked_mul(10)?;
        k -= 1;
    }
    Some(v)
}

/// 十进制数的文本形式（如 `1.5`、`-0.25`、`3`）。
pub fn decimal_to_string(value: i128, scale: u32) -> String {
    let neg = value < 0;
    let digits = value.unsigned_abs().to_string();
    let s = scale as usize;
    let body = if s == 0 {
        digits
    } else if digits.len() <= s {
        let mut out = String::from("0.");
        for _ in 0..(s - digits.len()) {
            out.push('0');
        }
        out.push_str(&digits);
        out
    } else {
        let split = digits.len() - s;
        format!("{}.{}", &digits[..split], &digits[split..])
    };
    if neg {
        format!("-{}", body)
    } else {
        body
    }
}

/// 解析十进制文本（支持 `1.5`、`-0.25`、`1e3`、`2.5E-2`）。
pub fn decimal_parse(text: &str) -> Option<(i128, u32)> {
    let t: String = text.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let mut it = t.chars().peekable();
    let mut neg = false;
    if it.peek() == Some(&'+') {
        it.next();
    } else if it.peek() == Some(&'-') {
        neg = true;
        it.next();
    }
    let mut digits = String::new();
    let mut scale: i32 = 0;
    let mut seen_dot = false;
    let mut seen_digit = false;
    while let Some(&c) = it.peek() {
        if c.is_ascii_digit() {
            digits.push(c);
            seen_digit = true;
            if seen_dot {
                scale += 1;
            }
            it.next();
        } else if c == '.' && !seen_dot {
            seen_dot = true;
            it.next();
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    if it.peek() == Some(&'e') || it.peek() == Some(&'E') {
        it.next();
        let mut eneg = false;
        if it.peek() == Some(&'+') {
            it.next();
        } else if it.peek() == Some(&'-') {
            eneg = true;
            it.next();
        }
        let mut exp: i32 = 0;
        let mut ed = false;
        while let Some(&c) = it.peek() {
            if let Some(d) = c.to_digit(10) {
                exp = exp.checked_mul(10)?.checked_add(d as i32)?;
                ed = true;
                it.next();
            } else {
                return None;
            }
        }
        if !ed {
            return None;
        }
        scale += if eneg { exp } else { -exp };
    }
    if it.next().is_some() {
        return None;
    }
    let mut coeff: i128 = 0;
    for c in digits.chars() {
        let d = c.to_digit(10)? as i128;
        coeff = coeff.checked_mul(10)?.checked_add(d)?;
    }
    if neg {
        coeff = -coeff;
    }
    if scale < 0 {
        let mut k = (-scale) as u32;
        while k > 0 {
            coeff = coeff.checked_mul(10)?;
            k -= 1;
        }
        scale = 0;
    }
    Some((coeff, scale as u32))
}

/// 部分应用函数（`functools.partial` 的简化版）。
///
/// 只支持位置参数；调用时把已绑定的参数拼在实参前面。
pub struct Partial {
    /// 被包装的可调用对象。
    pub func: Value,
    /// 已绑定的位置参数。
    pub args: Vec<Value>,
}
