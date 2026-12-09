//! 值的分派总表 —— 种类 → 名称 / 身份 / 窄 ABI 类别 / 调试打印（甲④）。
//!
//! 「按变体分派」的表以前散在三处：`值.rs` 的 `类型名()`、`内建函数_02.rs` 的
//! `标识值()`、`窄接口.rs` 的 `是整数()/是浮点()/是文本()`，另加 `值.rs` 里的
//! `impl Debug`。加一个值种类要改好几遍。这里把与种类相关的表集中到一处：
//! - `值种类::中文名()`：种类 → 中文类型名（`type(x).__名称__` 用）；
//! - `值::标识指针()`：地址身份（`is` / `id()` 用）；
//! - `值::窄类别()` 与 `窄取整数()/窄取浮点()`：窄 ABI 的类型判定与取值；
//! - `impl Debug for 值`：调试打印（输出格式保持不变）。
//!
//! 哈希表另在 `值哈希.rs`（甲③），取值类型查 `内建类型表::种类类型()`（甲①）。

use std::rc::Rc;

use super::值;
use super::值种类;

impl 值种类 {
    /// 种类 → 中文类型名（对应 `type(x).__名称__`）。
    ///
    /// 与 `内建类型表::种类类型()` 是同一张表的两个视图：那边给类型对象，
    /// 这边给名字（`实例` 归到「对象」，与 CPython 的 `object` 一致）。
    pub fn 中文名(&self) -> &'static str {
        use 值种类::*;
        match self {
            空 => "空值",
            未实现 => "未实现",
            未绑定 => "未绑定",
            布尔 => "布尔值",
            整数 => "整数",
            大整数 => "整数",
            浮点 => "浮点数",
            复数 => "复数",
            分数 => "分数",
            十进制 => "十进制",
            内存视图 => "内存视图",
            部分 => "部分函数",
            文本 => "文本",
            字节串 => "字节串",
            字节数组 => "字节数组",
            列表 => "列表",
            元组 => "元组",
            字典 => "字典",
            字典键视图 => "字典键视图",
            字典值视图 => "字典值视图",
            字典项视图 => "字典项视图",
            集合 => "集合",
            冻结集合 => "冻结集合",
            实例 => "对象",
            类型 => "类型",
            函数 => "函数",
            内建函数 => "内建函数",
            扩展函数 => "扩展函数",
            绑定方法 => "方法",
            模块 => "模块",
            迭代器 => "迭代器",
            生成器 => "生成器",
            未来 => "未来",
            切片 => "切片",
        }
    }
}

