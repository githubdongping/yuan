/* 源语言插件示例：文本统计.c（插件 ABI v1）
 *
 * 演示「重模块拆分」的形态：一个模块连同它的 C 实现整体外置成插件，
 * 主程序只保留窄 ABI 加载器。只用窄 ABI 子集（取文本/分配文本/抛出/是文本）。
 *
 * 字数：按 UTF-8 码位计数（与桌面 `长度(文本)` 一致）。
 * 词数：按空白（空格/制表/换行/中文全角空格 U+3000）切分后的非空段数。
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

static int 是空白(unsigned char 字节)
{
    return 字节 == ' ' || 字节 == '\t' || 字节 == '\n' || 字节 == '\r' || 字节 == '\f' || 字节 == '\v';
}

/* 取一个 UTF-8 码位的字节数（按首字节判断，非法序列按 1 字节前进）。 */
static unsigned 码位长度(unsigned char 首)
{
    if ((首 & 0x80u) == 0u) {
        return 1u;
    }
    if ((首 & 0xE0u) == 0xC0u) {
        return 2u;
    }
    if ((首 & 0xF0u) == 0xE0u) {
        return 3u;
    }
    if ((首 & 0xF8u) == 0xF0u) {
        return 4u;
    }
    return 1u;
}

static void* 字数(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参)
{
    (void)自身;
    if (个数 != 1 || !运行时->是文本(实参[0])) {
        return 运行时->抛出("TypeError", "字数 需要一个文本参数");
    }
    const char* 文本 = 运行时->取文本(实参[0]);
    long 计数 = 0;
    while (*文本 != '\0') {
        文本 += 码位长度((unsigned char)*文本);
        计数 += 1;
    }
    return 运行时->分配整数(计数);
}

static void* 词数(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参)
{
    (void)自身;
    if (个数 != 1 || !运行时->是文本(实参[0])) {
        return 运行时->抛出("TypeError", "词数 需要一个文本参数");
    }
    const char* 文本 = 运行时->取文本(实参[0]);
    long 计数 = 0;
    int 在词中 = 0;
    while (*文本 != '\0') {
        unsigned char 字节 = (unsigned char)*文本;
        /* 全角空格 U+3000 = E3 80 80 */
        int 空白 = 是空白(字节);
        if (!空白 && 字节 == 0xE3u && (unsigned char)文本[1] == 0x80u && (unsigned char)文本[2] == 0x80u) {
            空白 = 1;
            文本 += 3;
            if (在词中) {
                计数 += 1;
                在词中 = 0;
            }
            continue;
        }
        if (空白) {
            if (在词中) {
                计数 += 1;
                在词中 = 0;
            }
            文本 += 1;
        } else {
            在词中 = 1;
            文本 += 码位长度(字节);
        }
    }
    if (在词中) {
        计数 += 1;
    }
    return 运行时->分配整数(计数);
}

static int 初始化(const 源语言_运行时* 运行时)
{
    g_运行时 = 运行时;
    return 0;
}

static const 源语言_插件函数 函数表[] = {
    {"字数", "char_count", 1, 1, 字数},
    {"词数", "word_count", 1, 1, 词数},
};

static const 源语言_插件模块 模块 = {
    "文本统计",
    1,
    2,
    函数表,
    初始化,
    0,
};

__declspec(dllexport) int 源语言_插件入口(const 源语言_运行时* 运行时, const 源语言_插件模块** 输出)
{
    g_运行时 = 运行时;
    *输出 = &模块;
    return 0;
}
