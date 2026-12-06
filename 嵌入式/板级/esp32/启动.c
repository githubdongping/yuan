/* ESP32 启动入口：IDF 在调度器启动后调用 app_main()。 */
#include "sy_平台.h"

void app_main(void) {
    sy_入口();
}
