/* sy_平台_主机.c —— 宿主（x86-64 / PC）板级桩：输出走 stdio，供对拍与本地试跑。
 */
#include "sy_program.h"
#include "sy_平台.h"

#include <stdio.h>
#include <time.h>

void 板级_初始化(void) {}

void 板级_写(const char *文本, unsigned 长度) {
    fwrite(文本, 1, 长度, stdout);
}

unsigned long 板级_毫秒(void) {
    return (unsigned long)((double)clock() * 1000.0 / CLOCKS_PER_SEC);
}

int main(void) { return sy_入口(); }
