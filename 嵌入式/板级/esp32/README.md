# ESP32 板级（次目标）

芯片：ESP32（双核 Xtensa，320KB RAM）。裸机启动要处理 ROM 引导、分区表与 flash 映射，
成本明显高于 Cortex-M，所以 ESP32 走 **ESP-IDF 组件形态**：

- `CMakeLists.txt`：把 `运行时/` 编成 `idf_component_register(SRCS … INCLUDE_DIRS …)`；
- `板级.c`：`板级_写` 用 `uart_write_bytes`，`板级_毫秒` 用 `esp_timer`；
- `应用.y` 在构建时由 `导出器 --输出 构建/program.c` 生成，再当普通 C 源参与编译。

ESP-IDF 只作构建系统与芯片驱动，**不引入解释器**；运行时本身仍是 `嵌入式/运行时/` 那一份。
