//! 符号表 —— 对应 CPython 的 `Python/symtable.c`。
//!
//! 负责三件事：
//! 1. 记录每个作用域里**绑定**（赋值、参数、导入、循环目标…）与**使用**（读取）的名字；
//! 2. 按 Python 的作用域规则判定每个名字的归属：`局部` / `闭包单元` / `自由变量` / `全局`；
//! 3. 把「AST 节点 → 子作用域下标」的映射交给编译器，使编译器不必重复推导。
//!
//! 作用域规则要点（与 CPython 一致）：
//! - 模块作用域里的名字永远走全局命名空间，不会成为闭包变量；
//! - 类作用域**不是**闭包作用域：类体里定义的函数访问不到类体的局部变量，
//!   因此类作用域里的名字一律按「全局」处理（读写都落到类命名空间 / 全局命名空间）；
//! - 函数、匿名函数、推导式作用域提供闭包。

use std::collections::{HashMap, HashSet};

use crate::语法树::{
    类定义, 推导, 表达式, 格式化部分, 函数定义, 模块节点, 模式节点, Stmt, 语句,
};

/// 作用域种类。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 作用域种类 {
    /// 模块顶层。
    模块对象,
    /// 函数体。
    函数对象,
    /// 匿名函数体。
    匿名函数,
    /// 类体。
    类,
    /// 推导式。
    推导,
}

impl 作用域种类 {
    /// 是否提供闭包（能被内层作用域捕获）。
    pub fn 提供闭包(&self) -> bool {
        matches!(
            self,
            作用域种类::函数对象 | 作用域种类::匿名函数 | 作用域种类::推导
        )
    }
}

/// 名字归属。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 符号种类 {
    /// 本作用域的局部变量（走快速局部槽）。
    局部,
    /// 本作用域定义、被内层捕获（走闭包单元）。
    单元,
    /// 来自外层作用域的闭包变量。
    自由,
    /// 全局变量。
    全局,
}

/// 一个作用域。
#[derive(Debug)]
pub struct 作用域 {
    /// 作用域种类。
    pub 种类: 作用域种类,
    /// 作用域名（函数名 / 类名 / `<模块>`）。
    pub 名称: String,
    /// 父作用域下标。
    pub parent: Option<usize>,
    /// 子作用域下标。
    pub children: Vec<usize>,
    /// 本作用域中赋值或作为形参出现的名字。
    pub bound: HashSet<String>,
    /// 本作用域中读取的名字。
    pub used: HashSet<String>,
    /// `global` 声明的名字。
    pub 全局变量表: HashSet<String>,
    /// `nonlocal` 声明的名字。
    pub nonlocals: HashSet<String>,
    /// 最终的名字归属表。
    pub symbols: HashMap<String, 符号种类>,
    /// 局部变量顺序（索引即槽位）。
    pub 变量名表: Vec<String>,
    /// 闭包单元顺序（本作用域定义、被内层捕获）。
    pub 单元变量表: Vec<String>,
    /// 自由变量顺序（来自外层）。
    pub 自由变量表: Vec<String>,
}

impl 作用域 {
    fn 新建(kind: 作用域种类, 名称: String, parent: Option<usize>) -> Self {
        作用域 {
            种类: kind,
            名称: 名称,
            parent,
            children: Vec::new(),
            bound: HashSet::new(),
            used: HashSet::new(),
            全局变量表: HashSet::new(),
            nonlocals: HashSet::new(),
            symbols: HashMap::new(),
            变量名表: Vec::new(),
            单元变量表: Vec::new(),
            自由变量表: Vec::new(),
        }
    }
}

/// 符号表。
#[derive(Debug)]
pub struct 符号表对象 {
    /// 所有作用域。
    pub scopes: Vec<作用域>,
    /// 模块作用域下标。
    pub root: usize,
    /// AST 节点地址 → 该节点引入的子作用域下标。
    ///
    /// 编译器与符号表构建器借用**同一棵 AST**，因此节点的地址稳定，
    /// 可以用它把「函数定义语句 / 类定义语句 / 匿名函数表达式 / 推导式表达式」
    /// 精确对应到它们各自的作用域。
    pub node_scopes: HashMap<usize, usize>,
}

