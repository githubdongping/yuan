//! 抽象语法树 —— 对应 CPython 的 `Python/ast.c` 与 `Include/internal/pycore_ast.h`。
//!
//! 结构与 CPython AST 同构（表达式/语句二分、`Expr` 持 `Box`、位置信息用
//! `line` 而非 `lineno+col_offset` 的完整结构），但去掉了 CPython 里
//! 为 C API 服务的可变链表与引用计数细节。

use std::fmt;

/// 源码位置（行、列均 1 起）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "第 {} 行第 {} 列", self.line, self.col)
    }
}

/// 带位置的信息。
#[derive(Clone, Debug)]
pub struct Spanned<T> {
    pub node: T,
    pub pos: Pos,
}

impl<T> Spanned<T> {
    pub fn new(node: T, pos: Pos) -> Self {
        Spanned { node, pos }
    }
}

/// 二元运算符。对应 CPython 的 `ast_operator`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    MatMul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    LShift,
    RShift,
    BitOr,
    BitXor,
    BitAnd,
}

impl BinOp {
    /// 反向运算符的槽名后缀，如 `Add` → `radd`。
    pub fn reflected(self) -> &'static str {
        match self {
            BinOp::Add => "radd",
            BinOp::Sub => "rsub",
            BinOp::Mul => "rmul",
            BinOp::MatMul => "rmatmul",
            BinOp::Div => "rtruediv",
            BinOp::FloorDiv => "rfloordiv",
            BinOp::Mod => "rmod",
            BinOp::Pow => "rpow",
            BinOp::LShift => "rlshift",
            BinOp::RShift => "rrshift",
            BinOp::BitOr => "ror",
            BinOp::BitXor => "rxor",
            BinOp::BitAnd => "rand",
        }
    }

    /// 原地运算符的槽名后缀，如 `Add` → `iadd`。
    pub fn inplace(self) -> &'static str {
        match self {
            BinOp::Add => "iadd",
            BinOp::Sub => "isub",
            BinOp::Mul => "imul",
            BinOp::MatMul => "imatmul",
            BinOp::Div => "itruediv",
            BinOp::FloorDiv => "ifloordiv",
            BinOp::Mod => "imod",
            BinOp::Pow => "ipow",
            BinOp::LShift => "ilshift",
            BinOp::RShift => "irshift",
            BinOp::BitOr => "ior",
            BinOp::BitXor => "ixor",
            BinOp::BitAnd => "iand",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::MatMul => "@",
            BinOp::Div => "/",
            BinOp::FloorDiv => "//",
            BinOp::Mod => "%",
            BinOp::Pow => "**",
            BinOp::LShift => "<<",
            BinOp::RShift => ">>",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::BitAnd => "&",
        }
    }
}

/// 一元运算符。对应 CPython 的 `ast_unaryop`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp {
    Not,
    UAdd,
    USub,
    Invert,
}

impl UnOp {
    pub fn symbol(self) -> &'static str {
        match self {
            UnOp::Not => "非",
            UnOp::UAdd => "+",
            UnOp::USub => "-",
            UnOp::Invert => "~",
        }
    }
}

/// 布尔运算符。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoolOp {
    And,
    Or,
}

impl BoolOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BoolOp::And => "与",
            BoolOp::Or => "或",
        }
    }
}

/// 比较运算符。对应 CPython 的 `ast_cmpop`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CmpOp {
    Eq,
    NotEq,
    Lt,
    LtE,
    Gt,
    GtE,
    Is,
    IsNot,
    In,
    NotIn,
}

impl CmpOp {
    pub fn symbol(self) -> &'static str {
        match self {
            CmpOp::Eq => "==",
            CmpOp::NotEq => "!=",
            CmpOp::Lt => "<",
            CmpOp::LtE => "<=",
            CmpOp::Gt => ">",
            CmpOp::GtE => ">=",
            CmpOp::Is => "是",
            CmpOp::IsNot => "不是",
            CmpOp::In => "在",
            CmpOp::NotIn => "不在",
        }
    }
}

/// 调用实参。`name` 为 `None` 表示 `*args` 解包。
#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

/// 关键字实参。
#[derive(Clone, Debug)]
pub struct Keyword {
    pub name: String,
    pub value: Expr,
}

