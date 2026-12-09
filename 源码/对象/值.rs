//! 值与对象模型 —— 对应 CPython 的 `Include/对象.h`、`Objects/对象.c`。
//!
//! 设计取舍：
//! - **不使用引用计数 + 循环 GC**，改用 `Rc` + `RefCell`。这让实现复杂度
//!   下降一个量级；代价是暂时无法回收循环引用（`Rc` 泄漏）。循环 GC 列入
//!   路线图（对应 CPython 的 `Modules/gcmodule.c`）。
//! - 数值类型遵循 CPython 的**数值塔**语义：`真 == 1`、`1 == 1.0`，
//!   因此 `PartialEq` 与 `Hash` 需要跨数值类型统一。

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::字节码::代码对象;
use crate::错误::运行时错误;
use crate::类型对象::类型对象;

#[path = "值种类.rs"]
mod 值种类_定义;
pub use 值种类_定义::值种类;

/// 内建函数与内建方法的统一调用约定：**第一个实参是 `self`**。
///
/// 这与 Python 层 `__初始化__(self, ...)` 的约定一致，因此槽表里的
/// 每一项——无论是 C 层实现还是 Python 层重写——都能用同一条路径调用。
pub type 原生函数 = fn(&mut crate::虚拟机::虚拟机, Vec<值>) -> Result<值, 运行时错误>;

/// 内存视图对象：共享字节缓冲 + 可见区间 + 格式 + 形状。
///
/// 对应 CPython 的 `memoryview`：`format` 决定如何按元素解释字节（如 `H`、
/// `>i`），`shape` 为形状（空表示一维、长度由 `nbytes / itemsize` 得到）。
#[derive(Clone, Debug)]
pub struct 内存视图对象 {
    pub 缓冲: Rc<RefCell<Vec<u8>>>,
    pub 偏移: usize,
    /// 元素总数 × itemsize（形状各维乘积 × 元素大小）。
    pub 字节数: usize,
    pub 格式: Rc<str>,
    pub 项大小: usize,
    pub 形状: Vec<usize>,
    /// 每一维前进一个元素跨过的字节数（可为负）。
    pub 步长: Vec<isize>,
    /// 是否可写：由不可变字节串创建的视图为只读（与 CPython 一致）。
    pub 可写: bool,
}

impl 内存视图对象 {
    /// 字节视图（格式 `B`、一维、连续）。
    pub fn 新建(缓冲区: Rc<RefCell<Vec<u8>>>, 偏移2: usize, 字节数2: usize) -> Self {
        内存视图对象 {
            缓冲: 缓冲区,
            偏移: 偏移2,
            字节数: 字节数2,
            格式: Rc::from("B"),
            项大小: 1,
            形状: vec![字节数2],
            步长: vec![1],
            可写: true,
        }
    }

    /// 按 C 顺序排布的连续视图（`转换` 用）。
    pub fn 连续(
        缓冲区: Rc<RefCell<Vec<u8>>>,
        偏移2: usize,
        format: Rc<str>,
        itemsize: usize,
        形状2: Vec<usize>,
    ) -> Self {
        let 合计: usize = 形状2.iter().product();
        let 字节数2 = 合计 * itemsize;
        let mut 跨距集 = vec![0isize; 形状2.len().max(1)];
        let mut 累加器 = itemsize as isize;
        for i in (0..形状2.len()).rev() {
            跨距集[i] = 累加器;
            累加器 *= 形状2[i] as isize;
        }
        let 形状2 = if 形状2.is_empty() { vec![合计] } else { 形状2 };
        内存视图对象 {
            缓冲: 缓冲区,
            偏移: 偏移2,
            字节数: 字节数2,
            格式: format,
            项大小: itemsize,
            形状: 形状2,
            步长: 跨距集,
            可写: true,
        }
    }

    fn 小端(&self) -> bool {
        !(self.格式.starts_with('>') || self.格式.starts_with('!'))
    }

    fn 格式字符(&self) -> char {
        self.格式.chars().last().unwrap_or('B')
    }

    /// 第一维长度（`len(memoryview)`）。
    pub fn 长度(&self) -> usize {
        self.形状.first().copied().unwrap_or(0)
    }

    /// 元素总数（形状各维乘积）。
    pub fn 元素个数(&self) -> usize {
        let n: usize = self.形状.iter().product();
        n.max(self.长度())
    }

    /// 第 `i` 个元素的**物理字节偏移**（第一维上按 stride 前进）。
    fn 字节位置(&self, i: usize) -> usize {
        let 跨距值 = self.步长.first().copied().unwrap_or(1);
        (self.偏移 as isize + i as isize * 跨距值).max(0) as usize
    }

    /// 解出第 `i` 个元素。
    pub fn 解码(&self, i: usize) -> Option<值> {
        if i >= self.长度() {
            return None;
        }
        self.在位置解码(self.字节位置(i))
    }

    /// 解出第一个维度（不看形状，供 `转列表`/迭代使用）。
    pub fn 解码元素(&self, i: usize) -> Option<值> {
        if i >= self.长度() {
            return None;
        }
        self.在位置解码(self.字节位置(i))
    }

