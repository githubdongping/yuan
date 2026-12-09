//! 可执行内存：把机器码放进真正能跑的地方。
//!
//! JIT 与「自写 PE」共用同一份机器码，区别只在装载方式：
//!
//! - JIT：`VirtualAlloc` 申请一页 RWX，直接当函数指针调用（本文件）；
//! - PE：把同样的字节写进 `.zhcode` 节，落到磁盘上（后续 `pe.rs`）。
//!
//! 只调用 `kernel32` 的三个 API，不依赖任何 crate。

#![allow(non_snake_case)]

#[cfg(windows)]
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
/// 析构时释放内存；`入口()` 返回的地址可以直接 `transmute` 成函数指针。
pub struct 可执行缓冲 {
    #[cfg(windows)]
    内存: *mut u8,
    #[cfg(windows)]
    大小: usize,
    #[cfg(not(windows))]
    空: (),
}

impl 可执行缓冲 {
    /// 把 `code` 拷进一块可执行内存。
    pub fn 新建(code: &[u8]) -> Result<可执行缓冲, String> {
        if code.is_empty() {
            return Err("机器码为空".to_string());
        }
        #[cfg(windows)]
        {
            let 大小 = (code.len() + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            let 内存 = unsafe {
                VirtualAlloc(
                    std::ptr::null_mut(),
                    大小,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE,
                )
            } as *mut u8;
            if 内存.is_null() {
                return Err("VirtualAlloc 申请可执行内存失败".to_string());
            }
            unsafe {
                std::ptr::copy_nonoverlapping(code.as_ptr(), 内存, code.len());
                FlushInstructionCache(GetCurrentProcess(), 内存 as *const c_void, code.len());
            }
            Ok(可执行缓冲 { 内存, 大小 })
        }
        #[cfg(not(windows))]
        {
            let _ = code;
            Err("当前平台不支持可执行内存".to_string())
        }
    }

    /// 入口地址（机器码第一个字节）。
    pub fn 入口(&self) -> *const u8 {
        #[cfg(windows)]
        {
            self.内存
        }
        #[cfg(not(windows))]
        {
            std::ptr::null()
        }
    }

    /// 实际占用的字节数（页对齐后）。
    pub fn 已分配(&self) -> usize {
        #[cfg(windows)]
        {
            self.大小
        }
        #[cfg(not(windows))]
        {
            0
        }
    }
}

#[cfg(windows)]
impl Drop for 可执行缓冲 {
    fn drop(&mut self) {
        if !self.内存.is_null() {
            unsafe {
                VirtualFree(self.内存 as *mut c_void, 0, MEM_RELEASE);
            }
            self.内存 = std::ptr::null_mut();
        }
    }
}

// 这些测试要真的执行生成的机器码（Win64 调用约定 + VirtualAlloc），
// 只有 Windows 上能跑，非 Windows 平台整块裁剪。
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::后端::汇编::{汇编, 寄存器};

    #[test]
    fn 装载并调用() {
        let mut a = 汇编::新建();
        a.移动立即64(寄存器::累加寄存器, 7);
        a.返回();
        let 缓冲 = 可执行缓冲::新建(a.字节序列()).expect("装载失败");
        assert!(缓冲.已分配() >= 1);
        let f: extern "system" fn() -> i64 = unsafe { std::mem::transmute(缓冲.入口()) };
        assert_eq!(f(), 7);
    }

    #[test]
    fn 空机器码被拒绝() {
        assert!(可执行缓冲::新建(&[]).is_err());
    }

    #[test]
    fn 多段机器码互不干扰() {
        let mut a = 汇编::新建();
        a.移动立即64(寄存器::累加寄存器, 1);
        a.返回();
        let mut b = 汇编::新建();
        b.移动立即64(寄存器::累加寄存器, 2);
        b.返回();
        let 基础数组 = 可执行缓冲::新建(a.字节序列()).unwrap();
        let 块集 = 可执行缓冲::新建(b.字节序列()).unwrap();
        let 文件甲: extern "system" fn() -> i64 = unsafe { std::mem::transmute(基础数组.入口()) };
        let 文件乙: extern "system" fn() -> i64 = unsafe { std::mem::transmute(块集.入口()) };
        assert_eq!(文件甲(), 1);
        assert_eq!(文件乙(), 2);
        assert_eq!(文件甲(), 1);
    }
}
