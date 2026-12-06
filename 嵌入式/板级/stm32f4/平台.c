/* sy 语言 —— STM32F407 板级（UART1 + SysTick 毫秒）
 *
 * 前提：芯片用内部 HSI 16MHz 启动（不配 PLL）。实板若改用 168MHz PLL，
 * 需要把 SY_系统时钟 改成实际频率（USART 波特率与 SysTick 都依赖它）。
 * 串口：USART1，PA9=TX、PA10=RX，115200 8N1。
 */
#include <stdint.h>
#include "sy_平台.h"

#define SY_系统时钟 16000000u

/* ---- 最小寄存器定义（只列用到的） ---- */
typedef struct {
    volatile uint32_t AHB1ENR;
    uint32_t 填充0[2];
    volatile uint32_t APB1ENR;
    volatile uint32_t APB2ENR;
} SY_RCC;

typedef struct {
    volatile uint32_t MODER;
    volatile uint32_t OTYPER;
    volatile uint32_t OSPEEDR;
    volatile uint32_t PUPDR;
    volatile uint32_t IDR;
    volatile uint32_t ODR;
    volatile uint32_t BSRR;
    volatile uint32_t LCKR;
    volatile uint32_t AFR[2];
} SY_GPIO;

typedef struct {
    volatile uint32_t SR;
    volatile uint32_t DR;
    volatile uint32_t BRR;
    volatile uint32_t CR1;
} SY_USART;

typedef struct {
    volatile uint32_t CTRL;
    volatile uint32_t LOAD;
    volatile uint32_t VAL;
} SY_SYSTICK;

#define SY_RCC        ((SY_RCC *)0x40023800u)
#define SY_GPIOA      ((SY_GPIO *)0x40020000u)
#define SY_USART1     ((SY_USART *)0x40011000u)
#define SY_SYSTICK    ((SY_SYSTICK *)0xE000E010u)

#define SY_RCC_AHB1_GPIOA   (1u << 0)
#define SY_RCC_APB2_USART1  (1u << 4)
#define SY_USART_SR_TXE     (1u << 7)
#define SY_USART_CR1_TE     (1u << 3)
#define SY_USART_CR1_UE     (1u << 13)
#define SY_SYSTICK_ENABLE   (1u << 0)
#define SY_SYSTICK_TICKINT  (1u << 1)
#define SY_SYSTICK_CLKSRC   (1u << 2)

static volatile uint32_t sy_毫秒计数;

void SysTick_Handler(void)
{
    sy_毫秒计数 = sy_毫秒计数 + 1u;
}

void 板级_初始化(void)
{
    /* 时钟：GPIOA（AHB1）、USART1（APB2） */
    SY_RCC->AHB1ENR |= SY_RCC_AHB1_GPIOA;
    SY_RCC->APB2ENR |= SY_RCC_APB2_USART1;
    (void)SY_RCC->APB2ENR;

    /* PA9/PA10 复用功能 AF7（USART1） */
    SY_GPIOA->MODER = (SY_GPIOA->MODER & ~((3u << 18) | (3u << 20)))
                    | (2u << 18) | (2u << 20);
    SY_GPIOA->OSPEEDR |= (3u << 18) | (3u << 20);
    SY_GPIOA->AFR[1] = (SY_GPIOA->AFR[1] & ~((0xFu << 4) | (0xFu << 8)))
                     | (7u << 4) | (7u << 8);

    /* USART1：115200 8N1 */
    SY_USART1->BRR = (SY_系统时钟 + 115200u / 2u) / 115200u;
    SY_USART1->CR1 = SY_USART_CR1_TE | SY_USART_CR1_UE;

    /* SysTick：1ms 中断 */
    SY_SYSTICK->LOAD = SY_系统时钟 / 1000u - 1u;
    SY_SYSTICK->VAL = 0u;
    SY_SYSTICK->CTRL = SY_SYSTICK_CLKSRC | SY_SYSTICK_TICKINT | SY_SYSTICK_ENABLE;
}

void 板级_写(const char *文本, unsigned 长度)
{
    unsigned 位置 = 0u;
    while (位置 < 长度) {
        while ((SY_USART1->SR & SY_USART_SR_TXE) == 0u) {
        }
        SY_USART1->DR = (uint32_t)(unsigned char)文本[位置];
        位置 = 位置 + 1u;
    }
}

unsigned long 板级_毫秒(void)
{
    return (unsigned long)sy_毫秒计数;
}
