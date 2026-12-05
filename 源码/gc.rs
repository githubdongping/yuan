//! 循环垃圾回收（对应 CPython 的 `Modules/gcmodule.c`）。
//!
//! `Rc` 用的是引用计数，环状结构（`甲.乙 = 乙; 乙.甲 = 甲`）永远减不到零，
//! 于是整块内存被漏掉。这里的做法是**标记-清除**：
//!
//! 1. 所有容器（列表、字典、集合、实例）在创建时登记一个 `Weak` 指针；
//! 2. 从「根」出发（全局命名空间、内建命名空间、模块表、所有执行中的帧）
//!    把所有可达对象标一遍；
//! 3. 登记过却没被标上的，就是只能被自己引用的垃圾 —— 清空它的内容，
//!    引用计数随即归零，内存自然释放。
//!
//! 与 CPython 的差别：CPython 用「试删除」在分配时就地回收，这里是在安全点
//! 批量清扫。对用户可见的行为一样（不可达的环被回收），只是时机不同。
//!
//! 收集是**单线程**的（`Rc` 不是 `Send`），登记表放在 `thread_local` 里，
//! 与「一个解释器实例一个线程」的模型一致。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

use crate::value::{Instance, PyDict, Value};

/// 默认阈值：容器分配数超过它以后，在下一个安全点做一次收集。
pub const DEFAULT_THRESHOLD: usize = 50_000;

/// 少于这个数的分配不做清理登记表，省点开销。
const PRUNE_INTERVAL: usize = 4096;

#[derive(Default)]
struct Registry {
    lists: Vec<Weak<RefCell<Vec<Value>>>>,
    dicts: Vec<Weak<RefCell<PyDict>>>,
    sets: Vec<Weak<RefCell<crate::value::PySet>>>,
    instances: Vec<Weak<RefCell<Instance>>>,
    generators: Vec<Weak<RefCell<crate::vm::Generator>>>,
    /// 自上次收集以来的容器分配数。
    allocs: usize,
    threshold: usize,
    enabled: bool,
    /// 累计收集到的垃圾对象数（给 `垃圾回收()` 内建函数用）。
    collected: usize,
    /// 累计收集次数。
    rounds: usize,
}

thread_local! {
    static REG: RefCell<Registry> = RefCell::new(Registry {
        threshold: DEFAULT_THRESHOLD,
        enabled: true,
        ..Default::default()
    });
}

/// 登记一个列表。
pub fn register_list(rc: &Rc<RefCell<Vec<Value>>>) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.lists.push(Rc::downgrade(rc));
        r.allocs += 1;
        if r.allocs % PRUNE_INTERVAL == 0 {
            prune(&mut r);
        }
    });
}

/// 登记一个字典。
pub fn register_dict(rc: &Rc<RefCell<PyDict>>) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.dicts.push(Rc::downgrade(rc));
        r.allocs += 1;
        if r.allocs % PRUNE_INTERVAL == 0 {
            prune(&mut r);
        }
    });
}

/// 登记一个集合。
pub fn register_set(rc: &Rc<RefCell<crate::value::PySet>>) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.sets.push(Rc::downgrade(rc));
        r.allocs += 1;
        if r.allocs % PRUNE_INTERVAL == 0 {
            prune(&mut r);
        }
    });
}

/// 登记一个生成器。
pub fn register_generator(rc: &Rc<RefCell<crate::vm::Generator>>) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.generators.push(Rc::downgrade(rc));
        r.allocs += 1;
        if r.allocs % PRUNE_INTERVAL == 0 {
            prune(&mut r);
        }
    });
}

/// 登记一个实例。
pub fn register_instance(rc: &Rc<RefCell<Instance>>) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.instances.push(Rc::downgrade(rc));
        r.allocs += 1;
        if r.allocs % PRUNE_INTERVAL == 0 {
            prune(&mut r);
        }
    });
}

