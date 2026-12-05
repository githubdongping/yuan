/* 源语言插件示例：问候.c（插件 ABI v1 子集）
 *
 * 导出 int 源语言_插件入口(const 源语言_运行时*, const 源语言_插件模块**)。
 * v1 运行时表只填窄 ABI 部分（同 源语言_扩展.h 的 源语言_运行时），
 * 插件只能使用窄 ABI 子集。
 */
#include "../../扩展/示例/源语言_扩展.h"

typedef void* (*源语言_插件调用)(const 源语言_运行时*, void* 自身, uint32_t 个数, void** 实参);

typedef struct 源语言_插件函数 {
    const char* 中文名;
    const char* 英文名;
    uint32_t 最少;
    uint32_t 最多;
    源语言_插件调用 调用;
} 源语言_插件函数;

typedef struct 源语言_插件模块 {
    const char* 名称;
    uint32_t 版本;
    uint32_t 个数;
    const 源语言_插件函数* 函数;
    int  (*初始化)(const 源语言_运行时*);
    void (*退出)(void);
} 源语言_插件模块;

static const 源语言_运行时* g_运行时;

static void* 问候(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)自身;
    if (个数 != 0) {
        return 运行时->抛出("TypeError", "问候 不接受参数");
    }
    return 运行时->分配文本("你好，插件");
}

static void* 回显(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)自身;
    if (个数 != 1 || !运行时->是文本(实参[0])) {
        return 运行时->抛出("TypeError", "回显 需要一个文本参数");
    }
    return 运行时->分配文本(运行时->取文本(实参[0]));
}

static int 初始化(const 源语言_运行时* 运行时) {
    g_运行时 = 运行时;
    return 0;
}

static const 源语言_插件函数 函数表[] = {
    {"问候", "hello", 0, 0, 问候},
    {"回显", "echo", 1, 1, 回显},
};

static const 源语言_插件模块 模块 = {
    "问候",
    1,
    2,
    函数表,
    初始化,
    0,
};

__declspec(dllexport) int 源语言_插件入口(const 源语言_运行时* 运行时, const 源语言_插件模块** 输出) {
    g_运行时 = 运行时;
    *输出 = &模块;
    return 0;
}
