//! x86-64 机器码编码器。
//!
//! 只实现「自写后端」真正需要的指令子集，但每一条都按 Intel SDM 的
//! 编码规则逐字节生成，不做任何假设。
//!
//! # 调用约定
//!
//! 统一按 **Windows x64 调用约定**：
//!
//! - 整数实参：`RCX`、`RDX`、`R8`、`R9`，再多走栈；
//! - 返回值：`RAX`；
//! - `RBX`、`RBP`、`RDI`、`RSI`、`R12`~`R15` 是「非易失」寄存器，被调用者要保；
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
pub enum Reg {
    Rax = 0,
    Rcx = 1,
    Rdx = 2,
    Rbx = 3,
    Rsp = 4,
    Rbp = 5,
    Rsi = 6,
    Rdi = 7,
    R8 = 8,
    R9 = 9,
    R10 = 10,
    R11 = 11,
    R12 = 12,
    R13 = 13,
    R14 = 14,
    R15 = 15,
}

impl Reg {
    /// 编码用的 0~15 编号。
    pub fn 数值实参(self) -> u8 {
        self as u8
    }

    /// Win64 下前 4 个整数实参的寄存器。
    pub fn arg(i: usize) -> Option<Reg> {
        match i {
            0 => Some(Reg::Rcx),
            1 => Some(Reg::Rdx),
            2 => Some(Reg::R8),
            3 => Some(Reg::R9),
            _ => None,
        }
    }
}

impl fmt::Display for Reg {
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
pub enum Cond {
    /// `O` 溢出
    Overflow = 0x0,
    /// `NO` 未溢出
    NotOverflow = 0x1,
    /// `B`/`C` 无符号小于
    Below = 0x2,
    /// `AE`/`NC` 无符号大于等于
    AboveEqual = 0x3,
    /// `E`/`Z` 等于
    Equal = 0x4,
    /// `NE`/`NZ` 不等于
    NotEqual = 0x5,
    /// `BE` 无符号小于等于
    BelowEqual = 0x6,
    /// `A` 无符号大于
    Above = 0x7,
    /// `S` 负数
    Sign = 0x8,
    /// `NS` 非负
    NotSign = 0x9,
    /// `L` 有符号小于
    Less = 0xC,
    /// `GE` 有符号大于等于
    GreaterEqual = 0xD,
    /// `LE` 有符号小于等于
    LessEqual = 0xE,
    /// `G` 有符号大于
    Greater = 0xF,
}

/// 机器码缓冲区。
///
/// 只负责「追加字节 + 记录待回填位置」，不做任何跳转优化。
#[derive(Clone, Default)]
pub struct Asm {
    bytes: Vec<u8>,
}

impl Asm {
    pub fn new() -> Asm {
        Asm { bytes: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    // ---- 底层 ----------------------------------------------------------

    fn byte(&mut self, b: u8) {
        self.bytes.push(b);
    }

    fn i32(&mut self, v: i32) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }

    fn i64(&mut self, v: i64) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }

    /// REX 前缀：`0100WRXB`。三个扩展位和 W 位都为 0 时不输出。
    fn rex(&mut self, w: bool, reg: u8, index: u8, base: u8) {
        let r = (reg & 8) >> 1;
        let x = (index & 8) >> 2;
        let b = (base & 8) >> 3;
        let byte = 0x40 | ((w as u8) << 3) | r | x | b;
        if byte != 0x40 {
            self.byte(byte);
        }
    }

    /// MOD=11（寄存器直接寻址）的 MOD/RM 字节。
    fn modrm_reg(reg: u8, rm: u8) -> u8 {
        0xC0 | ((reg & 7) << 3) | (rm & 7)
    }

    /// MOD=10（`[base + disp32]`）的 MOD/RM 字节。
    fn modrm_disp32(reg: u8, base: u8) -> u8 {
        0x80 | ((reg & 7) << 3) | (base & 7)
    }

    // ---- 数据搬运 ------------------------------------------------------

    /// `mov dst, imm64`
    pub fn mov_imm64(&mut self, dst: Reg, v: i64) {
        let d = dst.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xB8 + (d & 7));
        self.i64(v);
    }

