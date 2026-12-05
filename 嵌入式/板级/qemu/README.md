# QEMU 板级

M6 阶段：用 `qemu-system-arm -M stm32vldiscovery`（或 `-M netduino2`）跑 Cortex-M 版运行时，
作为 CI 里的冒烟测试；实板（STM32F4）留给发布前。

板级只需要实现 `sy_config.h` 里声明的三个函数：

- `板级_初始化()`：时钟、串口
- `板级_写(文本, 长度)`：把运行时的输出送到串口（QEMU 里就是 UART）
- `板级_毫秒()`：毫秒时钟

现在（M0）是空目录占位。