fn prune(r: &mut Registry) {
    r.lists.retain(|w| w.strong_count() > 0);
    r.dicts.retain(|w| w.strong_count() > 0);
    r.sets.retain(|w| w.strong_count() > 0);
    r.instances.retain(|w| w.strong_count() > 0);
    r.generators.retain(|w| w.strong_count() > 0);
}

/// 是否到了该做一次收集的时候（供解释循环的安全点查询）。
pub fn due() -> bool {
    REG.with(|reg| {
        let r = reg.borrow();
        r.enabled && r.threshold > 0 && r.allocs >= r.threshold
    })
}

/// 打开/关闭自动回收，并设置阈值。
pub fn configure(enabled: bool, threshold: usize) {
    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.enabled = enabled;
        r.threshold = threshold;
    });
}

/// 累计收集到的垃圾对象数。
pub fn collected_total() -> usize {
    REG.with(|reg| reg.borrow().collected)
}

/// 累计收集次数。
pub fn rounds() -> usize {
    REG.with(|reg| reg.borrow().rounds)
}

/// 登记表里当前还活着的容器数（调试 / 测试用）。
pub fn tracked() -> usize {
    REG.with(|reg| {
        let r = reg.borrow();
        r.lists.iter().filter(|w| w.strong_count() > 0).count()
            + r.dicts.iter().filter(|w| w.strong_count() > 0).count()
            + r.sets.iter().filter(|w| w.strong_count() > 0).count()
            + r.instances.iter().filter(|w| w.strong_count() > 0).count()
    })
}

// —— 可达性 ——

/// 所有可能形成环的堆对象的类别号。
fn kind_of(v: &Value) -> Option<(u8, usize)> {
    Some(match v {
        Value::List(r) => (0, Rc::as_ptr(r) as *const () as usize),
        Value::Dict(r) => (1, Rc::as_ptr(r) as *const () as usize),
        Value::Set(r) => (2, Rc::as_ptr(r) as *const () as usize),
        Value::Instance(r) => (3, Rc::as_ptr(r) as *const () as usize),
        Value::Type(r) => (4, Rc::as_ptr(r) as *const () as usize),
        Value::Function(r) => (5, Rc::as_ptr(r) as *const () as usize),
        Value::Module(r) => (6, Rc::as_ptr(r) as *const () as usize),
        Value::BoundMethod(r) => (7, Rc::as_ptr(r) as *const () as usize),
        Value::Iterator(r) => (8, Rc::as_ptr(r) as *const () as usize),
        Value::Generator(r) => (9, Rc::as_ptr(r) as *const () as usize),
        Value::Tuple(r) => (10, Rc::as_ptr(r) as *const () as usize),
        Value::Builtin(_) => return None,
        _ => return None,
    })
}

/// 一个值**强引用**着哪些值（用于追踪可达性）。
fn children_of(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::List(r) => {
            if let Ok(b) = r.try_borrow() {
                out.extend(b.iter().cloned());
            }
        }
        Value::Set(r) => {
            if let Ok(b) = r.try_borrow() {
                out.extend(b.iter().cloned());
            }
        }
        Value::Tuple(r) => out.extend(r.iter().cloned()),
        Value::Dict(r) => {
            if let Ok(b) = r.try_borrow() {
                for (k, val) in b.items() {
                    out.push(k);
                    out.push(val);
                }
            }
        }
        Value::Instance(r) => {
            if let Ok(i) = r.try_borrow() {
                for val in i.dict.borrow().values() {
                    out.push(val.clone());
                }
                if let Some(p) = i.payload.borrow().as_ref() {
                    out.push(p.clone());
                }
                out.push(Value::Type(i.class.clone()));
            }
        }
        Value::Type(t) => {
            for val in t.dict.borrow().values() {
                out.push(val.clone());
            }
            for b in t.bases.borrow().iter() {
                out.push(Value::Type(b.clone()));
            }
        }
        Value::Function(f) => {
            for c in f.closure.iter() {
                out.push(c.borrow().clone());
            }
            out.extend(f.defaults.iter().cloned());
            for (_, v) in f.kwdefaults.iter() {
                out.push(v.clone());
            }
        }
        Value::Module(m) => {
            if let Ok(md) = m.try_borrow() {
                for val in md.dict.borrow().values() {
                    out.push(val.clone());
                }
            }
        }
        Value::BoundMethod(bm) => {
            out.push(bm.func.clone());
            out.push(bm.self_obj.clone());
        }
        Value::Iterator(it) => {
            if let Ok(i) = it.try_borrow() {
                match &i.source {
                    crate::value::IteratorSource::Seq { items, .. } => {
                        out.extend(items.iter().cloned());
                    }
                    crate::value::IteratorSource::Dict { items, .. } => {
                        out.extend(items.iter().cloned());
                    }
                    crate::value::IteratorSource::Custom { obj } => out.push(obj.clone()),
                    crate::value::IteratorSource::Gen { value } => out.push(value.clone()),
                    _ => {}
                }
            }
        }
        Value::Generator(g) => {
            if let Ok(b) = g.try_borrow() {
                b.trace_children(out);
            }
        }
        _ => {}
    }
}

