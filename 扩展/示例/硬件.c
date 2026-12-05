/* 源语言 C 扩展示例：硬件.c
 *
 * 演示窄 ABI v1 的最小扩展：模块「硬件」，函数
 *   读数(通道)  → 通道 * 2（模拟 ADC）
 *   版本()      → "1.0"
 *   加法(甲, 乙) → 甲 + 乙
 *
 * 构建（Windows + MinGW-w64）：
 *   D:\msys64\ucrt64\bin\gcc.exe -shared -O2 -o 硬件.dll 硬件.c
 * 或运行同目录 构建.bat。
 */
#include "源语言_扩展.h"

static const 源语言_运行时* g_运行时 = 0;

static void* 读数(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)自身;
    if (个数 != 1 || !运行时->是整数(实参[0])) {
        return 运行时->抛出("TypeError", "读数 需要一个整数参数");
    }
    return 运行时->分配整数(运行时->取整数(实参[0]) * 2);
}

static void* 版本(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)自身;
    (void)个数;
    (void)实参;
    return 运行时->分配文本("1.0");
}

static void* 加法(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)自身;
    if (个数 != 2 || !运行时->是整数(实参[0]) || !运行时->是整数(实参[1])) {
        return 运行时->抛出("TypeError", "加法 需要两个整数参数");
    }
    return 运行时->分配整数(运行时->取整数(实参[0]) + 运行时->取整数(实参[1]));
}

static const 源语言_函数 函数表[] = {
    {"读数", "read", 1, 1, 读数},
    {"版本", "version", 0, 0, 版本},
    {"加法", "add", 2, 2, 加法},
};

static const 源语言_模块 模块表[] = {
    {"硬件", 1, (uint32_t)(sizeof(函数表) / sizeof(函数表[0])), 函数表},
    {0, 0, 0, 0},
};

__declspec(dllexport) const 源语言_模块* 源语言_扩展入口(const 源语言_运行时* 运行时) {
    g_运行时 = 运行时;
    return 模块表;
}
