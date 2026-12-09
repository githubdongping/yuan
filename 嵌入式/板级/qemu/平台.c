/* 板级/qemu/平台.c —— QEMU mps2-an385（Cortex-M3）板级：输出直接写板载 UART0（PL011）。
 *
 * 为什么不用 ARM 半主机（`bkpt 0xAB`）：那要求 QEMU 带 `-semihosting` 且交互正常，
 * 而 CI 里 QEMU 只要有一个环节不对就是「零字节输出」，非常难查。PL011 是这块板子上
 * 的固定外设（`-nographic` 时串口 0 直连 stdio），写数据寄存器就出字节，最稳。
 *
 * PL011 寄存器（mps2-an385，UART0 基址 0x40004000）：
 *   0x00 DR   数据寄存器（写 = 发送）
 *   0x18 FR   状态寄存器（bit5 TXFF = 发送 FIFO 满）
 */

#include "sy_平台.h"

/* mps2-an385 上两个 PL011：UART0 在 0x40004000、UART1 在 0x40005000。
 * `-nographic` 会把「串口 0」接到 stdio，但不同 QEMU 版本/dtb 里 serial0 到底是
 * UART0 还是 UART1 并不统一，所以**两个都写**：写错的那个外设存在但没人读，无副作用。
 */
#define UART0_DR (*(volatile unsigned int *)0x40004000u)
#define UART0_FR (*(volatile unsigned int *)0x40004018u)
#define UART1_DR (*(volatile unsigned int *)0x40005000u)
#define UART1_FR (*(volatile unsigned int *)0x40005018u)
#define FR_TXFF (1u << 5)

void 板级_初始化(void) {}

void 板级_写(const char *文本, unsigned 长度) {
    unsigned i;
    for (i = 0; i < 长度; i++) {
        unsigned 等待 = 0;
        while ((UART0_FR & FR_TXFF) != 0) {
            /* FIFO 满就自旋；给个上限，别在真卡死时把 QEMU 拖成死循环。 */
            if (++等待 > 1000000u) break;
        }
        UART0_DR = (unsigned char)文本[i];
        UART1_DR = (unsigned char)文本[i];
    }
}

unsigned long 板级_毫秒(void) { return 0; }
