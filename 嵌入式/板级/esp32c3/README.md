# ESP32-C3 板级（RISC-V 验证点）

芯片：ESP32-C3（RISC-V RV32IMC，400KB RAM）。作用不是量产，而是**证明运行时与指令集无关**：
同一份 `嵌入式/运行时/` 不改一行，只换板级与工具链（`riscv32-esp-elf-gcc`）。

形态与 ESP32 相同：ESP-IDF 组件 + `板级.c`（UART 输出用 `uart_*`）。
