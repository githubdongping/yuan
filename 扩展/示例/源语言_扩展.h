/* 源语言 C 扩展示例：硬件.h（窄 ABI v1，见 架构/契约/窄ABI-v1.md） */
#ifndef 源语言_示例_硬件_H
#define 源语言_示例_硬件_H

#include <stdint.h>
#include <stddef.h>

typedef struct 源语言_运行时 {
    uint32_t 版本;
    void* (*分配整数)(int64_t);
    void* (*分配浮点)(double);
    void* (*分配文本)(const char*);
    void* (*分配字节)(const void*, size_t);
    int    (*是整数)(void*);
    int64_t(*取整数)(void*);
    int    (*是浮点)(void*);
    double (*取浮点)(void*);
    int    (*是文本)(void*);
    const char* (*取文本)(void*);
    void* (*调用)(void* 可调用, int64_t 实参个数, void** 实参);
    void* (*取属性)(void* 对象, const char* 名称);
    void* (*取项)(void* 对象, void* 键);
    void* (*抛出)(const char* 异常名, const char* 消息);
    void  (*取错误)(void** 异常名, void** 消息);
    int   (*有异常)(void);
    void* (*分配)(size_t);
    void  (*释放)(void*);
    void  (*写日志)(int32_t 级别, const char* 文本);
} 源语言_运行时;

typedef void* (*源语言_扩展调用)(const 源语言_运行时*, void* 自身, uint32_t 实参个数, void** 实参);

typedef struct 源语言_函数 {
    const char* 中文名;
    const char* 英文名;
    uint32_t 最少;
    uint32_t 最多;   /* 0 表示不限 */
    源语言_扩展调用 调用;
} 源语言_函数;

typedef struct 源语言_模块 {
    const char* 名称;
    uint32_t 版本;
    uint32_t 个数;
    const 源语言_函数* 函数;
} 源语言_模块;

const 源语言_模块* 源语言_扩展入口(const 源语言_运行时* 运行时);

#endif
