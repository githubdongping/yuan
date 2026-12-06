/* ESP32 板级（ESP-IDF 形态）：串口输出 + 毫秒时钟。
 *
 * 有 ESP-IDF 头时用 uart/esp_timer；否则退化为 ROM 接口（ets_printf / esp_timer_get_time），
 * 便于在无 IDF 的机器上做语法检查（`构建.ps1 -目标 esp32`）。
 */
#include <stddef.h>
#include <stdint.h>

#if defined(__has_include)
#  if __has_include("driver/uart.h") && __has_include("esp_timer.h")
#    include "driver/uart.h"
#    include "esp_timer.h"
#    define 源语言_IDF 1
#  endif
#endif

#ifndef 源语言_IDF
extern int ets_printf(const char *格式, ...);
extern int64_t esp_timer_get_time(void);
#endif

int 板级_初始化(void) {
#ifdef 源语言_IDF
    /* 引导加载器已把 UART0 配到 115200，这里只确保驱动可用（失败不致命）。 */
    uart_driver_install(UART_NUM_0, 256, 0, 0, NULL, 0);
#endif
    return 0;
}

void 板级_写(const char *文, size_t 长) {
    if (文 == NULL || 长 == 0) {
        return;
    }
#ifdef 源语言_IDF
    uart_write_bytes(UART_NUM_0, 文, 长);
#else
    ets_printf("%.*s", (int)长, 文);
#endif
}

unsigned long 板级_毫秒(void) {
    return (unsigned long)(esp_timer_get_time() / 1000);
}
