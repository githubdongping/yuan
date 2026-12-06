/* 源语言插件宽运行时表（插件 ABI v1 扩展，见 架构/契约/插件ABI-v1.md §2）
 *
 * 字段顺序与 Rust 侧 `源码/插件加载.rs` 的 `插件运行时宽` 逐字段一致，勿重排。
 * v1 只填「值/容器/长度/错误/释放」段；标注 NULL 的字段插件不得调用。
 */
#ifndef 源语言_插件宽_H
#define 源语言_插件宽_H

#include <stdint.h>
#include <stddef.h>
#include "../../扩展/示例/源语言_扩展.h"

typedef struct 源语言_插件运行时 {
    uint32_t 版本;
    void* (*分配整数)(int64_t);
    void* (*分配浮点)(double);
    void* (*分配文本)(const char*);
    void* (*分配字节)(const void*, size_t);
    void* (*分配列表)(void);
    void* (*分配字典)(void);
    int   (*是种类)(void*, int32_t);   /* 0 空 1 布尔 2 整数 3 浮点 4 文本 5 字节串
                                          6 列表 7 元组 8 字典 9 集合 10 实例 99 其他 */
    int64_t (*取整数)(void*);
    double  (*取浮点)(void*);
    const char* (*取文本)(void*);      /* 指针由运行时持有，插件不要 free */
    void* (*列表追加)(void* 列表, void* 元素);
    void* (*字典设置)(void* 字典, void* 键, void* 值);
    void* (*字典获取)(void* 字典, void* 键);  /* 未命中返回 NULL */
    int64_t (*长度)(void*);
    void* 调用;        /* NULL */
    void* 调用方法;    /* NULL */
    void* 执行源码;    /* NULL */
    void* 新建类型;    /* NULL */
    void* 注册模块;    /* NULL */
    void* 导入模块;    /* NULL */
    void* 有属性;      /* NULL */
    void* 取属性;      /* NULL */
    void* (*抛出)(const char* 异常名, const char* 消息);
    void* 有异常;      /* NULL */
    void* 取错误;      /* NULL */
    void* 分配;        /* NULL */
    void  (*释放)(void*);
    void* 写日志;      /* NULL */
    void* (*分配空)(void);   /* v1.1 追加：无返回值时返回它（返回 NULL 会报「没有返回值」） */
    const void* (*取字节)(void* 值, size_t* 长度);  /* v1.2 追加：字节串只读视图，指针由运行时持有 */
} 源语言_插件运行时;

typedef void* (*源语言_宽调用)(const 源语言_运行时*, void* 自身, uint32_t 个数, void** 实参);

typedef struct 源语言_宽函数 {
    const char* 中文名;
    const char* 英文名;
    uint32_t 最少;
    uint32_t 最多;
    源语言_宽调用 调用;
} 源语言_宽函数;

typedef struct 源语言_宽模块 {
    const char* 名称;
    uint32_t 版本;
    uint32_t 个数;
    const 源语言_宽函数* 函数;
    int  (*初始化)(const 源语言_运行时*);
    void (*退出)(void);
} 源语言_宽模块;

#define 源语言_插件入口_宽名 "源语言_插件入口_宽"

int 源语言_插件入口_宽(const 源语言_插件运行时* 运行时, const 源语言_宽模块** 输出);

#endif
