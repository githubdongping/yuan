//! 源语言 —— 一门仿照 CPython 架构、完全以中文为母语的动态语言。
//!
//! 模块划分刻意对齐 CPython 源码树：
//!
//! | CPython | 源语言 |
//! |---|---|
//! | `Parser/tokenizer.c` | [`lexer`] |
//! | `Parser/parser.c` | [`parser`] |
//! | `Python/ast.c` | [`ast`] |
//! | `Python/symtable.c` | [`symtable`] |
//! | `Python/compile.c` | [`compiler`] |
//! | `Python/ceval.c` | [`vm`] |
//! | `Objects/typeobject.c` | [`types`] |
//! | `Python/exceptions.c` | [`exceptions`] |
//!
//! 与 CPython 最大的不同：**不靠改写标识符实现汉化**。
//! 中文关键字由词法器原生识别，中文魔术方法由槽表按中文名查找，
//! 中文内建方法直接注册进类型字典——因此不存在 `矩形.长度` 被静默
//! 替换成 `矩形.__len__` 这类属性冲突。

pub mod ast;
pub mod bigint;
#[path = "后端/mod.rs"]
pub mod backend;
pub mod builtin_types;
pub mod builtins;
pub mod code;
#[path = "对照表.rs"]
pub mod 对照表;
pub mod cache;
pub mod compiler;
pub mod error;
pub mod eventloop;
pub mod exceptions;
pub mod lexer;
pub mod parser;
pub mod pe;
#[path = "语法/mod.rs"]
pub mod spec;
pub mod stdlib;
pub mod symtable;
pub mod typeck;
pub mod types;
pub mod value;
pub mod vm;

pub use error::{CompileError, RuntimeError, TraceEntry};
pub use value::Value;
pub mod gc;
