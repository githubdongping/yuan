//! x86-64 机器码编码器。
//!
//! 只实现「自写后端」真正需要的指令子集，但每一条都按 Intel SDM 的
//! 编码规则逐字节生成，不做任何假设。
//!
//! # 调用约定
//!
//! 统一按 **Windows x64 调用约定**：
//!
//! - 整数实参：`RCX`、`RDX`、`寄存器八`、`寄存器九`，再多走栈；
//! - 返回值：`RAX`；
//! - `RBX`、`RBP`、`RDI`、`RSI`、`寄存器十二`~`寄存器十五` 是「非易失」寄存器，被调用者要保；
//! - 调用前 `RSP` 必须 16 字节对齐；进入函数时因为压了返回地址，`RSP % 16 == 8`。
//!
//! # 为什么手写
//!
//! 这个项目不允许任何第三方 crate，机器上也不打算调用 `cl.exe`/`link.exe`，
//! 所以没有汇编器可用 —— 每条指令的 REX 前缀、MOD/RM 字节都自己算。

use std::fmt;

/// x86-64 通用寄存器。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum 寄存器 {
    累加寄存器 = 0,
    计数寄存器 = 1,
    数据寄存器 = 2,
    基址寄存器 = 3,
    栈指针 = 4,
    帧指针 = 5,
    源变址 = 6,
    目的变址 = 7,
    寄存器八 = 8,
    寄存器九 = 9,
    寄存器十 = 10,
    寄存器十一 = 11,
    寄存器十二 = 12,
    寄存器十三 = 13,
    寄存器十四 = 14,
    寄存器十五 = 15,
}

impl 寄存器 {
    /// 编码用的 0~15 编号。
    pub fn 数值实参(self) -> u8 {
        self as u8
    }

    /// Win64 下前 4 个整数实参的寄存器。
    pub fn 实参(i: usize) -> Option<寄存器> {
        match i {
            0 => Some(寄存器::计数寄存器),
            1 => Some(寄存器::数据寄存器),
            2 => Some(寄存器::寄存器八),
            3 => Some(寄存器::寄存器九),
            _ => None,
        }
    }
}

impl fmt::Display for 寄存器 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// 条件码（`Jcc` / `SETcc` 用）。
///
/// 数值就是 Intel 手册里的 `cc` 字段，所以 `Jcc` 是 `0x0F 0x80+cc`、
/// `SETcc` 是 `0x0F 0x90+cc`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum 条件 {
    /// `O` 溢出
    溢出 = 0x0,
    /// `NO` 未溢出
    不溢出 = 0x1,
    /// `B`/`C` 无符号小于
    低于 = 0x2,
    /// `AE`/`NC` 无符号大于等于
    高于或等于 = 0x3,
    /// `E`/`Z` 等于
    相等 = 0x4,
    /// `NE`/`NZ` 不等于
    不相等 = 0x5,
    /// `BE` 无符号小于等于
    低于或等于 = 0x6,
    /// `A` 无符号大于
    高于 = 0x7,
    /// `S` 负数
    符号 = 0x8,
    /// `NS` 非负
    非符号 = 0x9,
    /// `L` 有符号小于
    小于 = 0xC,
    /// `GE` 有符号大于等于
    大于或等于 = 0xD,
    /// `LE` 有符号小于等于
    小于或等于 = 0xE,
    /// `G` 有符号大于
    大于 = 0xF,
}

/// 机器码缓冲区。
///
/// 只负责「追加字节 + 记录待回填位置」，不做任何跳转优化。
#[derive(Clone, Default)]
pub struct 汇编 {
    字节序列: Vec<u8>,
}

impl 汇编 {
    pub fn 新建() -> 汇编 {
        汇编 { 字节序列: Vec::new() }
    }

    pub fn 长度(&self) -> usize {
        self.字节序列.len()
    }

    pub fn 为空(&self) -> bool {
        self.字节序列.is_empty()
    }

    pub fn 字节序列(&self) -> &[u8] {
        &self.字节序列
    }

    pub fn 转入字节(self) -> Vec<u8> {
        self.字节序列
    }

    // ---- 底层 ----------------------------------------------------------

    fn 取字节(&mut self, b: u8) {
        self.字节序列.push(b);
    }

    fn 写i32(&mut self, v: i32) {
        self.字节序列.extend_from_slice(&v.to_le_bytes());
    }

    fn 写i64(&mut self, v: i64) {
        self.字节序列.extend_from_slice(&v.to_le_bytes());
    }

