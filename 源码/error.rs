//! 错误与异常 —— 对应 CPython 的 `Python/exceptions.c`、`Include/pyerrors.h`。
//!
//! CPython 的错误分两层：**异常对象**（类 + 实例）与**回溯**（帧链）。
//! 这里保持同样的结构：运行时错误携带一个异常实例和一条回溯。

use std::fmt;
use std::rc::Rc;

use crate::value::Value;

/// 一条回溯帧。
#[derive(Clone, Debug)]
pub struct TraceEntry {
    /// 源文件名。
    pub file: Rc<str>,
    /// 行号（1 起）。
    pub line: u32,
    /// 所在函数名。
    pub func: Rc<str>,
}

impl fmt::Display for TraceEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "文件 \"{}\", 第 {} 行, 在 {}", self.file, self.line, self.func)
    }
}

/// 运行时错误。
#[derive(Clone, Debug)]
pub struct RuntimeError {
    /// 异常类（类型对象）。
    pub exc_type: Rc<str>,
    /// 异常消息（不含类名）。
    pub message: String,
    /// 回溯帧链，最内层在前。
    pub traceback: Vec<TraceEntry>,
    /// 原始异常实例（若异常是用 `抛出` 抛出的对象）。
    ///
    /// 这样 `捕获 值错误:` 才能按**类型对象**匹配，而不是只按名字。
    pub payload: Option<Value>,
    /// 显式原因（`抛出 X 从 原因`）。
    pub cause: Option<Box<RuntimeError>>,
    /// 隐式上下文（处理异常时又抛出新的异常）。
    pub context: Option<Box<RuntimeError>>,
    /// `从 空` 时抑制上下文显示。
    pub suppress_context: bool,
}

impl RuntimeError {
    pub fn new(exc_type: &str, message: impl Into<String>) -> Self {
        RuntimeError {
            exc_type: Rc::from(exc_type),
            message: message.into(),
            traceback: Vec::new(),
            payload: None,
            cause: None,
            context: None,
            suppress_context: false,
        }
    }

    /// 附带原始异常实例。
    pub fn with_payload(mut self, payload: Value) -> Self {
        self.payload = Some(payload);
        self
    }

    pub fn with_traceback(mut self, tb: Vec<TraceEntry>) -> Self {
        self.traceback = tb;
        self
    }

    /// 中文类名（若规格表里有登记）。
    pub fn display_name(&self) -> &str {
        crate::spec::exception_chinese(&self.exc_type).unwrap_or(&self.exc_type)
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.display_name(), self.message)
    }
}

/// 编译期错误（语法/符号表），带行列。
#[derive(Clone, Debug)]
pub struct CompileError {
    pub message: String,
    pub file: Rc<str>,
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "文件 \"{}\", 第 {} 行, 第 {} 列", self.file, self.line, self.col)?;
        if !self.message.is_empty() {
            write!(f, "\n{}", self.message)?;
        }
        Ok(())
    }
}

/// 求值器的通用错误信封：要么拿到值，要么拿到错误。
pub type EvalResult<T> = Result<T, RuntimeError>;
