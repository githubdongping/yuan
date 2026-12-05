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
    buf: Vec<u8>,
}

impl 写器 {
    pub fn 新建() -> Self {
        写器 { buf: Vec::new() }
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// 无符号变长整数（LEB128）。
    pub fn var(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(b);
                return;
            }
            self.buf.push(b | 0x80);
        }
    }

    /// 长度前缀 + UTF-8 字节。
    pub fn str(&mut self, s: &str) {
        self.var(s.len() as u64);
        self.buf.extend_from_slice(s.as_bytes());
    }

    pub fn bytes(&mut self, b: &[u8]) {
        self.var(b.len() as u64);
        self.buf.extend_from_slice(b);
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

/// 字节读取器。
pub struct 读器<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> 读器<'a> {
    pub fn 新建(buf: &'a [u8]) -> Self {
        读器 { buf, pos: 0 }
    }

    pub fn u8(&mut self) -> Result<u8, String> {
        let b = *self.buf.get(self.pos).ok_or("缓存意外结束")?;
        self.pos += 1;
        Ok(b)
    }

    pub fn u16(&mut self) -> Result<u16, String> {
        if self.pos + 2 > self.buf.len() {
            return Err("缓存意外结束".to_string());
        }
        let v = u16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    pub fn u64(&mut self) -> Result<u64, String> {
        if self.pos + 8 > self.buf.len() {
            return Err("缓存意外结束".to_string());
        }
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.buf[self.pos..self.pos + 8]);
        self.pos += 8;
        Ok(u64::from_le_bytes(a))
    }

    pub fn i64(&mut self) -> Result<i64, String> {
        Ok(self.u64()? as i64)
    }

    pub fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.u64()?))
    }

    pub fn var(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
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

    pub fn str(&mut self) -> Result<String, String> {
        let n = self.var()? as usize;
        if self.pos + n > self.buf.len() {
            return Err("缓存意外结束".to_string());
        }
        let s = std::str::from_utf8(&self.buf[self.pos..self.pos + n])
            .map_err(|e| format!("缓存里的文本不是 UTF-8：{}", e))?;
        self.pos += n;
        Ok(s.to_string())
    }

    pub fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let n = self.var()? as usize;
        if self.pos + n > self.buf.len() {
            return Err("缓存意外结束".to_string());
        }
        let s = self.buf[self.pos..self.pos + n].to_vec();
        self.pos += n;
        Ok(s)
    }
}

// ---------------------------------------------------------------------------
// 常量（值）编解码
// ---------------------------------------------------------------------------

fn 写值(w: &mut 写器, v: &值) -> Result<(), String> {
    match v {
        值::空 => w.u8(0),
        值::布尔(false) => w.u8(1),
        值::布尔(true) => w.u8(2),
        值::整数(n) => {
            w.u8(3);
            w.i64(*n);
        }
        值::浮点(f) => {
            w.u8(4);
            w.f64(*f);
        }
        值::文本(s) => {
            w.u8(5);
            w.str(s);
        }
        值::字节串(b) => {
            w.u8(6);
            w.bytes(b);
        }
        值::元组(items) => {
            w.u8(7);
            w.var(items.len() as u64);
            for x in items.iter() {
                写值(w, x)?;
            }
        }
        值::复数(re, im) => {
            w.u8(8);
            w.f64(*re);
            w.f64(*im);
        }
        值::分数(n, d) => {
            w.u8(9);
            w.i64(*n);
            w.i64(*d);
        }
        值::十进制(c, s) => {
            w.u8(10);
            w.i64(*c as i64);
            w.var(*s as u64);
        }
        _ => return Err(format!("常量 {} 暂不支持写进缓存", v.类型名())),
    }
    Ok(())
}

fn 读值(r: &mut 读器<'_>) -> Result<值, String> {
    match r.u8()? {
        0 => Ok(值::空),
        1 => Ok(值::布尔(false)),
        2 => Ok(值::布尔(true)),
        3 => Ok(值::整数(r.i64()?)),
        4 => Ok(值::浮点(r.f64()?)),
        5 => Ok(值::文本(Rc::from(r.str()?))),
        6 => Ok(值::字节串(Rc::new(r.bytes()?))),
        7 => {
            let n = r.var()? as usize;
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                items.push(读值(r)?);
            }
            Ok(值::元组(Rc::new(items)))
        }
        8 => Ok(值::复数(r.f64()?, r.f64()?)),
        9 => Ok(值::分数(r.i64()?, r.i64()?)),
        10 => Ok(值::十进制(r.i64()? as i128, r.var()? as u32)),
        t => Err(format!("未知常量标记：{}", t)),
    }
}

