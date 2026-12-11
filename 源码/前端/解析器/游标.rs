//! 解析器：游标
//!
//! 本文件由「解析器」按职责拆出的一部分。

use super::*;

impl 解析器对象 {
    /// 新建解析器。
    pub(crate) fn 新建(记号表: Vec<记号>, 文件名值: &str) -> Self {
        let 文件2: Rc<str> = Rc::from(文件名值);
        let 结束 = 记号 {
            种类: 记号种类::结束标记,
            行: 0,
            列: 0,
        };
        解析器对象 {
            记号表,
            位置: 0,
            文件名: 文件2,
            结束,
            深度值: 0,
        }
    }

    /// 当前记号。
    pub(crate) fn 预看(&self) -> &记号 {
        self.记号表.get(self.位置).unwrap_or(&self.结束)
    }

    /// 从当前位置往后第 `n` 个记号。
    pub(crate) fn 在位置预看(&self, n: usize) -> &记号 {
        self.记号表.get(self.位置 + n).unwrap_or(&self.结束)
    }

    /// 当前记号的位置（语句的起始位置）。
    pub(crate) fn 预看位置(&self) -> 语法树::位置 {
        let t = self.预看();
        语法树::位置 {
            行: t.行,
            列: t.列,
        }
    }

    /// 消费当前记号并前进。
    pub(crate) fn 前进(&mut self) -> 记号 {
        let 记号值 = self.记号表.get(self.位置).cloned().unwrap_or_else(|| self.结束.clone());
        if self.位置 < self.记号表.len() {
            self.位置 += 1;
        }
        记号值
    }

    /// 当前记号是否是指定运算符。
    pub(crate) fn 在运算符(&self, 操作: &str) -> bool {
        matches!(&self.预看().种类, 记号种类::操作(o) if o == 操作)
    }

    /// 当前记号是否是指定关键字。
    pub(crate) fn 在关键字(&self, kw: 关键字种类) -> bool {
        matches!(&self.预看().种类, 记号种类::关键字实参(k) if *k == kw)
    }

    /// 当前记号是否是指定名字（用于 `不是` / `不在` 这类非关键字写法）。
    pub(crate) fn 在名字(&self, 名称: &str) -> bool {
        matches!(&self.预看().种类, 记号种类::名字(n) if n == 名称)
    }

    /// 消费指定运算符，成功返回 `true`。
    pub(crate) fn 吃运算符(&mut self, 操作: &str) -> bool {
        if self.在运算符(操作) {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 消费指定关键字，成功返回 `true`。
    pub(crate) fn 吃关键字(&mut self, kw: 关键字种类) -> bool {
        if self.在关键字(kw) {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 要求当前记号是指定运算符。
    pub(crate) fn 期待运算符(&mut self, 操作: &str) -> Result<(), 编译错误> {
        if self.吃运算符(操作) {
            Ok(())
        } else {
            Err(self.错误(format!("语法错误：期望 '{}'，却遇到 '{}'", 操作, self.描述())))
        }
    }

    /// 要求当前记号是指定关键字。
    pub(crate) fn 期待关键字(&mut self, kw: 关键字种类) -> Result<(), 编译错误> {
        if self.吃关键字(kw) {
            Ok(())
        } else {
            Err(self.错误(format!(
                "语法错误：期望 '{}'，却遇到 '{}'",
                kw.中文名(),
                self.描述()
            )))
        }
    }

    /// 当前是否已经到文件末尾。
    pub(crate) fn 在结尾(&self) -> bool {
        matches!(self.预看().种类, 记号种类::结束标记)
    }

    /// 当前是否是逻辑行结束。
    pub(crate) fn 在换行(&self) -> bool {
        matches!(self.预看().种类, 记号种类::换行)
    }

    /// 当前是否是缩进。
    pub(crate) fn 在缩进(&self) -> bool {
        matches!(self.预看().种类, 记号种类::缩进)
    }

    /// 当前是否是反缩进。
    pub(crate) fn 在取消缩进(&self) -> bool {
        matches!(self.预看().种类, 记号种类::取消缩进)
    }

    /// 消费一个逻辑行结束。
    pub(crate) fn 吃换行(&mut self) -> bool {
        if self.在换行() {
            self.前进();
            true
        } else {
            false
        }
    }

    /// 要求一个逻辑行结束。
    pub(crate) fn 期待换行(&mut self) -> Result<(), 编译错误> {
        if self.吃换行() {
            return Ok(());
        }
        if self.在结尾() {
            return Ok(());
        }
        Err(self.错误(format!("语法错误：期望换行，却遇到 '{}'", self.描述())))
    }

    /// 构造编译期错误。
    pub(crate) fn 错误(&self, 消息值: impl Into<String>) -> 编译错误 {
        let t = self.预看();
        // 兜底记号的行列是 0，报错时统一落到 1 行 1 列。
        let (行号, 列2) = if t.行 == 0 { (1, 1) } else { (t.行, t.列) };
        编译错误 {
            消息: 消息值.into(),
            文件: self.文件名.clone(),
            行: 行号,
            列: 列2,
        }
    }

    /// 描述当前记号，用于错误信息。
    pub(crate) fn 描述(&self) -> String {
        match &self.预看().种类 {
            记号种类::名字(n) => n.clone(),
            记号种类::关键字实参(k) => k.中文名().to_string(),
            记号种类::操作(o) => o.clone(),
            记号种类::整数(v) => v.to_string(),
            记号种类::大整数文本(v) => v.clone(),
            记号种类::浮点(v) => v.to_string(),
            记号种类::虚数(v) => format!("{}j", v),
            记号种类::文本(_) => "字符串".to_string(),
            记号种类::格式文本(_) => "f-字符串".to_string(),
            记号种类::换行 => "换行".to_string(),
            记号种类::缩进 => "缩进".to_string(),
            记号种类::取消缩进 => "反缩进".to_string(),
            记号种类::结束标记 => "文件结束".to_string(),
        }
    }
}