    fn 在位置解码(&self, 起点: usize) -> Option<值> {
        let 结束 = 起点 + self.项大小;
        if 结束 > self.缓冲.borrow().len() {
            return None;
        }
        let 缓冲区 = self.缓冲.borrow();
        let 小于等于值 = self.小端();
        let b = |k: usize| 缓冲区[起点 + k];
        Some(match (self.格式字符(), self.项大小) {
            ('b', 1) => 值::整数(b(0) as i8 as i64),
            ('B', 1) | ('c', 1) => 值::整数(b(0) as i64),
            ('h', 2) => 值::整数(if 小于等于值 {
                i16::from_le_bytes([b(0), b(1)]) as i64
            } else {
                i16::from_be_bytes([b(0), b(1)]) as i64
            }),
            ('H', 2) => 值::整数(if 小于等于值 {
                u16::from_le_bytes([b(0), b(1)]) as i64
            } else {
                u16::from_be_bytes([b(0), b(1)]) as i64
            }),
            ('i' | 'l', 4) => 值::整数(if 小于等于值 {
                i32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64
            } else {
                i32::from_be_bytes([b(0), b(1), b(2), b(3)]) as i64
            }),
            ('I' | 'L', 4) => 值::整数(if 小于等于值 {
                u32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64
            } else {
                u32::from_be_bytes([b(0), b(1), b(2), b(3)]) as i64
            }),
            ('q', 8) => 值::整数(if 小于等于值 {
                i64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            } else {
                i64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            }),
            ('Q', 8) => 值::整数(if 小于等于值 {
                u64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)]) as i64
            } else {
                u64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)]) as i64
            }),
            ('f', 4) => 值::浮点(if 小于等于值 {
                f32::from_le_bytes([b(0), b(1), b(2), b(3)]) as f64
            } else {
                f32::from_be_bytes([b(0), b(1), b(2), b(3)]) as f64
            }),
            ('d', 8) => 值::浮点(if 小于等于值 {
                f64::from_le_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            } else {
                f64::from_be_bytes([b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7)])
            }),
            _ => return None,
        })
    }

    /// 把 `v` 写进第 `i` 个元素。
    pub fn 编码(&self, i: usize, v: &值) -> bool {
        if i >= self.长度() {
            return false;
        }
        self.在位置编码(self.字节位置(i), v)
    }

    fn 在位置编码(&self, 起点: usize, v: &值) -> bool {
        let 结束 = 起点 + self.项大小;
        if 结束 > self.缓冲.borrow().len() {
            return false;
        }
        let 小于等于值 = self.小端();
        let n = match v.取整数() {
            Some(n) => n,
            None => match v {
                值::浮点(f) => {
                    let mut 缓冲区 = self.缓冲.borrow_mut();
                    if self.格式字符() == 'f' && self.项大小 == 4 {
                        let b = (*f as f32).to_le_bytes();
                        if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&b[..4]); } else { 缓冲区[起点..结束].copy_from_slice(&(*f as f32).to_be_bytes()[..4]); }
                    } else if self.格式字符() == 'd' && self.项大小 == 8 {
                        if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&f.to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&f.to_be_bytes()); }
                    } else {
                        return false;
                    }
                    return true;
                }
                _ => return false,
            },
        };
        let mut 缓冲区 = self.缓冲.borrow_mut();
        match (self.格式字符(), self.项大小) {
            ('b', 1) | ('B', 1) | ('c', 1) => 缓冲区[起点] = n as u8,
            ('h', 2) => { let b = (n as i16).to_le_bytes(); if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&b); } else { 缓冲区[起点..结束].copy_from_slice(&(n as i16).to_be_bytes()); } }
            ('H', 2) => { if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&(n as u16).to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&(n as u16).to_be_bytes()); } }
            ('i' | 'l', 4) => { if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&(n as i32).to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&(n as i32).to_be_bytes()); } }
            ('I' | 'L', 4) => { if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&(n as u32).to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&(n as u32).to_be_bytes()); } }
            ('q', 8) => { if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&n.to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&n.to_be_bytes()); } }
            ('Q', 8) => { if 小于等于值 { 缓冲区[起点..结束].copy_from_slice(&(n as u64).to_le_bytes()); } else { 缓冲区[起点..结束].copy_from_slice(&(n as u64).to_be_bytes()); } }
            _ => return false,
        }
        true
    }

    /// 取第 `i` 个一维子视图（多维下标用）。
    pub fn 子视图(&self, i: usize) -> 内存视图对象 {
        let 跨距值 = self.步长.first().copied().unwrap_or(1);
        let 偏移2 = (self.偏移 as isize + i as isize * 跨距值).max(0) as usize;
        let 形状2 = if self.形状.len() > 1 { self.形状[1..].to_vec() } else { vec![1] };
        let 跨距集 = if self.步长.len() > 1 { self.步长[1..].to_vec() } else { vec![self.项大小 as isize] };
        let 字节数2 = 形状2.iter().product::<usize>() * self.项大小;
        内存视图对象 {
            缓冲: self.缓冲.clone(),
            偏移: 偏移2,
            字节数: 字节数2,
            格式: self.格式.clone(),
            项大小: self.项大小,
            形状: 形状2,
            步长: 跨距集,
            可写: self.可写,
        }
    }

    /// 对第一维做切片（`step` 可为负），产生带 stride 的新视图。
    pub fn 首维切片(&self, 起点: usize, 停止值: isize, step: isize) -> 内存视图对象 {
        let 跨距零 = self.步长.first().copied().unwrap_or(1);
        let 偏移2 = (self.偏移 as isize + 起点 as isize * 跨距零).max(0) as usize;
        let mut 形状2 = self.形状.clone();
        if 形状2.is_empty() {
            形状2.push(0);
        }
        let mut 计数 = 0usize;
        if step > 0 {
            let mut i = 起点 as isize;
            while i < 停止值 {
                计数 += 1;
                i += step;
            }
        } else if step < 0 {
            let mut i = 起点 as isize;
            while i > 停止值 {
                计数 += 1;
                i += step;
            }
        }
        形状2[0] = 计数;
        let mut 跨距集 = self.步长.clone();
        if 跨距集.is_empty() {
            跨距集.push(self.项大小 as isize);
        }
        跨距集[0] *= step;
        let 字节数2 = 形状2.iter().product::<usize>() * self.项大小;
        内存视图对象 {
            缓冲: self.缓冲.clone(),
            偏移: 偏移2,
            字节数: 字节数2,
            格式: self.格式.clone(),
            项大小: self.项大小,
            形状: 形状2,
            步长: 跨距集,
            可写: self.可写,
        }
    }

    /// 转成嵌套列表（与 `tolist()` 一致）。
    pub fn 转列表(&self) -> 值 {
        if self.形状.len() <= 1 {
            let mut 项目 = Vec::with_capacity(self.长度());
            for i in 0..self.长度() {
                if let Some(v) = self.解码(i) {
                    项目.push(v);
                }
            }
            return 值::列表(Rc::new(RefCell::new(项目)));
        }
        let mut 项目 = Vec::with_capacity(self.形状[0]);
        for i in 0..self.形状[0] {
            项目.push(self.子视图(i).转列表());
        }
        值::列表(Rc::new(RefCell::new(项目)))
    }

    /// 按元素顺序收集原始字节（非连续视图会逐元素收集）。
    pub fn 转字节串(&self) -> Vec<u8> {
        let mut 输出 = Vec::with_capacity(self.字节数);
        if self.形状.len() <= 1 {
            let 缓冲区 = self.缓冲.borrow();
            for i in 0..self.长度() {
                let s = self.字节位置(i);
                输出.extend_from_slice(&缓冲区[s..s + self.项大小]);
            }
        } else {
            for i in 0..self.形状[0] {
                输出.extend(self.子视图(i).转字节串());
            }
        }
        输出
    }
}


/// 集合的存储：保序的条目表 + 哈希索引（成员判断 O(1)）。
pub struct 集合值 {
    pub 条目: Vec<值>,
    pub 索引: std::collections::HashSet<值>,
}

impl std::fmt::Debug for 集合值 {
    fn fmt(&self, 格式: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        格式
            .debug_struct("集合值")
            .field("条目", &self.条目)
            .finish()
    }
}

impl Default for 集合值 {
    fn default() -> Self {
        集合值 {
            条目: Vec::new(),
            索引: std::collections::HashSet::new(),
        }
    }
}

