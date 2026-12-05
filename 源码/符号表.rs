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
    ClassDef, Comprehension, Expr, FStrPart, FunctionDef, Mod, Pattern, Stmt, StmtNode,
};

/// 作用域种类。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScopeKind {
    /// 模块顶层。
    Module,
    /// 函数体。
    Function,
    /// 匿名函数体。
    Lambda,
    /// 类体。
    Class,
    /// 推导式。
    Comprehension,
}

impl ScopeKind {
    /// 是否提供闭包（能被内层作用域捕获）。
    pub fn provides_closure(&self) -> bool {
        matches!(
            self,
            ScopeKind::Function | ScopeKind::Lambda | ScopeKind::Comprehension
        )
    }
}

/// 名字归属。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SymbolKind {
    /// 本作用域的局部变量（走快速局部槽）。
    Local,
    /// 本作用域定义、被内层捕获（走闭包单元）。
    Cell,
    /// 来自外层作用域的闭包变量。
    Free,
    /// 全局变量。
    Global,
}

/// 一个作用域。
#[derive(Debug)]
pub struct Scope {
    /// 作用域种类。
    pub kind: ScopeKind,
    /// 作用域名（函数名 / 类名 / `<模块>`）。
    pub name: String,
    /// 父作用域下标。
    pub parent: Option<usize>,
    /// 子作用域下标。
    pub children: Vec<usize>,
    /// 本作用域中赋值或作为形参出现的名字。
    pub bound: HashSet<String>,
    /// 本作用域中读取的名字。
    pub used: HashSet<String>,
    /// `global` 声明的名字。
    pub globals: HashSet<String>,
    /// `nonlocal` 声明的名字。
    pub nonlocals: HashSet<String>,
    /// 最终的名字归属表。
    pub symbols: HashMap<String, SymbolKind>,
    /// 局部变量顺序（索引即槽位）。
    pub varnames: Vec<String>,
    /// 闭包单元顺序（本作用域定义、被内层捕获）。
    pub cellvars: Vec<String>,
    /// 自由变量顺序（来自外层）。
    pub freevars: Vec<String>,
}

impl Scope {
    fn new(kind: ScopeKind, name: String, parent: Option<usize>) -> Self {
        Scope {
            kind,
            name,
            parent,
            children: Vec::new(),
            bound: HashSet::new(),
            used: HashSet::new(),
            globals: HashSet::new(),
            nonlocals: HashSet::new(),
            symbols: HashMap::new(),
            varnames: Vec::new(),
            cellvars: Vec::new(),
            freevars: Vec::new(),
        }
    }
}

/// 符号表。
#[derive(Debug)]
pub struct SymTable {
    /// 所有作用域。
    pub scopes: Vec<Scope>,
    /// 模块作用域下标。
    pub root: usize,
    /// AST 节点地址 → 该节点引入的子作用域下标。
    ///
    /// 编译器与符号表构建器借用**同一棵 AST**，因此节点的地址稳定，
    /// 可以用它把「函数定义语句 / 类定义语句 / 匿名函数表达式 / 推导式表达式」
    /// 精确对应到它们各自的作用域。
    pub node_scopes: HashMap<usize, usize>,
}

impl SymTable {
    /// 取作用域。
    pub fn scope(&self, idx: usize) -> &Scope {
        &self.scopes[idx]
    }

    /// 查名字的归属。
    pub fn symbol_kind(&self, scope: usize, name: &str) -> SymbolKind {
        self.scopes[scope]
            .symbols
            .get(name)
            .copied()
            .unwrap_or(SymbolKind::Global)
    }

    /// 局部变量下标。
    pub fn varname_index(&self, scope: usize, name: &str) -> Option<usize> {
        self.scopes[scope].varnames.iter().position(|n| n == name)
    }

    /// 闭包单元下标（本作用域定义）。
    pub fn cellvar_index(&self, scope: usize, name: &str) -> Option<usize> {
        self.scopes[scope].cellvars.iter().position(|n| n == name)
    }

    /// 自由变量下标（来自外层）。
    pub fn freevar_index(&self, scope: usize, name: &str) -> Option<usize> {
        self.scopes[scope].freevars.iter().position(|n| n == name)
    }

    /// 取某个 AST 节点引入的作用域下标。
    pub fn scope_of_node(&self, node: *const ()) -> Option<usize> {
        self.node_scopes.get(&(node as usize)).copied()
    }
}

