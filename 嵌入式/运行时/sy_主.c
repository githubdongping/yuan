/* sy_主.c —— 与板无关的入口：初始化板级，然后跑 `SY_主程序`。
 *
 * 谁提供 main：宿主用 `sy_平台_主机.c`；MCU 用 `板级/<板>/启动.c`。
 */
#include "sy_program.h"
#include "sy_平台.h"

int sy_入口(void) {
    板级_初始化();
    return sy_运行(&SY_主程序);
}