    /// `mov dst, imm32`（符号扩展；比 `mov_imm64` 短 4 字节）。
    pub fn mov_imm32(&mut self, dst: Reg, v: i32) {
        let d = dst.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xC7);
        self.byte(Self::modrm_reg(0, d));
        self.i32(v);
    }

    /// `mov dst, src`
    ///
    /// `8B /r` 是 `MOV r64, r/m64`：**目的**在 reg 字段，**源**在 r/m 字段。
    /// 反过来写就变成把 dst 搬进 src，寄存器级的错误极难察觉。
    pub fn mov_reg(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x8B);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `mov [rbp + disp], src`
    pub fn store_rbp(&mut self, disp: i32, src: Reg) {
        let s = src.数值实参();
        self.rex(true, s, 0, 5);
        self.byte(0x89);
        self.byte(Self::modrm_disp32(s, 5));
        self.i32(disp);
    }

    /// `mov dst, [rbp + disp]`
    pub fn load_rbp(&mut self, dst: Reg, disp: i32) {
        let d = dst.数值实参();
        self.rex(true, d, 0, 5);
        self.byte(0x8B);
        self.byte(Self::modrm_disp32(d, 5));
        self.i32(disp);
    }

    /// `mov [base + disp], src`
    pub fn store_base(&mut self, base: Reg, disp: i32, src: Reg) {
        let (s, b) = (src.数值实参(), base.数值实参());
        self.rex(true, s, 0, b);
        self.byte(0x89);
        self.byte(Self::modrm_disp32(s, b));
        self.i32(disp);
    }

    /// `mov dst, [base + disp]`
    pub fn load_base(&mut self, dst: Reg, base: Reg, disp: i32) {
        let (d, b) = (dst.数值实参(), base.数值实参());
        self.rex(true, d, 0, b);
        self.byte(0x8B);
        self.byte(Self::modrm_disp32(d, b));
        self.i32(disp);
    }

    /// `lea dst, [base + disp]`
    pub fn lea(&mut self, dst: Reg, base: Reg, disp: i32) {
        let (d, b) = (dst.数值实参(), base.数值实参());
        self.rex(true, d, 0, b);
        self.byte(0x8D);
        self.byte(Self::modrm_disp32(d, b));
        self.i32(disp);
    }

    /// `push reg`
    pub fn push(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(false, 0, 0, d);
        self.byte(0x50 + (d & 7));
    }

    /// `pop reg`
    pub fn pop(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(false, 0, 0, d);
        self.byte(0x58 + (d & 7));
    }

    // ---- 算术 / 逻辑（dst = dst OP src） --------------------------------

    /// `add dst, src`
    pub fn add(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x03);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `sub dst, src`
    pub fn sub(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x2B);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `imul dst, src`
    pub fn imul(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x0F);
        self.byte(0xAF);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `and dst, src`
    pub fn and(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x23);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `or dst, src`
    pub fn or(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x0B);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `xor dst, src`
    pub fn xor(&mut self, dst: Reg, src: Reg) {
        let (d, s) = (dst.数值实参(), src.数值实参());
        self.rex(true, d, 0, s);
        self.byte(0x33);
        self.byte(Self::modrm_reg(d, s));
    }

    /// `xor r, r`（32 位形式顺便清零高 32 位，常用来把寄存器置 0）。
    pub fn zero(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(false, d, 0, d);
        self.byte(0x33);
        self.byte(Self::modrm_reg(d, d));
    }

    /// `neg r`
    pub fn neg(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xF7);
        self.byte(Self::modrm_reg(3, d));
    }

    /// `not r`
    pub fn not(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xF7);
        self.byte(Self::modrm_reg(2, d));
    }

    /// `shl r, cl`（移位量必须在 `CL` 里）。
    pub fn shl_cl(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xD3);
        self.byte(Self::modrm_reg(4, d));
    }

    /// `sar r, cl`（算术右移，保留符号）。
    pub fn sar_cl(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xD3);
        self.byte(Self::modrm_reg(7, d));
    }

    /// `add r, imm32`
    pub fn add_imm(&mut self, r: Reg, v: i32) {
        self.alu_imm(0, r, v);
    }

    /// `sub r, imm32`
    pub fn sub_imm(&mut self, r: Reg, v: i32) {
        self.alu_imm(5, r, v);
    }

    /// `cmp r, imm32`
    pub fn cmp_imm(&mut self, r: Reg, v: i32) {
        self.alu_imm(7, r, v);
    }

    fn alu_imm(&mut self, digit: u8, r: Reg, v: i32) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0x81);
        self.byte(Self::modrm_reg(digit, d));
        self.i32(v);
    }

    // ---- 比较 ----------------------------------------------------------

    /// `cmp a, b` —— 按 `a - b` 置标志位。
    pub fn cmp(&mut self, a: Reg, b: Reg) {
        let (x, y) = (a.数值实参(), b.数值实参());
        self.rex(true, x, 0, y);
        self.byte(0x3B);
        self.byte(Self::modrm_reg(x, y));
    }

    /// `test a, b` —— 按 `a & b` 置标志位（判零用）。
    pub fn test(&mut self, a: Reg, b: Reg) {
        let (x, y) = (a.数值实参(), b.数值实参());
        self.rex(true, y, 0, x);
        self.byte(0x85);
        self.byte(Self::modrm_reg(y, x));
    }

    /// `setcc r8`（只写低 8 位，调用方负责先清零）。
    pub fn setcc(&mut self, cond: Cond, r: Reg) {
        let d = r.数值实参();
        self.rex(false, 0, 0, d);
        self.byte(0x0F);
        self.byte(0x90 + cond as u8);
        self.byte(Self::modrm_reg(0, d));
    }

    // ---- 控制流 --------------------------------------------------------

    /// `ret`
    pub fn ret(&mut self) {
        self.byte(0xC3);
    }

    /// `nop`
    pub fn nop(&mut self) {
        self.byte(0x90);
    }

    /// `call reg`
    pub fn call_reg(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(false, 0, 0, d);
        self.byte(0xFF);
        self.byte(0xD0 | (d & 7));
    }

    /// `cqo`：把 `rax` 的符号位扩到 `rdx`，为 `idiv` 准备 `rdx:rax`。
    pub fn cqo(&mut self) {
        self.byte(0x48);
        self.byte(0x99);
    }

    /// `idiv r`：有符号除法，商进 `rax`、余数进 `rdx`。
    ///
    /// 注意它**向零取整**，而 Python 的 `//` 是向下取整 —— 负数上两者不同，
    /// 所以 [`crate::后端::codegen`] 里还要补一条修正。
    pub fn idiv(&mut self, r: Reg) {
        let d = r.数值实参();
        self.rex(true, 0, 0, d);
        self.byte(0xF7);
        self.byte(Self::modrm_reg(7, d));
    }

    /// `call rel32`，返回待回填的 disp 位置。
    pub fn call_placeholder(&mut self) -> usize {
        self.byte(0xE8);
        let at = self.bytes.len();
        self.i32(0);
        at
    }

    /// `jmp rel32`，返回待回填的 disp 位置。
    pub fn jmp_placeholder(&mut self) -> usize {
        self.byte(0xE9);
        let at = self.bytes.len();
        self.i32(0);
        at
    }

    /// `jcc rel32`，返回待回填的 disp 位置。
    pub fn jcc_placeholder(&mut self, cond: Cond) -> usize {
        self.byte(0x0F);
        self.byte(0x80 + cond as u8);
        let at = self.bytes.len();
        self.i32(0);
        at
    }

    /// 把 `at` 处的 rel32 回填到**当前位置**。
    pub fn patch_here(&mut self, at: usize) {
        self.patch_to(at, self.bytes.len());
    }

    /// 把 `at` 处的 rel32 回填到 `target`。
    pub fn patch_to(&mut self, at: usize, target: usize) {
        let rel = target as i64 - (at as i64 + 4);
        debug_assert!(rel >= i32::MIN as i64 && rel <= i32::MAX as i64, "跳转距离超出 rel32");
        let b = (rel as i32).to_le_bytes();
        self.bytes[at..at + 4].copy_from_slice(&b);
    }

    /// 当前偏移，用作标签。
    pub fn here(&self) -> usize {
        self.bytes.len()
    }
}

