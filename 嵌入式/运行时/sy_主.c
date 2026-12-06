/* sy_主.c —— 宿主（x86-64 / PC）入口：把板级回调接到 stdio，然后跑 SY_主程序。
 *
 * MCU 上由 `板级/<板>.c` 提供 `main()`，不要链接本文件。
 */
#include "sy_program.h"

#include <stdio.h>

void 板级_初始化(void) {}

void 板级_写(const char *文本, unsigned 长度) {
    fwrite(文本, 1, 长度, stdout);
}

unsigned long 板级_毫秒(void) { return 0; }

int main(void) {
    板级_初始化();
    return sy_运行(&SY_主程序);
}