impl 符号表对象 {
    /// 取作用域。
    pub fn 作用域(&self, idx: usize) -> &作用域 {
        &self.scopes[idx]
    }

    /// 查名字的归属。
    pub fn 符号种类(&self, 作用域: usize, 名称: &str) -> 符号种类 {
        self.scopes[作用域]
            .symbols
            .get(名称)
            .copied()
            .unwrap_or(符号种类::全局)
    }

    /// 局部变量下标。
    pub fn 变量名下标(&self, 作用域: usize, 名称: &str) -> Option<usize> {
        self.scopes[作用域].变量名表.iter().position(|n| n == 名称)
    }

    /// 闭包单元下标（本作用域定义）。
    pub fn 单元变量下标(&self, 作用域: usize, 名称: &str) -> Option<usize> {
        self.scopes[作用域].单元变量表.iter().position(|n| n == 名称)
    }

    /// 自由变量下标（来自外层）。
    pub fn 自由变量下标(&self, 作用域: usize, 名称: &str) -> Option<usize> {
        self.scopes[作用域].自由变量表.iter().position(|n| n == 名称)
    }

    /// 取某个 AST 节点引入的作用域下标。
    pub fn 节点作用域(&self, node: *const ()) -> Option<usize> {
        self.node_scopes.get(&(node as usize)).copied()
    }
}

/// 构建符号表。
pub fn 构建(mod_ast: &模块节点) -> 符号表对象 {
    let mut b = 构建器 {
        scopes: vec![作用域::新建(作用域种类::模块对象, "<模块>".into(), None)],
        stack: vec![0],
        node_scopes: HashMap::new(),
    };
    for stmt in &mod_ast.函数体 {
        b.访问语句(stmt);
    }
    let mut table = 符号表对象 {
        scopes: b.scopes,
        root: 0,
        node_scopes: b.node_scopes,
    };
    解析(&mut table);
    table
}

struct 构建器 {
    scopes: Vec<作用域>,
    stack: Vec<usize>,
    node_scopes: HashMap<usize, usize>,
}

impl 构建器 {
    fn 当前(&self) -> usize {
        *self.stack.last().unwrap()
    }

    fn 压入作用域(&mut self, kind: 作用域种类, 名称: String) -> usize {
        let parent = self.当前();
        let idx = self.scopes.len();
        self.scopes.push(作用域::新建(kind, 名称, Some(parent)));
        self.scopes[parent].children.push(idx);
        self.stack.push(idx);
        idx
    }

    fn 弹出作用域(&mut self) {
        self.stack.pop();
    }

    /// 登记一个绑定名。
    ///
    /// 若该名字已被 `global` / `nonlocal` 声明，则不再算作本作用域的局部名。
    fn 绑定(&mut self, 名称: &str) {
        let c = self.当前();
        if self.scopes[c].全局变量表.contains(名称) || self.scopes[c].nonlocals.contains(名称) {
            return;
        }
        self.scopes[c].bound.insert(名称.to_string());
    }

    fn 使用名称(&mut self, 名称: &str) {
        let c = self.当前();
        self.scopes[c].used.insert(名称.to_string());
    }

    // —— 语句 ——

