/* 板级/qemu/平台.c —— QEMU mps2-an385（Cortex-M3）板级：输出写板载 UART（CMSDK APB UART）。
 *
 * 为什么不用 ARM 半主机（`bkpt 0xAB`）：那要求 QEMU 带 `-semihosting` 且交互正常，
 * 而 CI 里 QEMU 只要有一个环节不对就是「零字节输出」，非常难查。板上 UART 写字节就出字。
 *
 * **关键事实：mps2-an385 上的 UART 是 CMSDK APB UART，不是 PL011。**
 * 寄存器（偏移，来自 QEMU 的 hw/char/cmsdk-apb-uart.c）：
 *   0x00 DATA      数据寄存器（写 = 发送）
 *   0x04 STATE     bit0 TXFULL = 发送缓冲满；bit1 RXFULL；bit2 TXOVERRUN；bit3 RXOVERRUN
 *   0x08 CTRL      bit0 TX_EN；bit1 RX_EN；bit2 TX_INTEN；bit3 RX_INTEN
 *   0x0c INTSTATUS （写 1 清零）
 *   0x10 BAUDDIV   波特率分频（**合法范围 16 ~ pclk_frq**，小于 16 会被 QEMU 记
 *                  “Tx enabled with invalid baudrate”）
 *
 * 踩过的坑：早先按 PL011 去读 0x18（FR 状态寄存器），QEMU 事件日志刷满了
 * “CMSDK APB UART read: bad offset 18”，一个字节也没输出——读的不是这个外设的寄存器。
 * 现在改成 CMSDK 的 DATA/STATE/CTRL/BAUDDIV。
 *
 * 另外两条来自 QEMU 源码的规矩：
 *   1. 发送前必须先开 CTRL.TX_EN，否则 A_DATA 写进去只进发送缓冲，没人发（状态会一直 TXFULL）；
 *   2. 这个 UART 只有 1 个字符缓冲（没有 FIFO），忙时再写会被判溢出丢字节，所以要等 TXFULL 清零。
 */

#include "sy_平台.h"

/* mps2-an385 上 UART0 在 0x40004000、UART1 在 0x40005000，两个都是 CMSDK APB UART
 * （QEMU 的 mps2.c：uartbase = {0x40004000, 0x40005000, 0x4002c000, 0x4002d000, 0x4002e000}，
 * 且 uartbase[i] 配 serial_hd(i)）。
 * `-nographic` 把「串口 0」接到 stdio；不同 QEMU 版本里 serial0 绑到哪个 UART 不统一，
 * 所以**两个都写**：写错的那个外设存在但没人读，无副作用。
 */
#define UART0_DATA (*(volatile unsigned int *)0x40004000u)
#define UART0_STATE (*(volatile unsigned int *)0x40004004u)
#define UART0_CTRL (*(volatile unsigned int *)0x40004008u)
#define UART0_BAUDDIV (*(volatile unsigned int *)0x40004010u)
#define UART1_DATA (*(volatile unsigned int *)0x40005000u)
#define UART1_STATE (*(volatile unsigned int *)0x40005004u)
#define UART1_CTRL (*(volatile unsigned int *)0x40005008u)
#define UART1_BAUDDIV (*(volatile unsigned int *)0x40005010u)

#define STATE_TXFULL (1u << 0) /* 发送缓冲满 */
#define CTRL_TXEN (1u << 0)    /* 发送使能 */
#define CTRL_RXEN (1u << 1)    /* 接收使能 */

/* 分频值：规范要求 ≥16（QEMU 会拒绝更小的值）。16 = 最高速，冒烟跑得快。 */
#define BAUDDIV值 16u

static int 串口已开 = 0;

static void 打开串口(void) {
    /* 先写分频（规范要求发送关闭时改），再开收发。 */
    UART0_BAUDDIV = BAUDDIV值;
    UART1_BAUDDIV = BAUDDIV值;
    UART0_CTRL = CTRL_TXEN | CTRL_RXEN;
    UART1_CTRL = CTRL_TXEN | CTRL_RXEN;
    串口已开 = 1;
}

void 板级_初始化(void) { 打开串口(); }

static void 发字节(unsigned char 字节) {
    unsigned 等待;
    /* 发送前必须先开 TX_EN：没开就写 DATA，字符会卡在发送缓冲里再也发不出去
     * （TXFULL 只读，清不掉），后面所有输出都会丢。所以这里兜底开一次。 */
    if (!串口已开) 打开串口();
    /* 等发送缓冲空出来；忙时再写会被判溢出、丢掉这个字节。 */
    等待 = 0;
    while ((UART0_STATE & STATE_TXFULL) != 0) {
        if (++等待 > 100000u) break;
    }
    UART0_DATA = 字节;

    等待 = 0;
    while ((UART1_STATE & STATE_TXFULL) != 0) {
        if (++等待 > 100000u) break;
    }
    UART1_DATA = 字节;
}

void 板级_写(const char *文本, unsigned 长度) {
    unsigned i;
    for (i = 0; i < 长度; i++) {
        发字节((unsigned char)文本[i]);
    }
}

unsigned long 板级_毫秒(void) { return 0; }