    /// REX 前缀：`0100WRXB`。三个扩展位和 W 位都为 0 时不输出。
    fn REX前缀(&mut self, w: bool, 寄存器2: u8, 下标2: u8, 基准: u8) {
        let r = (寄存器2 & 8) >> 1;
        let x = (下标2 & 8) >> 2;
        let b = (基准 & 8) >> 3;
        let 取字节 = 0x40 | ((w as u8) << 3) | r | x | b;
        if 取字节 != 0x40 {
            self.取字节(取字节);
        }
    }

    /// MOD=11（寄存器直接寻址）的 MOD/RM 字节。
    fn 模组寄存器(寄存器2: u8, rm: u8) -> u8 {
        0xC0 | ((寄存器2 & 7) << 3) | (rm & 7)
    }

    /// MOD=10（`[base + disp32]`）的 MOD/RM 字节。
    fn 模组位移32(寄存器2: u8, 基准: u8) -> u8 {
        0x80 | ((寄存器2 & 7) << 3) | (基准 & 7)
    }

    // ---- 数据搬运 ------------------------------------------------------

    /// `mov dst, imm64`
    pub fn 移动立即64(&mut self, dst: 寄存器, v: i64) {
        let d = dst.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xB8 + (d & 7));
        self.写i64(v);
    }

    /// `mov dst, imm32`（符号扩展；比 `移动立即64` 短 4 字节）。
    pub fn 移动立即32(&mut self, dst: 寄存器, v: i32) {
        let d = dst.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xC7);
        self.取字节(Self::模组寄存器(0, d));
        self.写i32(v);
    }

    /// `mov dst, src`
    ///
    /// `8B /r` 是 `MOV r64, r/m64`：**目的**在 reg 字段，**源**在 r/m 字段。
    /// 反过来写就变成把 dst 搬进 src，寄存器级的错误极难察觉。
    pub fn 移动寄存器(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x8B);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `mov [rbp + disp], src`
    pub fn 存基址指针(&mut self, disp: i32, src: 寄存器) {
        let s = src.数值实参();
        self.REX前缀(true, s, 0, 5);
        self.取字节(0x89);
        self.取字节(Self::模组位移32(s, 5));
        self.写i32(disp);
    }

    /// `mov dst, [rbp + disp]`
    pub fn 取基址指针(&mut self, dst: 寄存器, disp: i32) {
        let d = dst.数值实参();
        self.REX前缀(true, d, 0, 5);
        self.取字节(0x8B);
        self.取字节(Self::模组位移32(d, 5));
        self.写i32(disp);
    }

    /// `mov [base + disp], src`
    pub fn 存基址(&mut self, 基准: 寄存器, disp: i32, src: 寄存器) {
        let (s, b) = (src.数值实参(), 基准.数值实参());
        self.REX前缀(true, s, 0, b);
        self.取字节(0x89);
        self.取字节(Self::模组位移32(s, b));
        self.写i32(disp);
    }

    /// `mov dst, [base + disp]`
    pub fn 取基址(&mut self, dst: 寄存器, 基准: 寄存器, disp: i32) {
        let (d, b) = (dst.数值实参(), 基准.数值实参());
        self.REX前缀(true, d, 0, b);
        self.取字节(0x8B);
        self.取字节(Self::模组位移32(d, b));
        self.写i32(disp);
    }

    /// `取地址 dst, [base + disp]`
    pub fn 取地址(&mut self, dst: 寄存器, 基准: 寄存器, disp: i32) {
        let (d, b) = (dst.数值实参(), 基准.数值实参());
        self.REX前缀(true, d, 0, b);
        self.取字节(0x8D);
        self.取字节(Self::模组位移32(d, b));
        self.写i32(disp);
    }

    /// `push reg`
    pub fn 压入(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(false, 0, 0, d);
        self.取字节(0x50 + (d & 7));
    }

    /// `pop reg`
    pub fn 弹出元素(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(false, 0, 0, d);
        self.取字节(0x58 + (d & 7));
    }

    // ---- 算术 / 逻辑（dst = dst OP src） --------------------------------

    /// `add dst, src`
    pub fn 加法(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x03);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `sub dst, src`
    pub fn 减法(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x2B);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `有符号乘 dst, src`
    pub fn 有符号乘(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x0F);
        self.取字节(0xAF);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `and dst, src`
    pub fn 按位与(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x23);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `or dst, src`
    pub fn 按位或(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x0B);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `xor dst, src`
    pub fn 按位异或(&mut self, dst: 寄存器, src: 寄存器) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.REX前缀(true, d, 0, s);
        self.取字节(0x33);
        self.取字节(Self::模组寄存器(d, s));
    }

    /// `xor r, r`（32 位形式顺便清零高 32 位，常用来把寄存器置 0）。
    pub fn 清零(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(false, d, 0, d);
        self.取字节(0x33);
        self.取字节(Self::模组寄存器(d, d));
    }

    /// `neg r`
    pub fn 取负值(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xF7);
        self.取字节(Self::模组寄存器(3, d));
    }

    /// `not r`
    pub fn 取反值(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xF7);
        self.取字节(Self::模组寄存器(2, d));
    }

    /// `shl r, cl`（移位量必须在 `CL` 里）。
    pub fn 左移计数(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xD3);
        self.取字节(Self::模组寄存器(4, d));
    }

    /// `sar r, cl`（算术右移，保留符号）。
    pub fn 算术右移计数(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xD3);
        self.取字节(Self::模组寄存器(7, d));
    }

    /// `add r, imm32`
    pub fn 加立即(&mut self, r: 寄存器, v: i32) {
        self.算术立即(0, r, v);
    }

    /// `sub r, imm32`
    pub fn 减立即(&mut self, r: 寄存器, v: i32) {
        self.算术立即(5, r, v);
    }

    /// `cmp r, imm32`
    pub fn 比较立即(&mut self, r: 寄存器, v: i32) {
        self.算术立即(7, r, v);
    }

    fn 算术立即(&mut self, 数字: u8, r: 寄存器, v: i32) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0x81);
        self.取字节(Self::模组寄存器(数字, d));
        self.写i32(v);
    }

    // ---- 比较 ----------------------------------------------------------

    /// `cmp a, b` —— 按 `a - b` 置标志位。
    pub fn 比较指令(&mut self, a: 寄存器, b: 寄存器) {
        let (x, y) = (a.数值实参(), b.数值实参());
        self.REX前缀(true, x, 0, y);
        self.取字节(0x3B);
        self.取字节(Self::模组寄存器(x, y));
    }

    /// `测试 a, b` —— 按 `a & b` 置标志位（判零用）。
    pub fn 测试(&mut self, a: 寄存器, b: 寄存器) {
        let (x, y) = (a.数值实参(), b.数值实参());
        self.REX前缀(true, y, 0, x);
        self.取字节(0x85);
        self.取字节(Self::模组寄存器(y, x));
    }

    /// `设置条件码 r8`（只写低 8 位，调用方负责先清零）。
    pub fn 设置条件码(&mut self, cond: 条件, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(false, 0, 0, d);
        self.取字节(0x0F);
        self.取字节(0x90 + cond as u8);
        self.取字节(Self::模组寄存器(0, d));
    }

    // ---- 控制流 --------------------------------------------------------

    /// `返回`
    pub fn 返回(&mut self) {
        self.取字节(0xC3);
    }

    /// `空操作`
    pub fn 空操作(&mut self) {
        self.取字节(0x90);
    }

    /// `call reg`
    pub fn 调用寄存器(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(false, 0, 0, d);
        self.取字节(0xFF);
        self.取字节(0xD0 | (d & 7));
    }

    /// `符号扩展`：把 `rax` 的符号位扩到 `rdx`，为 `有符号除` 准备 `rdx:rax`。
    pub fn 符号扩展(&mut self) {
        self.取字节(0x48);
        self.取字节(0x99);
    }

    /// `有符号除 r`：有符号除法，商进 `rax`、余数进 `rdx`。
    ///
    /// 注意它**向零取整**，而 Python 的 `//` 是向下取整 —— 负数上两者不同，
    /// 所以 [`crate::后端::codegen`] 里还要补一条修正。
    pub fn 有符号除(&mut self, r: 寄存器) {
        let d = r.数值实参();
        self.REX前缀(true, 0, 0, d);
        self.取字节(0xF7);
        self.取字节(Self::模组寄存器(7, d));
    }

    /// `call rel32`，返回待回填的 disp 位置。
    pub fn 调用占位(&mut self) -> usize {
        self.取字节(0xE8);
        let 位置 = self.字节序列.len();
        self.写i32(0);
        位置
    }

    /// `jmp rel32`，返回待回填的 disp 位置。
    pub fn 跳转占位(&mut self) -> usize {
        self.取字节(0xE9);
        let 位置 = self.字节序列.len();
        self.写i32(0);
        位置
    }

    /// `jcc rel32`，返回待回填的 disp 位置。
    pub fn 条件跳转占位(&mut self, cond: 条件) -> usize {
        self.取字节(0x0F);
        self.取字节(0x80 + cond as u8);
        let 位置 = self.字节序列.len();
        self.写i32(0);
        位置
    }

    /// 把 `at` 处的 rel32 回填到**当前位置**。
    pub fn 补丁此处(&mut self, 位置: usize) {
        self.补丁到(位置, self.字节序列.len());
    }

    /// 把 `at` 处的 rel32 回填到 `target`。
    pub fn 补丁到(&mut self, 位置: usize, 目标: usize) {
        let 相对值 = 目标 as i64 - (位置 as i64 + 4);
        debug_assert!(相对值 >= i32::MIN as i64 && 相对值 <= i32::MAX as i64, "跳转距离超出 rel32");
        let b = (相对值 as i32).to_le_bytes();
        self.字节序列[位置..位置 + 4].copy_from_slice(&b);
    }

    /// 当前偏移，用作标签。
    pub fn 当前位置(&self) -> usize {
        self.字节序列.len()
    }
}

