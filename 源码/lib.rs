#![allow(dead_code, non_snake_case)]

//! 源语言 —— 一门仿照 CPython 架构、完全以中文为母语的动态语言。
//!
//! 模块划分刻意对齐 CPython 源码树：
//!
//! | CPython | 源语言 |
//! |---|---|
//! | `解析器对象/tokenizer.c` | [`词法器`] |
//! | `解析器对象/parser.c` | [`解析器`] |
//! | `Python/ast.c` | [`语法树`] |
//! | `Python/symtable.c` | [`符号表`] |
//! | `Python/编译源码.c` | [`编译器`] |
//! | `Python/ceval.c` | [`虚拟机`] |
//! | `Objects/typeobject.c` | [`类型对象`] |
//! | `Python/异常项.c` | [`异常`] |
//!
//! 与 CPython 最大的不同：**不靠改写标识符实现汉化**。
//! 中文关键字由词法器原生识别，中文魔术方法由槽表按中文名查找，
//! 中文内建方法直接注册进类型字典——因此不存在 `矩形.长度` 被静默
//! 替换成 `矩形.__len__` 这类属性冲突。
//!
//! 注意：模块名是中文，Rust 无法按文件名自动发现，所以每个 `mod`
//! 都显式标了 `#[path = "…"]`。

#[path = "前端/语法树.rs"]
pub mod 语法树;
#[path = "运行时/大整数.rs"]
pub mod 大整数;
#[path = "编译/后端/模块.rs"]
pub mod 后端;
#[path = "运行时/内建类型.rs"]
pub mod 内建类型;
#[path = "运行时/内建函数.rs"]
pub mod 内建函数;
#[path = "编译/字节码.rs"]
pub mod 字节码;
#[path = "运行时/对照表.rs"]
pub mod 对照表;
#[path = "编译/字节码缓存.rs"]
pub mod 字节码缓存;
#[path = "编译/编译器.rs"]
pub mod 编译器;
#[path = "编译/错误.rs"]
pub mod 错误;
#[path = "运行时/事件循环.rs"]
pub mod 事件循环;
#[path = "运行时/异常.rs"]
pub mod 异常;
#[path = "前端/词法器.rs"]
pub mod 词法器;
#[path = "前端/解析器.rs"]
pub mod 解析器;
#[path = "应用/平台.rs"]
pub mod 平台;
#[path = "应用/可执行文件.rs"]
pub mod 可执行文件;
#[path = "前端/语法/模块.rs"]
pub mod 语法规范;
#[path = "标准库/标准库.rs"]
pub mod 标准库;
#[path = "前端/符号表.rs"]
pub mod 符号表;
#[path = "前端/类型检查.rs"]
pub mod 类型检查;
#[path = "运行时/类型对象.rs"]
pub mod 类型对象;
#[path = "运行时/值.rs"]
pub mod 值模块;
#[path = "运行时/虚拟机.rs"]
pub mod 虚拟机;
#[path = "运行时/回收器.rs"]
pub mod 回收器;

pub use 错误::{编译错误, 运行时错误, 回溯项};
pub use 值模块::值;
#[path = "应用/包管理.rs"]
pub mod 包管理;
#[path = "标准库/压缩编解码.rs"]
pub mod 压缩编解码;
#[path = "接口/窄接口.rs"]
pub mod 窄接口;
#[path = "接口/扩展加载.rs"]
pub mod 扩展加载;
#[path = "接口/插件加载.rs"]
pub mod 插件加载;
#[path = "应用/语言服务.rs"]
pub mod 语言服务;
#[path = "应用/界面.rs"]
pub mod 界面;