/// 形参表。对应 CPython 的 `ast_arguments`。
#[derive(Clone, Debug, Default)]
pub struct Arguments {
    /// 仅位置参数（`/` 之前）。
    pub posonly: Vec<String>,
    /// 位置或关键字参数。
    pub args: Vec<String>,
    /// `*args`。
    pub vararg: Option<String>,
    /// 仅关键字参数。
    pub kwonly: Vec<String>,
    /// 仅关键字参数的默认值（与 `kwonly` 等长）。
    pub kw_defaults: Vec<Option<Expr>>,
    /// `**kwargs`。
    pub kwarg: Option<String>,
    /// 位置参数的默认值（与 `args` 尾部对应）。
    pub defaults: Vec<Expr>,
    /// 形参注解：`名字 → 注解表达式`（`定义 甲(x: 整数)` 里的 `整数`）。
    ///
    /// 用一个扁平的「名字→注解」表而不是平行数组，是因为注解只被静态类型检查
    /// （[`crate::typeck`]）按名字查，顺序无所谓；而 `posonly`/`args`/`kwonly`
    /// 的顺序对运行时绑定是有意义的，不能为了对齐注解去动它们。
    pub annotations: Vec<(String, Expr)>,
}

/// `f"..."` 的一个片段。
#[derive(Clone, Debug)]
pub enum FStrPart {
    /// 字面文本。
    Lit(String),
    /// `{表达式}`。
    Expr(Expr),
    /// `{表达式!转换}`，转换取 `s` / `r` / `a`。
    ExprConv(Expr, char),
    /// `{表达式:格式规格}`。
    ExprFormat(Expr, String),
}