/// 构建符号表。
pub fn build(mod_ast: &Mod) -> SymTable {
    let mut b = Builder {
        scopes: vec![Scope::new(ScopeKind::Module, "<模块>".into(), None)],
        stack: vec![0],
        node_scopes: HashMap::new(),
    };
    for stmt in &mod_ast.body {
        b.visit_stmt(stmt);
    }
    let mut table = SymTable {
        scopes: b.scopes,
        root: 0,
        node_scopes: b.node_scopes,
    };
    resolve(&mut table);
    table
}

struct Builder {
    scopes: Vec<Scope>,
    stack: Vec<usize>,
    node_scopes: HashMap<usize, usize>,
}

impl Builder {
    fn cur(&self) -> usize {
        *self.stack.last().unwrap()
    }

    fn push_scope(&mut self, kind: ScopeKind, name: String) -> usize {
        let parent = self.cur();
        let idx = self.scopes.len();
        self.scopes.push(Scope::new(kind, name, Some(parent)));
        self.scopes[parent].children.push(idx);
        self.stack.push(idx);
        idx
    }

    fn pop_scope(&mut self) {
        self.stack.pop();
    }

    /// 登记一个绑定名。
    ///
    /// 若该名字已被 `global` / `nonlocal` 声明，则不再算作本作用域的局部名。
    fn bind(&mut self, name: &str) {
        let c = self.cur();
        if self.scopes[c].globals.contains(name) || self.scopes[c].nonlocals.contains(name) {
            return;
        }
        self.scopes[c].bound.insert(name.to_string());
    }

    fn use_name(&mut self, name: &str) {
        let c = self.cur();
        self.scopes[c].used.insert(name.to_string());
    }

    // —— 语句 ——

    fn visit_stmt(&mut self, stmt: &Stmt) {
        let key = stmt as *const Stmt as usize;
        match &stmt.node {
            StmtNode::Expr(e) => self.visit_expr(e),
            StmtNode::Assign { targets, value } => {
                self.visit_expr(value);
                for t in targets {
                    self.visit_target(t);
                }
            }
            StmtNode::AugAssign { target, value, .. } => {
                // `x += v` 先读 x 再写 x
                self.visit_expr(value);
                self.visit_read_target(target);
                self.visit_target(target);
            }
            StmtNode::AnnAssign {
                target,
                annotation,
                value,
            } => {
                if let Some(v) = value {
                    self.visit_expr(v);
                }
                self.visit_expr(annotation);
                self.visit_target(target);
            }
            StmtNode::Return(value) => {
                if let Some(v) = value {
                    self.visit_expr(v);
                }
            }
            StmtNode::Delete(targets) => {
                for t in targets {
                    self.visit_read_target(t);
                }
            }
            StmtNode::Pass | StmtNode::Break | StmtNode::Continue => {}
            StmtNode::If { test, body, orelse } => {
                self.visit_expr(test);
                for s in body {
                    self.visit_stmt(s);
                }
                for s in orelse {
                    self.visit_stmt(s);
                }
            }
            StmtNode::While { test, body, orelse } => {
                self.visit_expr(test);
                for s in body {
                    self.visit_stmt(s);
                }
                for s in orelse {
                    self.visit_stmt(s);
                }
            }
            StmtNode::For {
                target,
                iter,
                body,
                orelse,
                ..
            } => {
                self.visit_expr(iter);
                self.visit_target(target);
                for s in body {
                    self.visit_stmt(s);
                }
                for s in orelse {
                    self.visit_stmt(s);
                }
            }
            StmtNode::FunctionDef(f) => self.visit_function_def(f, key),
            StmtNode::ClassDef(c) => self.visit_class_def(c, key),
            StmtNode::Import { names } => {
                for alias in names {
                    let bind_name = alias.asname.clone().unwrap_or_else(|| {
                        alias
                            .name
                            .split('.')
                            .next()
                            .unwrap_or(&alias.name)
                            .to_string()
                    });
                    self.bind(&bind_name);
                }
            }
            StmtNode::ImportFrom { names, .. } => {
                for alias in names {
                    let bind_name = alias.asname.clone().unwrap_or_else(|| alias.name.clone());
                    self.bind(&bind_name);
                }
            }
            StmtNode::Global(names) => {
                let c = self.cur();
                for n in names {
                    self.scopes[c].globals.insert(n.clone());
                    self.scopes[c].bound.remove(n);
                }
            }
            StmtNode::Nonlocal(names) => {
                let c = self.cur();
                for n in names {
                    self.scopes[c].nonlocals.insert(n.clone());
                    self.scopes[c].bound.remove(n);
                }
            }
            StmtNode::Try {
                body,
                handlers,
                orelse,
                finalbody,
            } => {
                for s in body {
                    self.visit_stmt(s);
                }
                for h in handlers {
                    if let Some(t) = &h.typ {
                        self.visit_expr(t);
                    }
                    if let Some(n) = &h.name {
                        self.bind(n);
                    }
                    for s in &h.body {
                        self.visit_stmt(s);
                    }
                }
                for s in orelse {
                    self.visit_stmt(s);
                }
                for s in finalbody {
                    self.visit_stmt(s);
                }
            }
            StmtNode::Raise { exc, cause } => {
                if let Some(e) = exc {
                    self.visit_expr(e);
                }
                if let Some(c) = cause {
                    self.visit_expr(c);
                }
            }
            StmtNode::Assert { test, msg } => {
                self.visit_expr(test);
                if let Some(m) = msg {
                    self.visit_expr(m);
                }
            }
            StmtNode::With { items, body, .. } => {
                for item in items {
                    self.visit_expr(&item.context);
                    if let Some(v) = &item.optional_vars {
                        self.visit_target(v);
                    }
                }
                for s in body {
                    self.visit_stmt(s);
                }
            }
            StmtNode::Match { subject, cases } => {
                self.visit_expr(subject);
                for case in cases {
                    self.visit_pattern(&case.pattern);
                    if let Some(g) = &case.guard {
                        self.visit_expr(g);
                    }
                    for s in &case.body {
                        self.visit_stmt(s);
                    }
                }
            }
        }
    }

