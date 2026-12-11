//! 编译器的骨架：单元（code object）管理、常量与名字驻留、指令发射与跳转补丁。

use super::*;

impl 编译器对象 {
    /// 新建编译器。
    pub fn 新建(符号表: 符号表对象, 文件名值: &str) -> Self {
        编译器对象 {
            符号表,
            单元s: Vec::new(),
            文件名: 文件名值.to_string(),
            当前类名: None,
        }
    }

    /// 编译模块，返回顶层代码对象。
    pub fn 编译源码(mut self, mod_ast: &模块节点) -> Result<Rc<代码对象>, 编译错误> {
        let 单元 = self.新建单元(0, "<模块>", "<模块>", 1);
        self.单元s.push(单元);
        self.编译语句列表(&mod_ast.函数体)?;
        // 模块结束：返回空值。
        let c = self.驻留常量(值::空);
        self.发射(操作::装载常量(c), 位置::default());
        self.发射(操作::返回, 位置::default());
        self.完成单元()
    }

    pub(crate) fn 新建单元(&self, 作用域: usize, 名称: &str, 限定名2: &str, 首行号2: u32) -> 单元 {
        let 扫描值 = self.符号表.作用域(作用域);
        单元 {
            作用域,
            名称: 名称.to_string(),
            限定名: 限定名2.to_string(),
            首行号: 首行号2,
            常量表: Vec::new(),
            名称表: Vec::new(),
            // 局部变量顺序必须与符号表完全一致（运行时按名字查槽位）。
            变量名表: 扫描值.变量名表.clone(),
            单元变量表: 扫描值.单元变量表.clone(),
            自由变量表: 扫描值.自由变量表.clone(),
            指令表: Vec::new(),
            子项: Vec::new(),
            深度: 0,
            处理器深度: 0,
            最终栈: Vec::new(),
            使用栈: Vec::new(),
            隐藏槽: 0,
            覆盖表: Vec::new(),
            有让出: false,
            循环栈: Vec::new(),
            参数名表: Vec::new(),
            仅关键字参数名表: Vec::new(),
            关键字默认名表: Vec::new(),
            可变参数名: None,
            可变关键字参数名: None,
            参数个数: 0,
            位置参数个数: 0,
            仅关键字参数个数: 0,
            标志: 0,
            文档: None,
        }
    }

    /// 结束当前单元并返回代码对象（不挂到父单元）。
    pub(crate) fn 完成单元(&mut self) -> Result<Rc<代码对象>, 编译错误> {
        self.构建单元代码()
    }

    /// 结束当前单元，把代码对象挂到父单元的 `子项` 上，返回其下标。
    pub(crate) fn 弹出单元(&mut self) -> Result<usize, 编译错误> {
        let 代码值 = self.构建单元代码()?;
        let 父 = self.单元s.last_mut().expect("父单元缺失");
        父.子项.push(代码值);
        Ok(父.子项.len() - 1)
    }

    pub(crate) fn 构建单元代码(&mut self) -> Result<Rc<代码对象>, 编译错误> {
        let u = self.单元s.pop().expect("单元栈为空");
        let 代码值 = Rc::new(代码对象 {
            所属类: std::cell::RefCell::new(None),
            名称: u.名称,
            文档: u.文档,
            限定名: u.限定名,
            文件名: self.文件名.clone(),
            首行号: u.首行号,
            常量表: u.常量表,
            代码表: u.子项,
            名称表: u.名称表,
            变量名表: u.变量名表,
            单元变量表: u.单元变量表,
            自由变量表: u.自由变量表,
            指令表: u.指令表,
            参数个数: u.参数个数,
            位置参数个数: u.位置参数个数,
            仅关键字参数个数: u.仅关键字参数个数,
            参数名表: u.参数名表,
            仅关键字参数名表: u.仅关键字参数名表,
            关键字默认名表: u.关键字默认名表,
            可变参数名: u.可变参数名,
            可变关键字参数名: u.可变关键字参数名,
            标志: if u.有让出 { u.标志 | crate::字节码::flags::生成器标志 } else { u.标志 },
            参数槽缓存: std::cell::RefCell::new(None),
        });
        Ok(代码值)
    }

    pub(crate) fn 单元(&self) -> &单元 {
        self.单元s.last().expect("单元栈为空")
    }

    pub(crate) fn 单元可变(&mut self) -> &mut 单元 {
        self.单元s.last_mut().expect("单元栈为空")
    }

    pub(crate) fn 驻留名称(&mut self, 名称: &str) -> usize {
        let u = self.单元可变();
        if let Some(i) = u.名称表.iter().position(|n| n == 名称) {
            return i;
        }
        u.名称表.push(名称.to_string());
        u.名称表.len() - 1
    }

