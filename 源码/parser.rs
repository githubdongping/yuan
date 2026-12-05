//! 语法分析器 —— 对应 CPython 的 `Parser/parser.c`。
//!
//! 递归下降 + 优先级爬升（Pratt）混合实现：
//!
//! * **语句**用递归下降处理（`如果` / `循环` / `定义` / `匹配` …）。
//! * **表达式**按 Python 的优先级分层：每层一个函数，二元运算符在
//!   同层内左结合循环，`**` 单独一层并右结合，因此 `2 ** 3 ** 2`
//!   解析成 `2 ** (3 ** 2)`，`-2 ** 2` 解析成 `-(2 ** 2)`。
//!
//! 关键字一律通过 [`crate::spec::Kw`] 匹配，中文与英文写法在词法层
//! 已经归一，本文件完全不需要关心具体写法。

use std::rc::Rc;

use crate::ast;
use crate::error::CompileError;
use crate::lexer::{self, FStrSeg, FStrSegKind, TokKind, Token};
use crate::spec::Kw;

// ---------------------------------------------------------------------------
// 公共接口
// ---------------------------------------------------------------------------

/// 解析线程的栈大小（16 MiB）。
///
/// 递归下降解析的栈开销随嵌套深度线性增长，深层嵌套的源码可能把
/// 调用线程的栈撑爆（Windows 主线程默认只有 1 MiB）。放到独立的大
/// 栈线程里解析，再配合 [`MAX_DEPTH`] 的显式上限，就能把「栈溢出」
/// 变成一条干净的编译错误。
const PARSE_STACK_SIZE: usize = 16 * 1024 * 1024;

/// 允许的最大嵌套深度（表达式与语句共用一个计数器）。
///
/// 与 CPython 词法器的括号嵌套上限（200）接近；超出即报编译错误，
/// 而不是让进程因栈溢出而崩溃。
const MAX_DEPTH: u32 = 100;

/// 线程之间传递的错误。
///
/// [`CompileError`] 的文件名是 `Rc<str>`，不是 `Send`，所以解析线程
/// 内部用这个可跨线程的形态报错，回到调用方再还原成 [`CompileError`]。
struct ParseFail {
    message: String,
    line: u32,
    col: u32,
}

impl From<CompileError> for ParseFail {
    fn from(e: CompileError) -> Self {
        ParseFail {
            message: e.message,
            line: e.line,
            col: e.col,
        }
    }
}

/// 从源码直接解析成模块 AST。
pub fn parse_source(src: &str, filename: &str) -> Result<ast::Mod, CompileError> {
    let src = src.to_string();
    let filename = filename.to_string();
    let name = filename.clone();
    run_with_big_stack(
        move || {
            let tokens = lexer::lex(&src, &filename).map_err(ParseFail::from)?;
            parse_inner(tokens, &filename)
        },
        &name,
    )
}

/// 从已词法化的 token 流解析。
pub fn parse(tokens: Vec<Token>, filename: &str) -> Result<ast::Mod, CompileError> {
    let filename = filename.to_string();
    let name = filename.clone();
    run_with_big_stack(move || parse_inner(tokens, &filename), &name)
}

/// 真正的解析过程（在大栈线程里跑）。
fn parse_inner(tokens: Vec<Token>, filename: &str) -> Result<ast::Mod, ParseFail> {
    let mut p = Parser::new(tokens, filename);
    p.parse_module().map_err(ParseFail::from)
}

/// 在大栈线程里执行解析。
fn run_with_big_stack<F>(f: F, filename: &str) -> Result<ast::Mod, CompileError>
where
    F: FnOnce() -> Result<ast::Mod, ParseFail> + Send + 'static,
{
    let file = Rc::from(filename);
    let builder = std::thread::Builder::new().stack_size(PARSE_STACK_SIZE);
    let handle = match builder.spawn(f) {
        Ok(handle) => handle,
        Err(e) => {
            return Err(CompileError {
                message: format!("解析失败：无法创建解析线程：{}", e),
                file,
                line: 1,
                col: 1,
            })
        }
    };
    match handle.join() {
        Ok(Ok(mod_ast)) => Ok(mod_ast),
        Ok(Err(fail)) => Err(CompileError {
            message: fail.message,
            file,
            line: fail.line,
            col: fail.col,
        }),
        Err(_) => Err(CompileError {
            message: "解析失败：解析线程异常终止（嵌套层级可能过深）".to_string(),
            file,
            line: 1,
            col: 1,
        }),
    }
}

/// 下标的两种形态。
///
/// 解析阶段就要把「取第 b 项」和「从 b 切到末尾」分开，否则
/// `a[b]` 与 `a[b:]` 在 AST 里无法区分。
enum Subscript {
    /// 普通下标 `a[b]`。
    Index(ast::Expr),
    /// 切片 `a[b:c]`、`a[b:]`、`a[:c]`、`a[::2]`。
    Slice(Option<ast::Expr>, Option<ast::Expr>, Option<ast::Expr>),
}

// ---------------------------------------------------------------------------
// 解析器
// ---------------------------------------------------------------------------

/// 递归下降解析器。
struct Parser {
    /// 记号流（词法器保证以 `EndMarker` 结尾）。
    tokens: Vec<Token>,
    /// 当前游标。
    pos: usize,
    /// 报错时使用的文件名。
    filename: Rc<str>,
    /// 记号流耗尽时的兜底记号。
    end: Token,
    /// 当前嵌套深度（表达式与语句共用），用于防止栈溢出。
    depth: u32,
}

impl Parser {
    /// 新建解析器。
    fn new(tokens: Vec<Token>, filename: &str) -> Self {
        let file: Rc<str> = Rc::from(filename);
        let end = Token {
            kind: TokKind::EndMarker,
            line: 0,
            col: 0,
        };
        Parser {
            tokens,
            pos: 0,
            filename: file,
            end,
            depth: 0,
        }
    }

    // -- 记号操作 -------------------------------------------------------