    fn visit_function_def(&mut self, f: &FunctionDef, key: usize) {
        // 装饰器与默认值在**定义处**作用域求值
        for d in &f.decorators {
            self.visit_expr(d);
        }
        for a in &f.args.defaults {
            self.visit_expr(a);
        }
        for v in &f.args.kw_defaults {
            if let Some(v) = v {
                self.visit_expr(v);
            }
        }
        if let Some(r) = &f.returns {
            self.visit_expr(r);
        }
        self.bind(&f.name);
        let idx = self.push_scope(ScopeKind::Function, f.name.clone());
        self.node_scopes.insert(key, idx);
        self.bind_params(&f.args);
        for s in &f.body {
            self.visit_stmt(s);
        }
        self.pop_scope();
    }

    fn bind_params(&mut self, args: &crate::语法树::Arguments) {
        for a in &args.posonly {
            self.bind(a);
        }
        for a in &args.args {
            self.bind(a);
        }
        for a in &args.kwonly {
            self.bind(a);
        }
        if let Some(a) = &args.vararg {
            self.bind(a);
        }
        if let Some(a) = &args.kwarg {
            self.bind(a);
        }
    }

    fn visit_class_def(&mut self, c: &ClassDef, key: usize) {
        for d in &c.decorators {
            self.visit_expr(d);
        }
        for b in &c.bases {
            self.visit_expr(b);
        }
        for k in &c.keywords {
            self.visit_expr(&k.value);
        }
        self.bind(&c.name);
        let idx = self.push_scope(ScopeKind::Class, c.name.clone());
        self.node_scopes.insert(key, idx);
        for s in &c.body {
            self.visit_stmt(s);
        }
        self.pop_scope();
    }

    // —— 表达式 ——

