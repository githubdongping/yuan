# STM32F4 板级（主目标）

芯片：STM32F407VGT6（192KB RAM / 1MB Flash）。运行时 `sy_config.h` 默认 `SY_堆大小 16384`。

本目录将来放：

- `板级.c`：`板级_初始化`（RCC 时钟树 + USART2 PA2/PA3）、`板级_写`（UART 轮询发送）、`板级_毫秒`（SysTick）
- `启动.s`：最小向量表 + `Reset_Handler`（拷 `.data`、清 `.bss`、跳 `main`）
- `链接.ld`：Flash `0x08000000`，RAM `0x20000000`（CCM 可选做值栈）
- `Makefile`：`arm-none-eabi-gcc -O2 -nostdlib`

板级只依赖三个函数（见 `运行时/sy_config.h`），不碰运行时内部。
