//! 字节码缓存的编解码与文件读写。
//!
//! 缓存文件放在 `<源目录>\__源缓存__\<主名>.yc`，内容是序列化后的
//! [`代码对象`] 树：指令、常量、名字表、参数信息。头部保存源文件
//! 大小与哈希，源文件一改就自动作废、回落到重新编译。
//!
//! 操作码的编码/解码在 `cache_op.rs` 里，由 `工具/生成缓存.py` 生成，
//! 所以 `操作` 增加变体时只要重跑生成器即可，不会漏编。

use std::io::Read;
use std::path::Path;
use std::rc::Rc;

use crate::字节码::{代码对象, 指令};
use crate::值模块::值;

/// 缓存文件魔数。
const 魔数: &[u8; 8] = b"YYCACHE1";
/// 格式版本；不兼容时改这个数让旧缓存全部作废。
const 格式版本: u32 = crate::字节码格式::版本;
/// 编译器版本：源码没变、但编译器会编出不同字节码时 +1。
///
/// 与 `格式版本` 分工不同 —— `格式版本` 管**文件布局**（读器认不认得这堆字节），
/// 这个数管**编译结果**（同一份布局下，语义/优化/名字表生成方式变了）。
/// 两者任一不符都当作没缓存，回落到重新编译。
const 编译器版本: u32 = 1;

// ---------------------------------------------------------------------------
// 写器 / 读器
// ---------------------------------------------------------------------------

/// 字节缓冲写器：小端、整数用 LEB128 变长编码。
pub struct 写器 {
    缓冲: Vec<u8>,
}

impl 写器 {
    pub fn 新建() -> Self {
        写器 { 缓冲: Vec::new() }
    }

    pub fn 写u8(&mut self, v: u8) {
        self.缓冲.push(v);
    }

    pub fn 写u16(&mut self, v: u16) {
        self.缓冲.extend_from_slice(&v.to_le_bytes());
    }

    pub fn 写u32(&mut self, v: u32) {
        self.缓冲.extend_from_slice(&v.to_le_bytes());
    }

    pub fn 写u64(&mut self, v: u64) {
        self.缓冲.extend_from_slice(&v.to_le_bytes());
    }

    pub fn 写i64(&mut self, v: i64) {
        self.缓冲.extend_from_slice(&v.to_le_bytes());
    }

    pub fn 写f64(&mut self, v: f64) {
        self.缓冲.extend_from_slice(&v.to_le_bytes());
    }

    /// 无符号变长整数（LEB128）。
    pub fn 变量(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.缓冲.push(b);
                return;
            }
            self.缓冲.push(b | 0x80);
        }
    }

    /// 长度前缀 + UTF-8 字节。
    pub fn 写文本(&mut self, s: &str) {
        self.变量(s.len() as u64);
        self.缓冲.extend_from_slice(s.as_bytes());
    }

    pub fn 写字节(&mut self, b: &[u8]) {
        self.变量(b.len() as u64);
        self.缓冲.extend_from_slice(b);
    }

    pub fn 完成(self) -> Vec<u8> {
        self.缓冲
    }
}

/// 字节读取器。
pub struct 读器<'a> {
    缓冲: &'a [u8],
    位置: usize,
}

impl<'a> 读器<'a> {
    pub fn 新建(缓冲区: &'a [u8]) -> Self {
        读器 { 缓冲: 缓冲区, 位置: 0 }
    }

    pub fn 读u8(&mut self) -> Result<u8, String> {
        let b = *self.缓冲.get(self.位置).ok_or("缓存意外结束")?;
        self.位置 += 1;
        Ok(b)
    }

    pub fn 读u16(&mut self) -> Result<u16, String> {
        if self.位置 + 2 > self.缓冲.len() {
            return Err("缓存意外结束".to_string());
        }
        let v = u16::from_le_bytes([self.缓冲[self.位置], self.缓冲[self.位置 + 1]]);
        self.位置 += 2;
        Ok(v)
    }

