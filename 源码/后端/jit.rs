//! 可执行内存：把机器码放进真正能跑的地方。
//!
//! JIT 与「自写 PE」共用同一份机器码，区别只在装载方式：
//!
//! - JIT：`VirtualAlloc` 申请一页 RWX，直接当函数指针调用（本文件）；
//! - PE：把同样的字节写进 `.zhcode` 节，落到磁盘上（后续 `pe.rs`）。
//!
//! 只调用 `kernel32` 的三个 API，不依赖任何 crate。

#![allow(non_snake_case)]

use std::ffi::c_void;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn VirtualAlloc(
        lpAddress: *mut c_void,
        dwSize: usize,
        flAllocationType: u32,
        flProtect: u32,
    ) -> *mut c_void;
    fn VirtualFree(lpAddress: *mut c_void, dwSize: usize, dwFreeType: u32) -> i32;
    fn FlushInstructionCache(
        hProcess: *mut c_void,
        lpBaseAddress: *const c_void,
        dwSize: usize,
    ) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
}

#[cfg(windows)]
const MEM_COMMIT: u32 = 0x1000;
#[cfg(windows)]
const MEM_RESERVE: u32 = 0x2000;
#[cfg(windows)]
const MEM_RELEASE: u32 = 0x8000;
#[cfg(windows)]
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
#[cfg(windows)]
const PAGE_SIZE: usize = 4096;

/// 一段装载好的可执行机器码。
///
/// 析构时释放内存；`entry()` 返回的地址可以直接 `transmute` 成函数指针。
pub struct ExecutableBuffer {
    #[cfg(windows)]
    mem: *mut u8,
    #[cfg(windows)]
    size: usize,
    #[cfg(not(windows))]
    _empty: (),
}

impl ExecutableBuffer {
    /// 把 `code` 拷进一块可执行内存。
    pub fn new(code: &[u8]) -> Result<ExecutableBuffer, String> {
        if code.is_empty() {
            return Err("机器码为空".to_string());
        }
        #[cfg(windows)]
        {
            let size = (code.len() + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            let mem = unsafe {
                VirtualAlloc(
                    std::ptr::null_mut(),
                    size,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE,
                )
            } as *mut u8;
            if mem.is_null() {
                return Err("VirtualAlloc 申请可执行内存失败".to_string());
            }
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), mem, code.len());
                FlushInstructionCache(GetCurrentProcess(), mem as *const c_void, code.len());
            }
            Ok(ExecutableBuffer { mem, size })
        }
        #[cfg(not(windows))]
        {
            let _ = code;
            Err("当前平台不支持可执行内存".to_string())
        }
    }

    /// 入口地址（机器码第一个字节）。
    pub fn entry(&self) -> *const u8 {
        #[cfg(windows)]
        {
            self.mem
        }
        #[cfg(not(windows))]
        {
            std::ptr::null()
        }
    }

    /// 实际占用的字节数（页对齐后）。
    pub fn allocated(&self) -> usize {
        #[cfg(windows)]
        {
            self.size
        }
        #[cfg(not(windows))]
        {
            0
        }
    }
}

#[cfg(windows)]
impl Drop for ExecutableBuffer {
    fn drop(&mut self) {
        if !self.mem.is_null() {
            unsafe {
                VirtualFree(self.mem as *mut c_void, 0, MEM_RELEASE);
            }
            self.mem = std::ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::x64::{Asm, Reg};

    #[test]
    fn 装载并调用() {
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rax, 7);
        a.ret();
        let buf = ExecutableBuffer::new(a.bytes()).expect("装载失败");
        assert!(buf.allocated() >= 1);
        let f: extern "system" fn() -> i64 = unsafe { std::mem::transmute(buf.entry()) };
        assert_eq!(f(), 7);
    }

    #[test]
    fn 空机器码被拒绝() {
        assert!(ExecutableBuffer::new(&[]).is_err());
    }

    #[test]
    fn 多段机器码互不干扰() {
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rax, 1);
        a.ret();
        let mut b = Asm::new();
        b.mov_imm64(Reg::Rax, 2);
        b.ret();
        let ba = ExecutableBuffer::new(a.bytes()).unwrap();
        let bb = ExecutableBuffer::new(b.bytes()).unwrap();
        let fa: extern "system" fn() -> i64 = unsafe { std::mem::transmute(ba.entry()) };
        let fb: extern "system" fn() -> i64 = unsafe { std::mem::transmute(bb.entry()) };
        assert_eq!(fa(), 1);
        assert_eq!(fb(), 2);
        assert_eq!(fa(), 1);
    }
}
