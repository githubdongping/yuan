//! 抽象语法树 —— 对应 CPython 的 `Python/ast.c` 与 `Include/internal/pycore_ast.h`。
//!
//! 结构与 CPython AST 同构（表达式/语句二分、`表达式` 持 `Box`、位置信息用
//! `line` 而非 `lineno+col_offset` 的完整结构），但去掉了 CPython 里
//! 为 C API 服务的可变链表与引用计数细节。

use std::fmt;

/// 源码位置（行、列均 1 起）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct 位置 {
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for 位置 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "第 {} 行第 {} 列", self.line, self.col)
    }
}

/// 带位置的信息。
#[derive(Clone, Debug)]
pub struct 带位置<T> {
    pub node: T,
    pub pos: 位置,
}

impl<T> 带位置<T> {
    pub fn new(node: T, pos: 位置) -> Self {
        带位置 { node, pos }
    }
}

/// 二元运算符。对应 CPython 的 `ast_operator`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 二元运算 {
    Add,
    Sub,
    Mul,
    MatMul,
    Div,
    FloorDiv,
    模块节点,
    Pow,
    LShift,
    RShift,
    BitOr,
    BitXor,
    BitAnd,
}

impl 二元运算 {
    /// 反向运算符的槽名后缀，如 `Add` → `radd`。
    pub fn reflected(self) -> &'static str {
        match self {
            二元运算::Add => "radd",
            二元运算::Sub => "rsub",
            二元运算::Mul => "rmul",
            二元运算::MatMul => "rmatmul",
            二元运算::Div => "rtruediv",
            二元运算::FloorDiv => "rfloordiv",
            二元运算::模块节点 => "rmod",
            二元运算::Pow => "rpow",
            二元运算::LShift => "rlshift",
            二元运算::RShift => "rrshift",
            二元运算::BitOr => "ror",
            二元运算::BitXor => "rxor",
            二元运算::BitAnd => "rand",
        }
    }

    /// 原地运算符的槽名后缀，如 `Add` → `iadd`。
    pub fn inplace(self) -> &'static str {
        match self {
            二元运算::Add => "iadd",
            二元运算::Sub => "isub",
            二元运算::Mul => "imul",
            二元运算::MatMul => "imatmul",
            二元运算::Div => "itruediv",
            二元运算::FloorDiv => "ifloordiv",
            二元运算::模块节点 => "imod",
            二元运算::Pow => "ipow",
            二元运算::LShift => "ilshift",
            二元运算::RShift => "irshift",
            二元运算::BitOr => "ior",
            二元运算::BitXor => "ixor",
            二元运算::BitAnd => "iand",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            二元运算::Add => "+",
            二元运算::Sub => "-",
            二元运算::Mul => "*",
            二元运算::MatMul => "@",
            二元运算::Div => "/",
            二元运算::FloorDiv => "//",
            二元运算::模块节点 => "%",
            二元运算::Pow => "**",
            二元运算::LShift => "<<",
            二元运算::RShift => ">>",
            二元运算::BitOr => "|",
            二元运算::BitXor => "^",
            二元运算::BitAnd => "&",
        }
    }
}

/// 一元运算符。对应 CPython 的 `ast_unaryop`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 一元运算 {
    Not,
    UAdd,
    USub,
    Invert,
}

impl 一元运算 {
    pub fn symbol(self) -> &'static str {
        match self {
            一元运算::Not => "非",
            一元运算::UAdd => "+",
            一元运算::USub => "-",
            一元运算::Invert => "~",
        }
    }
}

/// 布尔运算符。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 布尔运算 {
    And,
    Or,
}

impl 布尔运算 {
    pub fn symbol(self) -> &'static str {
        match self {
            布尔运算::And => "与",
            布尔运算::Or => "或",
        }
    }
}

/// 比较运算符。对应 CPython 的 `ast_cmpop`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 比较运算 {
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

impl 比较运算 {
    pub fn symbol(self) -> &'static str {
        match self {
            比较运算::Eq => "==",
            比较运算::NotEq => "!=",
            比较运算::Lt => "<",
            比较运算::LtE => "<=",
            比较运算::Gt => ">",
            比较运算::GtE => ">=",
            比较运算::Is => "是",
            比较运算::IsNot => "不是",
            比较运算::In => "在",
            比较运算::NotIn => "不在",
        }
    }
}

/// 调用实参。`name` 为 `None` 表示 `*args` 解包。
#[derive(Clone, Debug)]
pub struct 实参节点 {
    pub name: Option<String>,
    pub value: 表达式,
}