impl 集合值 {
    pub fn 新建() -> Self {
        Self::default()
    }
    pub fn 从向量(项目: Vec<值>) -> Self {
        let mut s = Self::新建();
        for v in 项目 {
            s.插入(v);
        }
        s
    }
    pub fn 插入(&mut self, v: 值) -> bool {
        if self.索引.insert(v.clone()) {
            self.条目.push(v);
            true
        } else {
            false
        }
    }
    pub fn 移除(&mut self, v: &值) -> Option<值> {
        if self.索引.remove(v) {
            if let Some(i) = self.条目.iter().position(|x| x == v) {
                return Some(self.条目.remove(i));
            }
        }
        None
    }
    pub fn 丢弃(&mut self, v: &值) -> bool {
        self.移除(v).is_some()
    }
    pub fn 包含(&self, v: &值) -> bool {
        self.索引.contains(v)
    }
    pub fn 长度(&self) -> usize {
        self.条目.len()
    }
    pub fn 为空(&self) -> bool {
        self.条目.is_empty()
    }
    pub fn 迭代(&self) -> std::slice::Iter<'_, 值> {
        self.条目.iter()
    }
    pub fn 转向量(&self) -> Vec<值> {
        self.条目.clone()
    }
    pub fn 清空(&mut self) {
        self.条目.clear();
        self.索引.clear();
    }
    pub fn 弹出元素(&mut self) -> Option<值> {
        let v = self.条目.pop()?;
        self.索引.remove(&v);
        Some(v)
    }
    pub fn 替换(&mut self, 项目: Vec<值>) {
        self.清空();
        for v in 项目 {
            self.插入(v);
        }
    }
    pub fn 保留<F: FnMut(&值) -> bool>(&mut self, mut f: F) {
        let mut new = Vec::with_capacity(self.条目.len());
        for v in self.条目.drain(..) {
            if f(&v) {
                new.push(v);
            }
        }
        self.索引.clear();
        for v in &new {
            self.索引.insert(v.clone());
        }
        self.条目 = new;
    }
}

/// 运行期的值。
#[derive(Clone)]
pub enum 值 {
    /// `空` —— `None`。
    空,
    /// `未实现` —— 二元运算回退用的哨兵，对应 CPython 的 `NotImplemented`。
    未实现,
    /// 未绑定的局部变量（CPython 的 `UnboundLocalError` 哨兵）。
    未绑定,
    /// 布尔。
    布尔(bool),
    /// 整数。
    整数(i64),
    /// 任意精度整数（超出 64 位范围时使用）。
    ///
    /// 不变式：能被 `i64` 表示的数**永远**以 `Int` 形式存在，
    /// 所以 `大整数` 与 `Int` 之间只有「不相等」一种关系。
    大整数(Rc<crate::大整数::大整数>),
    /// 浮点数。
    浮点(f64),
    /// 复数（实部、虚部）。
    复数(f64, f64),
    /// 分数（已约分，`den > 0`）。
    分数(i64, i64),
    /// 十进制（系数, 小数位数）。
    十进制(i128, u32),
    /// 内存视图（共享字节缓冲、起始偏移、长度）。
    内存视图(Rc<内存视图对象>),
    /// 部分应用函数（`functools.partial`）。
    部分(Rc<部分函数对象>),
    /// 文本（不可变）。
    文本(Rc<str>),
    /// 字节串（不可变）。
    字节串(Rc<Vec<u8>>),
    /// 字节数组（可变，`bytearray`）。
    字节数组(Rc<RefCell<Vec<u8>>>),
    /// 列表（可变）。
    列表(Rc<RefCell<Vec<值>>>),
    /// 元组（不可变）。
    元组(Rc<Vec<值>>),
    /// 字典（可变，保持插入顺序）。
    字典(Rc<RefCell<字典>>),
    /// 字典视图（`d.键视图()` / `值视图` / `项视图`；第二项 0 键 1 值 2 项）。
    字典视图(Rc<RefCell<字典>>, u8),
    /// 集合（可变，保持插入顺序）。
    集合(Rc<RefCell<集合值>>),
    /// 冻结集合（不可变集合 `frozenset`）。
    冻结集合(Rc<Vec<值>>),
    /// 用户定义类的实例。
    实例(Rc<RefCell<实例>>),
    /// 类对象本身。
    类型(Rc<类型对象>),
    /// 函数。
    函数(Rc<函数对象>),
    /// 内建函数或内建方法。
    内建(Rc<内建函数对象>),
    /// C 扩展函数（窄 ABI）。
    扩展函数(Rc<扩展函数对象>),
    /// 绑定方法（方法 + 绑定的 `self`）。
    绑定方法(Rc<绑定方法对象>),
    /// 模块。
    模块(Rc<RefCell<模块对象>>),
    /// 迭代器。
    迭代器(Rc<RefCell<迭代器对象>>),
    /// 生成器对象（`让出` 产生的惰性序列）。
    生成器(Rc<RefCell<crate::虚拟机::生成器对象>>),
    /// 未来对象（`睡眠` 之类「还没完成的事情」，事件循环等它）。
    未来(Rc<RefCell<crate::事件循环::未来对象>>),
    /// 切片（`a[1:2]` 的下标部分）。
    切片 {
        /// 下界。
        下界: Option<Box<值>>,
        /// 上界。
        上界: Option<Box<值>>,
        /// 步长。
        step: Option<Box<值>>,
    },
}

/// 迭代器的数据来源。
#[derive(Debug)]
pub enum 迭代来源 {
    /// 序列：列表、元组等；列表迭代按索引读原表（CPython 语义：追加可见）。
    序列 {
        项目: Vec<值>,
        下标2: usize,
        活: Option<std::rc::Rc<std::cell::RefCell<Vec<值>>>>,
    },
    /// 整数区间。
    范围 { 当前值: i64, 结束: i64, step: i64 },
    /// 字典：产出键；带来源用于「迭代期间改变大小」检测。
    字典 {
        项目: Vec<值>,
        下标2: usize,
        来源: Option<std::rc::Rc<std::cell::RefCell<字典>>>,
        期望: usize,
    },
    /// 集合：产出元素；带来源用于「迭代期间改变大小」检测。
    集合 {
        项目: Vec<值>,
        下标2: usize,
        来源: Option<std::rc::Rc<std::cell::RefCell<集合值>>>,
        期望: usize,
    },
    /// 文本：产出字符。
    文本 { chars: Vec<char>, 下标2: usize },
    /// 自定义：走对象的 `__下一个__`。
    自定义 { 对象: 值 },
    /// 生成器：每次迭代都恢复它的帧。
    生成器 { 值: 值 },
}

/// 迭代器对象。
#[derive(Debug)]
pub struct 迭代器对象 {
    /// 数据来源。
    pub 来源: 迭代来源,
}