    fn visit_expr(&mut self, e: &Expr) {
        match e {
            Expr::Bool(_)
            | Expr::None
            | Expr::Int(_)
            | Expr::Float(_)
            | Expr::Str(_) => {}
            Expr::FStr(parts) => {
                for p in parts {
                    match p {
                        FStrPart::Expr(x) | FStrPart::ExprConv(x, _) | FStrPart::ExprFormat(x, _) => {
                            self.visit_expr(x)
                        }
                        FStrPart::Lit(_) => {}
                    }
                }
            }
            Expr::Name(id) => self.use_name(id),
            Expr::Attribute { value, .. } => self.visit_expr(value),
            Expr::Subscript { value, index } => {
                self.visit_expr(value);
                self.visit_expr(index);
            }
            Expr::Call {
                func,
                args,
                keywords,
            } => {
                self.visit_expr(func);
                for a in args {
                    self.visit_expr(&a.value);
                }
                for k in keywords {
                    self.visit_expr(&k.value);
                }
            }
            Expr::Tuple(elts) | Expr::List(elts) | Expr::Set(elts) => {
                for e in elts {
                    self.visit_expr(e);
                }
            }
            Expr::Dict(items) => {
                for (k, v) in items {
                    if let Some(k) = k {
                        self.visit_expr(k);
                    }
                    self.visit_expr(v);
                }
            }
            Expr::Slice { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    self.visit_expr(x);
                }
            }
            Expr::BinOp { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            Expr::UnaryOp { operand, .. } => self.visit_expr(operand),
            Expr::BoolOp { values, .. } => {
                for v in values {
                    self.visit_expr(v);
                }
            }
            Expr::Compare {
                left, comparators, ..
            } => {
                self.visit_expr(left);
                for c in comparators {
                    self.visit_expr(c);
                }
            }
            Expr::IfExp {
                test,
                body,
                orelse,
            } => {
                self.visit_expr(test);
                self.visit_expr(body);
                self.visit_expr(orelse);
            }
            Expr::Lambda { args, body } => {
                let key = e as *const Expr as usize;
                let idx = self.push_scope(ScopeKind::Lambda, "<匿名函数>".into());
                self.node_scopes.insert(key, idx);
                self.bind_params(args);
                self.visit_expr(body);
                self.pop_scope();
            }
            Expr::Comprehension {
                kind: _,
                elt,
                value,
                generators,
            } => {
                let key = e as *const Expr as usize;
                let idx = self.push_scope(ScopeKind::Comprehension, "<推导式>".into());
                self.node_scopes.insert(key, idx);
                self.visit_generators(generators);
                self.visit_expr(elt);
                if let Some(v) = value {
                    self.visit_expr(v);
                }
                self.pop_scope();
            }
            Expr::Starred(value) => self.visit_expr(value),
            Expr::YieldFrom(v) => self.visit_expr(v),
            Expr::Yield(value) => {
                if let Some(v) = value {
                    self.visit_expr(v);
                }
            }
            Expr::Await(value) => self.visit_expr(value),
            Expr::NamedExpr { target, value } => {
                self.visit_expr(value);
                self.visit_target(target);
            }
        }
    }

    /// 推导式的 `for` 子句链。
    ///
    /// 第一个可迭代对象在**外层**作用域求值（与 CPython 一致），
    /// 其余可迭代对象与过滤条件在推导式作用域内求值。
    fn visit_generators(&mut self, generators: &[Comprehension]) {
        for (i, g) in generators.iter().enumerate() {
            if i == 0 {
                let outer = self.scopes[self.cur()].parent.unwrap();
                let saved = self.stack.pop().unwrap();
                self.stack.push(outer);
                self.visit_expr(&g.iter);
                self.stack.pop();
                self.stack.push(saved);
            } else {
                self.visit_expr(&g.iter);
            }
            self.visit_target(&g.target);
            for cond in &g.ifs {
                self.visit_expr(cond);
            }
        }
    }

    /// 绑定目标：把赋值目标登记为本作用域的局部名。
    fn visit_target(&mut self, e: &Expr) {
        match e {
            Expr::Name(id) => self.bind(id),
            Expr::Tuple(elts) | Expr::List(elts) => {
                for x in elts {
                    self.visit_target(x);
                }
            }
            Expr::Attribute { value, .. } => self.visit_read_target(value),
            Expr::Subscript { value, index } => {
                self.visit_read_target(value);
                self.visit_expr(index);
            }
            Expr::Slice { .. } => self.visit_read_target(e),
            Expr::Starred(value) => self.visit_target(value),
            _ => self.visit_read_target(e),
        }
    }