/// 从给定的根出发做一次收集，返回这次清掉的垃圾对象数。
pub fn collect(roots: &[Value]) -> usize {
    // 1. 升级登记表，同时把这一轮的分配计数清零。
    let (lists, dicts, sets, insts, gens) = REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.allocs = 0;
        let lists: Vec<Rc<RefCell<Vec<Value>>>> =
            r.lists.iter().filter_map(|w| w.upgrade()).collect();
        let dicts: Vec<Rc<RefCell<PyDict>>> = r.dicts.iter().filter_map(|w| w.upgrade()).collect();
        let sets: Vec<Rc<RefCell<crate::value::PySet>>> =
            r.sets.iter().filter_map(|w| w.upgrade()).collect();
        let insts: Vec<Rc<RefCell<Instance>>> =
            r.instances.iter().filter_map(|w| w.upgrade()).collect();
        let gens: Vec<Rc<RefCell<crate::vm::Generator>>> =
            r.generators.iter().filter_map(|w| w.upgrade()).collect();
        // 顺手清掉已释放的弱引用，免得登记表无限长。
        prune(&mut r);
        (lists, dicts, sets, insts, gens)
    });

    // 2. 建立「堆对象指针 → 序号」，只有登记过的容器才需要清扫。
    let mut index: HashMap<(u8, usize), usize> = HashMap::new();
    let mut n = 0;
    for l in &lists {
        index.insert(
            (0, Rc::as_ptr(l) as *const () as usize),
            {
                let i = n;
                n += 1;
                i
            },
        );
    }
    for d in &dicts {
        index.insert(
            (1, Rc::as_ptr(d) as *const () as usize),
            {
                let i = n;
                n += 1;
                i
            },
        );
    }
    for s in &sets {
        index.insert(
            (2, Rc::as_ptr(s) as *const () as usize),
            {
                let i = n;
                n += 1;
                i
            },
        );
    }
    for it in &insts {
        index.insert(
            (3, Rc::as_ptr(it) as *const () as usize),
            {
                let i = n;
                n += 1;
                i
            },
        );
    }
    for g in &gens {
        index.insert(
            (9, Rc::as_ptr(g) as *const () as usize),
            {
                let i = n;
                n += 1;
                i
            },
        );
    }

    // 3. 标记：从根出发，遇到登记过的容器就记一笔。
    let mut marked = vec![false; n];
    let mut seen: HashSet<(u8, usize)> = HashSet::new();
    let mut stack: Vec<Value> = roots.to_vec();
    let mut buf: Vec<Value> = Vec::new();
    while let Some(v) = stack.pop() {
        // 先把自己标上：根本身可能就是登记过的容器（比如一个全局列表），
        // 只标「子节点」会把它误当成垃圾清掉。
        if let Some(key) = kind_of(&v) {
            if !seen.insert(key) {
                continue; // 已经处理过，不必再展开
            }
            if let Some(&i) = index.get(&key) {
                marked[i] = true;
            }
        }
        buf.clear();
        children_of(&v, &mut buf);
        for child in buf.iter() {
            stack.push(child.clone());
        }
    }

    // 4. 清扫：没标上的就是环状垃圾，清空内容让它自然释放。
    let mut removed = 0usize;
    for (i, l) in lists.iter().enumerate() {
        if !marked[i] {
            l.borrow_mut().clear();
            removed += 1;
        }
    }
    let base = lists.len();
    for (i, d) in dicts.iter().enumerate() {
        if !marked[base + i] {
            d.borrow_mut().clear();
            removed += 1;
        }
    }
    let base = base + dicts.len();
    for (i, s) in sets.iter().enumerate() {
        if !marked[base + i] {
            s.borrow_mut().clear();
            removed += 1;
        }
    }
    let base = base + sets.len();
    for (i, it) in insts.iter().enumerate() {
        if !marked[base + i] {
            it.borrow_mut().dict.borrow_mut().clear();
            *it.borrow_mut().payload.borrow_mut() = None;
            removed += 1;
        }
    }

    let base = base + insts.len();
    for (i, g) in gens.iter().enumerate() {
        if !marked[base + i] {
            let mut b = g.borrow_mut();
            b.frame = None;
            b.return_value = None;
            b.done = true;
            drop(b);
            removed += 1;
        }
    }

    REG.with(|reg| {
        let mut r = reg.borrow_mut();
        r.collected += removed;
        r.rounds += 1;
    });
    removed
}