/// 用户定义类的实例。
#[derive(Debug)]
pub struct 实例 {
    /// 所属类。
    pub 所属类: Rc<类型对象>,
    /// 实例属性字典，对应 CPython 的 `tp_dictoffset` 指向的 `__dict__`。
    pub 字典字段: RefCell<HashMap<String, 值>>,
    /// 内建基类的存储（继承自 列表/文本/字典/集合 时使用）。
    ///
    /// CPython 里内建类型的子类通过 `tp_basicsize` 共享基类布局；
    /// 这里改为显式携带一份基类数据，语义等价但省去了布局计算。
    pub 载荷: RefCell<Option<值>>,
}

/// 函数对象。
#[derive(Debug)]
pub struct 函数对象 {
    /// 函数名。
    pub 名称: String,
    /// 限定名（`类.方法`）。
    pub 限定名: String,
    /// 编译产物。
    pub 代码: Rc<代码对象>,
    /// 定义处的全局命名空间。
    pub 全局变量表: Rc<RefCell<HashMap<String, 值>>>,
    /// 闭包捕获的自由变量单元（对应 CPython 的 cell 数组）。
    pub 闭包: Vec<Rc<RefCell<值>>>,
    /// 位置参数默认值。
    pub 默认值: Vec<值>,
    /// 仅关键字参数的默认值。
    pub 关键字默认值: Vec<(String, 值)>,
    /// 文档字符串。
    pub 文档: Option<String>,
}

/// 绑定方法。
#[derive(Debug)]
pub struct 绑定方法对象 {
    /// 被绑定的函数或内建方法。
    pub 函数值: 值,
    /// 绑定的 `self`。
    pub 自身对象: 值,
}

/// 内建函数 / 内建方法 —— 对应 CPython 的 `PyCFunction`。
///
/// 内建方法与普通函数共用同一个调用约定：**第一个实参是 `self`**。
/// 这样类型字典里注册的方法与 Python 层定义的 `__初始化__(self, ...)`
/// 走完全相同的调用路径，槽表分派不必区分两者。
#[derive(Debug)]
pub struct 内建函数对象 {
    /// 中文名字，例如 `大写`。
    pub 名称: String,
    /// 英文名字（用于对照与英文名兼容），可为空串。
    pub 英文名: String,
    /// 实现。
    pub 函数值: 原生函数,
    /// 文档字符串。
    pub 文档: Option<String>,
}

/// C 扩展函数（窄 ABI v1，见 架构/契约/窄ABI-v1.md）。
pub struct 扩展函数对象 {
    /// 所属模块的中文名（诊断用）。
    pub 模块: String,
    /// 中文名。
    pub 中文名: String,
    /// 英文名（可为空）。
    pub 英文名: String,
    /// 最少实参个数。
    pub 最少: u32,
    /// 最多实参个数（`u32::MAX` 表示不限）。
    pub 最多: u32,
    /// C 侧的调用函数。
    pub 调用: crate::窄接口::扩展调用指针,
}

impl 内建函数对象 {
    pub fn 新建(名称: &str, en_name: &str, 函数: 原生函数, doc: &str) -> Rc<内建函数对象> {
        Rc::new(内建函数对象 {
            名称: 名称.to_string(),
            英文名: en_name.to_string(),
            函数值: 函数,
            文档: Some(doc.to_string()),
        })
    }
}

/// 模块对象。
#[derive(Debug)]
pub struct 模块对象 {
    /// 模块名。
    pub 名称: String,
    /// 模块命名空间：**只放中文名**（用户可见的名字）。
    pub 字典字段: RefCell<HashMap<String, 值>>,
    /// 英文别名表：`英文名 → 中文名`。
    ///
    /// 英文名不再进入命名空间（所以 `属性列表(模块)` 只列中文名），
    /// 但仍然可以按英文名取到值——用于兼容第三方 Python 代码。
    pub 英文别名: RefCell<HashMap<String, String>>,
}

/// 保持插入顺序的字典。
///
/// CPython 3.7+ 的字典保证插入顺序，这里用「哈希表 + 顺序表」复刻：
/// 查找走哈希表，遍历走顺序表。
#[derive(Default, Debug)]
pub struct 字典 {
    pub(crate) 条目: Vec<(值, 值)>,
    索引: HashMap<值, usize>,
}

impl 字典 {
    pub fn 新建() -> Self {
        字典::default()
    }

    pub fn 长度(&self) -> usize {
        self.条目.len()
    }

    pub fn 为空(&self) -> bool {
        self.条目.is_empty()
    }

    pub fn 取(&self, key: &值) -> Option<&值> {
        self.索引.get(key).map(|&i| &self.条目[i].1)
    }

    pub fn 有键(&self, key: &值) -> bool {
        self.索引.contains_key(key)
    }

    /// 插入或覆盖。返回 `true` 表示是新键。
    pub fn 插入(&mut self, key: 值, 值: 值) -> bool {
        match self.索引.get(&key) {
            Some(&i) => {
                self.条目[i].1 = 值;
                false
            }
            None => {
                self.索引.insert(key.clone(), self.条目.len());
                self.条目.push((key, 值));
                true
            }
        }
    }

    /// 删除。返回被删除的值。
    pub fn 移除(&mut self, key: &值) -> Option<值> {
        let i = self.索引.remove(key)?;
        let (_, v) = self.条目.remove(i);
        // 删除后所有后续下标前移，重建索引。
        self.索引.clear();
        for (n, (k, _)) in self.条目.iter().enumerate() {
            self.索引.insert(k.clone(), n);
        }
        Some(v)
    }

    pub fn 清空(&mut self) {
        self.条目.clear();
        self.索引.clear();
    }

    pub fn 键(&self) -> Vec<值> {
        self.条目.iter().map(|(k, _)| k.clone()).collect()
    }

    pub fn 值(&self) -> Vec<值> {
        self.条目.iter().map(|(_, v)| v.clone()).collect()
    }

    pub fn 项(&self) -> Vec<(值, 值)> {
        self.条目.clone()
    }
}

impl 值 {

    // —— 带垃圾回收登记的构造器 ——
    //
    // 所有**新分配**的容器都必须走这四个函数，否则循环垃圾收集器看不到它，
    // 环状引用就漏了。读代码时看到 `值::列表(Rc::new(...))` 直接新建的，
    // 一律应当改写成 `值::new_list(...)`。

    /// 新建列表（会登记进垃圾回收器）。
    pub fn 新建列表(项目: Vec<值>) -> 值 {
        let rc = Rc::new(RefCell::new(项目));
        crate::回收器::登记列表(&rc);
        值::列表(rc)
    }

    /// 新建集合（会登记进垃圾回收器）。
    pub fn 新建集合(项目: Vec<值>) -> 值 {
        let rc = Rc::new(RefCell::new(集合值::从向量(项目)));
        crate::回收器::登记集合(&rc);
        值::集合(rc)
    }