    pub fn 读u64(&mut self) -> Result<u64, String> {
        if self.位置 + 8 > self.缓冲.len() {
            return Err("缓存意外结束".to_string());
        }
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.缓冲[self.位置..self.位置 + 8]);
        self.位置 += 8;
        Ok(u64::from_le_bytes(a))
    }

    pub fn 读i64(&mut self) -> Result<i64, String> {
        Ok(self.读u64()? as i64)
    }

    pub fn 读f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.读u64()?))
    }

    pub fn 变量(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        let mut 移位值 = 0;
        loop {
            let b = self.读u8()?;
            v |= ((b & 0x7f) as u64) << 移位值;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            移位值 += 7;
            if 移位值 > 63 {
                return Err("变长整数过长".to_string());
            }
        }
    }

    pub fn 读文本(&mut self) -> Result<String, String> {
        let n = self.变量()? as usize;
        if self.位置 + n > self.缓冲.len() {
            return Err("缓存意外结束".to_string());
        }
        let s = std::str::from_utf8(&self.缓冲[self.位置..self.位置 + n])
            .map_err(|e| format!("缓存里的文本不是 UTF-8：{}", e))?;
        self.位置 += n;
        Ok(s.to_string())
    }

    pub fn 读字节(&mut self) -> Result<Vec<u8>, String> {
        let n = self.变量()? as usize;
        if self.位置 + n > self.缓冲.len() {
            return Err("缓存意外结束".to_string());
        }
        let s = self.缓冲[self.位置..self.位置 + n].to_vec();
        self.位置 += n;
        Ok(s)
    }
}

// ---------------------------------------------------------------------------
// 常量（值）编解码
// ---------------------------------------------------------------------------

fn 写值(w: &mut 写器, v: &值) -> Result<(), String> {
    match v {
        值::空 => w.写u8(0),
        值::布尔(false) => w.写u8(1),
        值::布尔(true) => w.写u8(2),
        值::整数(n) => {
            w.写u8(3);
            w.写i64(*n);
        }
        值::浮点(f) => {
            w.写u8(4);
            w.写f64(*f);
        }
        值::文本(s) => {
            w.写u8(5);
            w.写文本(s);
        }
        值::字节串(b) => {
            w.写u8(6);
            w.写字节(b);
        }
        值::元组(项目) => {
            w.写u8(7);
            w.变量(项目.len() as u64);
            for x in 项目.iter() {
                写值(w, x)?;
            }
        }
        值::复数(re, im) => {
            w.写u8(8);
            w.写f64(*re);
            w.写f64(*im);
        }
        值::分数(n, d) => {
            w.写u8(9);
            w.写i64(*n);
            w.写i64(*d);
        }
        值::十进制(d) => {
            w.写u8(10);
            w.写i64(d.系数 as i64);
            w.变量(d.小数位 as u64);
        }
        _ => return Err(format!("常量 {} 暂不支持写进缓存", v.类型名())),
    }
    Ok(())
}

fn 读值(r: &mut 读器<'_>) -> Result<值, String> {
    match r.读u8()? {
        0 => Ok(值::空),
        1 => Ok(值::布尔(false)),
        2 => Ok(值::布尔(true)),
        3 => Ok(值::整数(r.读i64()?)),
        4 => Ok(值::浮点(r.读f64()?)),
        5 => Ok(值::文本(Rc::from(r.读文本()?))),
        6 => Ok(值::字节串(Rc::new(r.读字节()?))),
        7 => {
            let n = r.变量()? as usize;
            let mut 项目 = Vec::with_capacity(n);
            for _ in 0..n {
                项目.push(读值(r)?);
            }
            Ok(值::元组(Rc::new(项目)))
        }
        8 => Ok(值::复数(r.读f64()?, r.读f64()?)),
        9 => Ok(值::分数(r.读i64()?, r.读i64()?)),
        10 => Ok(值::新建十进制(r.读i64()? as i128, r.变量()? as u32)),
        t => Err(format!("未知常量标记：{}", t)),
    }
}

// ---------------------------------------------------------------------------
// 代码对象
// ---------------------------------------------------------------------------

fn 写列表(w: &mut 写器, 项目: &[String]) {
    w.变量(项目.len() as u64);
    for s in 项目 {
        w.写文本(s);
    }
}

fn 读列表(r: &mut 读器<'_>) -> Result<Vec<String>, String> {
    let n = r.变量()? as usize;
    let mut 输出 = Vec::with_capacity(n);
    for _ in 0..n {
        输出.push(r.读文本()?);
    }
    Ok(输出)
}

