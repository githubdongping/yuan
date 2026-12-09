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
use crate::类型槽::槽位表;

/// 全局「类型定义变更」计数：任何类型被 `设成员` / `删成员` 都会 +1。
///
/// 属性写入/读取策略缓存用它当指纹——比逐层折叠 MRO 版本号便宜得多
/// （一次原子读 vs 一次 RefCell 借用 + N 次 Cell 读），代价是「别的类被改」
/// 也会让缓存失效，宁可多算不会算错。
pub static 类型变更计数: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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


/// 类型对象 —— 对应 CPython 的 `Py类型对象`。
pub struct 类型对象 {
    /// 类型名（中文）。
    pub 名称: RefCell<String>,
    /// 直接基类。
    pub 基类: RefCell<Vec<Rc<类型对象>>>,
    /// 方法解析顺序（C3 线性化），第一个是自身。
    pub 方法解析顺序: RefCell<Vec<Rc<类型对象>>>,
    /// 类型自己的**成员表**：类体里定义的一切——函数、描述符、静态方法、
    /// 类方法，以及普通数据（整数、文本、列表……）都在这张表里。
    ///
    /// 对应 CPython 的 `tp_dict`（`PyType_Ready` 里由 `tp_methods`/`tp_members`/
    /// `tp_getset` 三处填进同一张 dict）。CPython 也是**一张表**，这里原先拆成
    /// 「方法表 + 属性表」两张纯属多余：一次 `取成员` 要查两遍哈希表，而 MRO 查找
    /// 是属性访问与方法解析的最内层（每次方法调用要走上十遍）。第 372 轮合并成一张，
    /// 语义不变（一个名字只会有一个值，`设成员` 覆盖写）。
    pub 成员表: RefCell<crate::快速表::快速表<String, 值>>,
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
    /// 成员版本号：`设成员` / `删成员` 都会 +1。
    ///
    /// 缓存失效的唯一依据——属性写入策略缓存、方法直调缓存都靠它判断
    /// 「这个类自上次缓存以来有没有被改过」（对应 CPython 的 `tp_version_tag`）。
    pub 版本: std::cell::Cell<u64>,
    /// 属性写入策略缓存：`(MRO 版本指纹, 有无 __设置属性__, 槽位表, 有无数据描述符)`。
    ///
    /// `设属性` 原本每次都要沿 MRO 查 `__设置属性__`（2 次）、`__槽__`
    /// （最多 4 次）以及同名数据描述符（2 次），而绝大多数类三者都没有——
    /// 这笔查找在方法调用的「写自身字段」路径上每次都要付。指纹取 MRO 上
    /// 各类型版本号的折叠，任一基类被改动都会让指纹变化，缓存自然失效。
    pub 写策略: RefCell<Option<(u64, Option<值>, Option<Rc<Vec<String>>>, bool)>>,
}

impl 类型对象 {
    /// 取类型自己的成员（对应 `_PyType_Lookup` 的单层版本）。
    pub fn 取成员(&self, 名称: &str) -> Option<值> {
        self.成员表.borrow().get(名称).cloned()
    }

    /// 设类型自己的成员（同名覆盖）。
    pub fn 设成员(&self, 名称: &str, 值: 值) {
        self.成员表.borrow_mut().insert(名称.to_string(), 值);
        self.版本.set(self.版本.get() + 1);
        类型变更计数.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// 只在名字不存在时写入（对应 `entry().or_insert()`）。
    pub fn 设成员若缺(&self, 名称: &str, 值: 值) {
        if self.取成员(名称).is_none() {
            self.设成员(名称, 值);
        }
    }

    /// 删类型自己的成员。
    pub fn 删成员(&self, 名称: &str) -> bool {
        let 删了 = self.成员表.borrow_mut().remove(名称).is_some();
        if 删了 {
            self.版本.set(self.版本.get() + 1);
            类型变更计数.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        删了
    }

    /// 类型命名空间的合并快照，按名字排序。
    pub fn 成员快照(&self) -> Vec<(String, 值)> {
        let mut 输出: Vec<(String, 值)> = self
            .成员表
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        输出.sort_by(|a, b| a.0.cmp(&b.0));
        输出
    }

    /// 在 MRO 中按名字查找（对应 `_PyType_Lookup`）。
    pub fn 在继承链查找(&self, 名称: &str) -> Option<值> {
        for t in self.方法解析顺序.borrow().iter() {
            if let Some(v) = t.取成员(名称) {
                return Some(v);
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
    // 类体给出的字典整张收进成员表（CPython 的 `tp_dict` 也是这一张）。
    let mut 成员表集: crate::快速表::快速表<String, 值> = crate::快速表::新建快速表();
    for (名, v) in 字典 {
        成员表集.insert(名, v);
    }
    let t = Rc::new(类型对象 {
        名称: RefCell::new(名称.to_string()),
        基类: RefCell::new(基类表.to_vec()),
        方法解析顺序: RefCell::new(Vec::new()),
        成员表: RefCell::new(成员表集),
        槽位表: RefCell::new(槽位表::default()),
        种类: 种类,
        元类: RefCell::new(None),
        是用户定义: 用户定义,
        是异常: 种类 == 类型种类::异常,
        版本: std::cell::Cell::new(0),
        写策略: RefCell::new(None),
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