    /// 新建字典（会登记进垃圾回收器）。
    pub fn 新建字典(d: 字典) -> 值 {
        let rc = Rc::new(RefCell::new(d));
        crate::回收器::登记字典(&rc);
        值::字典(rc)
    }

    /// 造一个实例并直接带上初始字段（描述符、super 这类内建对象用）。
    pub fn 新建实例带字典(
        类值: &Rc<类型对象>,
        字典: std::collections::HashMap<String, 值>,
    ) -> 值 {
        值::新建实例(实例 {
            所属类: 类值.clone(),
            字典字段: std::cell::RefCell::new(字典),
            载荷: std::cell::RefCell::new(None),
        })
    }

    /// 新建实例（会登记进垃圾回收器）。
    pub fn 新建实例(i: 实例) -> 值 {
        let rc = Rc::new(RefCell::new(i));
        crate::回收器::登记实例(&rc);
        值::实例(rc)
    }
    /// 真值判定，对应 CPython 的 `PyObject_IsTrue`。
    pub fn 为真(&self) -> bool {
        match self {
            值::空 => false,
            值::未实现 => true,
            值::布尔(b) => *b,
            值::整数(i) => *i != 0,
            值::大整数(b) => !b.是否为零(),
            值::浮点(f) => *f != 0.0,
            值::复数(re, im) => *re != 0.0 || *im != 0.0,
            值::分数(num, _) => *num != 0,
            值::十进制(v, _) => *v != 0,
            值::内存视图(m) => m.字节数 != 0,
            值::文本(s) => !s.is_empty(),
            值::字节串(b) => !b.is_empty(),
            值::字节数组(b) => !b.borrow().is_empty(),
            值::列表(l) => !l.borrow().is_empty(),
            值::元组(t) => !t.is_empty(),
            值::字典(d) => !d.borrow().为空(),
            值::字典视图(d, _) => !d.borrow().为空(),
            值::集合(s) => !s.borrow().为空(),
            值::冻结集合(s) => !s.is_empty(),
            // 自定义对象的真值由 `__布尔__` 槽决定；这里拿不到虚拟机，
            // 交由 `虚拟机::虚拟机::is_truthy` 处理，此处只做保守判断。
            值::实例(_) => true,
            _ => true,
        }
    }

    /// 中文类型名，对应 `类型(x).__名称__`。
    pub fn 类型名(&self) -> &'static str {
        match self {
            值::空 => "空值",
            值::未实现 => "未实现",
            值::未绑定 => "未绑定",
            值::布尔(_) => "布尔值",
            值::整数(_) => "整数",
            值::大整数(_) => "整数",
            值::浮点(_) => "浮点数",
            值::复数(_, _) => "复数",
            值::分数(_, _) => "分数",
            值::十进制(_, _) => "十进制",
            值::内存视图(_) => "内存视图",
            值::部分(_) => "部分函数",
            值::文本(_) => "文本",
            值::字节串(_) => "字节串",
            值::字节数组(_) => "字节数组",
            值::列表(_) => "列表",
            值::元组(_) => "元组",
            值::字典(_) => "字典",
            值::字典视图(_, 0) => "字典键视图",
            值::字典视图(_, 1) => "字典值视图",
            值::字典视图(_, _) => "字典项视图",
            值::集合(_) => "集合",
            值::冻结集合(_) => "冻结集合",
            值::实例(_) => "对象",
            值::类型(_) => "类型",
            值::函数(_) => "函数",
            值::内建(_) => "内建函数",
    值::扩展函数(_) => "扩展函数",
            值::绑定方法(_) => "方法",
            值::模块(_) => "模块",
            值::迭代器(_) => "迭代器",
            值::生成器(g) => {
                if g.borrow().是协程 {
                    "协程"
                } else {
                    "生成器"
                }
            }
            值::未来(_) => "未来",
            值::切片 { .. } => "切片",
        }
    }

    /// 取文本内容。
    pub fn as_str(&self) -> Option<&str> {
        match self {
            值::文本(s) => Some(s.as_ref()),
            _ => None,
        }
    }

    /// 用任意精度整数造一个数值：能塞进 `i64` 就退回 `Int`。
    pub fn 自动整数(v: crate::大整数::大整数) -> 值 {
        match v.到_i64() {
            Some(i) => 值::整数(i),
            None => 值::大整数(Rc::new(v)),
        }
    }

    /// 取这个值的任意精度整数形式（布尔按 0/1）；不是整数则返回 `None`。
    pub fn 大整数值(&self) -> Option<crate::大整数::大整数> {
        match self {
            值::布尔(b) => Some(crate::大整数::大整数::从_i64(*b as i64)),
            值::整数(i) => Some(crate::大整数::大整数::从_i64(*i)),
            值::大整数(b) => Some((**b).clone()),
            _ => None,
        }
    }

    /// 取整数值（布尔按 0/1）。
    pub fn 取整数(&self) -> Option<i64> {
        match self {
            值::布尔(b) => Some(*b as i64),
            值::整数(i) => Some(*i),
            _ => None,
        }
    }

    /// 数值塔：整数与浮点数互转。
    pub fn 取数值(&self) -> Option<数值> {
        match self {
            值::布尔(b) => Some(数值::整数(*b as i64)),
            值::整数(i) => Some(数值::整数(*i)),
            值::浮点(f) => Some(数值::浮点(*f)),
            _ => None,
        }
    }

    /// 是否为可哈希值（能否作为字典键）。
    pub fn 可哈希(&self) -> bool {
        !matches!(
            self,
            值::列表(_) | 值::字典(_) | 值::字典视图(_, _) | 值::集合(_) | 值::实例(_)
        )
    }
}


/// 字典视图的内容：0 键、1 值、2 （键, 值）元组。
pub fn 字典视图项目(d: &Rc<RefCell<字典>>, 种类2: u8) -> Vec<值> {
    let d = d.borrow();
    match 种类2 {
        0 => d.键(),
        1 => d.值(),
        _ => d
            .项()
            .into_iter()
            .map(|(k, v)| 值::元组(Rc::new(vec![k, v])))
            .collect(),
    }
}

/// 数值：整数或浮点数。
#[derive(Clone, Copy, Debug)]
pub enum 数值 {
    整数(i64),
    浮点(f64),
}

impl 数值 {
    pub fn 取浮点(&self) -> f64 {
        match self {
            数值::整数(i) => *i as f64,
            数值::浮点(f) => *f,
        }
    }

    pub fn 是整数值(&self) -> bool {
        matches!(self, 数值::整数(_))
    }

    /// 取整数值（浮点数截断）。
    pub fn 取整数(&self) -> i64 {
        match self {
            数值::整数(i) => *i,
            数值::浮点(f) => *f as i64,
        }
    }
}