/// 关键字实参。
#[derive(Clone, Debug)]
pub struct 关键字实参 {
    pub name: String,
    pub value: 表达式,
}

/// 形参表。对应 CPython 的 `ast_arguments`。
#[derive(Clone, Debug, Default)]
pub struct 形参表 {
    /// 仅位置参数（`/` 之前）。
    pub posonly: Vec<String>,
    /// 位置或关键字参数。
    pub args: Vec<String>,
    /// `*args`。
    pub vararg: Option<String>,
    /// 仅关键字参数。
    pub kwonly: Vec<String>,
    /// 仅关键字参数的默认值（与 `kwonly` 等长）。
    pub kw_defaults: Vec<Option<表达式>>,
    /// `**kwargs`。
    pub kwarg: Option<String>,
    /// 位置参数的默认值（与 `args` 尾部对应）。
    pub defaults: Vec<表达式>,
    /// 形参注解：`名字 → 注解表达式`（`定义 甲(x: 整数)` 里的 `整数`）。
    ///
    /// 用一个扁平的「名字→注解」表而不是平行数组，是因为注解只被静态类型检查
    /// （[`crate::typeck`]）按名字查，顺序无所谓；而 `posonly`/`args`/`kwonly`
    /// 的顺序对运行时绑定是有意义的，不能为了对齐注解去动它们。
    pub annotations: Vec<(String, 表达式)>,
}

/// `f"..."` 的一个片段。
#[derive(Clone, Debug)]
pub enum 格式化部分 {
    /// 字面文本。
    Lit(String),
    /// `{表达式}`。
    表达式(表达式),
    /// `{表达式!转换}`，转换取 `s` / `r` / `a`。
    ExprConv(表达式, char),
    /// `{表达式:格式规格}`。
    ExprFormat(表达式, String),
}

/// 表达式。对应 CPython 的 `ast_expr`。
#[derive(Clone, Debug)]
pub enum 表达式 {
    Bool(bool),
    None,
    Int(i64),
    Float(f64),
    Str(String),
    FStr(Vec<格式化部分>),
    Name(String),
    Attribute {
        value: Box<表达式>,
        attr: String,
    },
    Call {
        func: Box<表达式>,
        args: Vec<实参节点>,
        keywords: Vec<关键字实参>,
    },
    /// 下标访问 `a[b]`。
    下标形式 {
        /// 被下标的对象。
        value: Box<表达式>,
        /// 下标表达式。
        index: Box<表达式>,
    },
    Tuple(Vec<表达式>),
    List(Vec<表达式>),
    /// 字典字面量；`None` 的键表示 `**expr` 解包。
    Dict(Vec<(Option<表达式>, 表达式)>),
    Set(Vec<表达式>),
    Slice {
        lower: Option<Box<表达式>>,
        upper: Option<Box<表达式>>,
        step: Option<Box<表达式>>,
    },
    二元运算 {
        left: Box<表达式>,
        op: 二元运算,
        right: Box<表达式>,
    },
    UnaryOp {
        op: 一元运算,
        operand: Box<表达式>,
    },
    布尔运算 {
        op: 布尔运算,
        values: Vec<表达式>,
    },
    Compare {
        left: Box<表达式>,
        ops: Vec<比较运算>,
        comparators: Vec<表达式>,
    },
    IfExp {
        test: Box<表达式>,
        body: Box<表达式>,
        orelse: Box<表达式>,
    },
    Lambda {
        args: Box<形参表>,
        body: Box<表达式>,
    },
    推导 {
        kind: 推导种类,
        elt: Box<表达式>,
        value: Option<Box<表达式>>,
        generators: Vec<推导>,
    },
    /// `*expr`（仅在调用与容器字面量中出现）。
    Starred(Box<表达式>),
    Yield(Option<Box<表达式>>),
    /// `让出自 e`（yield from）：把 `e` 的每个元素依次让出。
    YieldFrom(Box<表达式>),
    Await(Box<表达式>),
    /// `名字 := 值`。
    NamedExpr {
        target: Box<表达式>,
        value: Box<表达式>,
    },
}

/// 推导式类型。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 推导种类 {
    List,
    Set,
    Dict,
    生成器对象,
}

/// 推导式的 `for` 子句。
#[derive(Clone, Debug)]
pub struct 推导 {
    pub target: 表达式,
    pub iter: 表达式,
    pub ifs: Vec<表达式>,
    pub is_async: bool,
}

/// 导入别名。
#[derive(Clone, Debug)]
pub struct 别名 {
    pub name: String,
    pub asname: Option<String>,
}