/// 函数序言：`push rbp; mov rbp, rsp; sub rsp, frame_size`。
///
/// `frame_size` 会向上取整到 16 的倍数，保证调用其它函数时栈对齐正确
/// （进入时 `RSP % 16 == 8`，压了 `rbp` 之后 `RSP % 16 == 0`）。
pub fn 序言(a: &mut 汇编, frame_size: usize) {
    a.压入(寄存器::帧指针);
    a.移动寄存器(寄存器::帧指针, 寄存器::栈指针);
    if frame_size > 0 {
        let 已填充 = (frame_size + 15) & !15;
        a.减立即(寄存器::栈指针, 已填充 as i32);
    }
}

/// 函数尾声：`mov rsp, rbp; pop rbp; 返回`。
pub fn 尾声(a: &mut 汇编) {
    a.移动寄存器(寄存器::栈指针, 寄存器::帧指针);
    a.弹出元素(寄存器::帧指针);
    a.返回();
}

// 这些测试要真的执行机器码（Win64 调用约定 + VirtualAlloc），只有 Windows 上能跑；
// Linux / macOS 上 `可执行缓冲::新建` 会直接返回「当前平台不支持可执行内存」，
// 所以整个测试模块按平台裁剪，而不是让 CI 在非 Windows 上红。
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::后端::即时编译::可执行缓冲;

    /// 把一段代码变成可调用函数并执行（Win64 调用约定）。
    ///
    /// 这里刻意 `mem::forget` 掉缓冲区：函数指针活的比 `可执行缓冲`
    /// 的局部作用域长，一旦它被释放，后续调用就是在已释放内存上跑。
    fn 运行<F: Copy>(code: &汇编) -> F {
        let 缓冲 = Box::leak(Box::new(
            可执行缓冲::新建(code.字节序列()).expect("申请可执行内存失败"),
        ));
        unsafe { std::mem::transmute_copy(&缓冲.入口()) }
    }

    #[test]
    fn 返回常量() {
        let mut a = 汇编::新建();
        a.移动立即64(寄存器::累加寄存器, 42);
        a.返回();
        let f: extern "system" fn() -> i64 = 运行(&a);
        assert_eq!(f(), 42);
    }

    #[test]
    fn 立即数加() {
        let mut a = 汇编::新建();
        a.移动立即32(寄存器::累加寄存器, 100);
        a.加立即(寄存器::累加寄存器, 23);
        a.返回();
        let f: extern "system" fn() -> i64 = 运行(&a);
        assert_eq!(f(), 123);
    }

    #[test]
    fn 两个参数相加() {
        // Win64：第一实参 RCX，第二实参 RDX，返回值 RAX。
        let mut a = 汇编::新建();
        a.移动寄存器(寄存器::累加寄存器, 寄存器::计数寄存器);
        a.加法(寄存器::累加寄存器, 寄存器::数据寄存器);
        a.返回();
        let f: extern "system" fn(i64, i64) -> i64 = 运行(&a);
        assert_eq!(f(3, 4), 7);
        assert_eq!(f(-10, 3), -7);
    }

    #[test]
    fn 四个参数加减乘() {
        let mut a = 汇编::新建();
        a.移动寄存器(寄存器::累加寄存器, 寄存器::计数寄存器);
        a.加法(寄存器::累加寄存器, 寄存器::数据寄存器); // + rdx
        a.减法(寄存器::累加寄存器, 寄存器::寄存器八); // - r8
        a.有符号乘(寄存器::累加寄存器, 寄存器::寄存器九); // * r9
        a.返回();
        let f: extern "system" fn(i64, i64, i64, i64) -> i64 = 运行(&a);
        assert_eq!(f(1, 2, 3, 4), 0); // (1+2-3)*4
        assert_eq!(f(10, 5, 3, 2), 24); // (10+5-3)*2
    }

    #[test]
    fn 有符号比较产生布尔() {
        // 返回 a > b ? 1 : 0
        for (a_v, b_v) in [(2i64, 1i64), (1, 2), (5, 5), (-1, -2), (-2, -1)] {
            let mut a = 汇编::新建();
            a.清零(寄存器::累加寄存器);
            a.比较指令(寄存器::计数寄存器, 寄存器::数据寄存器);
            a.设置条件码(条件::大于, 寄存器::累加寄存器);
            a.返回();
            let f: extern "system" fn(i64, i64) -> i64 = 运行(&a);
            let expect = if a_v > b_v { 1 } else { 0 };
            assert_eq!(f(a_v, b_v), expect, "{} > {}", a_v, b_v);
        }
    }

    #[test]
    fn 条件跳转与标签回填() {
        // 返回 a < 0 ? -a : a（绝对值）
        let mut a = 汇编::新建();
        a.移动寄存器(寄存器::累加寄存器, 寄存器::计数寄存器);
        a.比较立即(寄存器::计数寄存器, 0);
        let j = a.条件跳转占位(条件::大于或等于);
        a.取负值(寄存器::累加寄存器);
        a.补丁此处(j);
        a.返回();
        let f: extern "system" fn(i64) -> i64 = 运行(&a);
        assert_eq!(f(-7), 7);
        assert_eq!(f(7), 7);
        assert_eq!(f(0), 0);
    }

    #[test]
    fn 局部变量走栈帧() {
        // int s = x + y; int t = s * 2; 返回urn s + t;
        let mut a = 汇编::新建();
        序言(&mut a, 16);
        a.移动寄存器(寄存器::累加寄存器, 寄存器::计数寄存器);
        a.加法(寄存器::累加寄存器, 寄存器::数据寄存器);
        a.存基址指针(-8, 寄存器::累加寄存器); // s
        a.移动寄存器(寄存器::数据寄存器, 寄存器::累加寄存器);
        a.加法(寄存器::数据寄存器, 寄存器::数据寄存器); // t = s * 2
        a.存基址指针(-16, 寄存器::数据寄存器);
        a.取基址指针(寄存器::累加寄存器, -8);
        a.取基址指针(寄存器::数据寄存器, -16);
        a.加法(寄存器::累加寄存器, 寄存器::数据寄存器);
        尾声(&mut a);
        let f: extern "system" fn(i64, i64) -> i64 = 运行(&a);
        assert_eq!(f(3, 4), 21); // s=7, t=14, s+t=21
    }

    #[test]
    fn 循环累加() {
        // 从 1 加到 n
        let mut a = 汇编::新建();
        序言(&mut a, 16);
        a.移动立即32(寄存器::累加寄存器, 0);
        a.存基址指针(-8, 寄存器::累加寄存器); // 累加器
        a.移动立即32(寄存器::累加寄存器, 1);
        a.存基址指针(-16, 寄存器::累加寄存器); // 计数器
        let 栈顶 = a.当前位置();
        a.取基址指针(寄存器::累加寄存器, -16);
        a.比较指令(寄存器::累加寄存器, 寄存器::计数寄存器);
        let exit = a.条件跳转占位(条件::大于);
        a.取基址指针(寄存器::累加寄存器, -8);
        a.取基址指针(寄存器::数据寄存器, -16);
        a.加法(寄存器::累加寄存器, 寄存器::数据寄存器);
        a.存基址指针(-8, 寄存器::累加寄存器);
        a.取基址指针(寄存器::累加寄存器, -16);
        a.加立即(寄存器::累加寄存器, 1);
        a.存基址指针(-16, 寄存器::累加寄存器);
        let 回退值 = a.跳转占位();
        a.补丁到(回退值, 栈顶);
        a.补丁此处(exit);
        a.取基址指针(寄存器::累加寄存器, -8);
        尾声(&mut a);
        let f: extern "system" fn(i64) -> i64 = 运行(&a);
        assert_eq!(f(10), 55);
        assert_eq!(f(100), 5050);
    }
}