    /// 只读取、不绑定的目标（属性 / 下标）。
    fn visit_read_target(&mut self, e: &Expr) {
        match e {
            Expr::Name(id) => self.use_name(id),
            Expr::Attribute { value, .. } => self.visit_read_target(value),
            Expr::Subscript { value, index } => {
                self.visit_read_target(value);
                self.visit_read_target(index);
            }
            Expr::Slice { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    self.visit_read_target(x);
                }
            }
            Expr::Tuple(elts) | Expr::List(elts) => {
                for x in elts {
                    self.visit_read_target(x);
                }
            }
            _ => {}
        }
    }

    /// `match` 模式：捕获的名字是本作用域的局部名。
    fn visit_pattern(&mut self, p: &Pattern) {
        match p {
            Pattern::Wildcard => {}
            Pattern::Value(e) => self.visit_expr(e),
            Pattern::Capture(name) => self.bind(name),
            Pattern::Sequence(ps) => {
                for p in ps {
                    self.visit_pattern(p);
                }
            }
            Pattern::Mapping(pairs, rest) => {
                for (k, v) in pairs {
                    self.visit_expr(k);
                    self.visit_pattern(v);
                }
                if let Some(r) = rest {
                    self.visit_pattern(r);
                }
            }
            Pattern::Or(ps) => {
                for p in ps {
                    self.visit_pattern(p);
                }
            }
            Pattern::Class { cls, args, kwd_attrs } => {
                self.visit_expr(cls);
                for a in args {
                    self.visit_pattern(a);
                }
                for (_, v) in kwd_attrs {
                    self.visit_pattern(v);
                }
            }
        }
    }
}

/// 从作用域 `from` 向外查找名字 `name` 的定义位置。
///
/// **只有函数类作用域（函数 / 匿名函数 / 推导式）才能提供闭包变量**。
/// 模块作用域里的名字永远通过全局命名空间访问，不会变成自由变量；
/// 类作用域同样不提供闭包。
fn find_home(scopes: &[Scope], from: usize, name: &str) -> Option<usize> {
    let mut cur = scopes[from].parent;
    while let Some(i) = cur {
        let s = &scopes[i];
        if s.kind.provides_closure() && s.bound.contains(name) && !s.globals.contains(name) {
            return Some(i);
        }
        cur = s.parent;
    }
    None
}

/// 判定每个作用域里每个名字的归属，并整理槽位顺序。
fn resolve(table: &mut SymTable) {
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

        let mut kinds: HashMap<String, SymbolKind> = HashMap::new();
        for name in names {
            let s = &table.scopes[i];
            // 模块作用域：所有名字都走全局命名空间
            if s.kind == ScopeKind::Module {
                kinds.insert(name, SymbolKind::Global);
                continue;
            }
            let kind = if s.globals.contains(&name) {
                SymbolKind::Global
            } else if s.nonlocals.contains(&name) {
                match find_home(&table.scopes, i, &name) {
                    Some(h) => {
                        needed[h].insert(name.clone());
                        origin[i].insert(name.clone(), h);
                        SymbolKind::Free
                    }
                    None => SymbolKind::Global,
                }
            } else if s.bound.contains(&name) {
                SymbolKind::Local
            } else {
                match find_home(&table.scopes, i, &name) {
                    Some(h) => {
                        needed[h].insert(name.clone());
                        origin[i].insert(name.clone(), h);
                        SymbolKind::Free
                    }
                    None => SymbolKind::Global,
                }
            };
            kinds.insert(name, kind);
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
            let items: Vec<(String, usize)> = origin[i]
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            for (name, h) in items {
                let mut j = table.scopes[i].parent;
                while let Some(jj) = j {
                    if jj == h {
                        break;
                    }
                    if !origin[jj].contains_key(&name) {
                        origin[jj].insert(name.clone(), h);
                        needed[h].insert(name.clone());
                        // 中间作用域不得把这个名字当成局部变量
                        if table.scopes[jj].symbols.get(&name) != Some(&SymbolKind::Global) {
                            table.scopes[jj].symbols.insert(name.clone(), SymbolKind::Free);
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
        for name in names {
            if table.scopes[i].symbols.get(&name) == Some(&SymbolKind::Local) {
                table.scopes[i].symbols.insert(name, SymbolKind::Cell);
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
        for name in names {
            match s.symbols[name] {
                SymbolKind::Local => varnames.push(name.clone()),
                SymbolKind::Cell => {
                    cellvars.push(name.clone());
                }
                SymbolKind::Free => freevars.push(name.clone()),
                SymbolKind::Global => {}
            }
        }
        let scope = &mut table.scopes[i];
        scope.varnames = varnames;
        scope.cellvars = cellvars;
        scope.freevars = freevars;
    }
}