    pub(crate) fn 驻留常量(&mut self, v: 值) -> usize {
        let u = self.单元可变();
        if let Some(i) = u.常量表.iter().position(|c| 常量相等(c, &v)) {
            return i;
        }
        u.常量表.push(v);
        u.常量表.len() - 1
    }

    /// 追加一个**不复用**的常量（用于关键字名元组等）。
    pub(crate) fn 新常量(&mut self, v: 值) -> usize {
        let u = self.单元可变();
        u.常量表.push(v);
        u.常量表.len() - 1
    }

    /// 申请一个隐藏局部变量槽位。
    pub(crate) fn 新建隐藏(&mut self, 标签: &str) -> usize {
        let u = self.单元可变();
        u.隐藏槽 += 1;
        let 名称 = format!("<{}·{}>", 标签, u.隐藏槽);
        u.变量名表.push(名称);
        u.变量名表.len() - 1
    }

    pub(crate) fn 发射(&mut self, 操作: 操作, 位置: 位置) {
        let (弹出集, pushes) = 栈效应(&操作);
        let u = self.单元可变();
        u.深度 -= 弹出集;
        u.深度 += pushes;
        u.指令表.push(指令 {
            操作码: 操作,
            行: 位置.行,
            列: 位置.列,
        });
    }

    pub(crate) fn 此处(&self) -> usize {
        self.单元().指令表.len()
    }

    /// 发射一条跳转指令，返回它的下标（待回填）。
    pub(crate) fn 发射跳转(&mut self, 操作: 操作, 位置: 位置) -> usize {
        self.发射(操作, 位置);
        self.此处() - 1
    }

    /// 回填跳转目标。
    pub(crate) fn 补丁(&mut self, 下标: usize, 目标2: usize) {
        let u = self.单元可变();
        match &mut u.指令表[下标].操作码 {
            操作::跳转(t)
            | 操作::弹出并假跳转(t)
            | 操作::弹出并真跳转(t)
            | 操作::循环迭代(t)
            | 操作::异步循环迭代(t) => *t = 目标2,
            操作::检查异常 { 目标: t, .. } | 操作::捕获全部 { 目标: t, .. } => *t = 目标2,
            操作::检查星号 { 目标: t, .. } => *t = 目标2,
            _ => panic!("不是跳转指令"),
        }
    }

    /// 回填 `检查异常` 的「不匹配」目标。
    pub(crate) fn 补丁检查失败(&mut self, 下标: usize, 目标2: usize) {
        let u = self.单元可变();
        match &mut u.指令表[下标].操作码 {
            操作::检查异常 { 失败目标, .. } => *失败目标 = 目标2,
            操作::检查星号 { 失败目标, .. } => *失败目标 = 目标2,
            _ => panic!("不是异常匹配指令"),
        }
    }

    /// 回填 `压入处理器` 的目标地址。
    pub(crate) fn 补丁处理器(&mut self, 下标: usize, 目标2: usize) {
        let u = self.单元可变();
        match &mut u.指令表[下标].操作码 {
            操作::压入处理器 { 目标: t, .. } => *t = 目标2,
            _ => panic!("不是处理器指令"),
        }
    }

    pub(crate) fn 发射压入处理器(&mut self, 目标2: usize, 种类2: 处理器种类, 槽位值: Option<usize>, 位置: 位置) {
        self.发射(操作::压入处理器 { 目标: 目标2, 种类: 种类2, 槽位: 槽位值 }, 位置);
        self.单元可变().处理器深度 += 1;
    }

    pub(crate) fn 发射弹出处理器(&mut self, 位置: 位置) {
        self.发射(操作::弹出处理器, 位置);
        let u = self.单元可变();
        // `return`/`break`/`continue` 已经自己弹过处理器，之后那段是死代码，
        // 这里再弹一次只会把计数压到负数 —— 用饱和减法。
        u.处理器深度 = u.处理器深度.saturating_sub(1);
    }

    /// 把一个赋值目标登记到当前的名字覆盖层。
    pub(crate) fn 绑定覆盖(&mut self, 目标2: &表达式, 槽位值: usize) {
        match 目标2 {
            表达式::名字(n) => {
                if let Some(层值) = self.单元可变().覆盖表.last_mut() {
                    层值.insert(n.clone(), 槽位值);
                }
            }
            表达式::元组(elts) | 表达式::列表(elts) => {
                for e in elts {
                    let s = self.新建隐藏("推导变量");
                    self.绑定覆盖(e, s);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn 在位置错误(&self, 位置: 位置, 消息值: String) -> 编译错误 {
        编译错误 {
            消息: 消息值,
            文件: self.文件名.clone().into(),
            行: 位置.行,
            列: 位置.列,
        }
    }
}
