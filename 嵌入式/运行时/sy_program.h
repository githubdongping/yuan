/* sy_program.h —— 源语言嵌入式运行时（M1）与导出器的共享约定。
 *
 * 本文件**只依赖 C99**；不动态分配内存（bump 池 + 固定数组）。
 * 值 = 16 字节 tagged union（标签 1 字节 + 对齐填充 + 数据 8 字节）。
 * 指令 = 平行数组（uint8 操作码[] + int32 操作数[] + int32 行号[]）。
 */
#ifndef SY_PROGRAM_H
#define SY_PROGRAM_H

#include <stddef.h>
#include <stdint.h>

#include <stdint.h>

#include "sy_config.h"

#ifdef __cplusplus
extern "C" {
#endif

/* 导出器把生成那一刻的字节码格式版本写进程序数据；运行时启动时核对。
 * 两者不一致说明「C 运行时」与「桌面导出器」版本错配，必须停，不能硬跑。 */
extern const unsigned SY_程序字节码格式版本;

typedef enum {
    SY_标签_空 = 0,
    SY_标签_布尔,
    SY_标签_整数,
    SY_标签_浮点,
    SY_标签_文本,
    SY_标签_元组,
    SY_标签_列表,
    SY_标签_迭代器,
    SY_标签_内建,
    SY_标签_函数,
    SY_标签_模块,
    SY_标签_类,
    SY_标签_实例,
    SY_标签_绑定方法,
    SY_标签_错误类型,
    SY_标签_错误,
    SY_标签_异常组
} sy_标签;

typedef struct sy_值 sy_值;

struct sy_值 {
    uint8_t 标签;
    union {
        int64_t 整数;
        double 浮点;
        const char *文本;
        struct {
            const sy_值 *元素;
            uint32_t 个数;
        } 元组;
        struct {
            sy_值 *元素; /* 指向 列表池 的切片，可写 */
            uint32_t 个数;
        } 列表;
        struct {
            const sy_值 *元素; /* 元组迭代时非空 */
            const char *文本;   /* 文本迭代时非空 */
            uint32_t 个数;
            uint32_t 下标;
            int64_t 当前值;
            int64_t 结束;
            int64_t 步长;
        } 迭代器;
        int 内建;
        struct {
            uint32_t 序号;   /* 函数表下标 */
            uint32_t 捕获基; /* 单元池 中的捕获块起点 */
            uint32_t 捕获数;
        } 函数;
        struct {
            uint32_t 序号; /* 模块表下标 */
        } 模块;
        struct {
            uint32_t 序号; /* 类池下标 */
        } 类;
        struct {
            uint32_t 序号; /* 实例池下标 */
        } 实例;
        struct {
            uint32_t 函数序号; /* 函数表下标 */
            uint32_t 实例序号; /* 实例池下标（绑定为 self） */
        } 绑定;
        struct {
            uint32_t 种类; /* SY_错_* */
        } 错误类型;
        struct {
            uint32_t 种类; /* SY_错_* */
            const char *消息;
        } 错误;
        struct {
            sy_值 *元素; /* 指向 列表池 的切片 */
            uint32_t 个数;
        } 异常组;
    } 数据;
};

/* 操作码编号：必须与 `嵌入式/导出器/src/main.rs` 的 `操作编号` 完全一致。 */
enum {
    SY_操作_装载常量 = 0,
    SY_操作_装载名称 = 1,
    SY_操作_存储名称 = 2,
    SY_操作_装载全局 = 3,
    SY_操作_存储全局 = 4,
    SY_操作_装载局部 = 5,
    SY_操作_存储局部 = 6,
    SY_操作_弹出值 = 7,
    SY_操作_复制栈顶 = 8,
    SY_操作_二元运算 = 9,
    SY_操作_一元运算 = 10,
    SY_操作_比较 = 11,
    SY_操作_跳转 = 12,
    SY_操作_弹出并假跳转 = 13,
    SY_操作_弹出并真跳转 = 14,
    SY_操作_调用 = 15,
    SY_操作_返回 = 16,
    SY_操作_构建文本 = 17,
    SY_操作_构建列表 = 18,
    SY_操作_构建元组 = 19,
    SY_操作_取迭代器 = 20,
    SY_操作_循环迭代 = 21,
    SY_操作_装载属性 = 22,
    SY_操作_格式化值 = 23,
    SY_操作_取项 = 24,
    SY_操作_设项 = 25,
    SY_操作_旋转三 = 26,
    SY_操作_创建函数 = 27,
    SY_操作_装载单元 = 28,
    SY_操作_存储单元 = 29,
    SY_操作_装载自由 = 30,
    SY_操作_存储自由 = 31,
    SY_操作_导入 = 32,
    SY_操作_创建类 = 33,
    SY_操作_存储属性 = 34,
    SY_操作_交换 = 35,
    SY_操作_压入处理器 = 36,
    SY_操作_弹出处理器 = 37,
    SY_操作_异常分派 = 38,   /* 操作数 = 异常表 里的项下标（4 个 int：模式/目标/失败目标/绑定） */
    SY_操作_抛出 = 39,
    SY_操作_弹出异常 = 40,
    SY_操作_断言失败 = 41,
    SY_操作_建立使用 = 42,
    SY_操作_结束使用 = 43,
    /* __退出__ 返回后的收尾（异常路径专用，程序末尾固定一条）。 */
    SY_操作_使用退出返回 = 46,
    /* `捕获*`：操作数 = 星号表 里的项下标（4 个 int：目标/失败目标/绑定/剩余）。 */
    SY_操作_检查星号 = 47,
    /* `捕获*` 收尾：操作数 = 剩余子异常列表的局部槽。 */
    SY_操作_星号结束 = 48
};

/* 二元运算 / 一元运算 / 比较的编号：与 `.yc` 编码一致（见 源码/字节码缓存_操作码.rs）。 */
enum {
    SY_二元_加 = 0, SY_二元_减 = 1, SY_二元_乘 = 2, SY_二元_矩阵乘 = 3,
    SY_二元_除 = 4, SY_二元_整除 = 5, SY_二元_取模 = 6, SY_二元_幂 = 7,
    SY_二元_左移 = 8, SY_二元_右移 = 9, SY_二元_按位或 = 10,
    SY_二元_按位异或 = 11, SY_二元_按位与 = 12
};
enum { SY_一元_非 = 0, SY_一元_正 = 1, SY_一元_负 = 2, SY_一元_按位取反 = 3 };
enum {
    SY_比较_相等 = 0, SY_比较_不等 = 1, SY_比较_小于 = 2, SY_比较_小于等于 = 3,
    SY_比较_大于 = 4, SY_比较_大于等于 = 5, SY_比较_是 = 6, SY_比较_不是 = 7,
    SY_比较_在 = 8, SY_比较_不在 = 9
};

/* 错误种类（M5 子集：只区分内置错误，不建异常类层级；`SY_错_异常` 匹配所有）。 */
enum {
    SY_错_异常 = 0,
    SY_错_索引 = 1,
    SY_错_零除 = 2,
    SY_错_断言 = 3,
    SY_错_名称 = 4,
    SY_错_类型 = 5,
    SY_错_属性 = 6,
    SY_错_运行时 = 7,
    SY_错_值 = 8,
    SY_错_键 = 9
};

/* 内建函数编号。 */
enum {
    SY_内建_打印 = 0,
    SY_内建_范围 = 1,
    SY_内建_长度 = 2,
    SY_内建_异常组 = 3
};

typedef struct {
    uint32_t 入口;      /* 指令表下标 */
    uint32_t 参数数;    /* 位置参数个数 */
    uint32_t 局部数;    /* 该帧的局部槽数 */
    uint32_t 自由数;    /* 自由变量数（帧单元数组前段） */
    uint32_t 单元数;    /* 本作用域定义的闭包单元数 */
    uint32_t 捕获数;    /* 创建时需从外层拷贝的单元数 */
    const unsigned short *捕获表; /* 捕获的单元下标（相对外层帧单元数组） */
    const unsigned short *参数单元; /* 形参落在闭包单元时的单元下标 + 1，0 表示普通局部 */
    uint32_t 参数单元数;
    const unsigned short *参数槽; /* 形参在局部空间中的槽位（按 参数名表 顺序），0xFFFF 表示落在闭包单元 */
    uint32_t 参数槽数;
    const char *名称;
} sy_函数;

/* 模块：`导入 x` 在导出期展开成「模块级函数表」，不执行模块体。 */
typedef struct {
    const char *名称;
    uint32_t 函数序号; /* 函数表下标 */
} sy_模块项;

typedef struct {
    const char *名称;
    uint32_t 项数;
    const sy_模块项 *项;
} sy_模块;

typedef struct {
    const char *const *名表;
    uint32_t 名字数;
    const sy_值 *常量表;
    uint32_t 常量数;
    const unsigned char *操作码;
    const int *操作数;
    const int *行号;
    uint32_t 指令数;
    const sy_函数 *函数表;
    uint32_t 函数数;
    const sy_模块 *模块表;
    uint32_t 模块数;
    const int *异常表; /* 每项 4 个 int：模式(0=检查异常/1=捕获全部)/目标/失败目标/绑定(-1 无) */
    uint32_t 异常项数;
    const int *星号表; /* 每项 4 个 int：目标/失败目标/绑定/剩余 */
    uint32_t 星号项数;
} sy_程序;

/* 导出器生成的入口程序。 */
extern const sy_程序 SY_主程序;

/* 运行主程序；返回 0 表示成功，非 0 为错误码。 */
int sy_运行(const sy_程序 *程序);

/* 以 Python 风格打印一个值（供运行时内部使用）。 */
void sy_打印值(const sy_值 *值);

#ifdef __cplusplus
}
#endif

#endif /* SY_PROGRAM_H */