/// 函数序言：`push rbp; mov rbp, rsp; sub rsp, frame_size`。
///
/// `frame_size` 会向上取整到 16 的倍数，保证调用其它函数时栈对齐正确
/// （进入时 `RSP % 16 == 8`，压了 `rbp` 之后 `RSP % 16 == 0`）。
pub fn prologue(a: &mut Asm, frame_size: usize) {
    a.push(Reg::Rbp);
    a.mov_reg(Reg::Rbp, Reg::Rsp);
    if frame_size > 0 {
        let padded = (frame_size + 15) & !15;
        a.sub_imm(Reg::Rsp, padded as i32);
    }
}

/// 函数尾声：`mov rsp, rbp; pop rbp; ret`。
pub fn epilogue(a: &mut Asm) {
    a.mov_reg(Reg::Rsp, Reg::Rbp);
    a.pop(Reg::Rbp);
    a.ret();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::后端::即时编译::ExecutableBuffer;

    /// 把一段代码变成可调用函数并执行（Win64 调用约定）。
    ///
    /// 这里刻意 `mem::forget` 掉缓冲区：函数指针活的比 `ExecutableBuffer`
    /// 的局部作用域长，一旦它被释放，后续调用就是在已释放内存上跑。
    fn run<F: Copy>(code: &Asm) -> F {
        let buf = Box::leak(Box::new(
            ExecutableBuffer::new(code.bytes()).expect("申请可执行内存失败"),
        ));
        unsafe { std::mem::transmute_copy(&buf.entry()) }
    }

    #[test]
    fn 返回常量() {
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rax, 42);
        a.ret();
        let f: extern "system" fn() -> i64 = run(&a);
        assert_eq!(f(), 42);
    }

    #[test]
    fn 立即数加() {
        let mut a = Asm::new();
        a.mov_imm32(Reg::Rax, 100);
        a.add_imm(Reg::Rax, 23);
        a.ret();
        let f: extern "system" fn() -> i64 = run(&a);
        assert_eq!(f(), 123);
    }

    #[test]
    fn 两个参数相加() {
        // Win64：第一实参 RCX，第二实参 RDX，返回值 RAX。
        let mut a = Asm::new();
        a.mov_reg(Reg::Rax, Reg::Rcx);
        a.add(Reg::Rax, Reg::Rdx);
        a.ret();
        let f: extern "system" fn(i64, i64) -> i64 = run(&a);
        assert_eq!(f(3, 4), 7);
        assert_eq!(f(-10, 3), -7);
    }

    #[test]
    fn 四个参数加减乘() {
        let mut a = Asm::new();
        a.mov_reg(Reg::Rax, Reg::Rcx);
        a.add(Reg::Rax, Reg::Rdx); // + rdx
        a.sub(Reg::Rax, Reg::R8); // - r8
        a.imul(Reg::Rax, Reg::R9); // * r9
        a.ret();
        let f: extern "system" fn(i64, i64, i64, i64) -> i64 = run(&a);
        assert_eq!(f(1, 2, 3, 4), 0); // (1+2-3)*4
        assert_eq!(f(10, 5, 3, 2), 24); // (10+5-3)*2
    }

    #[test]
    fn 有符号比较产生布尔() {
        // 返回 a > b ? 1 : 0
        for (a_v, b_v) in [(2i64, 1i64), (1, 2), (5, 5), (-1, -2), (-2, -1)] {
            let mut a = Asm::new();
            a.zero(Reg::Rax);
            a.cmp(Reg::Rcx, Reg::Rdx);
            a.setcc(Cond::Greater, Reg::Rax);
            a.ret();
            let f: extern "system" fn(i64, i64) -> i64 = run(&a);
            let expect = if a_v > b_v { 1 } else { 0 };
            assert_eq!(f(a_v, b_v), expect, "{} > {}", a_v, b_v);
        }
    }

    #[test]
    fn 条件跳转与标签回填() {
        // 返回 a < 0 ? -a : a（绝对值）
        let mut a = Asm::new();
        a.mov_reg(Reg::Rax, Reg::Rcx);
        a.cmp_imm(Reg::Rcx, 0);
        let j = a.jcc_placeholder(Cond::GreaterEqual);
        a.neg(Reg::Rax);
        a.patch_here(j);
        a.ret();
        let f: extern "system" fn(i64) -> i64 = run(&a);
        assert_eq!(f(-7), 7);
        assert_eq!(f(7), 7);
        assert_eq!(f(0), 0);
    }

    #[test]
    fn 局部变量走栈帧() {
        // int s = x + y; int t = s * 2; return s + t;
        let mut a = Asm::new();
        prologue(&mut a, 16);
        a.mov_reg(Reg::Rax, Reg::Rcx);
        a.add(Reg::Rax, Reg::Rdx);
        a.store_rbp(-8, Reg::Rax); // s
        a.mov_reg(Reg::Rdx, Reg::Rax);
        a.add(Reg::Rdx, Reg::Rdx); // t = s * 2
        a.store_rbp(-16, Reg::Rdx);
        a.load_rbp(Reg::Rax, -8);
        a.load_rbp(Reg::Rdx, -16);
        a.add(Reg::Rax, Reg::Rdx);
        epilogue(&mut a);
        let f: extern "system" fn(i64, i64) -> i64 = run(&a);
        assert_eq!(f(3, 4), 21); // s=7, t=14, s+t=21
    }

    #[test]
    fn 循环累加() {
        // 从 1 加到 n
        let mut a = Asm::new();
        prologue(&mut a, 16);
        a.mov_imm32(Reg::Rax, 0);
        a.store_rbp(-8, Reg::Rax); // 累加器
        a.mov_imm32(Reg::Rax, 1);
        a.store_rbp(-16, Reg::Rax); // 计数器
        let top = a.here();
        a.load_rbp(Reg::Rax, -16);
        a.cmp(Reg::Rax, Reg::Rcx);
        let exit = a.jcc_placeholder(Cond::Greater);
        a.load_rbp(Reg::Rax, -8);
        a.load_rbp(Reg::Rdx, -16);
        a.add(Reg::Rax, Reg::Rdx);
        a.store_rbp(-8, Reg::Rax);
        a.load_rbp(Reg::Rax, -16);
        a.add_imm(Reg::Rax, 1);
        a.store_rbp(-16, Reg::Rax);
        let back = a.jmp_placeholder();
        a.patch_to(back, top);
        a.patch_here(exit);
        a.load_rbp(Reg::Rax, -8);
        epilogue(&mut a);
        let f: extern "system" fn(i64) -> i64 = run(&a);
        assert_eq!(f(10), 55);
        assert_eq!(f(100), 5050);
    }
}
