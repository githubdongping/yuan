/* 板级/qemu/启动.c —— 最小启动：向量表 + 复位处理 + newlib 所需的最小系统调用。
 *
 * 内存布局由 `链接.ld` 提供：`__data_load/__data_start/__data_end/__bss_start/__bss_end/__stack_top`。
 */
#include <errno.h>
#include <stddef.h>

#include "sy_平台.h"

extern unsigned long __data_load, __data_start, __data_end, __bss_start, __bss_end, __stack_top;

void sy_reset(void);
void _exit(int 码);
int sy_入口(void);

/* ---- newlib 最小系统调用：写走半主机，其余返回失败 ---- */

int _write(int 文件, char *缓, int 长) {
    (void)文件;
    板级_写(缓, (unsigned)长);
    return 长;
}

void _exit(int 码) {
    for (;;) {
        (void)码;
    }
}

int _read(int 文件, char *缓, int 长) {
    (void)文件;
    (void)缓;
    (void)长;
    errno = EBADF;
    return -1;
}

int _close(int 文件) {
    (void)文件;
    return -1;
}

int _fstat(int 文件, void *状) {
    (void)文件;
    (void)状;
    return -1;
}

/* newlib 的 signal 支持会引用 _kill / _getpid；板上没有进程与信号，给空桩。 */
int _kill(int 进程, int 信号) {
    (void)进程;
    (void)信号;
    return -1;
}

int _getpid(void) { return 1; }

int _isatty(int 文件) {
    (void)文件;
    return 文件 == 1;
}

int _lseek(int 文件, int 偏移, int  whence) {
    (void)文件;
    (void)偏移;
    (void)whence;
    return -1;
}

/* 堆：只给 printf 之类兜底用；VM 本体用静态池，不依赖堆。 */
static char 堆区[2048];
static unsigned 堆用 = 0;

void *_sbrk(int 增量) {
    if (增量 < 0 || 堆用 + (unsigned)增量 > sizeof 堆区) {
        errno = ENOMEM;
        return (void *)-1;
    }
    {
        char *旧 = 堆区 + 堆用;
        堆用 += (unsigned)增量;
        return 旧;
    }
}

/* ---- 复位处理 ---- */

void sy_reset(void) {
    unsigned long *p;
    /* 先开串口：CMSDK 的 UART 必须在 TX_EN 打开后才能写，
     * 否则第一个字节会卡在发送缓冲里（TXFULL 只读清不掉），后面全丢。 */
    板级_初始化();
#ifdef SY_调试启动
    /* 只有显式定义了 SY_调试启动 才输出（CI 的 QEMU 冒烟用）：
     * 用来区分「根本没跑到复位处理」和「跑到了但后面出错」。 */
    板级_写("BOOT\n", 5);
#endif
    for (p = &__data_start; p < &__data_end; p++) *p = *(&__data_load + (p - &__data_start));
    for (p = &__bss_start; p < &__bss_end; p++) *p = 0;
#ifdef SY_调试启动
    板级_写("INIT\n", 5);
#endif
    sy_入口();
    _exit(0);
}

__attribute__((section(".isr_vector"), used))
const void *向量表[] = {
    &__stack_top,
    (void *)sy_reset,
};
