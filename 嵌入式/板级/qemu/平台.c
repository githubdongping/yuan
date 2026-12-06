/* 板级/qemu/平台.c —— QEMU mps2-an385（Cortex-M3）板级：输出走 ARM 半主机（semihosting）。
 *
 * 半主机调用：r0 = 操作号，r1 = 参数块，`bkpt 0xAB` 陷入调试器。
 * QEMU 用 `-semihosting` 时由 QEMU 实现，无需真实调试器。
 */
#include "sy_平台.h"

#define 半主机_写0 0x04 /* SYS_WRITE0：r1 = 以 NUL 结尾的字符串 */

static void 半主机(int 操作, const void *参) {
    register int r0 __asm__("r0") = 操作;
    register const void *r1 __asm__("r1") = 参;
    __asm__ volatile("bkpt 0xAB" : "+r"(r0) : "r"(r1) : "memory");
}

void 板级_初始化(void) {}

void 板级_写(const char *文本, unsigned 长度) {
    char 块[128];
    unsigned 起 = 0;
    while (起 < 长度) {
        unsigned 段 = 长度 - 起;
        unsigned i;
        if (段 > sizeof 块 - 1) 段 = (unsigned)(sizeof 块 - 1);
        for (i = 0; i < 段; i++) 块[i] = 文本[起 + i];
        块[段] = '\0';
        半主机(半主机_写0, 块);
        起 += 段;
    }
}

unsigned long 板级_毫秒(void) { return 0; }
