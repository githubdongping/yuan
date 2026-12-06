# ESP32 板级（次目标）

芯片：ESP32（双核 Xtensa，320KB RAM）。裸机启动要处理 ROM 引导、分区表与 flash 映射，
成本明显高于 Cortex-M，所以 ESP32 走 **ESP-IDF 组件形态**：IDF 只作构建系统与芯片驱动，
**不引入解释器**；运行时仍是 `嵌入式/运行时/` 那一份。

## 文件

- `平台.c`：`板级_初始化`（UART0 驱动）、`板级_写`（`uart_write_bytes`）、`板级_毫秒`
  （`esp_timer_get_time()/1000`）。无 ESP-IDF 头时退化到 ROM 接口（`ets_printf` /
  `esp_timer_get_time` 外部声明），因此可以在没装 IDF 的机器上做语法检查。
- `启动.c`：IDF 的 `app_main()` → `sy_入口()`。
- `CMakeLists.txt`：组件注册模板（`平台.c` + `启动.c` + `sy_vm.c` + 生成的 `program.c`）。

## 构建与烧录

```powershell
# 1) 导出 C（本仓库，无需 IDF）
.\嵌入式\导出器\target\debug\导出器.exe 应用.y --输出 嵌入式\板级\esp32\program.c

# 2) 放进 ESP-IDF 工程
#    cp -r 嵌入式\板级\esp32  <idf工程>\components\源语言
#    cd <idf工程>; idf.py set-target esp32; idf.py build flash monitor
```

没有 `xtensa-esp32-elf-gcc` 时，可用本仓库脚本做语法检查：

```powershell
powershell -ExecutionPolicy Bypass -File 嵌入式\构建.ps1 -程序 测试\嵌入式\050_串口打印.y -目标 esp32
```

输出 `程序.c 与 esp32 板级语法检查通过（未链接、未烧录）`。

## 状态

- 2026-12-06：平台层、启动入口、组件模板与构建脚本分支完成，本机语法检查通过；
  **未在实板与 QEMU 上验证**（Xtensa 无本地交叉工具链/QEMU 机型）。
- 限制：`板级_毫秒` 依赖 ROM 的 `esp_timer_get_time`；堆仍是 `SY_堆大小` 静态池（默认 16KB），
  上板前按模组 RAM 调整 `sy_config.h`。