#[cfg(test)]
mod 测试 {
    use super::*;
    use crate::value::Value;

    fn 空实例() -> Value {
        let t = crate::types::type_new(
            "测试类型",
            &[],
            std::collections::HashMap::new(),
            crate::types::TypeKind::Object,
            true,
        )
        .unwrap();
        Value::new_instance(Instance {
            class: t,
            dict: RefCell::new(std::collections::HashMap::new()),
            payload: RefCell::new(None),
        })
    }

    #[test]
    fn 自己引用自己的列表会被回收() {
        let l = Value::new_list(Vec::new());
        if let Value::List(rc) = &l {
            rc.borrow_mut().push(l.clone());
        }
        drop(l);
        let n = collect(&[]);
        assert!(n >= 1, "应该至少回收一个列表，实际 {}", n);
    }

    #[test]
    fn 可达的环不会被回收() {
        let l = Value::new_list(Vec::new());
        if let Value::List(rc) = &l {
            rc.borrow_mut().push(l.clone());
        }
        let n = collect(&[l.clone()]);
        assert_eq!(n, 0, "可达的环不该被回收");
        if let Value::List(rc) = &l {
            assert_eq!(rc.borrow().len(), 1, "内容不该被清空");
        }
    }

    #[test]
    fn 两个实例互相引用会被回收() {
        let a = 空实例();
        let b = 空实例();
        let (ia, ib) = match (&a, &b) {
            (Value::Instance(x), Value::Instance(y)) => (x.clone(), y.clone()),
            _ => unreachable!(),
        };
        ia.borrow().dict.borrow_mut().insert("下一个".to_string(), b.clone());
        ib.borrow().dict.borrow_mut().insert("下一个".to_string(), a.clone());
        drop(a);
        drop(b);
        let n = collect(&[]);
        assert!(n >= 2, "两个实例都该被回收，实际 {}", n);
    }

    #[test]
    fn 字典里的环会被回收() {
        let d = Value::new_dict(PyDict::new());
        if let Value::Dict(rc) = &d {
            rc.borrow_mut().insert(Value::Str(std::rc::Rc::from("我")), d.clone());
        }
        drop(d);
        let n = collect(&[]);
        assert!(n >= 1, "字典的环该被回收，实际 {}", n);
    }
}
