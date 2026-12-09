/* 板级/qemu/启动.c —— 最小启动：向量表 + 复位处理 + newlib 所需的最小系统调用。
 *
 * 内存布局由 `链接.ld` 提供：`__数据载入/__数据起/__数据止/__bss起/__bss止/__栈顶`。
 */
#include <errno.h>
#include <stddef.h>

#include "sy_平台.h"

extern unsigned long __数据载入, __数据起, __数据止, __bss起, __bss止, __栈顶;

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
    for (p = &__数据起; p < &__数据止; p++) *p = *(&__数据载入 + (p - &__数据起));
    for (p = &__bss起; p < &__bss止; p++) *p = 0;
    sy_入口();
    _exit(0);
}

__attribute__((section(".isr_vector"), used))
const void *向量表[] = {
    &__栈顶,
    (void *)sy_reset,
};