// ---------------------------------------------------------------------------
// 代码对象
// ---------------------------------------------------------------------------

fn 写列表(w: &mut 写器, items: &[String]) {
    w.var(items.len() as u64);
    for s in items {
        w.str(s);
    }
}

fn 读列表(r: &mut 读器<'_>) -> Result<Vec<String>, String> {
    let n = r.var()? as usize;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(r.str()?);
    }
    Ok(out)
}

fn 写代码对象(w: &mut 写器, c: &代码对象) -> Result<(), String> {
    w.str(&c.名称);
    w.str(&c.限定名);
    w.str(&c.文件名);
    w.var(c.首行号 as u64);
    w.var(c.常量表.len() as u64);
    for v in &c.常量表 {
        写值(w, v)?;
    }
    w.var(c.codes.len() as u64);
    for sub in &c.codes {
        写代码对象(w, sub)?;
    }
    写列表(w, &c.名称表);
    写列表(w, &c.变量名表);
    写列表(w, &c.单元变量表);
    写列表(w, &c.自由变量表);
    w.var(c.指令表.len() as u64);
    for ins in &c.指令表 {
        ins.操作码.编码(w);
        w.var(ins.行 as u64);
        w.var(ins.列 as u64);
    }
    w.var(c.参数个数 as u64);
    w.var(c.位置参数个数 as u64);
    w.var(c.仅关键字参数个数 as u64);
    写列表(w, &c.参数名表);
    写列表(w, &c.仅关键字参数名表);
    写列表(w, &c.关键字默认名表);
    match &c.可变参数名 {
        Some(s) => {
            w.u8(1);
            w.str(s);
        }
        None => w.u8(0),
    }
    match &c.可变关键字参数名 {
        Some(s) => {
            w.u8(1);
            w.str(s);
        }
        None => w.u8(0),
    }
    w.var(c.标志 as u64);
    Ok(())
}

fn 读代码对象(r: &mut 读器<'_>) -> Result<Rc<代码对象>, String> {
    let name = r.str()?;
    let qualname = r.str()?;
    let filename = r.str()?;
    let firstlineno = r.var()? as u32;
    let nconsts = r.var()? as usize;
    let mut consts = Vec::with_capacity(nconsts);
    for _ in 0..nconsts {
        consts.push(读值(r)?);
    }
    let ncodes = r.var()? as usize;
    let mut codes = Vec::with_capacity(ncodes);
    for _ in 0..ncodes {
        codes.push(读代码对象(r)?);
    }
    let names = 读列表(r)?;
    let varnames = 读列表(r)?;
    let cellvars = 读列表(r)?;
    let freevars = 读列表(r)?;
    let ninstrs = r.var()? as usize;
    let mut instrs = Vec::with_capacity(ninstrs);
    for _ in 0..ninstrs {
        let op = op_解码(r)?;
        let line = r.var()? as u32;
        let col = r.var()? as u32;
        instrs.push(指令::新建(op, line, col));
    }
    let argcount = r.var()? as usize;
    let posonlyargcount = r.var()? as usize;
    let kwonlyargcount = r.var()? as usize;
    let argnames = 读列表(r)?;
    let kwonlynames = 读列表(r)?;
    let kwdefault_names = 读列表(r)?;
    let varargname = if r.u8()? == 0 { None } else { Some(r.str()?) };
    let kwargname = if r.u8()? == 0 { None } else { Some(r.str()?) };
    let flags = r.var()? as u32;
    Ok(Rc::new(代码对象 {
        名称: name,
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
    let payload = body.finish();
    let mut out = 写器::新建();
    out.bytes(魔数);
    out.u64(src.len() as u64);
    out.u64(源哈希(src));
    out.u32(格式版本);
    out.u64(payload.len() as u64);
    let mut all = out.finish();
    all.extend_from_slice(&payload);
    let _ = std::fs::write(path, all);
}

include!("字节码缓存_操作码.rs");