    fn 访问语句(&mut self, stmt: &Stmt) {
        let key = stmt as *const Stmt as usize;
        match &stmt.node {
            语句::表达式(e) => self.访问表达式(e),
            语句::赋值 { targets, 值 } => {
                self.访问表达式(值);
                for t in targets {
                    self.访问目标(t);
                }
            }
            语句::增强赋值 { 目标, 值, .. } => {
                // `x += v` 先读 x 再写 x
                self.访问表达式(值);
                self.访问读目标(目标);
                self.访问目标(目标);
            }
            语句::注解赋值 {
                目标,
                annotation,
                值,
            } => {
                if let Some(v) = 值 {
                    self.访问表达式(v);
                }
                self.访问表达式(annotation);
                self.访问目标(目标);
            }
            语句::返回(值) => {
                if let Some(v) = 值 {
                    self.访问表达式(v);
                }
            }
            语句::删除(targets) => {
                for t in targets {
                    self.访问读目标(t);
                }
            }
            语句::空语句 | 语句::跳出 | 语句::继续 => {}
            语句::如果 { test, body, orelse } => {
                self.访问表达式(test);
                for s in body {
                    self.访问语句(s);
                }
                for s in orelse {
                    self.访问语句(s);
                }
            }
            语句::当 { test, body, orelse } => {
                self.访问表达式(test);
                for s in body {
                    self.访问语句(s);
                }
                for s in orelse {
                    self.访问语句(s);
                }
            }
            语句::循环 {
                目标,
                iter,
                body,
                orelse,
                ..
            } => {
                self.访问表达式(iter);
                self.访问目标(目标);
                for s in body {
                    self.访问语句(s);
                }
                for s in orelse {
                    self.访问语句(s);
                }
            }
            语句::函数定义(f) => self.访问函数定义(f, key),
            语句::类定义(c) => self.访问类定义(c, key),
            语句::导入 { names } => {
                for alias in names {
                    let bind_name = alias.asname.clone().unwrap_or_else(|| {
                        alias
                            .名称
                            .split('.')
                            .next()
                            .unwrap_or(&alias.名称)
                            .to_string()
                    });
                    self.绑定(&bind_name);
                }
            }
            语句::从导入 { names, .. } => {
                for alias in names {
                    let bind_name = alias.asname.clone().unwrap_or_else(|| alias.名称.clone());
                    self.绑定(&bind_name);
                }
            }
            语句::全局(names) => {
                let c = self.当前();
                for n in names {
                    self.scopes[c].全局变量表.insert(n.clone());
                    self.scopes[c].bound.remove(n);
                }
            }
            语句::非局部(names) => {
                let c = self.当前();
                for n in names {
                    self.scopes[c].nonlocals.insert(n.clone());
                    self.scopes[c].bound.remove(n);
                }
            }
            语句::尝试 {
                body,
                handlers,
                orelse,
                finalbody,
            } => {
                for s in body {
                    self.访问语句(s);
                }
                for h in handlers {
                    if let Some(t) = &h.typ {
                        self.访问表达式(t);
                    }
                    if let Some(n) = &h.名称 {
                        self.绑定(n);
                    }
                    for s in &h.函数体 {
                        self.访问语句(s);
                    }
                }
                for s in orelse {
                    self.访问语句(s);
                }
                for s in finalbody {
                    self.访问语句(s);
                }
            }
            语句::抛出 { exc, cause } => {
                if let Some(e) = exc {
                    self.访问表达式(e);
                }
                if let Some(c) = cause {
                    self.访问表达式(c);
                }
            }
            语句::断言 { test, msg } => {
                self.访问表达式(test);
                if let Some(m) = msg {
                    self.访问表达式(m);
                }
            }
            语句::使用 { 项目, body, .. } => {
                for item in 项目 {
                    self.访问表达式(&item.上下文);
                    if let Some(v) = &item.optional_vars {
                        self.访问目标(v);
                    }
                }
                for s in body {
                    self.访问语句(s);
                }
            }
            语句::匹配 { subject, cases } => {
                self.访问表达式(subject);
                for case in cases {
                    self.访问模式(&case.pattern);
                    if let Some(g) = &case.guard {
                        self.访问表达式(g);
                    }
                    for s in &case.函数体 {
                        self.访问语句(s);
                    }
                }
            }
        }
    }

    fn 访问函数定义(&mut self, f: &函数定义, key: usize) {
        // 装饰器与默认值在**定义处**作用域求值
        for d in &f.装饰器 {
            self.访问表达式(d);
        }
        for a in &f.实参.默认值 {
            self.访问表达式(a);
        }
        for v in &f.实参.kw_defaults {
            if let Some(v) = v {
                self.访问表达式(v);
            }
        }
        if let Some(r) = &f.returns {
            self.访问表达式(r);
        }
        self.绑定(&f.名称);
        let idx = self.压入作用域(作用域种类::函数对象, f.名称.clone());
        self.node_scopes.insert(key, idx);
        self.绑定参数(&f.实参);
        for s in &f.函数体 {
            self.访问语句(s);
        }
        self.弹出作用域();
    }