/// 函数定义。
#[derive(Clone, Debug)]
pub struct 函数定义 {
    /// `异步 定义`：调用后得到协程对象。
    pub is_async: bool,
    pub name: String,
    pub args: 形参表,
    pub body: Vec<Stmt>,
    pub decorators: Vec<表达式>,
    pub returns: Option<表达式>,
    pub doc: Option<String>,
}

/// 类定义。
#[derive(Clone, Debug)]
pub struct 类定义 {
    pub name: String,
    pub bases: Vec<表达式>,
    pub keywords: Vec<关键字实参>,
    pub body: Vec<Stmt>,
    pub decorators: Vec<表达式>,
    pub doc: Option<String>,
}

/// `except` 子句。
#[derive(Clone, Debug)]
pub struct 捕获处理器 {
    pub typ: Option<表达式>,
    pub name: Option<String>,
    pub body: Vec<Stmt>,
    /// `捕获*`：按异常组拆分处理（`except*`）。
    pub is_group: bool,
}

/// `with` 子句。
#[derive(Clone, Debug)]
pub struct 使用项 {
    pub context: 表达式,
    pub optional_vars: Option<表达式>,
}

/// `match` 的一个分支。
#[derive(Clone, Debug)]
pub struct 匹配分支 {
    pub pattern: 模式节点,
    pub guard: Option<表达式>,
    pub body: Vec<Stmt>,
}

/// `match` 模式。
#[derive(Clone, Debug)]
pub enum 模式节点 {
    /// 捕获全部（`_`）。
    Wildcard,
    /// 字面量匹配。
    值(表达式),
    /// 捕获单个名字。
    Capture(String),
    /// 序列模式。
    Sequence(Vec<模式节点>),
    /// 映射模式。
    Mapping(Vec<(表达式, 模式节点)>, Option<Box<模式节点>>),
    /// 或模式。
    Or(Vec<模式节点>),
    /// 类模式。
    Class { cls: 表达式, args: Vec<模式节点>, kwd_attrs: Vec<(String, 模式节点)> },
}

/// 语句节点种类。对应 CPython 的 `ast_stmt`。
#[derive(Clone, Debug)]
pub enum 语句 {
    表达式(表达式),
    Assign {
        targets: Vec<表达式>,
        value: 表达式,
    },
    AugAssign {
        target: 表达式,
        op: 二元运算,
        value: 表达式,
    },
    AnnAssign {
        target: 表达式,
        annotation: 表达式,
        value: Option<表达式>,
    },
    Return(Option<表达式>),
    Delete(Vec<表达式>),
    Pass,
    Break,
    Continue,
    If {
        test: 表达式,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
    },
    While {
        test: 表达式,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
    },
    For {
        target: 表达式,
        iter: 表达式,
        body: Vec<Stmt>,
        orelse: Vec<Stmt>,
        /// 异步 循环：走 __异步迭代器__ / __等待下一个__ 协议。
        is_async: bool,
    },
    函数定义(函数定义),
    类定义(类定义),
    Import {
        names: Vec<别名>,
    },
    ImportFrom {
        module: String,
        names: Vec<别名>,
        level: usize,
    },
    Global(Vec<String>),
    Nonlocal(Vec<String>),
    Try {
        body: Vec<Stmt>,
        handlers: Vec<捕获处理器>,
        orelse: Vec<Stmt>,
        finalbody: Vec<Stmt>,
    },
    Raise {
        exc: Option<表达式>,
        cause: Option<表达式>,
    },
    Assert {
        test: 表达式,
        msg: Option<表达式>,
    },
    With {
        items: Vec<使用项>,
        body: Vec<Stmt>,
        /// 异步 使用：走 __进入异步__ / __退出异步__ 协议。
        is_async: bool,
    },
    Match {
        subject: 表达式,
        cases: Vec<匹配分支>,
    },
}

/// 语句 = 节点 + 起始位置。
///
/// 位置取该语句**第一个记号**的行列（行、列均 1 起）。CPython 的每条
/// 字节码都带行号，运行期回溯才能报出 `File "x.py", line 42`；这里把
/// 位置挂在语句节点上，编译器在生成指令时直接取用。
///
/// 嵌套语句（`如果` / `当` / `循环` / `尝试` 的语句体）各自带自己的位置。
pub type Stmt = 带位置<语句>;

/// 一个可执行单元：模块（顶层）或函数体。
#[derive(Clone, Debug)]
pub struct 模块节点 {
    pub body: Vec<Stmt>,
}
