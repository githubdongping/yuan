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
const 格式版本: u32 = 1;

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
    pub fn 新建(buf: &'a [u8]) -> Self {
        读器 { 缓冲: buf, 位置: 0 }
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
        let mut shift = 0;
        loop {
            let b = self.读u8()?;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 63 {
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
        值::十进制(c, s) => {
            w.写u8(10);
            w.写i64(*c as i64);
            w.变量(*s as u64);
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
        10 => Ok(值::十进制(r.读i64()? as i128, r.变量()? as u32)),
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
    w.变量(c.首行号 as u64);
    w.变量(c.常量表.len() as u64);
    for v in &c.常量表 {
        写值(w, v)?;
    }
    w.变量(c.codes.len() as u64);
    for sub in &c.codes {
        写代码对象(w, sub)?;
    }
    写列表(w, &c.名称表);
    写列表(w, &c.变量名表);
    写列表(w, &c.单元变量表);
    写列表(w, &c.自由变量表);
    w.变量(c.指令表.len() as u64);
    for ins in &c.指令表 {
        ins.操作码.编码(w);
        w.变量(ins.行 as u64);
        w.变量(ins.列 as u64);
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
    let qualname = r.读文本()?;
    let filename = r.读文本()?;
    let firstlineno = r.变量()? as u32;
    let nconsts = r.变量()? as usize;
    let mut consts = Vec::with_capacity(nconsts);
    for _ in 0..nconsts {
        consts.push(读值(r)?);
    }
    let ncodes = r.变量()? as usize;
    let mut codes = Vec::with_capacity(ncodes);
    for _ in 0..ncodes {
        codes.push(读代码对象(r)?);
    }
    let names = 读列表(r)?;
    let varnames = 读列表(r)?;
    let cellvars = 读列表(r)?;
    let freevars = 读列表(r)?;
    let ninstrs = r.变量()? as usize;
    let mut instrs = Vec::with_capacity(ninstrs);
    for _ in 0..ninstrs {
        let op = op_解码(r)?;
        let line = r.变量()? as u32;
        let col = r.变量()? as u32;
        instrs.push(指令::新建(op, line, col));
    }
    let argcount = r.变量()? as usize;
    let posonlyargcount = r.变量()? as usize;
    let kwonlyargcount = r.变量()? as usize;
    let argnames = 读列表(r)?;
    let kwonlynames = 读列表(r)?;
    let kwdefault_names = 读列表(r)?;
    let varargname = if r.读u8()? == 0 { None } else { Some(r.读文本()?) };
    let kwargname = if r.读u8()? == 0 { None } else { Some(r.读文本()?) };
    let flags = r.变量()? as u32;
    Ok(Rc::new(代码对象 {
        名称: 名称,
        限定名: qualname,
        文件名: filename,
        首行号: firstlineno,
        所属类: std::cell::RefCell::new(None),
        常量表: consts,
        codes,
        名称表: names,
        变量名表: varnames,
        单元变量表: cellvars,
        自由变量表: freevars,
        指令表: instrs,
        参数个数: argcount,
        位置参数个数: posonlyargcount,
        仅关键字参数个数: kwonlyargcount,
        参数名表: argnames,
        仅关键字参数名表: kwonlynames,
        关键字默认名表: kwdefault_names,
        可变参数名: varargname,
        可变关键字参数名: kwargname,
        标志: flags,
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
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    if buf.len() < 8 + 8 + 8 + 4 {
        return None;
    }
    if &buf[0..8] != 魔数 {
        return None;
    }
    let mut p = 8usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        if p + n > buf.len() {
            None
        } else {
            let s = &buf[p..p + n];
            p += n;
            Some(s)
        }
    };
    let size = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let hash = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let version = u32::from_le_bytes(take(4)?.try_into().ok()?);
    if version != 格式版本 || size != src.len() as u64 || hash != 源哈希(src) {
        return None;
    }
    let mut r = 读器::新建(&buf[p..]);
    读代码对象(&mut r).ok()
}

/// 写缓存；失败静默忽略（缓存只是加速，不影响正确性）。
pub fn 写缓存(path: &Path, src: &[u8], code: &代码对象) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut body = 写器::新建();
    if 写代码对象(&mut body, code).is_err() {
        return;
    }
    let payload = body.完成();
    let mut 输出 = 写器::新建();
    输出.写字节(魔数);
    输出.写u64(src.len() as u64);
    输出.写u64(源哈希(src));
    输出.写u32(格式版本);
    输出.写u64(payload.len() as u64);
    let mut all = 输出.完成();
    all.extend_from_slice(&payload);
    let _ = std::fs::write(path, all);
}

include!("字节码缓存_操作码.rs");