/// 表达式。对应 CPython 的 `ast_expr`。
#[derive(Clone, Debug)]
pub enum Expr {
    Bool(bool),
    None,
    Int(i64),
    Float(f64),
    Str(String),
    FStr(Vec<FStrPart>),
    Name(String),
    Attribute {
        value: Box<Expr>,
        attr: String,
    },
    Call {
        func: Box<Expr>,
        args: Vec<Arg>,
        keywords: Vec<Keyword>,
    },
    /// 下标访问 `a[b]`。
    Subscript {
        /// 被下标的对象。
        value: Box<Expr>,
        /// 下标表达式。
        index: Box<Expr>,
    },
    Tuple(Vec<Expr>),
    List(Vec<Expr>),
    /// 字典字面量；`None` 的键表示 `**expr` 解包。
    Dict(Vec<(Option<Expr>, Expr)>),
    Set(Vec<Expr>),
    Slice {
        lower: Option<Box<Expr>>,
        upper: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
    BinOp {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    UnaryOp {
        op: UnOp,
        operand: Box<Expr>,
    },
    BoolOp {
        op: BoolOp,
        values: Vec<Expr>,
    },
    Compare {
        left: Box<Expr>,
        ops: Vec<CmpOp>,
        comparators: Vec<Expr>,
    },
    IfExp {
        test: Box<Expr>,
        body: Box<Expr>,
        orelse: Box<Expr>,
    },
    Lambda {
        args: Box<Arguments>,
        body: Box<Expr>,
    },
    Comprehension {
        kind: CompKind,
        elt: Box<Expr>,
        value: Option<Box<Expr>>,
        generators: Vec<Comprehension>,
    },
    /// `*expr`（仅在调用与容器字面量中出现）。
    Starred(Box<Expr>),
    Yield(Option<Box<Expr>>),
    /// `让出自 e`（yield from）：把 `e` 的每个元素依次让出。
    YieldFrom(Box<Expr>),
    Await(Box<Expr>),
    /// `名字 := 值`。
    NamedExpr {
        target: Box<Expr>,
        value: Box<Expr>,
    },
}

/// 推导式类型。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompKind {
    List,
    Set,
    Dict,
    Generator,
}

/// 推导式的 `for` 子句。
#[derive(Clone, Debug)]
pub struct Comprehension {
    pub target: Expr,
    pub iter: Expr,
    pub ifs: Vec<Expr>,
    pub is_async: bool,
}

/// 导入别名。
#[derive(Clone, Debug)]
pub struct Alias {
    pub name: String,
    pub asname: Option<String>,
}

/// 函数定义。
#[derive(Clone, Debug)]
pub struct FunctionDef {
    /// `异步 定义`：调用后得到协程对象。
    pub is_async: bool,
    pub name: String,
    pub args: Arguments,
    pub body: Vec<Stmt>,
    pub decorators: Vec<Expr>,
    pub returns: Option<Expr>,
    pub doc: Option<String>,
}

/// 类定义。
#[derive(Clone, Debug)]
pub struct ClassDef {
    pub name: String,
    pub bases: Vec<Expr>,
    pub keywords: Vec<Keyword>,
    pub body: Vec<Stmt>,
    pub decorators: Vec<Expr>,
    pub doc: Option<String>,
}

/// `except` 子句。
#[derive(Clone, Debug)]
pub struct ExceptHandler {
    pub typ: Option<Expr>,
    pub name: Option<String>,
    pub body: Vec<Stmt>,
    /// `捕获*`：按异常组拆分处理（`except*`）。
    pub is_group: bool,
}

/// `with` 子句。
#[derive(Clone, Debug)]
pub struct WithItem {
    pub context: Expr,
    pub optional_vars: Option<Expr>,
}

/// `match` 的一个分支。
#[derive(Clone, Debug)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

/// `match` 模式。
#[derive(Clone, Debug)]
pub enum Pattern {
    /// 捕获全部（`_`）。
    Wildcard,
    /// 字面量匹配。
    Value(Expr),
    /// 捕获单个名字。
    Capture(String),
    /// 序列模式。
    Sequence(Vec<Pattern>),
    /// 映射模式。
    Mapping(Vec<(Expr, Pattern)>, Option<Box<Pattern>>),
    /// 或模式。
    Or(Vec<Pattern>),
    /// 类模式。
    Class { cls: Expr, args: Vec<Pattern>, kwd_attrs: Vec<(String, Pattern)> },
}

/// 语句节点种类。对应 CPython 的 `ast_stmt`。
#[derive(Clone, Debug)]
pub enum StmtNode {
    Expr(Expr),
    Assign {
        targets: Vec<Expr>,
        value: Expr,
    },
    AugAssign {
        target: Expr,
        op: BinOp,
        value: Expr,
    },
    AnnAssign {
        target: Expr,
        annotation: Expr,
        value: Option<Expr>,
    },
    Return(Option<Expr>),
    Delete(Vec<Expr>),
    Pass,
    Break,
    Continue,
    If {
        test: Expr,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
    },
    While {
        test: Expr,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
    },
    For {
        target: Expr,
        iter: Expr,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
        /// 异步 循环：走 __异步迭代器__ / __等待下一个__ 协议。
        is_async: bool,
    },
    FunctionDef(FunctionDef),
    ClassDef(ClassDef),
    Import {
        names: Vec<Alias>,
    },
    ImportFrom {
        module: String,
        names: Vec<Alias>,
        level: usize,
    },
    Global(Vec<String>),
    Nonlocal(Vec<String>),
    Try {
        body: Vec<Stmt>,
        handlers: Vec<ExceptHandler>,
        orelse: Vec<Stmt>,
        finalbody: Vec<Stmt>,
    },
    Raise {
        exc: Option<Expr>,
        cause: Option<Expr>,
    },
    Assert {
        test: Expr,
        msg: Option<Expr>,
    },
    With {
        items: Vec<WithItem>,
        body: Vec<Stmt>,
        /// 异步 使用：走 __进入异步__ / __退出异步__ 协议。
        is_async: bool,
    },
    Match {
        subject: Expr,
        cases: Vec<MatchCase>,
    },
}

/// 语句 = 节点 + 起始位置。
///
/// 位置取该语句**第一个记号**的行列（行、列均 1 起）。CPython 的每条
/// 字节码都带行号，运行期回溯才能报出 `File "x.py", line 42`；这里把
/// 位置挂在语句节点上，编译器在生成指令时直接取用。
///
/// 嵌套语句（`如果` / `当` / `循环` / `尝试` 的语句体）各自带自己的位置。
pub type Stmt = Spanned<StmtNode>;

/// 一个可执行单元：模块（顶层）或函数体。
#[derive(Clone, Debug)]
pub struct Mod {
    pub body: Vec<Stmt>,
}