impl 值 {
    /// 地址身份：能按地址区分的种类返回其 `Rc` 指针，其余返回 `None`（走内容哈希）。
    ///
    /// 语义与旧 `标识值()` 一致：`Rc` 承载的引用型对象按地址区分，
    /// 标量（整数、浮点、复数、分数、十进制、切片等）按内容区分。
    pub fn 标识指针(&self) -> Option<usize> {
        let 细值 = |p: *const u8| p as usize;
        match self {
            值::大整数(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::内存视图(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::部分(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::文本(r) => Some(r.as_ptr() as usize),
            值::字节串(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::字节数组(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::列表(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::元组(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::字典(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::字典视图(r, _) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::集合(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::冻结集合(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::实例(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::类型(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::函数(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::内建(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::绑定方法(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::模块(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::迭代器(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::生成器(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            值::未来(r) => Some(细值(Rc::as_ptr(r) as *const u8)),
            _ => None,
        }
    }
}

/// 窄 ABI 的类型判定（甲④）。
///
/// 窄 ABI 只认四种标量（整数、布尔、浮点、文本）加字节串，
/// 其余一律当「其他」，由宿主自己决定怎么处理。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 窄类别 {
    整数,
    布尔,
    浮点,
    文本,
    字节,
    其他,
}

impl 值 {
    /// 窄 ABI 的类型判定。
    pub fn 窄类别(&self) -> 窄类别 {
        match self {
            值::整数(_) => 窄类别::整数,
            值::布尔(_) => 窄类别::布尔,
            值::浮点(_) => 窄类别::浮点,
            值::文本(_) => 窄类别::文本,
            值::字节串(_) => 窄类别::字节,
            _ => 窄类别::其他,
        }
    }

    /// 窄 ABI 的整数取值：布尔当 0/1，其余非整数取 0。
    pub fn 窄取整数(&self) -> i64 {
        match self {
            值::整数(n) => *n,
            值::布尔(b) => *b as i64,
            _ => 0,
        }
    }

    /// 窄 ABI 的浮点取值：整数自动提升，其余非数值取 0.0。
    pub fn 窄取浮点(&self) -> f64 {
        match self {
            值::浮点(x) => *x,
            值::整数(n) => *n as f64,
            _ => 0.0,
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
            值::十进制(d) => write!(fmt, "十进制({:?}E-{})", d.系数, d.小数位),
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
            值::切片(d) => {
                let 取 = |o: &Option<Box<值>>| match o {
                    Some(v) => match &**v {
                        值::空 => "空".to_string(),
                        其他 => format!("{:?}", 其他),
                    },
                    None => "空".to_string(),
                };
                write!(fmt, "切片({}, {}, {})", 取(&d.下界), 取(&d.上界), 取(&d.步长))
            }
        }
    }
}

#[cfg(test)]
mod 分派测试 {
    use super::*;
    use crate::值模块::{值, 字典};
    use std::cell::RefCell;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    #[test]
    fn 种类名与类型名一致() {
        // `值::类型名()` 与 `值种类::中文名()` 必须一致（生成器/协程除外）。
        let 样本 = vec![
            值::空,
            值::未实现,
            值::未绑定,
            值::布尔(true),
            值::整数(1),
            值::大整数(Rc::new(crate::大整数::大整数::从_i64(7))),
            值::浮点(1.5),
            值::复数(1.0, 2.0),
            值::分数(1, 2),
            值::十进制(Rc::new(crate::值模块::十进制数据 { 系数: 1, 小数位: 0 })),
            值::文本(Rc::from("甲")),
            值::字节串(Rc::new(vec![1u8])),
            值::字节数组(Rc::new(RefCell::new(vec![1u8]))),
            值::新建列表(vec![值::整数(1)]),
            值::元组(Rc::new(vec![值::整数(1)])),
            值::新建字典(字典::新建()),
            值::集合(Rc::new(RefCell::new(crate::值模块::集合值::新建()))),
            值::冻结集合(Rc::new(vec![值::整数(1)])),
        ];
        for v in 样本 {
            assert_eq!(v.类型名(), v.种类().中文名(), "种类名不一致：{:?}", v);
        }
        // 三种字典视图各有各的名。
        let 字典值 = Rc::new(RefCell::new(字典::新建()));
        assert_eq!(值::字典视图(字典值.clone(), 0).类型名(), "字典键视图");
        assert_eq!(值::字典视图(字典值.clone(), 1).类型名(), "字典值视图");
        assert_eq!(值::字典视图(字典值, 2).类型名(), "字典项视图");
    }

    #[test]
    fn 身份按地址区分() {
        // 引用型对象按地址区分，标量按内容区分。
        let 列表一 = 值::新建列表(vec![值::整数(1)]);
        let 列表二 = 值::新建列表(vec![值::整数(1)]);
        assert_ne!(列表一.标识指针(), 列表二.标识指针());
        assert!(列表一.标识指针().is_some());
        // 标量没有地址身份。
        assert!(值::整数(1).标识指针().is_none());
        assert!(值::浮点(1.0).标识指针().is_none());
        // 文本按 `str` 数据地址区分。
        let 文本 = 值::文本(Rc::from("甲"));
        assert!(文本.标识指针().is_some());
    }

    #[test]
    fn 窄类别判定() {
        assert_eq!(值::整数(1).窄类别(), 窄类别::整数);
        assert_eq!(值::布尔(true).窄类别(), 窄类别::布尔);
        assert_eq!(值::浮点(1.0).窄类别(), 窄类别::浮点);
        assert_eq!(值::文本(Rc::from("甲")).窄类别(), 窄类别::文本);
        assert_eq!(值::字节串(Rc::new(vec![1u8])).窄类别(), 窄类别::字节);
        assert_eq!(值::新建列表(vec![]).窄类别(), 窄类别::其他);
        // 取值规则。
        assert_eq!(值::整数(7).窄取整数(), 7);
        assert_eq!(值::布尔(true).窄取整数(), 1);
        assert_eq!(值::文本(Rc::from("甲")).窄取整数(), 0);
        assert_eq!(值::整数(3).窄取浮点(), 3.0);
        assert_eq!(值::浮点(2.5).窄取浮点(), 2.5);
        assert_eq!(值::布尔(true).窄取浮点(), 0.0);
    }

    #[test]
    fn 调试打印格式不变() {
        let mut 器 = DefaultHasher::new();
        值::整数(1).hash(&mut 器);
        assert_eq!(format!("{:?}", 值::整数(1)), "1");
        assert_eq!(format!("{:?}", 值::文本(Rc::from("甲"))), "\"甲\"");
        assert_eq!(format!("{:?}", 值::空), "空");
        assert_eq!(format!("{:?}", 值::布尔(false)), "false");
    }
}