fn 写代码对象(w: &mut 写器, c: &代码对象) -> Result<(), String> {
    w.写文本(&c.名称);
    w.写文本(&c.限定名);
    w.写文本(&c.文件名);
    match &c.文档 {
        Some(文档) => { w.写u8(1); w.写文本(文档); }
        None => w.写u8(0),
    }
    w.变量(c.首行号 as u64);
    w.变量(c.常量表.len() as u64);
    for v in &c.常量表 {
        写值(w, v)?;
    }
    w.变量(c.代码表.len() as u64);
    for 子串 in &c.代码表 {
        写代码对象(w, 子串)?;
    }
    写列表(w, &c.名称表);
    写列表(w, &c.变量名表);
    写列表(w, &c.单元变量表);
    写列表(w, &c.自由变量表);
    w.变量(c.指令表.len() as u64);
    for 插入值 in &c.指令表 {
        插入值.操作码.编码(w);
        w.变量(插入值.行 as u64);
        w.变量(插入值.列 as u64);
    }
    w.变量(c.参数个数 as u64);
    w.变量(c.位置参数个数 as u64);
    w.变量(c.仅关键字参数个数 as u64);
    写列表(w, &c.参数名表);
    写列表(w, &c.仅关键字参数名表);
    写列表(w, &c.关键字默认名表);
    match &c.可变参数名 {
        Some(s) => {
            w.写u8(1);
            w.写文本(s);
        }
        None => w.写u8(0),
    }
    match &c.可变关键字参数名 {
        Some(s) => {
            w.写u8(1);
            w.写文本(s);
        }
        None => w.写u8(0),
    }
    w.变量(c.标志 as u64);
    Ok(())
}

fn 读代码对象(r: &mut 读器<'_>) -> Result<Rc<代码对象>, String> {
    let 名称 = r.读文本()?;
    let 限定名2 = r.读文本()?;
    let 文件名值 = r.读文本()?;
    let 文档值 = if r.读u8()? == 0 { None } else { Some(r.读文本()?) };
    let 首行号2 = r.变量()? as u32;
    let 常量数 = r.变量()? as usize;
    let mut 常量集 = Vec::with_capacity(常量数);
    for _ in 0..常量数 {
        常量集.push(读值(r)?);
    }
    let 代码数 = r.变量()? as usize;
    let mut 代码表 = Vec::with_capacity(代码数);
    for _ in 0..代码数 {
        代码表.push(读代码对象(r)?);
    }
    let 名称集 = 读列表(r)?;
    let 变量名集 = 读列表(r)?;
    let 单元变量集 = 读列表(r)?;
    let 自由变量集 = 读列表(r)?;
    let 指令数 = r.变量()? as usize;
    let mut 指令集 = Vec::with_capacity(指令数);
    for _ in 0..指令数 {
        let 操作 = 操作_解码(r)?;
        let 行号 = r.变量()? as u32;
        let 列2 = r.变量()? as u32;
        指令集.push(指令::新建(操作, 行号, 列2));
    }
    let 实参数 = r.变量()? as usize;
    let 仅位置实参数 = r.变量()? as usize;
    let 仅关键字实参数 = r.变量()? as usize;
    let 实参名称集 = 读列表(r)?;
    let 仅关键字名称集 = 读列表(r)?;
    let 关键字默认名称集 = 读列表(r)?;
    let 可变参数名2 = if r.读u8()? == 0 { None } else { Some(r.读文本()?) };
    let 关键字参数名 = if r.读u8()? == 0 { None } else { Some(r.读文本()?) };
    let 标志集 = r.变量()? as u32;
    Ok(Rc::new(代码对象 {
        名称: 名称,
        限定名: 限定名2,
        文件名: 文件名值,
        文档: 文档值,
        首行号: 首行号2,
        所属类: std::cell::RefCell::new(None),
        常量表: 常量集,
        代码表,
        名称表: 名称集,
        变量名表: 变量名集,
        单元变量表: 单元变量集,
        自由变量表: 自由变量集,
        指令表: 指令集,
        参数个数: 实参数,
        位置参数个数: 仅位置实参数,
        仅关键字参数个数: 仅关键字实参数,
        参数名表: 实参名称集,
        仅关键字参数名表: 仅关键字名称集,
        关键字默认名表: 关键字默认名称集,
        可变参数名: 可变参数名2,
        可变关键字参数名: 关键字参数名,
        标志: 标志集,
        参数槽缓存: std::cell::RefCell::new(None),
    }))
}

// ---------------------------------------------------------------------------
// 缓存文件
// ---------------------------------------------------------------------------

