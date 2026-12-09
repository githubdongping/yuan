/* sy_主.c —— 与板无关的入口：初始化板级，然后跑 `SY_主程序`。
 *
 * 谁提供 main：宿主用 `sy_平台_主机.c`；MCU 用 `板级/<板>/启动.c`。
 */
#include <stdio.h>
#include <string.h>

#include "sy_program.h"
#include "sy_平台.h"

/* 字节码格式契约：程序数据带的版本必须与运行时头里的 SY_字节码格式版本 相等。
 * 这里在进解释器之前就判，错配时只说一句人话，不让它跑到板子上算错数。 */
int sy_入口(void) {
    if (SY_程序字节码格式版本 != (unsigned)SY_字节码格式版本) {
        char 说明[160];
        snprintf(说明, sizeof 说明,
                 "字节码格式 v%u 与运行时 v%u 不一致：请用当前版本的导出器重新生成 C 数据\n",
                 SY_程序字节码格式版本, (unsigned)SY_字节码格式版本);
        板级_写(说明, (unsigned)strlen(说明));
        return 1;
    }
    板级_初始化();
    return sy_运行(&SY_主程序);
}