    fn 绑定参数(&mut self, 实参: &crate::语法树::形参表) {
        for a in &实参.posonly {
            self.绑定(a);
        }
        for a in &实参.实参 {
            self.绑定(a);
        }
        for a in &实参.kwonly {
            self.绑定(a);
        }
        if let Some(a) = &实参.vararg {
            self.绑定(a);
        }
        if let Some(a) = &实参.kwarg {
            self.绑定(a);
        }
    }

    fn 访问类定义(&mut self, c: &类定义, key: usize) {
        for d in &c.装饰器 {
            self.访问表达式(d);
        }
        for b in &c.基类 {
            self.访问表达式(b);
        }
        for k in &c.keywords {
            self.访问表达式(&k.值项);
        }
        self.绑定(&c.名称);
        let idx = self.压入作用域(作用域种类::类, c.名称.clone());
        self.node_scopes.insert(key, idx);
        for s in &c.函数体 {
            self.访问语句(s);
        }
        self.弹出作用域();
    }

    // —— 表达式 ——

    fn 访问表达式(&mut self, e: &表达式) {
        match e {
            表达式::布尔(_)
            | 表达式::None
            | 表达式::整数(_)
            | 表达式::浮点(_)
            | 表达式::文本(_) => {}
            表达式::格式文本(parts) => {
                for p in parts {
                    match p {
                        格式化部分::表达式(x) | 格式化部分::表达式转换(x, _) | 格式化部分::表达式格式(x, _) => {
                            self.访问表达式(x)
                        }
                        格式化部分::字面(_) => {}
                    }
                }
            }
            表达式::名字(id) => self.使用名称(id),
            表达式::属性 { 值, .. } => self.访问表达式(值),
            表达式::下标形式 { 值, index } => {
                self.访问表达式(值);
                self.访问表达式(index);
            }
            表达式::调用 {
                函数,
                实参,
                keywords,
            } => {
                self.访问表达式(函数);
                for a in 实参 {
                    self.访问表达式(&a.值项);
                }
                for k in keywords {
                    self.访问表达式(&k.值项);
                }
            }
            表达式::元组(elts) | 表达式::列表(elts) | 表达式::集合(elts) => {
                for e in elts {
                    self.访问表达式(e);
                }
            }
            表达式::字典(项目) => {
                for (k, v) in 项目 {
                    if let Some(k) = k {
                        self.访问表达式(k);
                    }
                    self.访问表达式(v);
                }
            }
            表达式::切片 { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    self.访问表达式(x);
                }
            }
            表达式::二元运算 { left, right, .. } => {
                self.访问表达式(left);
                self.访问表达式(right);
            }
            表达式::一元运算 { operand, .. } => self.访问表达式(operand),
            表达式::布尔运算 { values, .. } => {
                for v in values {
                    self.访问表达式(v);
                }
            }
            表达式::比较 {
                left, comparators, ..
            } => {
                self.访问表达式(left);
                for c in comparators {
                    self.访问表达式(c);
                }
            }
            表达式::条件表达式 {
                test,
                body,
                orelse,
            } => {
                self.访问表达式(test);
                self.访问表达式(body);
                self.访问表达式(orelse);
            }
            表达式::匿名函数 { 实参, body } => {
                let key = e as *const 表达式 as usize;
                let idx = self.压入作用域(作用域种类::匿名函数, "<匿名函数>".into());
                self.node_scopes.insert(key, idx);
                self.绑定参数(实参);
                self.访问表达式(body);
                self.弹出作用域();
            }
            表达式::推导 {
                种类: _,
                elt,
                值,
                generators,
            } => {
                let key = e as *const 表达式 as usize;
                let idx = self.压入作用域(作用域种类::推导, "<推导式>".into());
                self.node_scopes.insert(key, idx);
                self.访问生成器(generators);
                self.访问表达式(elt);
                if let Some(v) = 值 {
                    self.访问表达式(v);
                }
                self.弹出作用域();
            }
            表达式::星号(值) => self.访问表达式(值),
            表达式::让出自(v) => self.访问表达式(v),
            表达式::让出(值) => {
                if let Some(v) = 值 {
                    self.访问表达式(v);
                }
            }
            表达式::等待(值) => self.访问表达式(值),
            表达式::命名表达式 { 目标, 值 } => {
                self.访问表达式(值);
                self.访问目标(目标);
            }
        }
    }

    /// 推导式的 `for` 子句链。
    ///
    /// 第一个可迭代对象在**外层**作用域求值（与 CPython 一致），
    /// 其余可迭代对象与过滤条件在推导式作用域内求值。
    fn 访问生成器(&mut self, generators: &[推导]) {
        for (i, g) in generators.iter().enumerate() {
            if i == 0 {
                let outer = self.scopes[self.当前()].parent.unwrap();
                let saved = self.stack.pop().unwrap();
                self.stack.push(outer);
                self.访问表达式(&g.iter);
                self.stack.pop();
                self.stack.push(saved);
            } else {
                self.访问表达式(&g.iter);
            }
            self.访问目标(&g.目标);
            for cond in &g.ifs {
                self.访问表达式(cond);
            }
        }
    }

    /// 绑定目标：把赋值目标登记为本作用域的局部名。
    fn 访问目标(&mut self, e: &表达式) {
        match e {
            表达式::名字(id) => self.绑定(id),
            表达式::元组(elts) | 表达式::列表(elts) => {
                for x in elts {
                    self.访问目标(x);
                }
            }
            表达式::属性 { 值, .. } => self.访问读目标(值),
            表达式::下标形式 { 值, index } => {
                self.访问读目标(值);
                self.访问表达式(index);
            }
            表达式::切片 { .. } => self.访问读目标(e),
            表达式::星号(值) => self.访问目标(值),
            _ => self.访问读目标(e),
        }
    }

    /// 只读取、不绑定的目标（属性 / 下标）。
    fn 访问读目标(&mut self, e: &表达式) {
        match e {
            表达式::名字(id) => self.使用名称(id),
            表达式::属性 { 值, .. } => self.访问读目标(值),
            表达式::下标形式 { 值, index } => {
                self.访问读目标(值);
                self.访问读目标(index);
            }
            表达式::切片 { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    self.访问读目标(x);
                }
            }
            表达式::元组(elts) | 表达式::列表(elts) => {
                for x in elts {
                    self.访问读目标(x);
                }
            }
            _ => {}
        }
    }

    /// `match` 模式：捕获的名字是本作用域的局部名。
    fn 访问模式(&mut self, p: &模式节点) {
        match p {
            模式节点::通配 => {}
            模式节点::值(e) => self.访问表达式(e),
            模式节点::捕获(名称) => self.绑定(名称),
            模式节点::序列(ps) => {
                for p in ps {
                    self.访问模式(p);
                }
            }
            模式节点::映射(pairs, rest) => {
                for (k, v) in pairs {
                    self.访问表达式(k);
                    self.访问模式(v);
                }
                if let Some(r) = rest {
                    self.访问模式(r);
                }
            }
            模式节点::或(ps) => {
                for p in ps {
                    self.访问模式(p);
                }
            }
            模式节点::类 { 类, 实参, kwd_attrs } => {
                self.访问表达式(类);
                for a in 实参 {
                    self.访问模式(a);
                }
                for (_, v) in kwd_attrs {
                    self.访问模式(v);
                }
            }
        }
    }
}