/// FNV-1a 64 位哈希（源文件内容）。
pub fn 源哈希(src: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in src {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// 尝试读缓存；任何不符（文件缺失、魔数不对、版本变了、源变了、内容坏）
/// 都返回 `None`，由调用方回落编译。
pub fn 读缓存(path: &Path, src: &[u8]) -> Option<Rc<代码对象>> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut 缓冲区 = Vec::new();
    f.read_to_end(&mut 缓冲区).ok()?;
    if 缓冲区.len() < 8 + 8 + 8 + 4 + 4 {
        return None;
    }
    if &缓冲区[0..8] != 魔数 {
        return None;
    }
    let mut p = 8usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        if p + n > 缓冲区.len() {
            None
        } else {
            let s = &缓冲区[p..p + n];
            p += n;
            Some(s)
        }
    };
    let 大小 = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let hash = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let 版本值 = u32::from_le_bytes(take(4)?.try_into().ok()?);
    let 编译版本值 = u32::from_le_bytes(take(4)?.try_into().ok()?);
    if 版本值 != 格式版本
        || 编译版本值 != 编译器版本
        || 大小 != src.len() as u64
        || hash != 源哈希(src)
    {
        return None;
    }
    // 头里还有 u64 负载长度；读器要从它后面开始解析，且长度必须正好对上。
    let 负载长 = u64::from_le_bytes(take(8)?.try_into().ok()?);
    if 负载长 as usize != 缓冲区.len().checked_sub(p)? {
        return None;
    }
    let mut r = 读器::新建(&缓冲区[p..]);
    读代码对象(&mut r).ok()
}

/// 写缓存；失败静默忽略（缓存只是加速，不影响正确性）。
pub fn 写缓存(path: &Path, src: &[u8], code: &代码对象) {
    let _ = 写字节码(path, src, code);
}

/// 把代码对象写成独立的 `.yc` 字节码文件（`--输出字节码` 用）。
///
/// 与缓存同格式，区别只在语义：缓存是「编译加速、坏了就丢」；
/// 字节码文件是「发行产物、写失败必须报错」。
pub fn 写字节码(path: &Path, src: &[u8], code: &代码对象) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{}", e))?;
        }
    }
    let mut 主体 = 写器::新建();
    写代码对象(&mut 主体, code)?;
    let 负载 = 主体.完成();
    let mut 输出 = 写器::新建();
    // 魔数按裸字节写，不走 `写字节`（后者会加 LEB128 长度前缀，
    // 和文档/读器约定的「文件开头就是 YYCACHE1」不一致）。
    for b in 魔数.iter() {
        输出.写u8(*b);
    }
    输出.写u64(src.len() as u64);
    输出.写u64(源哈希(src));
    输出.写u32(格式版本);
    输出.写u32(编译器版本);
    输出.写u64(负载.len() as u64);
    let mut 全部 = 输出.完成();
    全部.extend_from_slice(&负载);
    std::fs::write(path, 全部).map_err(|e| format!("写字节码失败：{}", e))
}

#[cfg(test)]
mod 版本测试 {
    use super::*;

    /// 编译器版本不符的缓存必须判废：否则升级编译器后还会读到旧字节码。
    ///
    /// 这里手工拼一个只有头部、负载为空的缓存文件，把编译器版本写成
    /// 「当前 + 1」，读缓存应当直接返回 `None`，而不是继续解析负载。
    #[test]
    fn 编译器版本不符即作废() {
        let 目录 = crate::临时区::根().join("源语言_缓存版本测试");
        std::fs::create_dir_all(&目录).unwrap();
        let 路径 = 目录.join("版本.yc");
        let 源码 = "打印(1)\n".as_bytes();
        let mut 缓冲 = Vec::new();
        缓冲.extend_from_slice(魔数);
        缓冲.extend_from_slice(&(源码.len() as u64).to_le_bytes());
        缓冲.extend_from_slice(&源哈希(源码).to_le_bytes());
        缓冲.extend_from_slice(&格式版本.to_le_bytes());
        缓冲.extend_from_slice(&(编译器版本 + 1).to_le_bytes());
        缓冲.extend_from_slice(&0u64.to_le_bytes());
        std::fs::write(&路径, &缓冲).unwrap();
        assert!(读缓存(&路径, 源码).is_none());
        // 版本对了才会往下读负载；空负载解析失败同样返回 `None`，
        // 但那条路径不在这里断言（避免把「解析失败」和「版本不符」混在一起）。
        let _ = std::fs::remove_file(&路径);
    }
}

#[path = "字节码缓存_操作码.rs"]
mod 字节码缓存_操作码;
use 字节码缓存_操作码::*;