/// 数值相等：跨类型统一（`1 == 1.0 == 真`）。
fn 数值相等(a: &值, b: &值) -> bool {
    match (a, b) {
        (值::布尔(x), 值::布尔(y)) => x == y,
        (值::布尔(x), 值::整数(y)) => (*x as i64) == *y,
        (值::整数(x), 值::布尔(y)) => *x == (*y as i64),
        (值::整数(x), 值::整数(y)) => x == y,
        (值::浮点(x), 值::浮点(y)) => x == y,
        (值::整数(x), 值::浮点(y)) => (*x as f64) == *y,
        (值::浮点(x), 值::整数(y)) => *x == (*y as f64),
        _ => false,
    }
}

impl PartialEq for 值 {
    fn eq(&self, 其他: &Self) -> bool {
        // 任意精度整数：与自身精确比较；按不变式不会与 `Int`/`Bool` 相等；
        // 与浮点数按 `到_f64` 比较（超过 53 位有效位时是已知偏差）。
        match (self, 其他) {
            (值::大整数(a), 值::大整数(b)) => return a == b,
            (值::大整数(a), 值::浮点(f)) | (值::浮点(f), 值::大整数(a)) => {
                return a.到_f64() == *f;
            }
            (值::大整数(_), _) | (_, 值::大整数(_)) => return false,
            _ => {}
        }
        match (self, 其他) {
            (值::空, 值::空) => true,
            (值::未实现, 值::未实现) => true,
            _ if matches!(
                (self, 其他),
                (值::布尔(_), 值::布尔(_))
                    | (值::布尔(_), 值::整数(_))
                    | (值::整数(_), 值::布尔(_))
                    | (值::整数(_), 值::整数(_))
                    | (值::浮点(_), 值::浮点(_))
                    | (值::整数(_), 值::浮点(_))
                    | (值::浮点(_), 值::整数(_))
            ) => 数值相等(self, 其他),
            (值::文本(a), 值::文本(b)) => a == b,
            (值::复数(re, im), 值::复数(re2, im2)) => re == re2 && im == im2,
            (值::复数(re, im), 值::浮点(f)) | (值::浮点(f), 值::复数(re, im)) => {
                *im == 0.0 && *re == *f
            }
            (值::复数(re, im), 值::整数(i)) | (值::整数(i), 值::复数(re, im)) => {
                *im == 0.0 && *re == *i as f64
            }
            (值::复数(re, im), 值::布尔(b)) | (值::布尔(b), 值::复数(re, im)) => {
                *im == 0.0 && *re == (*b as i64) as f64
            }
            (值::分数(a, b), 值::分数(c, d)) => a == c && b == d,
            (值::分数(a, b), 值::整数(i)) | (值::整数(i), 值::分数(a, b)) => {
                *b == 1 && *a == *i
            }
            (值::分数(a, b), 值::布尔(v)) | (值::布尔(v), 值::分数(a, b)) => {
                *b == 1 && *a == (*v as i64)
            }
            (值::十进制(a, 起始值), 值::十进制(b, 字符串缓冲)) => {
                crate::值模块::十进制比较部分(*a, *起始值, *b, *字符串缓冲) == Some(std::cmp::Ordering::Equal)
            }
            (值::内存视图(a), 值::内存视图(b)) => {
                Rc::ptr_eq(&a.缓冲, &b.缓冲)
                    && a.偏移 == b.偏移
                    && a.字节数 == b.字节数
                    && a.格式 == b.格式
                    && a.形状 == b.形状
            }
            (值::部分(a), 值::部分(b)) => Rc::ptr_eq(a, b),
            (值::字节串(a), 值::字节串(b)) => a == b,
            (值::字节数组(a), 值::字节数组(b)) => Rc::ptr_eq(a, b),
            (值::字节串(a), 值::字节数组(b)) | (值::字节数组(b), 值::字节串(a)) => {
                a.as_slice() == b.borrow().as_slice()
            }
            (值::列表(a), 值::列表(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y)
            }
            (值::元组(a), 值::元组(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y)
            }
            (值::字典(a), 值::字典(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.长度() == b.长度()
                    && a.条目
                        .iter()
                        .all(|(k, v)| b.取(k).map(|o| o == v).unwrap_or(false))
            }
            (值::集合(a), 值::集合(b)) => {
                let (a, b) = (a.borrow(), b.borrow());
                a.长度() == b.长度() && a.迭代().all(|x| b.包含(x))
            }
            // 字典视图：同类视图按内容（顺序无关）比较；键视图与集合/冻结集合也按内容比。
            (值::字典视图(a, ka), 值::字典视图(b, kb)) => {
                if ka != kb {
                    return false;
                }
                let (可变参数, 变参值) = (字典视图项目(a, *ka), 字典视图项目(b, *kb));
                可变参数.len() == 变参值.len() && 可变参数.iter().all(|x| 变参值.iter().any(|y| x == y))
            }
            (值::字典视图(a, 0), 值::集合(s)) | (值::集合(s), 值::字典视图(a, 0)) => {
                let 可变参数 = 字典视图项目(a, 0);
                let 变参值 = s.borrow();
                可变参数.len() == 变参值.长度() && 可变参数.iter().all(|x| 变参值.包含(x))
            }
            (值::字典视图(a, 0), 值::冻结集合(s)) | (值::冻结集合(s), 值::字典视图(a, 0)) => {
                let 可变参数 = 字典视图项目(a, 0);
                可变参数.len() == s.len() && 可变参数.iter().all(|x| s.contains(x))
            }
            (值::冻结集合(a), 值::冻结集合(b)) => {
                a.len() == b.len() && a.iter().all(|x| b.contains(x))
            }
            (值::实例(a), 值::实例(b)) => Rc::ptr_eq(a, b),
            (值::类型(a), 值::类型(b)) => Rc::ptr_eq(a, b),
            (值::函数(a), 值::函数(b)) => Rc::ptr_eq(a, b),
            (值::内建(a), 值::内建(b)) => Rc::ptr_eq(a, b),
        (值::扩展函数(a), 值::扩展函数(b)) => Rc::ptr_eq(a, b),
            (值::绑定方法(a), 值::绑定方法(b)) => Rc::ptr_eq(a, b),
            (值::模块(a), 值::模块(b)) => Rc::ptr_eq(a, b),
            (值::迭代器(a), 值::迭代器(b)) => Rc::ptr_eq(a, b),
            (值::生成器(a), 值::生成器(b)) => Rc::ptr_eq(a, b),
            (值::未来(a), 值::未来(b)) => Rc::ptr_eq(a, b),
            (值::切片 { 下界: l1, 上界: u1, step: s1 }, 值::切片 { 下界: l2, 上界: u2, step: s2 }) => {
                let 选项值相等值 = |a: &Option<Box<值>>, b: &Option<Box<值>>| match (a, b) {
                    (None, None) => true,
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                };
                选项值相等值(l1, l2) && 选项值相等值(u1, u2) && 选项值相等值(s1, s2)
            }
            _ => false,
        }
    }
}

impl Eq for 值 {}

impl Hash for 值 {
    fn hash<H: Hasher>(&self, 状态值: &mut H) {
        // 数值统一：整数 1、浮点 1.0、布尔 真 必须得到相同的哈希。
        match self {
            值::未绑定 => {
                状态值.write_u8(255);
            }
            值::布尔(b) => {
                状态值.write_u8(0);
                状态值.write_i64(*b as i64);
            }
            值::整数(i) => {
                状态值.write_u8(0);
                状态值.write_i64(*i);
            }
            值::大整数(b) => {
                // 标记 2 与整数的 0 区分开；因为超出 `i64` 的数永远不以 `Int` 存在，
                // 两者不可能代表同一个值，也就不需要哈希一致。
                状态值.write_u8(2);
                状态值.write_u8(b.负 as u8);
                for d in &b.位 {
                    状态值.write_u32(*d);
                }
            }
            值::浮点(f) => {
                状态值.write_u8(0);
                if f.fract() == 0.0 && f.is_finite() && *f >= i64::MIN as f64 && *f <= i64::MAX as f64
                {
                    状态值.write_i64(*f as i64);
                } else {
                    状态值.write_u64(f.to_bits());
                }
            }
            值::空 => {
                状态值.write_u8(1);
            }
            值::未实现 => {
                状态值.write_u8(2);
            }
            值::文本(s) => {
                状态值.write_u8(3);
                状态值.write(s.as_bytes());
            }
            值::字节串(b) => {
                状态值.write_u8(4);
                状态值.write(b);
            }
            值::字节数组(b) => {
                状态值.write_u8(17);
                状态值.write_usize(Rc::as_ptr(b) as usize);
            }
            值::复数(re, im) => {
                状态值.write_u8(19);
                状态值.write_u64(re.to_bits());
                状态值.write_u64(im.to_bits());
            }
            值::分数(数值实参, den) => {
                状态值.write_u8(20);
                状态值.write_i64(*数值实参);
                状态值.write_i64(*den);
            }
            值::十进制(v, s) => {
                状态值.write_u8(21);
                let (v, s) = 十进制去尾零(*v, *s);
                状态值.write_i128(v);
                状态值.write_u32(s);
            }
            值::内存视图(m) => {
                状态值.write_u8(22);
                状态值.write_usize(Rc::as_ptr(&m.缓冲) as usize);
                状态值.write_usize(m.偏移);
                状态值.write_usize(m.字节数);
            }
            值::部分(p) => {
                状态值.write_u8(23);
                状态值.write_usize(Rc::as_ptr(p) as usize);
            }
            值::元组(t) => {
                状态值.write_u8(5);
                状态值.write_usize(t.len());
                for v in t.iter() {
                    v.hash(状态值);
                }
            }
            值::列表(l) => {
                状态值.write_u8(6);
                状态值.write_usize(l.borrow().len());
            }
            值::字典(d) => {
                状态值.write_u8(7);
                状态值.write_usize(d.borrow().长度());
            }
            值::字典视图(d, k) => {
                状态值.write_u8(24);
                状态值.write_u8(*k);
                状态值.write_usize(d.borrow().长度());
            }
            值::集合(s) => {
                状态值.write_u8(8);
                状态值.write_usize(s.borrow().长度());
            }
            值::冻结集合(s) => {
                状态值.write_u8(18);
                状态值.write_usize(s.len());
                for v in s.iter() {
                    v.hash(状态值);
                }
            }
            值::实例(i) => {
                状态值.write_u8(9);
                状态值.write_usize(Rc::as_ptr(i) as usize);
            }
            值::类型(t) => {
                状态值.write_u8(10);
                状态值.write_usize(Rc::as_ptr(t) as usize);
            }
            值::函数(f) => {
                状态值.write_u8(11);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::扩展函数(f) => {
                状态值.write_u8(28);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::内建(f) => {
                状态值.write_u8(12);
                状态值.write_usize(Rc::as_ptr(f) as usize);
            }
            值::绑定方法(m) => {
                状态值.write_u8(13);
                状态值.write_usize(Rc::as_ptr(m) as usize);
            }
            值::模块(m) => {
                状态值.write_u8(14);
                状态值.write_usize(Rc::as_ptr(m) as usize);
            }
            值::生成器(g) => {
                std::ptr::hash(Rc::as_ptr(g), 状态值);
            }
            值::未来(f) => {
                状态值.write_u8(16);
                std::ptr::hash(Rc::as_ptr(f), 状态值);
            }
            值::迭代器(i) => {
                状态值.write_u8(15);
                状态值.write_usize(Rc::as_ptr(i) as usize);
            }
            值::切片 { .. } => {
                状态值.write_u8(16);
                状态值.write_u8(0);
            }
        }
    }
}

impl std::fmt::Debug for 值 {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            值::空 => write!(fmt, "空"),
            值::未实现 => write!(fmt, "未实现"),
            值::未绑定 => write!(fmt, "<未绑定>"),
            值::布尔(b) => write!(fmt, "{}", b),
            值::整数(i) => write!(fmt, "{}", i),
            值::大整数(b) => write!(fmt, "{}", b),
            值::浮点(x) => write!(fmt, "{}", x),
            值::复数(re, im) => write!(fmt, "复数({:?},{:?})", re, im),
            值::分数(num, den) => write!(fmt, "分数({}/{})", num, den),
            值::十进制(v, s) => write!(fmt, "十进制({:?}E-{})", v, s),
            值::内存视图(m) => {
                write!(fmt, "内存视图({}..{})", m.偏移, m.偏移 + m.字节数)
            }
            值::部分(p) => write!(fmt, "部分函数({:?}, {:?})", p.函数值, p.实参),
            值::文本(s) => write!(fmt, "{:?}", s),
            值::字节串(b) => write!(fmt, "{:?}", b),
            值::字节数组(b) => write!(fmt, "bytearray({:?})", b.borrow()),
            值::列表(l) => write!(fmt, "列表({:?})", l.borrow()),
            值::元组(t) => write!(fmt, "元组({:?})", t),
            值::字典(d) => write!(fmt, "字典({:?})", d.borrow().条目),
            值::字典视图(d, k) => {
                write!(fmt, "字典视图({}, {} 项)", k, d.borrow().长度())
            }
            值::集合(s) => write!(fmt, "集合({:?})", s.borrow().条目),
            值::冻结集合(s) => write!(fmt, "冻结集合({:?})", s),
            值::实例(i) => {
                write!(fmt, "实例<{}>", i.borrow().所属类.名称.borrow())
            }
            值::类型(t) => write!(fmt, "<类型 {}>", t.名称.borrow()),
            值::函数(函数) => write!(fmt, "<函数 {}>", 函数.名称),
            值::内建(bf) => write!(fmt, "<内建函数 {}>", bf.名称),
        值::扩展函数(f) => write!(fmt, "<扩展函数 {}>", f.中文名),
            值::绑定方法(m) => write!(fmt, "<方法 {:?}>", m.函数值),
            值::模块(m) => write!(fmt, "<模块 {}>", m.borrow().名称),
            值::迭代器(i) => write!(fmt, "<迭代器 {:?}>", i.borrow().来源),
            值::生成器(g) => write!(
                fmt,
                "<生成器 {}{}>",
                g.borrow().名称,
                if g.borrow().已完成 { "（已结束）" } else { "" }
            ),
            值::未来(f) => {
                if f.borrow().是待定() {
                    write!(fmt, "<未来（等待中）>")
                } else {
                    write!(fmt, "<未来（已完成）>")
                }
            }
            值::切片 { 下界, 上界, step } => {
                let 取 = |o: &Option<Box<值>>| match o {
                    Some(v) => match &**v {
                        值::空 => "空".to_string(),
                        其他 => format!("{:?}", 其他),
                    },
                    None => "空".to_string(),
                };
                write!(fmt, "切片({}, {}, {})", 取(下界), 取(上界), 取(step))
            }
        }
    }
}


/// 去掉小数部分的尾随零（`1.50` → `1.5`），用于哈希与比较。
pub fn 十进制去尾零(值: i128, 比例值: u32) -> (i128, u32) {
    if 值 == 0 {
        return (0, 0);
    }
    let mut v = 值;
    let mut s = 比例值;
    while s > 0 && v % 10 == 0 {
        v /= 10;
        s -= 1;
    }
    (v, s)
}

/// 比较两个十进制数的大小（按数值对齐后比较）。
pub fn 十进制比较部分(
    系数甲: i128,
    起始值: u32,
    系数乙: i128,
    字符串缓冲: u32,
) -> Option<std::cmp::Ordering> {
    let (x, y, _) = 十进制对齐(系数甲, 起始值, 系数乙, 字符串缓冲)?;
    Some(x.cmp(&y))
}

/// 对齐两个十进制数到公共小数位数，返回 `(系数甲, 系数乙, 小数位数)`。
pub fn 十进制对齐(a: i128, 起始值: u32, b: i128, 字符串缓冲: u32) -> Option<(i128, i128, u32)> {
    let 目标 = 起始值.max(字符串缓冲);
    let x = 十进制重标度(a, 起始值, 目标)?;
    let y = 十进制重标度(b, 字符串缓冲, 目标)?;
    Some((x, y, 目标))
}

/// 把十进制数重新缩放到目标小数位数（只放大）。
pub fn 十进制重标度(值: i128, 比例值: u32, 目标: u32) -> Option<i128> {
    if 目标 < 比例值 {
        return None;
    }
    let mut v = 值;
    let mut k = 目标 - 比例值;
    while k > 0 {
        v = v.checked_mul(10)?;
        k -= 1;
    }
    Some(v)
}

/// 十进制数的文本形式（如 `1.5`、`-0.25`、`3`）。
pub fn 十进制转文本(值: i128, 比例值: u32) -> String {
    let 负值 = 值 < 0;
    let 数字集 = 值.unsigned_abs().to_string();
    let s = 比例值 as usize;
    let 主体 = if s == 0 {
        数字集
    } else if 数字集.len() <= s {
        let mut 输出 = String::from("0.");
        for _ in 0..(s - 数字集.len()) {
            输出.push('0');
        }
        输出.push_str(&数字集);
        输出
    } else {
        let 分割值 = 数字集.len() - s;
        format!("{}.{}", &数字集[..分割值], &数字集[分割值..])
    };
    if 负值 {
        format!("-{}", 主体)
    } else {
        主体
    }
}

/// 解析十进制文本（支持 `1.5`、`-0.25`、`1e3`、`2.5E-2`）。
pub fn 十进制解析(文本2: &str) -> Option<(i128, u32)> {
    let t: String = 文本2.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    let mut 迭代项 = t.chars().peekable();
    let mut 负值 = false;
    if 迭代项.peek() == Some(&'+') {
        迭代项.next();
    } else if 迭代项.peek() == Some(&'-') {
        负值 = true;
        迭代项.next();
    }
    let mut 数字集 = String::new();
    let mut 比例值: i32 = 0;
    let mut 已见点值 = false;
    let mut 已见数字 = false;
    while let Some(&c) = 迭代项.peek() {
        if c.is_ascii_digit() {
            数字集.push(c);
            已见数字 = true;
            if 已见点值 {
                比例值 += 1;
            }
            迭代项.next();
        } else if c == '.' && !已见点值 {
            已见点值 = true;
            迭代项.next();
        } else {
            break;
        }
    }
    if !已见数字 {
        return None;
    }
    if 迭代项.peek() == Some(&'e') || 迭代项.peek() == Some(&'E') {
        迭代项.next();
        let mut 负指数 = false;
        if 迭代项.peek() == Some(&'+') {
            迭代项.next();
        } else if 迭代项.peek() == Some(&'-') {
            负指数 = true;
            迭代项.next();
        }
        let mut exp: i32 = 0;
        let mut 已编辑 = false;
        while let Some(&c) = 迭代项.peek() {
            if let Some(d) = c.to_digit(10) {
                exp = exp.checked_mul(10)?.checked_add(d as i32)?;
                已编辑 = true;
                迭代项.next();
            } else {
                return None;
            }
        }
        if !已编辑 {
            return None;
        }
        比例值 += if 负指数 { exp } else { -exp };
    }
    if 迭代项.next().is_some() {
        return None;
    }
    let mut 系数值: i128 = 0;
    for c in 数字集.chars() {
        let d = c.to_digit(10)? as i128;
        系数值 = 系数值.checked_mul(10)?.checked_add(d)?;
    }
    if 负值 {
        系数值 = -系数值;
    }
    if 比例值 < 0 {
        let mut k = (-比例值) as u32;
        while k > 0 {
            系数值 = 系数值.checked_mul(10)?;
            k -= 1;
        }
        比例值 = 0;
    }
    Some((系数值, 比例值 as u32))
}

/// 部分应用函数（`functools.partial` 的简化版）。
///
/// 只支持位置参数；调用时把已绑定的参数拼在实参前面。
pub struct 部分函数对象 {
    /// 被包装的可调用对象。
    pub 函数值: 值,
    /// 已绑定的位置参数。
    pub 实参: Vec<值>,
}