/// 从作用域 `from` 向外查找名字 `名称` 的定义位置。
///
/// **只有函数类作用域（函数 / 匿名函数 / 推导式）才能提供闭包变量**。
/// 模块作用域里的名字永远通过全局命名空间访问，不会变成自由变量；
/// 类作用域同样不提供闭包。
fn 找归属(scopes: &[作用域], from: usize, 名称: &str) -> Option<usize> {
    let mut cur = scopes[from].parent;
    while let Some(i) = cur {
        let s = &scopes[i];
        if s.种类.提供闭包() && s.bound.contains(名称) && !s.全局变量表.contains(名称) {
            return Some(i);
        }
        cur = s.parent;
    }
    None
}

/// 判定每个作用域里每个名字的归属，并整理槽位顺序。
fn 解析(table: &mut 符号表对象) {
    let n = table.scopes.len();

    // 需要升级为闭包单元的名字：needed[作用域] = { 被内层捕获的名字 }
    let mut needed: Vec<HashSet<String>> = vec![HashSet::new(); n];
    // 自由变量的「定义来源」：origin[作用域][名字] = 定义它的作用域下标
    let mut origin: Vec<HashMap<String, usize>> = vec![HashMap::new(); n];

    // —— 第一遍：判定归属 ——
    for i in 0..n {
        let mut names: Vec<String> = table.scopes[i]
            .used
            .iter()
            .chain(table.scopes[i].bound.iter())
            .chain(table.scopes[i].nonlocals.iter())
            .cloned()
            .collect();
        names.sort();
        names.dedup();

        let mut kinds: HashMap<String, 符号种类> = HashMap::new();
        for 名称 in names {
            let s = &table.scopes[i];
            // 模块作用域：所有名字都走全局命名空间
            if s.种类 == 作用域种类::模块对象 {
                kinds.insert(名称, 符号种类::全局);
                continue;
            }
            let kind = if s.全局变量表.contains(&名称) {
                符号种类::全局
            } else if s.nonlocals.contains(&名称) {
                match 找归属(&table.scopes, i, &名称) {
                    Some(h) => {
                        needed[h].insert(名称.clone());
                        origin[i].insert(名称.clone(), h);
                        符号种类::自由
                    }
                    None => 符号种类::全局,
                }
            } else if s.bound.contains(&名称) {
                符号种类::局部
            } else {
                match 找归属(&table.scopes, i, &名称) {
                    Some(h) => {
                        needed[h].insert(名称.clone());
                        origin[i].insert(名称.clone(), h);
                        符号种类::自由
                    }
                    None => 符号种类::全局,
                }
            };
            kinds.insert(名称, kind);
        }
        table.scopes[i].symbols = kinds;
    }

    // —— 第二遍：闭包链传播 ——
    //
    // 若 `inner` 捕获了 `outer` 定义的变量 `x`，而两者之间还隔着若干作用域，
    // 这些中间作用域也必须持有 `x`（作为自由变量），否则闭包链断裂：
    // `inner` 只能从**直接外层**的单元数组里取到 `x`。
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            let 项目: Vec<(String, usize)> = origin[i]
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            for (名称, h) in 项目 {
                let mut j = table.scopes[i].parent;
                while let Some(jj) = j {
                    if jj == h {
                        break;
                    }
                    if !origin[jj].contains_key(&名称) {
                        origin[jj].insert(名称.clone(), h);
                        needed[h].insert(名称.clone());
                        // 中间作用域不得把这个名字当成局部变量
                        if table.scopes[jj].symbols.get(&名称) != Some(&符号种类::全局) {
                            table.scopes[jj].symbols.insert(名称.clone(), 符号种类::自由);
                        }
                        changed = true;
                    }
                    j = table.scopes[jj].parent;
                }
            }
        }
    }

    // —— 第三遍：被内层捕获的名字升级为闭包单元 ——
    for i in 0..n {
        let names: Vec<String> = needed[i].iter().cloned().collect();
        for 名称 in names {
            if table.scopes[i].symbols.get(&名称) == Some(&符号种类::局部) {
                table.scopes[i].symbols.insert(名称, 符号种类::单元);
            }
        }
    }

    // —— 第三遍：整理 varnames / cellvars / freevars ——
    for i in 0..n {
        let s = &table.scopes[i];
        let mut names: Vec<&String> = s.symbols.keys().collect();
        names.sort();
        let mut varnames = Vec::new();
        let mut cellvars = Vec::new();
        let mut freevars = Vec::new();
        for 名称 in names {
            match s.symbols[名称] {
                符号种类::局部 => varnames.push(名称.clone()),
                符号种类::单元 => {
                    cellvars.push(名称.clone());
                }
                符号种类::自由 => freevars.push(名称.clone()),
                符号种类::全局 => {}
            }
        }
        let 作用域 = &mut table.scopes[i];
        作用域.变量名表 = varnames;
        作用域.单元变量表 = cellvars;
        作用域.自由变量表 = freevars;
    }
}
