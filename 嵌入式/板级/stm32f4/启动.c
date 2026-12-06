/* sy 语言 —— STM32F407 启动文件（向量表 + 复位入口 + 默认处理）
 *
 * 只放最小可运行内容：栈顶、复位、SysTick 三个向量，其余走「默认处理」死循环。
 * 复位流程：复制 .data → 清 .bss → call sy_入口()。
 */
#include <stdint.h>

extern uint32_t _数据装载;   /* .data 在 FLASH 的装载地址（链接脚本） */
extern uint32_t _数据开始;   /* .data 在 RAM 的开始 */
extern uint32_t _数据结束;   /* .data 在 RAM 的结束 */
extern uint32_t _BSS开始;
extern uint32_t _BSS结束;
extern uint32_t _栈顶;       /* 链接脚本里的栈顶符号 */

extern void sy_入口(void);
extern void SysTick_Handler(void);   /* 定义在 平台.c */

void 默认处理(void)
{
    for (;;) {
    }
}

void 复位处理(void)
{
    uint32_t *源 = &_数据装载;
    uint32_t *目 = &_数据开始;
    while (目 < &_数据结束) {
        *目 = *源;
        目 = 目 + 1;
        源 = 源 + 1;
    }
    目 = &_BSS开始;
    while (目 < &_BSS结束) {
        *目 = 0u;
        目 = 目 + 1;
    }
    sy_入口();
    for (;;) {
    }
}

__attribute__((section(".isr_vector")))
static void *const 向量表[] = {
    (void *)&_栈顶,
    (void *)复位处理,
    (void *)默认处理,      /* NMI */
    (void *)默认处理,      /* HardFault */
    (void *)默认处理,      /* MemManage */
    (void *)默认处理,      /* BusFault */
    (void *)默认处理,      /* UsageFault */
    0, 0, 0, 0,
    (void *)默认处理,      /* SVCall */
    (void *)默认处理,      /* DebugMon */
    0,
    (void *)默认处理,      /* PendSV */
    (void *)SysTick_Handler
};