    /// 当前记号。
    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&self.end)
    }

    /// 从当前位置往后第 `n` 个记号。
    fn peek_at(&self, n: usize) -> &Token {
        self.tokens.get(self.pos + n).unwrap_or(&self.end)
    }

    /// 当前记号的位置（语句的起始位置）。
    fn peek_pos(&self) -> ast::Pos {
        let t = self.peek();
        ast::Pos {
            line: t.line,
            col: t.col,
        }
    }

    /// 消费当前记号并前进。
    fn bump(&mut self) -> Token {
        let tok = self.tokens.get(self.pos).cloned().unwrap_or_else(|| self.end.clone());
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    /// 当前记号是否是指定运算符。
    fn at_op(&self, op: &str) -> bool {
        matches!(&self.peek().kind, TokKind::Op(o) if o == op)
    }

    /// 当前记号是否是指定关键字。
    fn at_kw(&self, kw: Kw) -> bool {
        matches!(&self.peek().kind, TokKind::Keyword(k) if *k == kw)
    }

    /// 当前记号是否是指定名字（用于 `不是` / `不在` 这类非关键字写法）。
    fn at_name(&self, name: &str) -> bool {
        matches!(&self.peek().kind, TokKind::Name(n) if n == name)
    }

    /// 消费指定运算符，成功返回 `true`。
    fn eat_op(&mut self, op: &str) -> bool {
        if self.at_op(op) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// 消费指定关键字，成功返回 `true`。
    fn eat_kw(&mut self, kw: Kw) -> bool {
        if self.at_kw(kw) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// 要求当前记号是指定运算符。
    fn expect_op(&mut self, op: &str) -> Result<(), CompileError> {
        if self.eat_op(op) {
            Ok(())
        } else {
            Err(self.err(format!("语法错误：期望 '{}'，却遇到 '{}'", op, self.describe())))
        }
    }

    /// 要求当前记号是指定关键字。
    fn expect_kw(&mut self, kw: Kw) -> Result<(), CompileError> {
        if self.eat_kw(kw) {
            Ok(())
        } else {
            Err(self.err(format!(
                "语法错误：期望 '{}'，却遇到 '{}'",
                kw.chinese(),
                self.describe()
            )))
        }
    }

    /// 当前是否已经到文件末尾。
    fn at_end(&self) -> bool {
        matches!(self.peek().kind, TokKind::EndMarker)
    }

    /// 当前是否是逻辑行结束。
    fn at_newline(&self) -> bool {
        matches!(self.peek().kind, TokKind::Newline)
    }

    /// 当前是否是缩进。
    fn at_indent(&self) -> bool {
        matches!(self.peek().kind, TokKind::Indent)
    }

    /// 当前是否是反缩进。
    fn at_dedent(&self) -> bool {
        matches!(self.peek().kind, TokKind::Dedent)
    }

    /// 消费一个逻辑行结束。
    fn eat_newline(&mut self) -> bool {
        if self.at_newline() {
            self.bump();
            true
        } else {
            false
        }
    }

    /// 要求一个逻辑行结束。
    fn expect_newline(&mut self) -> Result<(), CompileError> {
        if self.eat_newline() {
            return Ok(());
        }
        if self.at_end() {
            return Ok(());
        }
        Err(self.err(format!("语法错误：期望换行，却遇到 '{}'", self.describe())))
    }

    /// 构造编译期错误。
    fn err(&self, message: impl Into<String>) -> CompileError {
        let t = self.peek();
        // 兜底记号的行列是 0，报错时统一落到 1 行 1 列。
        let (line, col) = if t.line == 0 { (1, 1) } else { (t.line, t.col) };
        CompileError {
            message: message.into(),
            file: self.filename.clone(),
            line,
            col,
        }
    }

    /// 描述当前记号，用于错误信息。
    fn describe(&self) -> String {
        match &self.peek().kind {
            TokKind::Name(n) => n.clone(),
            TokKind::Keyword(k) => k.chinese().to_string(),
            TokKind::Op(o) => o.clone(),
            TokKind::Int(v) => v.to_string(),
            TokKind::Float(v) => v.to_string(),
            TokKind::Str(_) => "字符串".to_string(),
            TokKind::FStr(_) => "f-string".to_string(),
            TokKind::Newline => "换行".to_string(),
            TokKind::Indent => "缩进".to_string(),
            TokKind::Dedent => "反缩进".to_string(),
            TokKind::EndMarker => "文件结束".to_string(),
        }
    }

    /// 读一个标识符。
    fn parse_ident(&mut self) -> Result<String, CompileError> {
        match self.peek().kind.clone() {
            TokKind::Name(n) => {
                self.bump();
                Ok(n)
            }
            TokKind::Keyword(k) => Err(self.err(format!(
                "语法错误：此处需要标识符，却遇到关键字 '{}'",
                k.chinese()
            ))),
            _ => Err(self.err(format!(
                "语法错误：此处需要标识符，却遇到 '{}'",
                self.describe()
            ))),
        }
    }

    // -- 模块与语句块 ---------------------------------------------------

    /// 解析整个模块。
    fn parse_module(&mut self) -> Result<ast::Mod, CompileError> {
        let mut body = Vec::new();
        while !self.at_end() {
            self.skip_newlines();
            if self.at_end() {
                break;
            }
            if self.is_compound_start() {
                body.push(self.parse_compound()?);
            } else {
                let line = self.parse_simple_stmt_line()?;
                body.extend(line);
            }
        }
        Ok(ast::Mod { body })
    }

    /// 跳过空行记号。
    ///
    /// 词法层已经吞掉了纯注释行与空行，正常不会留下孤立换行；
    /// 这里再兜一层，避免外部构造的记号流把解析器带进死路。
    fn skip_newlines(&mut self) {
        while self.at_newline() {
            self.bump();
        }
    }

    /// 当前记号是否开启一条复合语句。
    fn is_compound_start(&self) -> bool {
        match &self.peek().kind {
            TokKind::Op(o) => o == "@",
            TokKind::Keyword(k) => matches!(
                k,
                Kw::If | Kw::While | Kw::For | Kw::Def | Kw::Class | Kw::Try | Kw::With | Kw::Match | Kw::Async
            ),
            _ => false,
        }
    }

    /// 解析一个语句块（`:` 之后的部分）。
    fn parse_block(&mut self) -> Result<Vec<ast::Stmt>, CompileError> {
        self.expect_op(":")?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(self.err("语法错误：语句嵌套层级过深"));
        }
        let result = self.parse_block_body();
        self.depth -= 1;
        result
    }

    /// 语句块的实际内容。
    fn parse_block_body(&mut self) -> Result<Vec<ast::Stmt>, CompileError> {
        if self.at_newline() {
            self.bump();
            if !self.at_indent() {
                return Err(self.err("语法错误：期望缩进的语句块"));
            }
            self.bump();
            let mut stmts = Vec::new();
            while !self.at_dedent() && !self.at_end() {
                self.skip_newlines();
                if self.at_dedent() || self.at_end() {
                    break;
                }
                if self.is_compound_start() {
                    stmts.push(self.parse_compound()?);
                } else {
                    let line = self.parse_simple_stmt_line()?;
                    stmts.extend(line);
                }
            }
            if self.at_dedent() {
                self.bump();
            } else {
                return Err(self.err("语法错误：语句块缺少反缩进"));
            }
            Ok(stmts)
        } else {
            // 同行写法：`如果 x: 打印(x)`
            let stmts = self.parse_simple_stmt_line()?;
            Ok(stmts)
        }
    }

    /// 解析一行里的若干简单语句（以 `;` 分隔）。
    fn parse_simple_stmt_line(&mut self) -> Result<Vec<ast::Stmt>, CompileError> {
        let mut stmts = Vec::new();
        loop {
            stmts.push(self.parse_simple_stmt()?);
            if self.eat_op(";") {
                // 行尾分号是允许的
                if self.at_newline() || self.at_end() {
                    break;
                }
                continue;
            }
            break;
        }
        self.expect_newline()?;
        Ok(stmts)
    }

    /// 解析一条简单语句（不含换行消费）。
    fn parse_simple_stmt(&mut self) -> Result<ast::Stmt, CompileError> {
        // 语句的起始位置：第一个记号的行列。
        let pos = self.peek_pos();
        match self.peek().kind.clone() {
            TokKind::Keyword(kw) => match kw {
                Kw::Return => {
                    self.bump();
                    let value = if self.at_expr_start() {
                        Some(self.parse_expr_list()?)
                    } else {
                        None
                    };
                    Ok(stmt(ast::StmtNode::Return(value), pos))
                }
                Kw::Del => {
                    self.bump();
                    let mut targets = Vec::new();
                    loop {
                        targets.push(self.parse_expr()?);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                    Ok(stmt(ast::StmtNode::Delete(targets), pos))
                }
                Kw::Pass => {
                    self.bump();
                    Ok(stmt(ast::StmtNode::Pass, pos))
                }
                Kw::Break => {
                    self.bump();
                    Ok(stmt(ast::StmtNode::Break, pos))
                }
                Kw::Continue => {
                    self.bump();
                    Ok(stmt(ast::StmtNode::Continue, pos))
                }
                Kw::Raise => {
                    self.bump();
                    let exc = if self.at_expr_start() {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    let cause = if self.eat_kw(Kw::From) {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    Ok(stmt(ast::StmtNode::Raise { exc, cause }, pos))
                }
                Kw::Assert => {
                    self.bump();
                    let test = self.parse_expr()?;
                    let msg = if self.eat_op(",") {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    Ok(stmt(ast::StmtNode::Assert { test, msg }, pos))
                }
                Kw::Case => Err(self.err("语法错误：'为' 分句只能出现在 '匹配' 语句中")),
                Kw::Import => self.parse_import(),
                Kw::From => self.parse_import_from(),
                Kw::Global => self.parse_global(),
                Kw::Nonlocal => self.parse_nonlocal(),
                Kw::Else | Kw::Elif | Kw::Except | Kw::Finally => Err(self.err(format!(
                    "语法错误：'{}' 没有匹配的语句头",
                    kw.chinese()
                ))),
                _ => self.parse_assign_or_expr(),
            },
            _ => self.parse_assign_or_expr(),
        }
    }

    /// 解析赋值语句或表达式语句。
    fn parse_assign_or_expr(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        // 这里用**完整表达式文法**：语句既可能是赋值，也可能是光秃秃的
        // 表达式（`a 与 b 或 c` 这种）。赋值目标是否合法，交给后面的
        // `check_assignable` 判定。
        let first = self.parse_expr_list()?;

        // 注解赋值 `x: int = 5`
        if self.at_op(":") {
            self.bump();
            let annotation = self.parse_expr()?;
            let value = if self.eat_op("=") {
                Some(self.parse_expr_list()?)
            } else {
                None
            };
            return Ok(stmt(
                ast::StmtNode::AnnAssign {
                    target: first,
                    annotation,
                    value,
                },
                pos,
            ));
        }

        // 普通赋值（含多目标 `a = b = c`）
        if self.at_op("=") {
            let mut targets = vec![first];
            let value;
            loop {
                self.bump(); // '='
                let e = self.parse_expr_list()?;
                if self.at_op("=") {
                    targets.push(e);
                } else {
                    value = e;
                    break;
                }
            }
            for t in &targets {
                self.check_assignable(t)?;
            }
            return Ok(stmt(ast::StmtNode::Assign { targets, value }, pos));
        }

        // 增强赋值 `x += 1`
        if let Some(op) = self.aug_op() {
            self.bump();
            let value = self.parse_expr_list()?;
            return Ok(stmt(
                ast::StmtNode::AugAssign {
                    target: first,
                    op,
                    value,
                },
                pos,
            ));
        }

        Ok(stmt(ast::StmtNode::Expr(first), pos))
    }

    /// 当前记号是否是增强赋值运算符，返回对应二元运算符。
    fn aug_op(&self) -> Option<ast::BinOp> {
        let op = match &self.peek().kind {
            TokKind::Op(o) => o.as_str(),
            _ => return None,
        };
        Some(match op {
            "+=" => ast::BinOp::Add,
            "-=" => ast::BinOp::Sub,
            "*=" => ast::BinOp::Mul,
            "/=" => ast::BinOp::Div,
            "//=" => ast::BinOp::FloorDiv,
            "%=" => ast::BinOp::Mod,
            "@=" => ast::BinOp::MatMul,
            "&=" => ast::BinOp::BitAnd,
            "|=" => ast::BinOp::BitOr,
            "^=" => ast::BinOp::BitXor,
            ">>=" => ast::BinOp::RShift,
            "<<=" => ast::BinOp::LShift,
            "**=" => ast::BinOp::Pow,
            _ => return None,
        })
    }

    /// 检查目标是否可以赋值。
    fn check_assignable(&self, target: &ast::Expr) -> Result<(), CompileError> {
        let ok = match target {
            ast::Expr::Name(_)
            | ast::Expr::Attribute { .. }
            | ast::Expr::Subscript { .. } => true,
            ast::Expr::Tuple(items) | ast::Expr::List(items) => {
                items.iter().all(|e| matches!(e, ast::Expr::Name(_) | ast::Expr::Starred(_)))
            }
            ast::Expr::Starred(_) => true,
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            Err(self.err("语法错误：无法赋值给该表达式"))
        }
    }

    // -- 复合语句 -------------------------------------------------------

    /// 解析一条复合语句（含装饰器）。
    fn parse_compound(&mut self) -> Result<ast::Stmt, CompileError> {
        // 装饰器
        if self.at_op("@") {
            // 装饰器属于同一条语句，位置取第一个记号 `@`。
            let pos = self.peek_pos();
            let mut decorators = Vec::new();
            while self.eat_op("@") {
                decorators.push(self.parse_expr()?);
                self.expect_newline()?;
            }
            match self.peek().kind.clone() {
                TokKind::Keyword(Kw::Def) => return self.parse_function_def(decorators, Some(pos), false),
                TokKind::Keyword(Kw::Class) => return self.parse_class_def(decorators, Some(pos)),
                _ => {
                    return Err(self.err("语法错误：装饰器之后必须跟 '定义' 或 '类'"));
                }
            }
        }
        match self.peek().kind.clone() {
            TokKind::Keyword(Kw::If) => self.parse_if(),
            TokKind::Keyword(Kw::While) => self.parse_while(),
            TokKind::Keyword(Kw::For) => self.parse_for(false),
            TokKind::Keyword(Kw::Def) => self.parse_function_def(Vec::new(), None, false),
            TokKind::Keyword(Kw::Class) => self.parse_class_def(Vec::new(), None),
            TokKind::Keyword(Kw::Try) => self.parse_try(),
            TokKind::Keyword(Kw::With) => self.parse_with(false),
            TokKind::Keyword(Kw::Match) => self.parse_match(),
            TokKind::Keyword(Kw::Async) => self.parse_async(),
            _ => Err(self.err("语法错误：此处不是复合语句")),
        }
    }

    /// `如果` / `或如` / `否则`
    fn parse_if(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 如果
        if !self.at_expr_start() {
            return Err(self.err("语法错误：'如果' 语句缺少条件表达式"));
        }
        let test = self.parse_expr()?;
        let body = self.parse_block()?;
        let orelse = self.parse_elif_else()?;
        Ok(stmt(ast::StmtNode::If { test, body, orelse }, pos))
    }

    /// `或如` / `否则` 分支。
    fn parse_elif_else(&mut self) -> Result<Vec<ast::Stmt>, CompileError> {
        if self.at_kw(Kw::Elif) {
            let pos = self.peek_pos();
            self.bump(); // 或如
            let test = self.parse_expr()?;
            let body = self.parse_block()?;
            let orelse = self.parse_elif_else()?;
            Ok(vec![stmt(ast::StmtNode::If { test, body, orelse }, pos)])
        } else if self.eat_kw(Kw::Else) {
            self.parse_block()
        } else {
            Ok(Vec::new())
        }
    }

    /// `当`（while）
    fn parse_while(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 当
        let test = self.parse_expr()?;
        let body = self.parse_block()?;
        let orelse = if self.eat_kw(Kw::Else) {
            self.parse_block()?
        } else {
            Vec::new()
        };
        Ok(stmt(ast::StmtNode::While { test, body, orelse }, pos))
    }

    /// `循环`（for）
    fn parse_for(&mut self, is_async: bool) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 循环
        let target = self.parse_target_list()?;
        self.expect_kw(Kw::In)?;
        let iter = self.parse_expr_list()?;
        let body = self.parse_block()?;
        let orelse = if self.eat_kw(Kw::Else) {
            self.parse_block()?
        } else {
            Vec::new()
        };
        Ok(stmt(
            ast::StmtNode::For {
                target,
                iter,
                body,
                orelse,
                is_async,
            },
            pos,
        ))
    }

    /// `定义`（def）
    ///
    /// `at` 给出整条语句的起始位置（带装饰器时是 `@` 的位置）。
    fn parse_function_def(
        &mut self,
        decorators: Vec<ast::Expr>,
        at: Option<ast::Pos>,
        is_async: bool,
    ) -> Result<ast::Stmt, CompileError> {
        let pos = at.unwrap_or_else(|| self.peek_pos());
        self.bump(); // 定义
        let name = self.parse_ident()?;
        let args = self.parse_parameters()?;
        let returns = if self.eat_op("->") {
            Some(self.parse_expr()?)
        } else {
            None
        };
        let (body, doc) = split_doc(self.parse_block()?);
        Ok(stmt(
            ast::StmtNode::FunctionDef(ast::FunctionDef {
                is_async,
                name,
                args,
                body,
                decorators,
                returns,
                doc,
            }),
            pos,
        ))
    }

    /// 形参表。
    fn parse_parameters(&mut self) -> Result<ast::Arguments, CompileError> {
        self.expect_op("(")?;
        let mut out = ast::Arguments::default();
        let mut posonly: Vec<String> = Vec::new();
        let mut normal: Vec<String> = Vec::new();
        let mut normal_defaults: Vec<Option<ast::Expr>> = Vec::new();
        let mut kwonly: Vec<String> = Vec::new();
        let mut kw_defaults: Vec<Option<ast::Expr>> = Vec::new();
        let mut seen_slash = false;
        let mut seen_star = false;

        loop {
            if self.at_op(")") {
                break;
            }
            if self.eat_op("/") {
                if seen_slash {
                    return Err(self.err("语法错误：位置限定符 '/' 不能重复"));
                }
                seen_slash = true;
                posonly = normal.clone();
                normal.clear();
                normal_defaults.clear();
                // TODO(ast)：位置限定参数的默认值在 `Arguments` 里无处存放，此处丢弃。
            } else if self.at_op("*") {
                self.bump();
                if self.at_op(",") || self.at_op(")") {
                    // 裸 `*`：其后全是仅关键字参数
                    seen_star = true;
                } else {
                    if out.vararg.is_some() {
                        return Err(self.err("语法错误：重复的 '*' 参数"));
                    }
                    out.vararg = Some(self.parse_ident()?);
                    seen_star = true;
                }
            } else if self.eat_op("**") {
                if out.kwarg.is_some() {
                    return Err(self.err("语法错误：重复的 '**' 参数"));
                }
                out.kwarg = Some(self.parse_ident()?);
            } else {
                let name = self.parse_ident()?;
                if self.eat_op(":") {
                    let annotation = self.parse_expr()?;
                    out.annotations.push((name.clone(), annotation));
                }
                let default = if self.eat_op("=") {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                if seen_star {
                    kwonly.push(name);
                    kw_defaults.push(default);
                } else {
                    normal.push(name);
                    normal_defaults.push(default);
                }
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(")")?;

        out.posonly = posonly;
        out.args = normal;
        out.kwonly = kwonly;
        out.kw_defaults = kw_defaults;
        // `defaults` 只覆盖 `args` 尾部那些带默认值的参数
        let mut defaults: Vec<ast::Expr> = Vec::new();
        while let Some(Some(d)) = normal_defaults.last() {
            defaults.push(d.clone());
            normal_defaults.pop();
        }
        defaults.reverse();
        out.defaults = defaults;
        Ok(out)
    }

    /// `类`（class）
    ///
    /// `at` 给出整条语句的起始位置（带装饰器时是 `@` 的位置）。
    fn parse_class_def(
        &mut self,
        decorators: Vec<ast::Expr>,
        at: Option<ast::Pos>,
    ) -> Result<ast::Stmt, CompileError> {
        let pos = at.unwrap_or_else(|| self.peek_pos());
        self.bump(); // 类
        let name = self.parse_ident()?;
        let mut bases = Vec::new();
        let mut keywords = Vec::new();
        if self.eat_op("(") {
            loop {
                if self.at_op(")") {
                    break;
                }
                // 形如 `元类=类型` 的关键字实参
                if let TokKind::Name(n) = self.peek().kind.clone() {
                    if matches!(&self.peek_at(1).kind, TokKind::Op(o) if o == "=") {
                        self.bump();
                        self.bump();
                        let value = self.parse_expr()?;
                        keywords.push(ast::Keyword { name: n, value });
                        if !self.eat_op(",") {
                            break;
                        }
                        continue;
                    }
                }
                bases.push(self.parse_expr()?);
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op(")")?;
        }
        let (body, doc) = split_doc(self.parse_block()?);
        Ok(stmt(
            ast::StmtNode::ClassDef(ast::ClassDef {
                name,
                bases,
                keywords,
                body,
                decorators,
                doc,
            }),
            pos,
        ))
    }

    /// `尝试` / `捕获` / `否则` / `最终`
    fn parse_try(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 尝试
        let body = self.parse_block()?;
        let mut handlers = Vec::new();
        while self.at_kw(Kw::Except) {
            self.bump();
            // `捕获* 类别:` —— `except*`（星号紧跟在关键字之后）。
            let is_group = self.eat_op("*");
            let typ = if self.at_op(":") {
                None
            } else {
                Some(self.parse_expr()?)
            };
            let name = if self.eat_kw(Kw::As) {
                Some(self.parse_ident()?)
            } else {
                None
            };
            let hbody = self.parse_block()?;
            handlers.push(ast::ExceptHandler {
                typ,
                name,
                body: hbody,
                is_group,
            });
        }
        let orelse = if self.eat_kw(Kw::Else) {
            self.parse_block()?
        } else {
            Vec::new()
        };
        let finalbody = if self.eat_kw(Kw::Finally) {
            self.parse_block()?
        } else {
            Vec::new()
        };
        Ok(stmt(
            ast::StmtNode::Try {
                body,
                handlers,
                orelse,
                finalbody,
            },
            pos,
        ))
    }

    /// `使用`（with）
    fn parse_with(&mut self, is_async: bool) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 使用
        let mut items = Vec::new();
        loop {
            let context = self.parse_expr()?;
            let optional_vars = if self.eat_kw(Kw::As) {
                // 逗号用于分隔多个 with 项，所以目标只取单个（不支持 `作为 (x, y)`）。
                Some(self.parse_target_item()?)
            } else {
                None
            };
            items.push(ast::WithItem {
                context,
                optional_vars,
            });
            if !self.eat_op(",") {
                break;
            }
        }
        let body = self.parse_block()?;
        Ok(stmt(ast::StmtNode::With { items, body, is_async }, pos))
    }

    /// `异步`：`异步 定义` / `异步 循环` / `异步 使用`
    fn parse_async(&mut self) -> Result<ast::Stmt, CompileError> {
        self.bump(); // 异步
        if self.at_kw(Kw::Def) {
            return self.parse_function_def(Vec::new(), None, true);
        }
        // 本实现里 `等待` 是把子协程一路驱动到结束，没有真正的调度器，
        // 所以「异步迭代 / 异步上下文」与普通迭代 / 普通上下文行为一致，
        // 这里直接按普通语句解析，而不是报错。
        if self.at_kw(Kw::For) {
            return self.parse_for(true);
        }
        if self.at_kw(Kw::With) {
            return self.parse_with(true);
        }
        Err(self.err("语法错误：'异步' 之后只能是 '定义' / '循环' / '使用'"))
    }

    /// `匹配` / `为`（match / case）
    fn parse_match(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 匹配
        let subject = self.parse_expr_list()?;
        self.expect_op(":")?;
        self.expect_newline()?;
        if !self.at_indent() {
            return Err(self.err("语法错误：'匹配' 语句缺少缩进的分支"));
        }
        self.bump();
        let mut cases = Vec::new();
        while !self.at_dedent() && !self.at_end() {
            self.expect_kw(Kw::Case)?;
            let pattern = self.parse_pattern()?;
            let guard = if self.eat_kw(Kw::If) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            let body = self.parse_block()?;
            cases.push(ast::MatchCase {
                pattern,
                guard,
                body,
            });
        }
        if self.at_dedent() {
            self.bump();
        } else {
            return Err(self.err("语法错误：'匹配' 语句缺少反缩进"));
        }
        Ok(stmt(ast::StmtNode::Match { subject, cases }, pos))
    }

    // -- 导入与作用域 ----------------------------------------------------

    /// `导入`（import）
    fn parse_import(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 导入
        let mut names = Vec::new();
        loop {
            let mut path = self.parse_ident()?;
            while self.at_op(".") {
                self.bump();
                path.push('.');
                path.push_str(&self.parse_ident()?);
            }
            let asname = if self.eat_kw(Kw::As) {
                Some(self.parse_ident()?)
            } else {
                None
            };
            names.push(ast::Alias { name: path, asname });
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(stmt(ast::StmtNode::Import { names }, pos))
    }

    /// `从 ... 导入 ...`
    fn parse_import_from(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump(); // 从
        let mut level = 0usize;
        while self.at_op(".") {
            self.bump();
            level += 1;
        }
        let mut module = String::new();
        if !self.at_kw(Kw::Import) {
            module.push_str(&self.parse_ident()?);
            while self.at_op(".") {
                self.bump();
                module.push('.');
                module.push_str(&self.parse_ident()?);
            }
        }
        self.expect_kw(Kw::Import)?;
        let mut names = Vec::new();
        loop {
            if self.eat_op("*") {
                names.push(ast::Alias {
                    name: "*".to_string(),
                    asname: None,
                });
                break;
            }
            let name = self.parse_ident()?;
            let asname = if self.eat_kw(Kw::As) {
                Some(self.parse_ident()?)
            } else {
                None
            };
            names.push(ast::Alias { name, asname });
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(stmt(
            ast::StmtNode::ImportFrom {
                module,
                names,
                level,
            },
            pos,
        ))
    }

    /// `全局`（global）
    fn parse_global(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump();
        let mut names = Vec::new();
        loop {
            names.push(self.parse_ident()?);
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(stmt(ast::StmtNode::Global(names), pos))
    }

    /// `外层`（nonlocal）
    fn parse_nonlocal(&mut self) -> Result<ast::Stmt, CompileError> {
        let pos = self.peek_pos();
        self.bump();
        let mut names = Vec::new();
        loop {
            names.push(self.parse_ident()?);
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(stmt(ast::StmtNode::Nonlocal(names), pos))
    }

    // -- 表达式 ---------------------------------------------------------

    /// 表达式入口：处理条件表达式与海象赋值。
    ///
    /// 这里同时承担嵌套深度的计数，超过 [`MAX_DEPTH`] 直接报错，
    /// 避免极端嵌套的源码把解析线程的栈撑爆。
    fn parse_expr(&mut self) -> Result<ast::Expr, CompileError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(self.err("语法错误：表达式嵌套层级过深"));
        }
        let result = self.parse_expr_inner();
        self.depth -= 1;
        result
    }

    /// 表达式入口的实际内容。
    fn parse_expr_inner(&mut self) -> Result<ast::Expr, CompileError> {
        let body = self.parse_or_expr()?;
        // 条件表达式 `a 如果 c 否则 b`
        if self.at_kw(Kw::If) {
            self.bump();
            let test = self.parse_or_expr()?;
            self.expect_kw(Kw::Else)?;
            let orelse = self.parse_expr()?;
            return Ok(ast::Expr::IfExp {
                test: Box::new(test),
                body: Box::new(body),
                orelse: Box::new(orelse),
            });
        }
        // 海象 `名字 := 值`
        if self.at_op(":=") {
            self.bump();
            let value = self.parse_expr()?;
            return match body {
                ast::Expr::Name(name) => Ok(ast::Expr::NamedExpr {
                    target: Box::new(ast::Expr::Name(name)),
                    value: Box::new(value),
                }),
                _ => Err(self.err("语法错误：海象表达式的左侧必须是变量名")),
            };
        }
        Ok(body)
    }

    /// 布尔或。
    fn parse_or_expr(&mut self) -> Result<ast::Expr, CompileError> {
        let mut values = vec![self.parse_and_expr()?];
        while self.eat_kw(Kw::Or) {
            values.push(self.parse_and_expr()?);
        }
        if values.len() == 1 {
            Ok(values.pop().unwrap_or(ast::Expr::None))
        } else {
            Ok(ast::Expr::BoolOp {
                op: ast::BoolOp::Or,
                values,
            })
        }
    }

    /// 布尔与。
    fn parse_and_expr(&mut self) -> Result<ast::Expr, CompileError> {
        let mut values = vec![self.parse_not_expr()?];
        while self.eat_kw(Kw::And) {
            values.push(self.parse_not_expr()?);
        }
        if values.len() == 1 {
            Ok(values.pop().unwrap_or(ast::Expr::None))
        } else {
            Ok(ast::Expr::BoolOp {
                op: ast::BoolOp::And,
                values,
            })
        }
    }

    /// 逻辑非。
    fn parse_not_expr(&mut self) -> Result<ast::Expr, CompileError> {
        if self.eat_kw(Kw::Not) {
            let operand = self.parse_not_expr()?;
            return Ok(ast::Expr::UnaryOp {
                op: ast::UnOp::Not,
                operand: Box::new(operand),
            });
        }
        self.parse_comparison()
    }

    /// 比较链。
    fn parse_comparison(&mut self) -> Result<ast::Expr, CompileError> {
        let left = self.parse_bitor()?;
        let mut ops = Vec::new();
        let mut comparators = Vec::new();
        loop {
            // `extra` 表示该运算符额外占用的记号数：`是 非` / `非 在`
            // 这类两词写法要吃掉两个记号。
            let (op, extra) = if self.at_op("==") {
                (Some(ast::CmpOp::Eq), 0)
            } else if self.at_op("!=") {
                (Some(ast::CmpOp::NotEq), 0)
            } else if self.at_op("<=") {
                (Some(ast::CmpOp::LtE), 0)
            } else if self.at_op(">=") {
                (Some(ast::CmpOp::GtE), 0)
            } else if self.at_op("<") {
                (Some(ast::CmpOp::Lt), 0)
            } else if self.at_op(">") {
                (Some(ast::CmpOp::Gt), 0)
            } else if self.at_kw(Kw::Is) {
                // `是 非`（is not）
                if self.peek_is_kw(1, Kw::Not) {
                    (Some(ast::CmpOp::IsNot), 1)
                } else {
                    (Some(ast::CmpOp::Is), 0)
                }
            } else if self.at_kw(Kw::In) {
                (Some(ast::CmpOp::In), 0)
            } else if self.at_kw(Kw::Not) {
                // `非 在`（not in）
                if self.peek_is_kw(1, Kw::In) {
                    (Some(ast::CmpOp::NotIn), 1)
                } else {
                    (None, 0)
                }
            } else if self.at_kw(Kw::IsNot) {
                (Some(ast::CmpOp::IsNot), 0)
            } else if self.at_kw(Kw::NotIn) {
                (Some(ast::CmpOp::NotIn), 0)
            } else {
                (None, 0)
            };
            let op = match op {
                Some(op) => op,
                None => break,
            };
            self.bump();
            for _ in 0..extra {
                self.bump();
            }
            ops.push(op);
            comparators.push(self.parse_bitor()?);
        }
        if ops.is_empty() {
            Ok(left)
        } else {
            Ok(ast::Expr::Compare {
                left: Box::new(left),
                ops,
                comparators,
            })
        }
    }

    /// 往后第 `n` 个记号是否是指定关键字。
    fn peek_is_kw(&self, n: usize, kw: Kw) -> bool {
        matches!(&self.peek_at(n).kind, TokKind::Keyword(k) if *k == kw)
    }

    /// 按位或。
    fn parse_bitor(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_bitxor()?;
        while self.at_op("|") {
            self.bump();
            let right = self.parse_bitxor()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op: ast::BinOp::BitOr,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 按位异或。
    fn parse_bitxor(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_bitand()?;
        while self.at_op("^") {
            self.bump();
            let right = self.parse_bitand()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op: ast::BinOp::BitXor,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 按位与。
    fn parse_bitand(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_shift()?;
        while self.at_op("&") {
            self.bump();
            let right = self.parse_shift()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op: ast::BinOp::BitAnd,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 移位。
    fn parse_shift(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_arith()?;
        loop {
            let op = if self.at_op("<<") {
                ast::BinOp::LShift
            } else if self.at_op(">>") {
                ast::BinOp::RShift
            } else {
                break;
            };
            self.bump();
            let right = self.parse_arith()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 加减。
    fn parse_arith(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_term()?;
        loop {
            let op = if self.at_op("+") {
                ast::BinOp::Add
            } else if self.at_op("-") {
                ast::BinOp::Sub
            } else {
                break;
            };
            self.bump();
            let right = self.parse_term()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 乘除取模与矩阵乘。
    fn parse_term(&mut self) -> Result<ast::Expr, CompileError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = if self.at_op("*") {
                ast::BinOp::Mul
            } else if self.at_op("//") {
                ast::BinOp::FloorDiv
            } else if self.at_op("/") {
                ast::BinOp::Div
            } else if self.at_op("%") {
                ast::BinOp::Mod
            } else if self.at_op("@") {
                ast::BinOp::MatMul
            } else {
                break;
            };
            self.bump();
            let right = self.parse_unary()?;
            left = ast::Expr::BinOp {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 一元运算。
    fn parse_unary(&mut self) -> Result<ast::Expr, CompileError> {
        let op = if self.at_op("-") {
            Some(ast::UnOp::USub)
        } else if self.at_op("+") {
            Some(ast::UnOp::UAdd)
        } else if self.at_op("~") {
            Some(ast::UnOp::Invert)
        } else {
            None
        };
        if let Some(op) = op {
            self.bump();
            let operand = self.parse_unary()?;
            return Ok(ast::Expr::UnaryOp {
                op,
                operand: Box::new(operand),
            });
        }
        self.parse_power()
    }

    /// 幂运算（右结合）。
    fn parse_power(&mut self) -> Result<ast::Expr, CompileError> {
        let base = self.parse_postfix()?;
        if self.at_op("**") {
            self.bump();
            // 右操作数允许是一元表达式（`2 ** -1`），并因此右结合。
            let right = self.parse_unary()?;
            return Ok(ast::Expr::BinOp {
                left: Box::new(base),
                op: ast::BinOp::Pow,
                right: Box::new(right),
            });
        }
        Ok(base)
    }

    /// 后缀：属性、下标、调用。
    fn parse_postfix(&mut self) -> Result<ast::Expr, CompileError> {
        let mut e = self.parse_atom()?;
        loop {
            if self.at_op(".") {
                self.bump();
                // 点号后面允许直接写关键字：`文件.删除(...)`、`对象.全局`。
                // CPython 不允许 `obj.class`，但中文关键字里恰好有 `删除`/`空`/`真` 这些
                // 很自然的方法名；点在前面已无歧义，这里放宽。
                let attr = match self.peek().kind.clone() {
                    TokKind::Keyword(k) => {
                        self.bump();
                        k.chinese().to_string()
                    }
                    _ => self.parse_ident()?,
                };
                e = ast::Expr::Attribute {
                    value: Box::new(e),
                    attr,
                };
            } else if self.at_op("(") {
                let (args, keywords) = self.parse_call_args()?;
                e = ast::Expr::Call {
                    func: Box::new(e),
                    args,
                    keywords,
                };
            } else if self.at_op("[") {
                match self.parse_subscript()? {
                    Subscript::Index(index) => {
                        e = ast::Expr::Subscript {
                            value: Box::new(e),
                            index: Box::new(index),
                        };
                    }
                    Subscript::Slice(lower, upper, step) => {
                        // 切片必须是**下标的形态**：`a[1:4]` → `Subscript { value: a, index: Slice{..} }`。
                        // 早先直接把整个表达式编成 `Expr::Slice`，会丢掉被切的对象。
                        e = ast::Expr::Subscript {
                            value: Box::new(e),
                            index: Box::new(ast::Expr::Slice {
                                lower: lower.map(Box::new),
                                upper: upper.map(Box::new),
                                step: step.map(Box::new),
                            }),
                        };
                    }
                }
            } else {
                break;
            }
        }
        Ok(e)
    }

    /// 调用实参。
    fn parse_call_args(&mut self) -> Result<(Vec<ast::Arg>, Vec<ast::Keyword>), CompileError> {
        self.expect_op("(")?;
        let mut args = Vec::new();
        let mut keywords = Vec::new();
        loop {
            if self.at_op(")") {
                break;
            }
            // 关键字实参 `名字=值`
            if let TokKind::Name(n) = self.peek().kind.clone() {
                if matches!(&self.peek_at(1).kind, TokKind::Op(o) if o == "=") {
                    self.bump();
                    self.bump();
                    let value = self.parse_expr()?;
                    keywords.push(ast::Keyword { name: n, value });
                    if !self.eat_op(",") {
                        break;
                    }
                    continue;
                }
            }
            // `**` 解包
            if self.eat_op("**") {
                let value = self.parse_expr()?;
                keywords.push(ast::Keyword {
                    // 「**」解包没有参数名，用 "**" 标记以便编译器区分
                    name: "**".to_string(),
                    value: ast::Expr::Starred(Box::new(value)),
                });
                if !self.eat_op(",") {
                    break;
                }
                continue;
            }
            // `*` 解包
            if self.eat_op("*") {
                let value = self.parse_expr()?;
                args.push(ast::Arg {
                    name: None,
                    value: ast::Expr::Starred(Box::new(value)),
                });
                if !self.eat_op(",") {
                    break;
                }
                continue;
            }
            args.push(ast::Arg {
                name: None,
                value: self.parse_expr()?,
            });
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(")")?;
        Ok((args, keywords))
    }

    /// 下标与切片。
    ///
    /// 普通下标 `a[b]` 走 [`ast::Expr::Subscript`]，切片 `a[b:c]` 走
    /// [`ast::Expr::Slice`]。二者在 AST 里严格区分：
    ///
    /// | 写法 | AST |
    /// |---|---|
    /// | `a[b]` | `Subscript { value: a, index: b }` |
    /// | `a[b:c]` | `Subscript { value: a, index: Slice{lower: Some(b), upper: Some(c), step: None} }` |
    /// | `a[b:]` | `Subscript { value: a, index: Slice{lower: Some(b), upper: None, step: None} }` |
    /// | `a[:c]` | `Subscript { value: a, index: Slice{lower: None, upper: Some(c), step: None} }` |
    /// | `a[::2]` | `Subscript { value: a, index: Slice{lower: None, upper: None, step: Some(2)} }` |
    /// | `a[:]` | `Subscript { value: a, index: Slice{lower: None, upper: None, step: None} }` |
    fn parse_subscript(&mut self) -> Result<Subscript, CompileError> {
        self.expect_op("[")?;
        let lower = if self.at_op(":") {
            None
        } else {
            Some(self.parse_expr()?)
        };
        if self.at_op(":") {
            self.bump();
            let upper = if self.at_op(":") || self.at_op("]") {
                None
            } else {
                Some(self.parse_expr()?)
            };
            let step = if self.eat_op(":") {
                if self.at_op("]") {
                    None
                } else {
                    Some(self.parse_expr()?)
                }
            } else {
                None
            };
            self.expect_op("]")?;
            return Ok(Subscript::Slice(lower, upper, step));
        }
        self.expect_op("]")?;
        match lower {
            Some(e) => Ok(Subscript::Index(e)),
            None => Err(self.err("语法错误：下标表达式缺失")),
        }
    }

    /// 原子表达式。
    fn parse_atom(&mut self) -> Result<ast::Expr, CompileError> {
        match self.peek().kind.clone() {
            TokKind::Int(v) => {
                self.bump();
                Ok(ast::Expr::Int(v))
            }
            TokKind::Float(v) => {
                self.bump();
                Ok(ast::Expr::Float(v))
            }
            TokKind::Str(_) | TokKind::FStr(_) => self.parse_string_literal(),
            TokKind::Name(n) if n == "让出自" => {
                self.bump();
                let e = self.parse_expr()?;
                Ok(ast::Expr::YieldFrom(Box::new(e)))
            }
            TokKind::Name(n) => {
                self.bump();
                Ok(ast::Expr::Name(n))
            }
            TokKind::Keyword(kw) => match kw {
                Kw::True => {
                    self.bump();
                    Ok(ast::Expr::Bool(true))
                }
                Kw::False => {
                    self.bump();
                    Ok(ast::Expr::Bool(false))
                }
                Kw::None => {
                    self.bump();
                    Ok(ast::Expr::None)
                }
                Kw::Lambda => self.parse_lambda(),
                Kw::Await => {
                    self.bump();
                    let e = self.parse_postfix()?;
                    Ok(ast::Expr::Await(Box::new(e)))
                }
                Kw::Yield => self.parse_yield(),
                other => Err(self.err(format!(
                    "语法错误：关键字 '{}' 不能出现在表达式中",
                    other.chinese()
                ))),
            },
            TokKind::Op(o) => match o.as_str() {
                "(" => self.parse_paren(),
                "[" => self.parse_list_display(),
                "{" => self.parse_brace_display(),
                "*" => {
                    self.bump();
                    let e = self.parse_expr()?;
                    Ok(ast::Expr::Starred(Box::new(e)))
                }
                _ => Err(self.err(format!("语法错误：意外的运算符 '{}'", o))),
            },
            _ => Err(self.err(format!("语法错误：意外的记号 '{}'", self.describe()))),
        }
    }

    /// 字符串字面量（含隐式拼接）。
    fn parse_string_literal(&mut self) -> Result<ast::Expr, CompileError> {
        let mut parts: Vec<ast::FStrPart> = Vec::new();
        let mut lit = String::new();
        let mut has_fstring = false;
        loop {
            match self.peek().kind.clone() {
                TokKind::Str(s) => {
                    self.bump();
                    lit.push_str(&s);
                }
                TokKind::FStr(segs) => {
                    let tok = self.bump();
                    has_fstring = true;
                    if !lit.is_empty() {
                        parts.push(ast::FStrPart::Lit(std::mem::take(&mut lit)));
                    }
                    let converted = self.convert_fstring(&segs, tok.line, tok.col)?;
                    parts.extend(converted);
                }
                _ => break,
            }
        }
        if !has_fstring {
            return Ok(ast::Expr::Str(lit));
        }
        if !lit.is_empty() {
            parts.push(ast::FStrPart::Lit(lit));
        }
        Ok(ast::Expr::FStr(parts))
    }

    /// 把词法层的 f-string 片段转换成 AST 片段。
    ///
    /// `line` / `col` 是这个 f-string 字面量的位置，用来给替换字段
    /// 里的错误兜底。
    fn convert_fstring(
        &self,
        segs: &[FStrSeg],
        line: u32,
        col: u32,
    ) -> Result<Vec<ast::FStrPart>, CompileError> {
        let mut parts = Vec::new();
        for seg in segs {
            match &seg.kind {
                FStrSegKind::Lit(s) => parts.push(ast::FStrPart::Lit(s.clone())),
                FStrSegKind::Expr {
                    tokens,
                    conv,
                    spec,
                } => {
                    let expr = self.parse_expr_tokens(tokens, line, col)?;
                    match (conv, spec) {
                        // 转换符与格式规格同时出现时优先保留转换符
                        // TODO(ast)：`FStrPart` 无法同时表达转换符与格式规格。
                        (Some(c), _) => parts.push(ast::FStrPart::ExprConv(expr, *c)),
                        (None, Some(spec)) => {
                            let text = render_spec(spec);
                            parts.push(ast::FStrPart::ExprFormat(expr, text));
                        }
                        (None, None) => parts.push(ast::FStrPart::Expr(expr)),
                    }
                }
            }
        }
        Ok(parts)
    }

    /// 用一段记号流解析出一个表达式（f-string 字段用）。
    ///
    /// `line` / `col` 是 f-string 字面量的位置：字段为空或子解析在
    /// 字段末尾出错时，用它兜底报错位置。
    fn parse_expr_tokens(
        &self,
        tokens: &[Token],
        line: u32,
        col: u32,
    ) -> Result<ast::Expr, CompileError> {
        if tokens.is_empty() {
            return Err(CompileError {
                message: "语法错误：f-string 的替换字段为空".to_string(),
                file: self.filename.clone(),
                line,
                col,
            });
        }
        let mut sub = Parser::new(tokens.to_vec(), &self.filename);
        sub.parse_expr().map_err(|e| {
            if e.line == 0 {
                CompileError {
                    message: e.message,
                    file: self.filename.clone(),
                    line,
                    col,
                }
            } else {
                e
            }
        })
    }

    /// 圆括号：元组、生成器表达式或分组。
    fn parse_paren(&mut self) -> Result<ast::Expr, CompileError> {
        self.expect_op("(")?;
        if self.eat_op(")") {
            return Ok(ast::Expr::Tuple(Vec::new()));
        }
        let first = self.parse_expr_or_star()?;
        if self.at_kw(Kw::For) {
            let generators = self.parse_comprehension_clauses()?;
            self.expect_op(")")?;
            return Ok(ast::Expr::Comprehension {
                kind: ast::CompKind::Generator,
                elt: Box::new(first),
                value: None,
                generators,
            });
        }
        if self.at_op(",") {
            let mut elts = vec![first];
            while self.eat_op(",") {
                if self.at_list_end() {
                    break;
                }
                elts.push(self.parse_expr_or_star()?);
            }
            self.expect_op(")")?;
            return Ok(ast::Expr::Tuple(elts));
        }
        self.expect_op(")")?;
        Ok(first)
    }

    /// 方括号：列表或列表推导式。
    fn parse_list_display(&mut self) -> Result<ast::Expr, CompileError> {
        self.expect_op("[")?;
        if self.eat_op("]") {
            return Ok(ast::Expr::List(Vec::new()));
        }
        let first = self.parse_expr_or_star()?;
        if self.at_kw(Kw::For) {
            let generators = self.parse_comprehension_clauses()?;
            self.expect_op("]")?;
            return Ok(ast::Expr::Comprehension {
                kind: ast::CompKind::List,
                elt: Box::new(first),
                value: None,
                generators,
            });
        }
        let mut elts = vec![first];
        while self.eat_op(",") {
            if self.at_list_end() {
                break;
            }
            elts.push(self.parse_expr_or_star()?);
        }
        self.expect_op("]")?;
        Ok(ast::Expr::List(elts))
    }

    /// 花括号：字典、集合或它们的推导式。
    fn parse_brace_display(&mut self) -> Result<ast::Expr, CompileError> {
        self.expect_op("{")?;
        if self.eat_op("}") {
            return Ok(ast::Expr::Dict(Vec::new()));
        }
        // 以 `**` 开头只能是字典
        if self.at_op("**") {
            let mut items = Vec::new();
            loop {
                if self.at_op("}") {
                    break;
                }
                if self.eat_op("**") {
                    let value = self.parse_expr()?;
                    items.push((None, value));
                } else {
                    let key = self.parse_expr()?;
                    self.expect_op(":")?;
                    let value = self.parse_expr()?;
                    items.push((Some(key), value));
                }
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op("}")?;
            return Ok(ast::Expr::Dict(items));
        }
        let first = self.parse_expr()?;
        if self.at_op(":") {
            self.bump();
            let value = self.parse_expr()?;
            if self.at_kw(Kw::For) {
                let generators = self.parse_comprehension_clauses()?;
                self.expect_op("}")?;
                return Ok(ast::Expr::Comprehension {
                    kind: ast::CompKind::Dict,
                    elt: Box::new(first),
                    value: Some(Box::new(value)),
                    generators,
                });
            }
            let mut items = vec![(Some(first), value)];
            while self.eat_op(",") {
                if self.at_list_end() {
                    break;
                }
                if self.eat_op("**") {
                    let v = self.parse_expr()?;
                    items.push((None, v));
                } else {
                    let key = self.parse_expr()?;
                    self.expect_op(":")?;
                    let v = self.parse_expr()?;
                    items.push((Some(key), v));
                }
            }
            self.expect_op("}")?;
            return Ok(ast::Expr::Dict(items));
        }
        // 集合
        if self.at_kw(Kw::For) {
            let generators = self.parse_comprehension_clauses()?;
            self.expect_op("}")?;
            return Ok(ast::Expr::Comprehension {
                kind: ast::CompKind::Set,
                elt: Box::new(first),
                value: None,
                generators,
            });
        }
        let mut elts = vec![first];
        while self.eat_op(",") {
            if self.at_list_end() {
                break;
            }
            elts.push(self.parse_expr()?);
        }
        self.expect_op("}")?;
        Ok(ast::Expr::Set(elts))
    }

    /// 推导式的 `循环 ... 在 ... [如果 ...]` 子句链。
    fn parse_comprehension_clauses(&mut self) -> Result<Vec<ast::Comprehension>, CompileError> {
        let mut generators = Vec::new();
        loop {
            let is_async = if self.at_kw(Kw::Async) {
                self.bump();
                true
            } else {
                false
            };
            if !self.eat_kw(Kw::For) {
                if is_async {
                    return Err(self.err("语法错误：'异步' 之后必须跟 '循环'"));
                }
                break;
            }
            let target = self.parse_target_list()?;
            self.expect_kw(Kw::In)?;
            let iter = self.parse_or_expr()?;
            let mut ifs = Vec::new();
            while self.at_kw(Kw::If) {
                self.bump();
                ifs.push(self.parse_or_expr()?);
            }
            generators.push(ast::Comprehension {
                target,
                iter,
                ifs,
                is_async,
            });
            if !(self.at_kw(Kw::For) || self.at_kw(Kw::Async)) {
                break;
            }
        }
        Ok(generators)
    }

    /// `匿名`（lambda）
    fn parse_lambda(&mut self) -> Result<ast::Expr, CompileError> {
        self.bump(); // 匿名
        let mut args = ast::Arguments::default();
        loop {
            if self.at_op(":") {
                break;
            }
            if self.at_op("*") {
                self.bump();
                if !self.at_op(",") && !self.at_op(":") {
                    args.vararg = Some(self.parse_ident()?);
                }
            } else if self.at_op("**") {
                self.bump();
                args.kwarg = Some(self.parse_ident()?);
            } else {
                let name = self.parse_ident()?;
                let default = if self.eat_op("=") {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                args.args.push(name);
                if let Some(d) = default {
                    args.defaults.push(d);
                }
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op(":")?;
        let body = self.parse_expr()?;
        Ok(ast::Expr::Lambda {
            args: Box::new(args),
            body: Box::new(body),
        })
    }

    /// `让出`（yield）
    fn parse_yield(&mut self) -> Result<ast::Expr, CompileError> {
        self.bump(); // 让出
        let is_from = self.at_kw(Kw::From)
            || matches!(&self.peek().kind, TokKind::Name(n) if n == "自");
        if is_from {
            self.bump();
            let e = self.parse_expr()?;
            return Ok(ast::Expr::YieldFrom(Box::new(e)));
        }
        if self.at_expr_start() {
            let value = self.parse_expr_list()?;
            return Ok(ast::Expr::Yield(Some(Box::new(value))));
        }
        Ok(ast::Expr::Yield(None))
    }

    // -- 表达式列表与目标 ------------------------------------------------

    /// 解析一个表达式，允许 `*` 解包。
    fn parse_expr_or_star(&mut self) -> Result<ast::Expr, CompileError> {
        if self.at_op("*") {
            self.bump();
            let e = self.parse_expr()?;
            return Ok(ast::Expr::Starred(Box::new(e)));
        }
        self.parse_expr()
    }

    /// 解析逗号分隔的表达式列表，逗号存在时组成元组。
    fn parse_expr_list(&mut self) -> Result<ast::Expr, CompileError> {
        let first = self.parse_expr_or_star()?;
        if !self.at_op(",") {
            return Ok(first);
        }
        let mut elts = vec![first];
        while self.eat_op(",") {
            if self.at_list_end() {
                break;
            }
            elts.push(self.parse_expr_or_star()?);
        }
        Ok(ast::Expr::Tuple(elts))
    }

    /// 解析赋值目标（可以带逗号，构成元组目标）。
    ///
    /// 目标用的是**受限文法**：不允许比较、布尔、条件表达式这些层级。
    /// 原因很实际 —— `循环 i 在 列表:` 里的 `在` 属于语句头，如果目标
    /// 允许比较运算，`i 在 列表` 会被整个吞成一个比较表达式，语句头就
    /// 找不到 `在` 了。CPython 的 `star_targets` 也是同样的做法。
    fn parse_target_list(&mut self) -> Result<ast::Expr, CompileError> {
        let first = self.parse_target_item()?;
        if !self.at_op(",") {
            return Ok(first);
        }
        let mut elts = vec![first];
        while self.eat_op(",") {
            if self.at_list_end() {
                break;
            }
            elts.push(self.parse_target_item()?);
        }
        Ok(ast::Expr::Tuple(elts))
    }

    /// 单个赋值目标项（允许 `*` 解包）。
    fn parse_target_item(&mut self) -> Result<ast::Expr, CompileError> {
        if self.at_op("*") {
            self.bump();
            let e = self.parse_target_expr()?;
            return Ok(ast::Expr::Starred(Box::new(e)));
        }
        self.parse_target_expr()
    }

    /// 受限的目标表达式：从按位或这一层开始解析，
    /// 即**跳过**比较 / 布尔 / 条件表达式 / 海象这几层。
    fn parse_target_expr(&mut self) -> Result<ast::Expr, CompileError> {
        self.parse_bitor()
    }

    /// 当前记号是否可以结束一个表达式列表。
    fn at_list_end(&self) -> bool {
        match &self.peek().kind {
            TokKind::Newline | TokKind::EndMarker | TokKind::Indent | TokKind::Dedent => true,
            TokKind::Op(o) => matches!(o.as_str(), ")" | "]" | "}" | "=" | ":" | ";"),
            _ => false,
        }
    }

    /// 当前记号是否可以开始一个表达式。
    fn at_expr_start(&self) -> bool {
        match &self.peek().kind {
            TokKind::Name(_) | TokKind::Int(_) | TokKind::Float(_) | TokKind::Str(_) => true,
            TokKind::FStr(_) => true,
            TokKind::Keyword(k) => matches!(
                k,
                Kw::True | Kw::False | Kw::None | Kw::Lambda | Kw::Await | Kw::Yield | Kw::Not
            ),
            TokKind::Op(o) => matches!(o.as_str(), "(" | "[" | "{" | "-" | "+" | "~" | "*"),
            _ => false,
        }
    }

    // -- 匹配模式 --------------------------------------------------------

    /// 解析模式（允许 `|` 或模式）。
    fn parse_pattern(&mut self) -> Result<ast::Pattern, CompileError> {
        let mut alts = vec![self.parse_closed_pattern()?];
        while self.eat_op("|") {
            alts.push(self.parse_closed_pattern()?);
        }
        if alts.len() == 1 {
            Ok(alts.pop().unwrap_or(ast::Pattern::Wildcard))
        } else {
            Ok(ast::Pattern::Or(alts))
        }
    }

    /// 解析不能含 `|` 的模式。
    fn parse_closed_pattern(&mut self) -> Result<ast::Pattern, CompileError> {
        // 星号捕获 `*名字`
        if self.at_op("*") {
            self.bump();
            let name = self.parse_ident()?;
            // TODO(ast)：`Pattern` 没有星号捕获的表示，用 "*名字" 标记。
            return Ok(ast::Pattern::Capture(format!("*{}", name)));
        }
        // 序列模式 `[a, b]`
        if self.at_op("[") {
            self.bump();
            let mut items = Vec::new();
            while !self.at_op("]") {
                items.push(self.parse_pattern()?);
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op("]")?;
            return Ok(ast::Pattern::Sequence(items));
        }
        // 序列模式 `(a, b)`
        if self.at_op("(") {
            self.bump();
            let mut items = Vec::new();
            while !self.at_op(")") {
                items.push(self.parse_pattern()?);
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op(")")?;
            return Ok(ast::Pattern::Sequence(items));
        }
        // 映射模式 `{"键": 模式}`
        if self.at_op("{") {
            self.bump();
            let mut items = Vec::new();
            let mut rest = None;
            while !self.at_op("}") {
                if self.eat_op("**") {
                    rest = Some(Box::new(self.parse_pattern()?));
                } else {
                    let key = self.parse_expr()?;
                    self.expect_op(":")?;
                    let value = self.parse_pattern()?;
                    items.push((key, value));
                }
                if !self.eat_op(",") {
                    break;
                }
            }
            self.expect_op("}")?;
            return Ok(ast::Pattern::Mapping(items, rest));
        }
        // 名字：通配 / 捕获 / 值模式 / 类模式
        if let TokKind::Name(name) = self.peek().kind.clone() {
            if name == "_" {
                self.bump();
                return Ok(ast::Pattern::Wildcard);
            }
            // 类模式 `名字(...)`
            if matches!(&self.peek_at(1).kind, TokKind::Op(o) if o == "(") {
                let cls = self.parse_dotted_name()?;
                self.expect_op("(")?;
                let mut args = Vec::new();
                let mut kwd_attrs = Vec::new();
                while !self.at_op(")") {
                    if let TokKind::Name(n) = self.peek().kind.clone() {
                        if matches!(&self.peek_at(1).kind, TokKind::Op(o) if o == "=") {
                            self.bump();
                            self.bump();
                            let pat = self.parse_pattern()?;
                            kwd_attrs.push((n, pat));
                            if !self.eat_op(",") {
                                break;
                            }
                            continue;
                        }
                    }
                    args.push(self.parse_pattern()?);
                    if !self.eat_op(",") {
                        break;
                    }
                }
                self.expect_op(")")?;
                return Ok(ast::Pattern::Class {
                    cls,
                    args,
                    kwd_attrs,
                });
            }
            // 值模式 `名字.属性`
            if matches!(&self.peek_at(1).kind, TokKind::Op(o) if o == ".") {
                let expr = self.parse_dotted_name()?;
                return Ok(ast::Pattern::Value(expr));
            }
            self.bump();
            return Ok(ast::Pattern::Capture(name));
        }
        // 其余都是字面量模式。注意只解析到「按位或」之下：顶层的 `|` 属于或模式。
        let expr = self.parse_bitxor()?;
        Ok(ast::Pattern::Value(expr))
    }

    /// 解析点号连接的名称（值模式与类模式都用它）。
    fn parse_dotted_name(&mut self) -> Result<ast::Expr, CompileError> {
        let mut expr = ast::Expr::Name(self.parse_ident()?);
        while self.at_op(".") {
            self.bump();
            let attr = self.parse_ident()?;
            expr = ast::Expr::Attribute {
                value: Box::new(expr),
                attr,
            };
        }
        Ok(expr)
    }
}

// ---------------------------------------------------------------------------
// 辅助函数
// ---------------------------------------------------------------------------

/// 拆出文档字符串：函数体 / 类体的第一条字符串字面量。
///
/// AST 为函数与类单独提供了 `doc` 字段，所以文档字符串在这里被**移出**
/// 语句体，避免生成一条毫无作用的表达式语句。模块没有 `doc` 字段，
/// 模块级文档字符串仍留在语句体里。
///
/// 返回 `(剩余语句体, 文档字符串)`。
fn split_doc(body: Vec<ast::Stmt>) -> (Vec<ast::Stmt>, Option<String>) {
    if let Some(ast::Stmt {
        node: ast::StmtNode::Expr(ast::Expr::Str(s)),
        ..
    }) = body.first()
    {
        let doc = Some(s.clone());
        return (body[1..].to_vec(), doc);
    }
    (body, None)
}

/// 造一条带位置信息的语句。
fn stmt(node: ast::StmtNode, pos: ast::Pos) -> ast::Stmt {
    ast::Stmt { node, pos }
}

/// 把格式规格片段还原成一段文本。
///
/// 嵌套字段（`f"{x:{宽度}}"`）在 AST 里只能表现为字符串，
/// 因此这里用记号流反推源码文本。
fn render_spec(spec: &[FStrSeg]) -> String {
    let mut out = String::new();
    for seg in spec {
        match &seg.kind {
            FStrSegKind::Lit(s) => out.push_str(s),
            FStrSegKind::Expr { tokens, .. } => out.push_str(&render_tokens(tokens)),
        }
    }
    out
}

/// 由记号流反推源码文本（仅用于 f-string 格式规格里的嵌套字段）。
fn render_tokens(tokens: &[Token]) -> String {
    let mut out = String::new();
    for t in tokens {
        match &t.kind {
            TokKind::Name(n) => out.push_str(n),
            TokKind::Keyword(k) => out.push_str(k.english()),
            TokKind::Int(v) => out.push_str(&v.to_string()),
            TokKind::Float(v) => out.push_str(&v.to_string()),
            TokKind::Str(v) => {
                out.push('"');
                out.push_str(&v.replace('\\', "\\\\").replace('"', "\\\""));
                out.push('"');
            }
            TokKind::FStr(_) => out.push_str("..."),
            TokKind::Op(o) => out.push_str(o),
            TokKind::Newline => out.push(' '),
            TokKind::Indent | TokKind::Dedent | TokKind::EndMarker => {}
        }
    }
    out.trim().to_string()
}
