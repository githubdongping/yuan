use super::*;

impl 虚拟机 {
    /// 执行一段代码（模块）。
    /// 交互模式执行：返回模块层最后一个表达式语句的值。
    pub fn 运行交互代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        self.线程.上次弹出 = None;
        self.线程.交互回显 = true;
        self.线程.强制回显 += 1;
        let 结果值2 = self.运行代码(代码值);
        self.线程.强制回显 -= 1;
        self.线程.交互回显 = false;
        match 结果值2 {
            Ok(值::空) => Ok(self.线程.上次弹出.take().unwrap_or(值::空)),
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn 运行代码(&mut self, 代码值: Rc<代码对象>) -> Result<值, 运行时错误> {
        let 帧 = self.取帧(代码值, self.解释器.全局变量表.clone(), Vec::new());
        let 基准 = self.线程.帧列表.len();
        self.线程.帧列表.push(帧);
        let r = self.运行(基准);
        self.线程.帧列表.truncate(基准);
        r
    }
}
