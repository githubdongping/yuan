/* sy_vm.c —— 源语言嵌入式运行时（M1）：整数子集字节码 VM。
 *
 * 支持：整数/浮点/文本/元组/列表/范围，加减乘、整除、取模、真除，比较，
 * 一元运算，跳转，函数定义/调用/递归/只读闭包，调用内建（打印/范围/长度），
 * 取迭代器/循环迭代，取项/设项，f-string。
 * 不支持：类、属性、异常、推导式、生成器（遇到即报错）。
 */
#include "sy_program.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define SY_名字上限 256

static sy_值 值栈[SY_栈深];
static int 栈顶 = 0;

/* 模块级名字与全局是同一个命名空间（与桌面语义一致）。 */
static sy_值 全局空间[SY_名字上限];
static sy_值 局部空间[SY_栈深 * SY_局部深];
static int 局部基 = 0;

typedef struct {
    uint32_t 返回地址;
    int 栈基;
    int 局部基;
    int 局部数;
    unsigned 单元基;  /* 帧单元数组在 单元池 中的起点 */
    uint32_t 自由数;
    uint32_t 单元数;
    int 类基;       /* >=0：正在执行的类体，类池下标；-1：普通函数帧 */
    int 构造实例;   /* >=0：构造方法帧，返回时压实例；-1：普通帧 */
    int 使用;       /* 0 普通；1 正在执行 __进入__；2 正在执行 __退出__ */
    unsigned 局部顶旧;
} sy_帧;

static sy_帧 帧栈[SY_栈深];
static int 帧顶 = 0;

static sy_值 单元池[SY_单元槽];
static unsigned 单元偏移 = 0;

static sy_值 列表池[SY_列表槽];
static unsigned 列表偏移 = 0;

static char 文本池[SY_文本池大小];
static size_t 文本偏移 = 0;

static void 报错(const sy_程序 *程序, int 指令号, const char *说明) {
    int 行 = (指令号 >= 0 && (uint32_t)指令号 < 程序->指令数)
                 ? 程序->行号[指令号]
                 : 0;
    fprintf(stderr, "运行时错误（行 %d）：%s\n", 行, 说明);
}

typedef struct {
    uint32_t 目标;
    int 栈顶;
    int 局部基;
    int 帧顶;
    unsigned 单元偏移;
    int 种类;   /* 0 捕获；1 最终；2 使用；3 异步使用 */
    sy_值 退出; /* with 的 __退出__（异常路径要调用它） */
} sy_处理器;

static sy_处理器 处理器栈[SY_处理器深];
static unsigned 处理器顶;
static sy_值 待用退出;
#if SY_统计内存
static unsigned 文本峰值;
static unsigned 列表峰值;
static unsigned 单元峰值;
#define 记文本(n) do { if ((unsigned)(n) > 文本峰值) 文本峰值 = (unsigned)(n); } while (0)
#define 记列表(n) do { if ((unsigned)(n) > 列表峰值) 列表峰值 = (unsigned)(n); } while (0)
#define 记单元(n) do { if ((unsigned)(n) > 单元峰值) 单元峰值 = (unsigned)(n); } while (0)
#else
#define 记文本(n) ((void)0)
#define 记列表(n) ((void)0)
#define 记单元(n) ((void)0)
#endif
static unsigned 局部顶 = 32;  /* 模块帧保留 0..31 个局部槽，函数帧从 32 起分配 */
static sy_值 退出栈[SY_栈深];
static unsigned 退出顶;
static int 有异常;
static uint32_t 异常种类;
static const char *异常消息;
/* 异常值本身（单个错误 / 异常组）：展开时压栈，供 `捕获*` 继续拆分。 */
static sy_值 异常值;
static int 异常是组;
/* __退出__ 返回后的收尾信息（异常路径）。 */
static uint32_t 恢复目标;
static uint32_t 恢复种类;
static const char *恢复消息;

static int 值真(const sy_值 *v) {
    switch (v->标签) {
        case SY_标签_空: return 0;
        case SY_标签_布尔: return v->数据.整数 != 0;
        case SY_标签_整数: return v->数据.整数 != 0;
        case SY_标签_浮点: return v->数据.浮点 != 0.0;
        case SY_标签_文本: return v->数据.文本[0] != 0;
        case SY_标签_列表: return v->数据.列表.个数 > 0;
        case SY_标签_元组: return v->数据.元组.个数 > 0;
        default: return 1;
    }
}

static sy_值 值_错误(uint32_t 种类, const char *消息);
static sy_值 值_异常组(sy_值 *元素, uint32_t 个数);

static void 抛出错误(uint32_t 种类, const char *消息) {
    有异常 = 1;
    异常种类 = 种类;
    异常消息 = 消息;
    异常值 = 值_错误(种类, 消息);
    异常是组 = 0;
}

static sy_值 值_异常组(sy_值 *元素, uint32_t 个数) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_异常组;
    v.数据.异常组.元素 = 元素;
    v.数据.异常组.个数 = 个数;
    return v;
}

static sy_值 值_错误类型(uint32_t 种类) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_错误类型;
    v.数据.错误类型.种类 = 种类;
    return v;
}

static sy_值 值_错误(uint32_t 种类, const char *消息) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_错误;
    v.数据.错误.种类 = 种类;
    v.数据.错误.消息 = 消息;
    return v;
}

static int 错误种类_按名(const char *名) {
    if (strcmp(名, "异常") == 0) return SY_错_异常;
    if (strcmp(名, "索引错误") == 0) return SY_错_索引;
    if (strcmp(名, "除零错误") == 0) return SY_错_零除;
    if (strcmp(名, "断言失败") == 0) return SY_错_断言;
    if (strcmp(名, "名称错误") == 0) return SY_错_名称;
    if (strcmp(名, "类型错误") == 0) return SY_错_类型;
    if (strcmp(名, "属性错误") == 0) return SY_错_属性;
    if (strcmp(名, "运行时错误") == 0) return SY_错_运行时;
    if (strcmp(名, "运行错误") == 0) return SY_错_运行时;
    if (strcmp(名, "值错误") == 0) return SY_错_值;
    if (strcmp(名, "键错误") == 0) return SY_错_键;
    return -1;
}

static sy_值 值_空(void) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_空;
    return v;
}




static sy_值 值_整数(int64_t n) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_整数;
    v.数据.整数 = n;
    return v;
}

static int 是命名常量(const char *名, sy_值 *出) {
    if (strcmp(名, "空") == 0 || strcmp(名, "None") == 0 || strcmp(名, "none") == 0) { *出 = 值_空(); return 1; }
    if (strcmp(名, "真") == 0 || strcmp(名, "True") == 0 || strcmp(名, "true") == 0) { *出 = 值_整数(1); return 1; }
    if (strcmp(名, "假") == 0 || strcmp(名, "False") == 0 || strcmp(名, "false") == 0) { *出 = 值_整数(0); return 1; }
    return 0;
}



static sy_值 值_布尔(int b) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_布尔;
    v.数据.整数 = b ? 1 : 0;
    return v;
}

static sy_值 值_列表(sy_值 *元素, uint32_t 个数) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_列表;
    v.数据.列表.元素 = 元素;
    v.数据.列表.个数 = 个数;
    return v;
}

static sy_值 值_函数(uint32_t 序号, uint32_t 捕获基, uint32_t 捕获数) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_函数;
    v.数据.函数.序号 = 序号;
    v.数据.函数.捕获基 = 捕获基;
    v.数据.函数.捕获数 = 捕获数;
    return v;
}

static sy_值 值_类(uint32_t 序号) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_类;
    v.数据.类.序号 = 序号;
    return v;
}

static sy_值 值_实例(uint32_t 序号) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_实例;
    v.数据.实例.序号 = 序号;
    return v;
}

static sy_值 值_绑定方法(uint32_t 函数序号, uint32_t 实例序号) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_绑定方法;
    v.数据.绑定.函数序号 = 函数序号;
    v.数据.绑定.实例序号 = 实例序号;
    return v;
}

/* 类池 / 实例池（M4）：类体执行时把 `存储名字` 写成方法表；实例属性是定长小表。 */
typedef struct {
    uint32_t 名称; /* 名表下标 */
    sy_值 值;
} sy_类项;

typedef struct {
    uint32_t 类; /* 类池下标 */
    uint32_t 属性数;
    sy_类项 项[SY_实例属性数];
} sy_实例;

typedef struct {
    uint32_t 项数;
    sy_类项 项[SY_类项数];
} sy_类;

static sy_类 类池[SY_类槽];
static unsigned 类数 = 0;
static sy_实例 实例池[SY_实例槽];
static unsigned 实例数 = 0;

static int 找类项(int 类, uint32_t 名下标) {
    uint32_t i;
    for (i = 0; i < 类池[类].项数; i++) {
        if (类池[类].项[i].名称 == 名下标) return (int)i;
    }
    return -1;
}

static int 找实例项(int 实, uint32_t 名下标) {
    uint32_t i;
    for (i = 0; i < 实例池[实].属性数; i++) {
        if (实例池[实].项[i].名称 == 名下标) return (int)i;
    }
    return -1;
}

/* 取属性：实例（实例属性 → 类方法绑定）或类方法表；找不到返回 0。 */
static int 取属性(const sy_程序 *程序, sy_值 对象, uint32_t 名, sy_值 *出) {
    (void)程序;
    if (对象.标签 == SY_标签_实例) {
        int 实 = (int)对象.数据.实例.序号;
        int 方 = 找实例项(实, 名);
        if (方 >= 0) { *出 = 实例池[实].项[方].值; return 1; }
        {
            int 类 = (int)实例池[实].类;
            int 方2 = 找类项(类, 名);
            if (方2 >= 0) {
                sy_值 fv = 类池[类].项[方2].值;
                if (fv.标签 == SY_标签_函数) {
                    *出 = 值_绑定方法(fv.数据.函数.序号, (uint32_t)实);
                } else {
                    *出 = fv;
                }
                return 1;
            }
        }
        return 0;
    }
    if (对象.标签 == SY_标签_类) {
        int 类 = (int)对象.数据.类.序号;
        int 方 = 找类项(类, 名);
        if (方 >= 0) { *出 = 类池[类].项[方].值; return 1; }
    }
    return 0;
}

static sy_值 值_内建(int id) {
    sy_值 v;
    memset(&v, 0, sizeof v);
    v.标签 = SY_标签_内建;
    v.数据.内建 = id;
    return v;
}

static int 假值(const sy_值 *v) {
    switch (v->标签) {
        case SY_标签_空: return 1;
        case SY_标签_布尔: return v->数据.整数 == 0;
        case SY_标签_整数: return v->数据.整数 == 0;
        case SY_标签_浮点: return v->数据.浮点 == 0.0;
        case SY_标签_文本: return v->数据.文本 == NULL || v->数据.文本[0] == '\0';
        case SY_标签_元组: return v->数据.元组.个数 == 0;
        case SY_标签_列表: return v->数据.列表.个数 == 0;
        case SY_标签_函数: return 0;
        default: return 0;
    }
}

static const char *错误种类名(uint32_t 种) {
    switch (种) {
        case SY_错_异常: return "异常";
        case SY_错_索引: return "索引错误";
        case SY_错_零除: return "除零错误";
        case SY_错_断言: return "断言失败";
        case SY_错_名称: return "名称错误";
        case SY_错_类型: return "类型错误";
        case SY_错_属性: return "属性错误";
        case SY_错_运行时: return "运行时错误";
        case SY_错_值: return "值错误";
        case SY_错_键: return "键错误";
        default: return "未知错误";
    }
}

static int 相等(const sy_值 *a, const sy_值 *b) {
    if (a->标签 != b->标签) {
        if ((a->标签 == SY_标签_整数 || a->标签 == SY_标签_浮点) &&
            (b->标签 == SY_标签_整数 || b->标签 == SY_标签_浮点)) {
            double x = a->标签 == SY_标签_整数 ? (double)a->数据.整数 : a->数据.浮点;
            double y = b->标签 == SY_标签_整数 ? (double)b->数据.整数 : b->数据.浮点;
            return x == y;
        }
        return 0;
    }
    switch (a->标签) {
        case SY_标签_空: return 1;
        case SY_标签_布尔:
        case SY_标签_整数: return a->数据.整数 == b->数据.整数;
        case SY_标签_浮点: return a->数据.浮点 == b->数据.浮点;
        case SY_标签_文本: return strcmp(a->数据.文本, b->数据.文本) == 0;
        case SY_标签_错误类型: return a->数据.错误类型.种类 == b->数据.错误类型.种类;
        case SY_标签_错误:
            return a->数据.错误.种类 == b->数据.错误.种类 &&
                   strcmp(a->数据.错误.消息 ? a->数据.错误.消息 : "", b->数据.错误.消息 ? b->数据.错误.消息 : "") == 0;
        case SY_标签_列表: {
            uint32_t i;
            if (a->数据.列表.个数 != b->数据.列表.个数) return 0;
            for (i = 0; i < a->数据.列表.个数; i++) {
                if (!相等(&a->数据.列表.元素[i], &b->数据.列表.元素[i])) return 0;
            }
            return 1;
        }
        default: return a == b;
    }
}

/* 与桌面 float_repr 对齐：整数形式带 `.0`，其余用「逐字节加长直到往返」的
 * 最短十进制表示，不使用指数记法。 */
static void 写浮点(char *缓, size_t 大, double v) {
    int n;
    if (v != v) { snprintf(缓, 大, "nan"); return; }
    if (isinf(v)) {
        snprintf(缓, 大, v < 0 ? "-inf" : "inf");
        return;
    }
    /* 与桌面一致：绝对值 >= 1e16 或 < 1e-4（且非零）时用科学计数法，尾数最短往返。 */
    if (v != 0.0 && (fabs(v) >= 1e16 || fabs(v) < 1e-4)) {
        for (n = 0; n <= 16; n++) {
            char 试[64];
            char 尾[64];
            char *e;
            int i = 0;
            int j = 0;
            snprintf(试, sizeof 试, "%.*e", n, v);
            if (strtod(试, NULL) != v) continue;
            e = strchr(试, 'e');
            if (!e) break;
            while (试 + i < e) {
                尾[j++] = 试[i++];
            }
            尾[j] = '\0';
            while (j > 1 && 尾[j - 1] == '0') 尾[--j] = '\0';
            if (j > 1 && 尾[j - 1] == '.') 尾[--j] = '\0';
            snprintf(缓, 大, "%s%s", 尾, e);
            return;
        }
    }
    if (v == floor(v) && fabs(v) < 1e18) { snprintf(缓, 大, "%.1f", v); return; }
    for (n = 1; n <= 17; n++) {
        char *点;
        char *尾;
        snprintf(缓, 大, "%.*f", n, v);
        if (strtod(缓, NULL) != v) continue;
        点 = strchr(缓, '.');
        if (点) {
            尾 = 缓 + strlen(缓) - 1;
            while (尾 > 点 + 1 && *尾 == '0') *尾-- = '\0';
        }
        return;
    }
    snprintf(缓, 大, "%.17g", v);
}

/* 把值转成短文本：文本直接返回，其余写进调用者的缓冲。
 * 与 文本化 不同，本函数不分配文本池，可安全用于构建文本的测量/拷贝两趟。 */
static const char *短文本(sy_值 v, char *缓, size_t 大) {
    switch (v.标签) {
        case SY_标签_文本: return v.数据.文本;
        case SY_标签_空: return "空";
        case SY_标签_布尔: return v.数据.整数 ? "真" : "假";
        case SY_标签_整数:
            snprintf(缓, 大, "%lld", (long long)v.数据.整数);
            return 缓;
        case SY_标签_浮点:
            写浮点(缓, 大, v.数据.浮点);
            return 缓;
        case SY_标签_错误: return v.数据.错误.消息;
        case SY_标签_错误类型: {
            static char 缓[64];
            snprintf(缓, sizeof 缓, "<类型 %s>", 错误种类名(v.数据.错误类型.种类));
            return 缓;
        }
        default: return "<?>";
    }
}

void sy_打印值(const sy_值 *v) {
    switch (v->标签) {
        case SY_标签_空: fputs("空", stdout); break;
        case SY_标签_布尔: fputs(v->数据.整数 ? "真" : "假", stdout); break;
        case SY_标签_整数: printf("%lld", (long long)v->数据.整数); break;
        case SY_标签_浮点: {
            char 缓[64];
            写浮点(缓, sizeof 缓, v->数据.浮点);
            fputs(缓, stdout);
            break;
        }
        case SY_标签_文本: fputs(v->数据.文本, stdout); break;
        case SY_标签_元组: {
            uint32_t i;
            fputc('(', stdout);
            for (i = 0; i < v->数据.元组.个数; i++) {
                if (i) fputs(", ", stdout);
                sy_打印值(&v->数据.元组.元素[i]);
            }
            if (v->数据.元组.个数 == 1) fputc(',', stdout);
            fputc(')', stdout);
            break;
        }
        case SY_标签_列表: {
            uint32_t i;
            fputc('[', stdout);
            for (i = 0; i < v->数据.列表.个数; i++) {
                if (i) fputs(", ", stdout);
                sy_打印值(&v->数据.列表.元素[i]);
            }
            fputc(']', stdout);
            break;
        }
        case SY_标签_函数: fputs("<函数>", stdout); break;
        case SY_标签_内建: fputs("<内建函数>", stdout); break;
        case SY_标签_错误: fputs(v->数据.错误.消息, stdout); break;
        case SY_标签_错误类型: printf("<类型 %s>", 错误种类名(v->数据.错误类型.种类)); break;
        default: fputs("<?>", stdout); break;
    }
}

/* 把值转成文本写进文本池，返回池内偏移；失败返回 0。 */
static const char *文本化(sy_值 v) {
    char 缓[64];
    size_t 长;
    switch (v.标签) {
        case SY_标签_文本: return v.数据.文本;
        case SY_标签_空: return "空";
        case SY_标签_布尔: return v.数据.整数 ? "真" : "假";
        case SY_标签_整数:
            snprintf(缓, sizeof 缓, "%lld", (long long)v.数据.整数);
            break;
        case SY_标签_浮点:
            写浮点(缓, sizeof 缓, v.数据.浮点);
            break;
        default: return "<?>";
    }
    长 = strlen(缓) + 1;
    if (文本偏移 + 长 > sizeof 文本池) return NULL;
    {
        char *目 = 文本池 + 文本偏移;
        memcpy(目, 缓, 长);
        文本偏移 += 长;
记文本(文本偏移);
        return 目;
    }
}

static int 运算(int op, const sy_值 *a, const sy_值 *b, sy_值 *出) {
    long long x, y;
    if (a->标签 == SY_标签_整数 && b->标签 == SY_标签_整数) {
        x = a->数据.整数;
        y = b->数据.整数;
        switch (op) {
            case SY_二元_加: *出 = 值_整数(x + y); return 0;
            case SY_二元_减: *出 = 值_整数(x - y); return 0;
            case SY_二元_乘: *出 = 值_整数(x * y); return 0;
            case SY_二元_整除:
                if (y == 0) return -3;
                *出 = 值_整数(x / y);
                return 0;
            case SY_二元_取模:
                if (y == 0) return -3;
                *出 = 值_整数(x % y);
                return 0;
            case SY_二元_除: {
                sy_值 f;
                if (y == 0) return -3;
                memset(&f, 0, sizeof f);
                f.标签 = SY_标签_浮点;
                f.数据.浮点 = (double)x / (double)y;
                *出 = f;
                return 0;
            }
            case SY_二元_左移: *出 = 值_整数(x << y); return 0;
            case SY_二元_右移: *出 = 值_整数(x >> y); return 0;
            case SY_二元_按位与: *出 = 值_整数(x & y); return 0;
            case SY_二元_按位或: *出 = 值_整数(x | y); return 0;
            case SY_二元_按位异或: *出 = 值_整数(x ^ y); return 0;
            default: return -2;
        }
    }
    if ((a->标签 == SY_标签_整数 || a->标签 == SY_标签_浮点) &&
        (b->标签 == SY_标签_整数 || b->标签 == SY_标签_浮点)) {
        double xf = a->标签 == SY_标签_整数 ? (double)a->数据.整数 : a->数据.浮点;
        double yf = b->标签 == SY_标签_整数 ? (double)b->数据.整数 : b->数据.浮点;
        sy_值 f;
        memset(&f, 0, sizeof f);
        f.标签 = SY_标签_浮点;
        switch (op) {
            case SY_二元_加: f.数据.浮点 = xf + yf; break;
            case SY_二元_减: f.数据.浮点 = xf - yf; break;
            case SY_二元_乘: f.数据.浮点 = xf * yf; break;
            case SY_二元_除:
                if (yf == 0) return -3;
                f.数据.浮点 = xf / yf; break;
            case SY_二元_整除:
                if (yf == 0) return -3;
                f.数据.浮点 = floor(xf / yf); break;
            case SY_二元_取模:
                if (yf == 0) return -3;
                f.数据.浮点 = fmod(xf, yf); break;
            default: return -2;
        }
        *出 = f;
        return 0;
    }
    if (op == SY_二元_加 && a->标签 == SY_标签_文本 && b->标签 == SY_标签_文本) {
        const char *p = 文本化(*a);
        const char *q = 文本化(*b);
        size_t 长;
        sy_值 s;
        if (!p || !q) return -3;
        长 = strlen(p) + strlen(q) + 1;
        if (文本偏移 + 长 > sizeof 文本池) return -3;
        memcpy(文本池 + 文本偏移, p, strlen(p));
        memcpy(文本池 + 文本偏移 + strlen(p), q, strlen(q) + 1);
        memset(&s, 0, sizeof s);
        s.标签 = SY_标签_文本;
        s.数据.文本 = 文本池 + 文本偏移;
        文本偏移 += 长;
记文本(文本偏移);
        *出 = s;
        return 0;
    }
    return -2;
}

static int 比较(int op, const sy_值 *a, const sy_值 *b, sy_值 *出) {
    int r;
    if (a->标签 == SY_标签_整数 && b->标签 == SY_标签_整数) {
        r = (a->数据.整数 > b->数据.整数) - (a->数据.整数 < b->数据.整数);
    } else if (a->标签 == SY_标签_文本 && b->标签 == SY_标签_文本) {
        r = strcmp(a->数据.文本, b->数据.文本);
    } else if ((a->标签 == SY_标签_整数 || a->标签 == SY_标签_浮点) &&
               (b->标签 == SY_标签_整数 || b->标签 == SY_标签_浮点)) {
        double x = a->标签 == SY_标签_整数 ? (double)a->数据.整数 : a->数据.浮点;
        double y = b->标签 == SY_标签_整数 ? (double)b->数据.整数 : b->数据.浮点;
        r = (x > y) - (x < y);
    } else {
        int 同 = 相等(a, b);
        switch (op) {
            case SY_比较_相等: *出 = 值_布尔(同); return 0;
            case SY_比较_不等: *出 = 值_布尔(!同); return 0;
            case SY_比较_是: *出 = 值_布尔(同); return 0;
            case SY_比较_不是: *出 = 值_布尔(!同); return 0;
            default: return -2;
        }
    }
    switch (op) {
        case SY_比较_相等: *出 = 值_布尔(r == 0); return 0;
        case SY_比较_不等: *出 = 值_布尔(r != 0); return 0;
        case SY_比较_小于: *出 = 值_布尔(r < 0); return 0;
        case SY_比较_小于等于: *出 = 值_布尔(r <= 0); return 0;
        case SY_比较_大于: *出 = 值_布尔(r > 0); return 0;
        case SY_比较_大于等于: *出 = 值_布尔(r >= 0); return 0;
        default: return -2;
    }
}

static uint32_t 名称下标(const sy_程序 *程序, const char *名) {
    uint32_t i;
    for (i = 0; i < 程序->名字数; i++) {
        if (strcmp(程序->名表[i], 名) == 0) return i;
    }
    return (uint32_t)-1;
}

static int 找内建(const char *名) {
    if (strcmp(名, "打印") == 0) return SY_内建_打印;
    if (strcmp(名, "范围") == 0) return SY_内建_范围;
    if (strcmp(名, "长度") == 0) return SY_内建_长度;
    if (strcmp(名, "异常组") == 0) return SY_内建_异常组;
    return -1;
}

int sy_运行(const sy_程序 *程序) {
    uint32_t 指 = 0;
    int 返回码 = 0;

    while (指 < 程序->指令数) {
        unsigned char 码;
        int 参;
        if (有异常) {
            有异常 = 0;
            if (处理器顶 == 0) {
                fprintf(stderr, "未捕获的错误：%s\n", 异常消息 ? 异常消息 : "未知");
                fflush(stdout);
                返回码 = 4;
                goto 结束;
            }
            处理器顶--;
            {
                sy_处理器 处 = 处理器栈[处理器顶];
                栈顶 = 处.栈顶;
                局部基 = 处.局部基;
                帧顶 = 处.帧顶;
                单元偏移 = 处.单元偏移;
                if (处.种类 == 2 &&
                    (处.退出.标签 == SY_标签_绑定方法 || 处.退出.标签 == SY_标签_函数)) {
                    /* `with` 体内抛异常：先调 __退出__(异常类型, 异常值, 空)，
                       返回真则吞掉异常、返回假则继续传播（由末尾的收尾指令判断）。 */
                    const sy_函数 *f;
                    uint32_t 序;
                    int 隐含 = 0;
                    sy_值 隐含值;
                    sy_值 参值[16];
                    int k;
                    unsigned 新基;
                    memset(&隐含值, 0, sizeof 隐含值);
                    if (处.退出.标签 == SY_标签_绑定方法) {
                        序 = 处.退出.数据.绑定.函数序号;
                        隐含 = 1;
                        隐含值 = 值_实例(处.退出.数据.绑定.实例序号);
                    } else {
                        序 = 处.退出.数据.函数.序号;
                    }
                    if (序 >= 程序->函数数) { 报错(程序, (int)指, "__退出__ 序号越界"); 返回码 = 4; goto 结束; }
                    f = &程序->函数表[序];
                    if (f->参数数 != (uint32_t)(隐含 + 3) && f->参数数 != (uint32_t)隐含) {
                        报错(程序, (int)指, "__退出__ 参数个数不匹配");
                        返回码 = 4;
                        goto 结束;
                    }
                    if (帧顶 >= (int)SY_栈深 || 局部基 + (int)f->局部数 > (int)(SY_栈深 * SY_局部深)) {
                        报错(程序, (int)指, "递归过深（__退出__）");
                        返回码 = 3;
                        goto 结束;
                    }
                    if (单元偏移 + f->自由数 + f->单元数 > (unsigned)SY_单元槽) {
                        报错(程序, (int)指, "闭包单元池溢出");
                        返回码 = 5;
                        goto 结束;
                    }
                    恢复目标 = 处.目标;
                    恢复种类 = 异常种类;
                    恢复消息 = 异常消息;
                    有异常 = 0;
                    memset(参值, 0, sizeof 参值);
                    if (隐含) 参值[0] = 隐含值;
                    参值[隐含 + 0] = 值_错误类型(异常种类);
                    参值[隐含 + 1] = 值_错误(异常种类, 异常消息);
                    参值[隐含 + 2] = 值_空();
                    帧栈[帧顶].返回地址 = 程序->指令数 - 1; /* 末尾收尾指令 */
                    帧栈[帧顶].栈基 = 栈顶;
                    帧栈[帧顶].局部基 = 局部基;
                    帧栈[帧顶].局部数 = (int)f->局部数;
                    帧栈[帧顶].类基 = -1;
                    帧栈[帧顶].构造实例 = -1;
                    帧栈[帧顶].使用 = 0;
                    帧顶++;
                    帧栈[帧顶 - 1].局部顶旧 = 局部顶;
                    局部基 = (int)局部顶;
                    局部顶 = (unsigned)(局部基 + (int)f->局部数);
                    for (k = 0; k < (int)f->局部数; k++) 局部空间[局部基 + k] = 值_空();
                    新基 = 单元偏移;
                    帧栈[帧顶 - 1].单元基 = 新基;
                    帧栈[帧顶 - 1].自由数 = f->自由数;
                    帧栈[帧顶 - 1].单元数 = f->单元数;
                    for (k = 0; (uint32_t)k < f->自由数; k++) 单元池[新基 + k] = 值_空();
                    for (k = 0; (uint32_t)k < f->单元数; k++) 单元池[新基 + f->自由数 + k] = 值_空();
                    单元偏移 = 新基 + f->自由数 + f->单元数;
                    for (k = 0; (uint32_t)k < f->参数数 && k < 16; k++) {
                        unsigned short ss = (f->参数槽 && (uint32_t)k < f->参数槽数) ? f->参数槽[k] : 0xFFFFu;
                        if (ss < f->局部数) 局部空间[局部基 + ss] = 参值[k];
                    }
                    指 = f->入口;
                    continue;
                }
                if (栈顶 < (int)SY_栈深) 值栈[栈顶++] = 异常是组 ? 异常值 : 值_错误(异常种类, 异常消息);
                异常是组 = 0;
                指 = 处.目标;
            }
            continue;
        }
        码 = 程序->操作码[指];
        参 = 程序->操作数[指];

        switch (码) {
            case SY_操作_装载常量:
                if ((uint32_t)参 >= 程序->常量数) { 报错(程序, (int)指, "常量下标越界"); 返回码 = 3; goto 结束; }
                if (栈顶 >= (int)SY_栈深) { 报错(程序, (int)指, "值栈溢出"); 返回码 = 3; goto 结束; }
                值栈[栈顶++] = 程序->常量表[参];
                break;
            case SY_操作_装载名称: {
                sy_值 v;
                if ((uint32_t)参 >= 程序->名字数) { 报错(程序, (int)指, "名字下标越界"); 返回码 = 3; goto 结束; }
                v = 全局空间[参];
                if (帧顶 > 0 && 帧栈[帧顶 - 1].类基 >= 0) {
                    int 方 = 找类项(帧栈[帧顶 - 1].类基, (uint32_t)参);
                    if (方 >= 0) v = 类池[帧栈[帧顶 - 1].类基].项[方].值;
                }
                if (v.标签 == SY_标签_空) {
                    int 错号 = 错误种类_按名(程序->名表[参]);
                    int 内建号 = -1;
                    if (错号 >= 0) {
                        v = 值_错误类型((uint32_t)错号);
                    } else {
                        内建号 = 找内建(程序->名表[参]);
                        if (内建号 < 0) { 报错(程序, (int)指, "名字未定义"); 返回码 = 3; goto 结束; }
                        v = 值_内建(内建号);
                    }
                }
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_存储名称:
                if (栈顶 <= 0) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                if (帧顶 > 0 && 帧栈[帧顶 - 1].类基 >= 0) {
                    int 类 = 帧栈[帧顶 - 1].类基;
                    int 方 = 找类项(类, (uint32_t)参);
                    if (方 < 0) {
                        if (类池[类].项数 >= SY_类项数) { 报错(程序, (int)指, "类方法过多"); 返回码 = 5; goto 结束; }
                        方 = (int)类池[类].项数++;
                        类池[类].项[方].名称 = (uint32_t)参;
                    }
                    类池[类].项[方].值 = 值栈[--栈顶];
                    break;
                }
                全局空间[参] = 值栈[--栈顶];
                break;
            case SY_操作_装载全局: {
                sy_值 v = 全局空间[参];
                if (v.标签 == SY_标签_空 && !是命名常量(程序->名表[参], &v)) {
                    int 错号 = 错误种类_按名(程序->名表[参]);
                    int 内建号 = -1;
                    if (错号 >= 0) {
                        v = 值_错误类型((uint32_t)错号);
                    } else {
                        内建号 = 找内建(程序->名表[参]);
                        if (内建号 < 0) { 报错(程序, (int)指, "全局名未定义"); 返回码 = 3; goto 结束; }
                        v = 值_内建(内建号);
                    }
                }
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_存储全局:
                全局空间[参] = 值栈[--栈顶];
                break;
            case SY_操作_装载局部:
                值栈[栈顶++] = 局部空间[局部基 + 参];
                break;
            case SY_操作_存储局部:
                局部空间[局部基 + 参] = 值栈[--栈顶];
                break;
            case SY_操作_弹出值:
                /* 与桌面虚拟机一致：弹出到本帧栈底为止，不越过调用者的值。
                   编译器「退出转移」会按编译期深度多弹，桌面每帧一个独立栈，
                   这里用帧基模拟同样的边界。 */
                if (栈顶 > (帧顶 ? 帧栈[帧顶 - 1].栈基 : 0)) 栈顶--;
                break;
            case SY_操作_复制栈顶:
                值栈[栈顶] = 值栈[栈顶 - 1];
                栈顶++;
                break;
            case SY_操作_二元运算: {
                sy_值 a, b, 出;
                int r;
                if (栈顶 < 2) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                b = 值栈[--栈顶];
                a = 值栈[--栈顶];
                r = 运算(参, &a, &b, &出);
                if (r == -3) { 抛出错误(SY_错_零除, "除以零"); break; }
                if (r == -1) { 报错(程序, (int)指, "除零"); 返回码 = 4; goto 结束; }
                if (r < 0) { 报错(程序, (int)指, "不支持的操作数类型"); 返回码 = 4; goto 结束; }
                值栈[栈顶++] = 出;
                break;
            }
            case SY_操作_一元运算: {
                sy_值 a, 出;
                a = 值栈[--栈顶];
                if (a.标签 != SY_标签_整数) { 报错(程序, (int)指, "一元运算仅支持整数"); 返回码 = 4; goto 结束; }
                switch (参) {
                    case SY_一元_非: 出 = 值_布尔(假值(&a)); break;
                    case SY_一元_正: 出 = a; break;
                    case SY_一元_负: 出 = 值_整数(-a.数据.整数); break;
                    case SY_一元_按位取反: 出 = 值_整数(~a.数据.整数); break;
                    default: 出 = 值_空(); break;
                }
                值栈[栈顶++] = 出;
                break;
            }
            case SY_操作_比较: {
                sy_值 a, b, 出;
                int r;
                b = 值栈[--栈顶];
                a = 值栈[--栈顶];
                r = 比较(参, &a, &b, &出);
                if (r < 0) { 报错(程序, (int)指, "不支持的比较"); 返回码 = 4; goto 结束; }
                值栈[栈顶++] = 出;
                break;
            }
            case SY_操作_跳转:
                指 = (uint32_t)参;
                continue;
            case SY_操作_弹出并假跳转: {
                sy_值 v = 值栈[--栈顶];
                if (假值(&v)) { 指 = (uint32_t)参; continue; }
                break;
            }
            case SY_操作_弹出并真跳转: {
                sy_值 v = 值栈[--栈顶];
                if (!假值(&v)) { 指 = (uint32_t)参; continue; }
                break;
            }
            case SY_操作_调用: {
                int 参数量 = 参;
                sy_值 被调 = 值栈[栈顶 - 1 - 参数量];
                if (被调.标签 == SY_标签_函数 || 被调.标签 == SY_标签_绑定方法 ||
                    被调.标签 == SY_标签_类) {
                    const sy_函数 *f;
                    int 基;
                    uint32_t 序号 = 0;
                    uint32_t 捕获基 = 0, 捕获数 = 0;
                    int 隐含 = 0;
                    int 构造 = -1;
                    sy_值 隐含值;
                    memset(&隐含值, 0, sizeof 隐含值);
                    if (被调.标签 == SY_标签_函数) {
                        序号 = 被调.数据.函数.序号;
                        捕获基 = 被调.数据.函数.捕获基;
                        捕获数 = 被调.数据.函数.捕获数;
                    }
                    else if (被调.标签 == SY_标签_绑定方法) {
                        序号 = 被调.数据.绑定.函数序号;
                        隐含 = 1;
                        隐含值 = 值_实例(被调.数据.绑定.实例序号);
                    }
                    else {
                        int 类 = (int)被调.数据.类.序号;
                        int 方;
                        if (类 < 0 || (unsigned)类 >= 类数) { 报错(程序, (int)指, "类序号越界"); 返回码 = 4; goto 结束; }
                        if (实例数 >= SY_实例槽) { 报错(程序, (int)指, "实例池溢出"); 返回码 = 5; goto 结束; }
                        构造 = (int)实例数++;
                        实例池[构造].类 = (uint32_t)类;
                        实例池[构造].属性数 = 0;
                        方 = 找类项(类, 名称下标(程序, "__初始化__"));
                        if (方 < 0) {
                            栈顶 = 栈顶 - 1 - 参数量;
                            值栈[栈顶++] = 值_实例((uint32_t)构造);
                            break;
                        }
                        if (类池[类].项[方].值.标签 != SY_标签_函数) { 报错(程序, (int)指, "构造方法不是函数"); 返回码 = 4; goto 结束; }
                        序号 = 类池[类].项[方].值.数据.函数.序号;
                        隐含 = 1;
                        隐含值 = 值_实例((uint32_t)构造);
                    }
                    if (序号 >= 程序->函数数) {
                        报错(程序, (int)指, "函数序号越界"); 返回码 = 4; goto 结束;
                    }
                    f = &程序->函数表[序号];
                    if (参数量 + 隐含 != (int)f->参数数) {
                        报错(程序, (int)指, "参数个数不匹配"); 返回码 = 4; goto 结束;
                    }
                    if (帧顶 >= (int)SY_栈深 || 局部基 + (int)f->局部数 > (int)(SY_栈深 * SY_局部深)) {
                        报错(程序, (int)指, "递归过深（超过 SY_栈深 帧）"); 返回码 = 3; goto 结束;
                    }
                    if (单元偏移 + f->自由数 + f->单元数 > (unsigned)SY_单元槽) {
                        报错(程序, (int)指, "闭包单元池溢出"); 返回码 = 5; goto 结束;
                    }
                    基 = 栈顶 - 1 - 参数量;
                    帧栈[帧顶].返回地址 = 指 + 1;
                    帧栈[帧顶].栈基 = 基;
                    帧栈[帧顶].局部基 = 局部基;
                    帧栈[帧顶].局部数 = (int)f->局部数;
                    帧栈[帧顶].类基 = -1;
                    帧栈[帧顶].构造实例 = 构造;
                    帧顶++;
                    帧栈[帧顶 - 1].局部顶旧 = 局部顶;
                    局部基 = (int)局部顶;
                    局部顶 = (unsigned)(局部基 + (int)f->局部数);
                    {
                        sy_值 参值[16];
                        unsigned 新基 = 单元偏移;
                        int k;
                        if ((int)f->参数数 > 16) { 报错(程序, (int)指, "参数过多"); 返回码 = 4; goto 结束; }
                        for (k = 0; k < (int)f->局部数; k++) 局部空间[局部基 + k] = 值_空();
                        memset(参值, 0, sizeof 参值);
                        if (隐含) 参值[0] = 隐含值;
                        for (k = 0; k < 参数量; k++) 参值[隐含 + k] = 值栈[基 + 1 + k];
                        /* 形参按「参数名表顺序 → 局部槽位」落位：编译器按变量名表分配槽，
                           和方法参数名的书写顺序不一定一致（例如 自身/增量 会被倒序分配）。 */
                        for (k = 0; k < (int)f->参数数; k++) {
                            unsigned short s = (f->参数槽 && (uint32_t)k < f->参数槽数) ? f->参数槽[k] : 0xFFFFu;
                            if (s < f->局部数) 局部空间[局部基 + s] = 参值[k];
                        }
                        /* 帧单元数组：[自由变量..., 闭包单元...] */
                        帧栈[帧顶 - 1].单元基 = 新基;
                        帧栈[帧顶 - 1].自由数 = f->自由数;
                        帧栈[帧顶 - 1].单元数 = f->单元数;
                        for (k = 0; (uint32_t)k < f->自由数; k++) {
                            单元池[新基 + k] = ((uint32_t)k < 捕获数) ? 单元池[捕获基 + k] : 值_空();
                        }
                        for (k = 0; (uint32_t)k < f->单元数; k++) {
                            单元池[新基 + f->自由数 + k] = 值_空();
                        }
                        单元偏移 = 新基 + f->自由数 + f->单元数;
                        /* 被内层捕获的形参直接写进单元槽（桌面语义）。 */
                        for (k = 0; f->参数单元 && (uint32_t)k < f->参数单元数 && k < (int)f->参数数; k++) {
                            if (f->参数单元[k] != 0) {
                                单元池[新基 + f->自由数 + f->参数单元[k] - 1] = 参值[k];
                            }
                        }
                    }
                    栈顶 = 基;
                    指 = f->入口;
                    continue;
                }
                /* 内置错误类型当构造器用：值错误("坏") → 错误值（消息取最后一个文本实参）。 */
                if (被调.标签 == SY_标签_错误类型) {
                    const char *消息 = "";
                    if (参数量 > 0) {
                        sy_值 末 = 值栈[栈顶 - 1];
                        if (末.标签 == SY_标签_文本) 消息 = 末.数据.文本;
                    }
                    栈顶 -= 参数量 + 1;
                    值栈[栈顶++] = 值_错误(被调.数据.错误类型.种类, 消息);
                    break;
                }
                if (被调.标签 != SY_标签_内建) { 报错(程序, (int)指, "不能调用该对象"); 返回码 = 4; goto 结束; }
                switch (被调.数据.内建) {
                    case SY_内建_打印: {
                        int i;
                        for (i = 0; i < 参数量; i++) {
                            if (i) fputc(' ', stdout);
                            sy_打印值(&值栈[栈顶 - 参数量 + i]);
                        }
                        fputc('\n', stdout);
                        栈顶 -= 参数量 + 1;
                        值栈[栈顶++] = 值_空();
                        break;
                    }
                    case SY_内建_范围: {
                        sy_值 开始 = 值_整数(0), 结束;
                        int 起 = 栈顶 - 参数量;
                        if (参数量 < 1 || 参数量 > 2) { 报错(程序, (int)指, "范围参数个数"); 返回码 = 4; goto 结束; }
                        if (参数量 == 2) 开始 = 值栈[起];
                        结束 = 值栈[栈顶 - 1];
                        if (开始.标签 != SY_标签_整数 || 结束.标签 != SY_标签_整数) {
                            报错(程序, (int)指, "范围仅支持整数"); 返回码 = 4; goto 结束;
                        }
                        栈顶 -= 参数量 + 1;
                        {
                            sy_值 v;
                            memset(&v, 0, sizeof v);
                            v.标签 = SY_标签_迭代器;
                            v.数据.迭代器.当前值 = 开始.数据.整数;
                            v.数据.迭代器.结束 = 结束.数据.整数;
                            v.数据.迭代器.步长 = 1;
                            v.数据.迭代器.元素 = NULL;
                            值栈[栈顶++] = v;
                        }
                        break;
                    }
                    case SY_内建_长度: {
                        sy_值 x = 值栈[栈顶 - 1];
                        long long 长;
                        if (x.标签 == SY_标签_文本) {
                            const unsigned char *p = (const unsigned char *)x.数据.文本;
                            长 = 0;
                            while (*p) {
                                if ((*p & 0xC0) != 0x80) 长++;
                                p++;
                            }
                        }
                        else if (x.标签 == SY_标签_元组) 长 = (long long)x.数据.元组.个数;
                        else if (x.标签 == SY_标签_列表) 长 = (long long)x.数据.列表.个数;
                        else { 报错(程序, (int)指, "长度不支持该类型"); 返回码 = 4; goto 结束; }
                        栈顶 -= 参数量 + 1;
                        值栈[栈顶++] = 值_整数(长);
                        break;
                    }
                    case SY_内建_异常组: {
                        sy_值 消息值, 表值, v;
                        if (参数量 != 2) { 报错(程序, (int)指, "异常组参数个数"); 返回码 = 4; goto 结束; }
                        消息值 = 值栈[栈顶 - 2];
                        表值 = 值栈[栈顶 - 1];
                        if (表值.标签 != SY_标签_列表) { 报错(程序, (int)指, "异常组第二参必须是列表"); 返回码 = 4; goto 结束; }
                        (void)消息值;
                        v = 值_异常组(表值.数据.列表.元素, 表值.数据.列表.个数);
                        栈顶 -= 参数量 + 1;
                        值栈[栈顶++] = v;
                        break;
                    }
                    default:
                        报错(程序, (int)指, "未知内建函数"); 返回码 = 4; goto 结束;
                }
                break;
            }
            case SY_操作_返回: {
                sy_值 v = 值栈[--栈顶];
                if (帧顶 == 0) {
                    (void)v;
                    goto 结束;
                }
                帧顶--;
                单元偏移 = 帧栈[帧顶].单元基;
                局部基 = 帧栈[帧顶].局部基;
                局部顶 = 帧栈[帧顶].局部顶旧;
                栈顶 = 帧栈[帧顶].栈基;
                if (帧栈[帧顶].构造实例 >= 0) {
                    v = 值_实例((uint32_t)帧栈[帧顶].构造实例);
                } else if (帧栈[帧顶].类基 >= 0) {
                    v = 值_类((uint32_t)帧栈[帧顶].类基);
                }
                值栈[栈顶++] = v;
                if (帧栈[帧顶].使用 == 1) {
                    值栈[栈顶++] = 待用退出;
                } else if (帧栈[帧顶].使用 == 2) {
                    栈顶--;
                }
                指 = 帧栈[帧顶].返回地址;
                continue;
            }
            case SY_操作_构建文本: {
                int n = 参;
                int 起 = 栈顶 - n;
                size_t 长 = 0;
                int i;
                sy_值 s;
                for (i = 0; i < n; i++) {
                    char 缓[64];
                    长 += strlen(短文本(值栈[起 + i], 缓, sizeof 缓));
                }
                if (文本偏移 + 长 + 1 > sizeof 文本池) { 报错(程序, (int)指, "文本池溢出"); 返回码 = 5; goto 结束; }
                {
                    char *目 = 文本池 + 文本偏移;
                    for (i = 0; i < n; i++) {
                        char 缓[64];
                        const char *p = 短文本(值栈[起 + i], 缓, sizeof 缓);
                        memcpy(目, p, strlen(p));
                        目 += strlen(p);
                    }
                    *目 = '\0';
                    memset(&s, 0, sizeof s);
                    s.标签 = SY_标签_文本;
                    s.数据.文本 = 文本池 + 文本偏移;
                    文本偏移 += 长 + 1;
记文本(文本偏移);
                }
                栈顶 = 起;
                值栈[栈顶++] = s;
                break;
            }
            case SY_操作_格式化值: {
                sy_值 规范;
                sy_值 v;
                const char *p;
                规范 = 值栈[--栈顶]; /* 栈顶是格式说明文本，M1 忽略其内容 */
                v = 值栈[--栈顶];
                (void)规范;
                p = 文本化(v);
                sy_值 s;
                if (!p) { 报错(程序, (int)指, "文本池溢出"); 返回码 = 5; goto 结束; }
                memset(&s, 0, sizeof s);
                s.标签 = SY_标签_文本;
                s.数据.文本 = p;
                值栈[栈顶++] = s;
                break;
            }
            case SY_操作_取迭代器: {
                sy_值 x = 值栈[--栈顶];
                sy_值 it;
                memset(&it, 0, sizeof it);
                it.标签 = SY_标签_迭代器;
                if (x.标签 == SY_标签_迭代器) {
                    it = x;
                } else if (x.标签 == SY_标签_元组) {
                    it.数据.迭代器.元素 = x.数据.元组.元素;
                    it.数据.迭代器.个数 = x.数据.元组.个数;
                    it.数据.迭代器.下标 = 0;
                } else if (x.标签 == SY_标签_列表) {
                    it.数据.迭代器.元素 = x.数据.列表.元素;
                    it.数据.迭代器.个数 = x.数据.列表.个数;
                    it.数据.迭代器.下标 = 0;
                } else if (x.标签 == SY_标签_文本) {
                    it.数据.迭代器.文本 = x.数据.文本;
                    it.数据.迭代器.下标 = 0; /* 字节偏移 */
                } else {
                    报错(程序, (int)指, "该类型不可迭代"); 返回码 = 4; goto 结束;
                }
                值栈[栈顶++] = it;
                break;
            }
            case SY_操作_循环迭代: {
                sy_值 *it = &值栈[栈顶 - 1];
                int 有 = 0;
                if (it->标签 != SY_标签_迭代器) { 报错(程序, (int)指, "迭代栈顶不是迭代器"); 返回码 = 4; goto 结束; }
                if (it->数据.迭代器.文本) {
                    const unsigned char *源 = (const unsigned char *)it->数据.迭代器.文本;
                    size_t 长 = strlen((const char *)源);
                    size_t 起 = it->数据.迭代器.下标;
                    if (起 < 长) {
                        size_t 宽 = 1;
                        char *目;
                        sy_值 字;
                        unsigned char c = 源[起];
                        if ((c & 0xF8) == 0xF0) 宽 = 4;
                        else if ((c & 0xF0) == 0xE0) 宽 = 3;
                        else if ((c & 0xE0) == 0xC0) 宽 = 2;
                        if (起 + 宽 > 长) 宽 = 1;
                        if (文本偏移 + 宽 + 1 > sizeof 文本池) {
                            报错(程序, (int)指, "文本池溢出"); 返回码 = 5; goto 结束;
                        }
                        目 = 文本池 + 文本偏移;
                        memcpy(目, 源 + 起, 宽);
                        目[宽] = '\0';
                        文本偏移 += 宽 + 1;
记文本(文本偏移);
                        it->数据.迭代器.下标 = 起 + 宽;
                        memset(&字, 0, sizeof 字);
                        字.标签 = SY_标签_文本;
                        字.数据.文本 = 目;
                        值栈[栈顶++] = 字;
                        有 = 1;
                    }
                } else if (it->数据.迭代器.元素) {
                    if (it->数据.迭代器.下标 < it->数据.迭代器.个数) {
                        值栈[栈顶++] = it->数据.迭代器.元素[it->数据.迭代器.下标++];
                        有 = 1;
                    }
                } else if (it->数据.迭代器.步长 > 0
                               ? it->数据.迭代器.当前值 < it->数据.迭代器.结束
                               : it->数据.迭代器.当前值 > it->数据.迭代器.结束) {
                    值栈[栈顶++] = 值_整数(it->数据.迭代器.当前值);
                    it->数据.迭代器.当前值 += it->数据.迭代器.步长;
                    有 = 1;
                }
                if (!有) {
                    栈顶--;
                    指 = (uint32_t)参;
                    continue;
                }
                break;
            }
            case SY_操作_构建元组: {
                int n = 参;
                int 起 = 栈顶 - n;
                sy_值 v;
                /* M1：元组只允许常量元素（导出器已把常量元组放进常量池），
                   运行时构造元组指向值栈会失效，这里只支持 n==0。 */
                if (n != 0) { 报错(程序, (int)指, "M1 暂不支持运行时构造元组"); 返回码 = 4; goto 结束; }
                memset(&v, 0, sizeof v);
                v.标签 = SY_标签_元组;
                v.数据.元组.元素 = NULL;
                v.数据.元组.个数 = 0;
                栈顶 = 起;
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_构建列表: {
                int n = 参;
                int 起 = 栈顶 - n;
                sy_值 v;
                if (n < 0 || 起 < 0) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                if (列表偏移 + (unsigned)n > SY_列表槽) {
                    报错(程序, (int)指, "列表池溢出"); 返回码 = 5; goto 结束;
                }
                memcpy(列表池 + 列表偏移, 值栈 + 起, sizeof(sy_值) * (size_t)n);
                v = 值_列表((n > 0) ? 列表池 + 列表偏移 : NULL, (uint32_t)n);
                列表偏移 += (unsigned)n;
记列表(列表偏移);
                栈顶 = 起;
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_取项: {
                sy_值 下标值 = 值栈[--栈顶];
                sy_值 容器 = 值栈[--栈顶];
                sy_值 出;
                long long 位置;
                if (下标值.标签 != SY_标签_整数) { 抛出错误(SY_错_类型, "下标必须是整数"); break; }
                位置 = 下标值.数据.整数;
                if (容器.标签 == SY_标签_文本) {
                    const unsigned char *p = (const unsigned char *)容器.数据.文本;
                    size_t 长 = strlen((const char *)p);
                    size_t 起 = 0;
                    long long 剩余 = 位置;
                    int 计数 = 0;
                    if (位置 < 0) {
                        int 码位 = 0;
                        size_t q;
                        for (q = 0; q < 长; q++) if ((p[q] & 0xC0) != 0x80) 码位++;
                        剩余 = 位置 + 码位;
                    }
                    while (起 < 长 && 计数 < 剩余) {
                        起 += (p[起] & 0xF8) == 0xF0 ? 4 : (p[起] & 0xF0) == 0xE0 ? 3 : (p[起] & 0xE0) == 0xC0 ? 2 : 1;
                        计数++;
                    }
                    if (起 >= 长 || 剩余 < 0) { 抛出错误(SY_错_索引, "下标越界"); break; }
                    {
                        size_t 宽 = (p[起] & 0xF8) == 0xF0 ? 4 : (p[起] & 0xF0) == 0xE0 ? 3 : (p[起] & 0xE0) == 0xC0 ? 2 : 1;
                        char *目;
                        if (文本偏移 + 宽 + 1 > sizeof 文本池) { 报错(程序, (int)指, "文本池溢出"); 返回码 = 5; goto 结束; }
                        目 = 文本池 + 文本偏移;
                        memcpy(目, p + 起, 宽);
                        目[宽] = '\0';
                        文本偏移 += 宽 + 1;
记文本(文本偏移);
                        memset(&出, 0, sizeof 出);
                        出.标签 = SY_标签_文本;
                        出.数据.文本 = 目;
                    }
                } else if (容器.标签 == SY_标签_列表 || 容器.标签 == SY_标签_元组) {
                    uint32_t 个数 = 容器.标签 == SY_标签_列表 ? 容器.数据.列表.个数 : 容器.数据.元组.个数;
                    sy_值 *元素 = 容器.标签 == SY_标签_列表 ? 容器.数据.列表.元素 : (sy_值 *)容器.数据.元组.元素;
                    long long i = 位置;
                    if (i < 0) i += (long long)个数;
                    if (i < 0 || i >= (long long)个数) { 抛出错误(SY_错_索引, "下标越界"); break; }
                    出 = 元素[i];
                } else {
                    抛出错误(SY_错_类型, "该类型不支持下标"); break;
                }
                值栈[栈顶++] = 出;
                break;
            }
            case SY_操作_旋转三: {
                sy_值 a;
                if (栈顶 < 3) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                a = 值栈[栈顶 - 3];
                值栈[栈顶 - 3] = 值栈[栈顶 - 2];
                值栈[栈顶 - 2] = 值栈[栈顶 - 1];
                值栈[栈顶 - 1] = a;
                break;
            }
            case SY_操作_设项: {
                sy_值 值 = 值栈[--栈顶];
                sy_值 下标值 = 值栈[--栈顶];
                sy_值 容器 = 值栈[--栈顶];
                long long i;
                if (容器.标签 != SY_标签_列表) { 抛出错误(SY_错_类型, "只有列表支持下标赋值"); break; }
                if (下标值.标签 != SY_标签_整数) { 抛出错误(SY_错_类型, "下标必须是整数"); break; }
                i = 下标值.数据.整数;
                if (i < 0) i += (long long)容器.数据.列表.个数;
                if (i < 0 || i >= (long long)容器.数据.列表.个数) { 抛出错误(SY_错_索引, "下标越界"); break; }
                容器.数据.列表.元素[i] = 值;
                break;
            }
            case SY_操作_创建函数: {
                const sy_函数 *f;
                unsigned 新基;
                uint32_t k;
                unsigned 源基;
                if ((uint32_t)参 >= 程序->函数数) {
                    报错(程序, (int)指, "函数序号越界"); 返回码 = 4; goto 结束;
                }
                f = &程序->函数表[参];
                if (单元偏移 + f->捕获数 > (unsigned)SY_单元槽) {
                    报错(程序, (int)指, "闭包单元池溢出"); 返回码 = 5; goto 结束;
                }
                /* 从创建者帧的单元数组里按捕获表拷贝当前值（M3 只读闭包）。 */
                源基 = 帧顶 ? 帧栈[帧顶 - 1].单元基 : 0;
                新基 = 单元偏移;
                for (k = 0; k < f->捕获数; k++) {
                    unsigned 下标 = f->捕获表 ? f->捕获表[k] : 0;
                    单元池[新基 + k] = 单元池[源基 + 下标];
                }
                单元偏移 = 新基 + f->捕获数;
                值栈[栈顶++] = 值_函数((uint32_t)参, 新基, f->捕获数);
                break;
            }
            case SY_操作_装载单元: {
                sy_帧 *帧 = &帧栈[帧顶 - 1];
                值栈[栈顶++] = 单元池[帧->单元基 + 帧->自由数 + (unsigned)参];
                break;
            }
            case SY_操作_存储单元: {
                sy_帧 *帧 = &帧栈[帧顶 - 1];
                单元池[帧->单元基 + 帧->自由数 + (unsigned)参] = 值栈[--栈顶];
                break;
            }
            case SY_操作_装载自由: {
                sy_帧 *帧 = &帧栈[帧顶 - 1];
                值栈[栈顶++] = 单元池[帧->单元基 + (unsigned)参];
                break;
            }
            case SY_操作_存储自由: {
                sy_帧 *帧 = &帧栈[帧顶 - 1];
                单元池[帧->单元基 + (unsigned)参] = 值栈[--栈顶];
                break;
            }
                break;
            case SY_操作_建立使用: {
                sy_值 上下文 = 值栈[--栈顶];
                sy_值 进入;
                sy_值 退出;
                int 有进入 = 0;
                uint32_t 名进入 = 名称下标(程序, "__进入__");
                uint32_t 名退出 = 名称下标(程序, "__退出__");
                memset(&退出, 0, sizeof 退出);
                退出.标签 = SY_标签_空;
                if (名进入 != (uint32_t)-1 && 取属性(程序, 上下文, 名进入, &进入)) 有进入 = 1;
                if (名退出 != (uint32_t)-1) (void)取属性(程序, 上下文, 名退出, &退出);
                if (退出顶 < (unsigned)SY_栈深) 退出栈[退出顶++] = 退出;
                if (!有进入 || 进入.标签 != SY_标签_绑定方法) {
                    值栈[栈顶++] = 上下文;
                    值栈[栈顶++] = 退出;
                    break;
                }
                {
                    uint32_t 序 = 进入.数据.绑定.函数序号;
                    sy_帧 *fr;
                    if (帧顶 >= SY_栈深) { 报错(程序, (int)指, "递归过深（超过 SY_栈深 帧）"); 返回码 = 4; goto 结束; }
                    if (局部基 + 1 > SY_栈深 * SY_局部深) { 报错(程序, (int)指, "局部空间溢出"); 返回码 = 5; goto 结束; }
                    fr = &帧栈[帧顶++];
                    fr->返回地址 = 指 + 1;
                    fr->栈基 = 栈顶;
                    fr->局部基 = 局部基;
                    fr->局部数 = 1;
                    fr->单元基 = 单元偏移;
                    fr->自由数 = 0;
                    fr->单元数 = 1;
                    fr->构造实例 = -1;
                    fr->类基 = -1;
                    fr->使用 = 1;
                    待用退出 = 退出;
                    fr->局部顶旧 = 局部顶;
                    局部基 = (int)局部顶;
                    局部顶 = (unsigned)(局部基 + 1);
                    局部空间[局部基] = 值_实例(进入.数据.绑定.实例序号);
                    指 = 程序->函数表[序].入口;
                }
                continue;
            }
            case SY_操作_使用退出返回: {
                sy_值 v = 值栈[--栈顶];
                if (有异常) break; /* __退出__ 自己又抛了异常：让它继续传播 */
                if (值真(&v)) {
                    有异常 = 0;
                    指 = 恢复目标 > 0 ? 恢复目标 - 1 : 0;
                } else {
                    有异常 = 1;
                    异常种类 = 恢复种类;
                    异常消息 = 恢复消息;
                    指 = 恢复目标 > 0 ? 恢复目标 - 1 : 0;
                }
                break;
            }
            case SY_操作_结束使用: {
                int 槽 = 参;
                sy_值 退出 = (退出顶 > 0) ? 退出栈[--退出顶] : 局部空间[局部基 + 槽];
                if (退出.标签 == SY_标签_绑定方法 || 退出.标签 == SY_标签_函数) {
                    uint32_t 序;
                    sy_值 隐含;
                    int 隐含数 = 0;
                    int 局部数;
                    int i;
                    sy_帧 *fr;
                    if (退出.标签 == SY_标签_绑定方法) {
                        序 = 退出.数据.绑定.函数序号;
                        隐含 = 值_实例(退出.数据.绑定.实例序号);
                        隐含数 = 1;
                    } else {
                        序 = 退出.数据.函数.序号;
                        memset(&隐含, 0, sizeof 隐含);
                        隐含.标签 = SY_标签_空;
                    }
                    局部数 = (int)程序->函数表[序].局部数;
                    if (局部数 < 隐含数 + 3) 局部数 = 隐含数 + 3;
                    if (帧顶 >= SY_栈深 || 局部基 + 局部数 > SY_栈深 * SY_局部深) {
                        报错(程序, (int)指, "递归过深（调用 __退出__）");
                        返回码 = 4;
                        goto 结束;
                    }
                    fr = &帧栈[帧顶++];
                    fr->返回地址 = 指 + 1;
                    fr->栈基 = 栈顶;
                    fr->局部基 = 局部基;
                    fr->局部数 = 局部数;
                    fr->单元基 = 单元偏移;
                    fr->自由数 = 0;
                    fr->单元数 = 局部数;
                    fr->构造实例 = -1;
                    fr->类基 = -1;
                    fr->使用 = 2;
                    if (隐含数) 局部空间[局部基] = 隐含;
                    for (i = 0; i < 3; i++) {
                        memset(&局部空间[局部基 + 隐含数 + i], 0, sizeof(sy_值));
                        局部空间[局部基 + 隐含数 + i].标签 = SY_标签_空;
                    }
                    fr->局部顶旧 = 局部顶;
                    局部基 = (int)局部顶;
                    局部顶 = (unsigned)(局部基 + 局部数);
                    {
                        int k;
                        for (k = 0; k < 局部数; k++) 局部空间[局部基 + k] = 值_空();
                    }
                    {
                        int k;
                        sy_值 参值[16];
                        memset(参值, 0, sizeof 参值);
                        if (隐含数) 参值[0] = 隐含;
                        for (k = 0; k < (int)程序->函数表[序].参数数 && k < 16; k++) {
                            unsigned short ss = (程序->函数表[序].参数槽 &&
                                                 (uint32_t)k < 程序->函数表[序].参数槽数)
                                                    ? 程序->函数表[序].参数槽[k] : 0xFFFFu;
                            if (ss < 程序->函数表[序].局部数) 局部空间[局部基 + ss] = 参值[k];
                        }
                    }
                    指 = 程序->函数表[序].入口;
                    continue;
                }
                break;
            }
            case SY_操作_装载属性: {
                sy_值 *容器 = &值栈[栈顶 - 1];
                if (容器->标签 == SY_标签_实例) {
                    int 实 = (int)容器->数据.实例.序号;
                    int 方 = 找实例项(实, (uint32_t)参);
                    if (方 >= 0) {
                        *容器 = 实例池[实].项[方].值;
                        break;
                    }
                    {
                        int 类 = (int)实例池[实].类;
                        int 方2 = 找类项(类, (uint32_t)参);
                        if (方2 >= 0) {
                            sy_值 fv = 类池[类].项[方2].值;
                            if (fv.标签 == SY_标签_函数) {
                                *容器 = 值_绑定方法(fv.数据.函数.序号, (uint32_t)实);
                            } else {
                                *容器 = fv;
                            }
                            break;
                        }
                    }
                    报错(程序, (int)指, "实例没有该属性");
                    返回码 = 4;
                    goto 结束;
                }
                if (容器->标签 == SY_标签_类) {
                    int 类 = (int)容器->数据.类.序号;
                    int 方 = 找类项(类, (uint32_t)参);
                    if (方 >= 0) {
                        *容器 = 类池[类].项[方].值;
                        break;
                    }
                    报错(程序, (int)指, "类没有该属性");
                    返回码 = 4;
                    goto 结束;
                }
                if (容器->标签 == SY_标签_模块 && (uint32_t)参 < 程序->名字数 &&
                    容器->数据.模块.序号 < 程序->模块数) {
                    const sy_模块 *m = &程序->模块表[容器->数据.模块.序号];
                    const char *名 = 程序->名表[参];
                    uint32_t i;
                    int 命中 = 0;
                    for (i = 0; i < m->项数; i++) {
                        if (strcmp(m->项[i].名称, 名) == 0) {
                            *容器 = 值_函数(m->项[i].函数序号, 0, 0);
                            命中 = 1;
                            break;
                        }
                    }
                    if (命中) break;
                    报错(程序, (int)指, "模块没有该属性");
                    返回码 = 4;
                    goto 结束;
                }
                报错(程序, (int)指, "对象没有该属性");
                返回码 = 4;
                goto 结束;
            }
            case SY_操作_存储属性: {
                sy_值 值;
                sy_值 对象;
                int 实, 方;
                if (栈顶 < 2) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                值 = 值栈[--栈顶];
                对象 = 值栈[--栈顶];
                if (对象.标签 != SY_标签_实例) { 报错(程序, (int)指, "只能给实例设置属性"); 返回码 = 4; goto 结束; }
                实 = (int)对象.数据.实例.序号;
                方 = 找实例项(实, (uint32_t)参);
                if (方 < 0) {
                    if (实例池[实].属性数 >= SY_实例属性数) { 报错(程序, (int)指, "实例属性过多"); 返回码 = 5; goto 结束; }
                    方 = (int)实例池[实].属性数++;
                    实例池[实].项[方].名称 = (uint32_t)参;
                }
                实例池[实].项[方].值 = 值;
                break;
            }
            case SY_操作_交换: {
                sy_值 甲, 乙;
                if (栈顶 < 2) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                甲 = 值栈[栈顶 - 1];
                乙 = 值栈[栈顶 - 2];
                值栈[栈顶 - 1] = 乙;
                值栈[栈顶 - 2] = 甲;
                break;
            }
            case SY_操作_创建类: {
                uint32_t id = (uint32_t)参;
                const sy_函数 *f;
                int i;
                int 槽;
                if (id == 0 || id > 程序->函数数) { 报错(程序, (int)指, "类体序号越界"); 返回码 = 4; goto 结束; }
                if (类数 >= SY_类槽) { 报错(程序, (int)指, "类池溢出"); 返回码 = 5; goto 结束; }
                f = &程序->函数表[id - 1];
                if (帧顶 >= (int)SY_栈深 || 局部基 + (int)f->局部数 > (int)(SY_栈深 * SY_局部深)) {
                    报错(程序, (int)指, "递归过深（超过 SY_栈深 帧）"); 返回码 = 3; goto 结束;
                }
                槽 = (int)类数++;
                类池[槽].项数 = 0;
                帧栈[帧顶].返回地址 = 指 + 1;
                帧栈[帧顶].栈基 = 栈顶;
                帧栈[帧顶].局部基 = 局部基;
                帧栈[帧顶].局部数 = (int)f->局部数;
                帧栈[帧顶].类基 = 槽;
                帧栈[帧顶].构造实例 = -1;
                帧栈[帧顶].单元基 = 单元偏移;
                帧栈[帧顶].自由数 = 0;
                帧栈[帧顶].单元数 = 0;
                帧顶++;
                局部基 += (int)f->局部数;
                for (i = 0; i < (int)f->局部数; i++) 局部空间[局部基 + i] = 值_空();
                指 = f->入口;
                continue;
            }
            case SY_操作_导入: {
                sy_值 v;
                if ((uint32_t)参 >= 程序->模块数) { 报错(程序, (int)指, "模块下标越界"); 返回码 = 4; goto 结束; }
                memset(&v, 0, sizeof v);
                v.标签 = SY_标签_模块;
                v.数据.模块.序号 = (uint32_t)参;
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_压入处理器:
                if (处理器顶 >= SY_处理器深) { 报错(程序, (int)指, "处理器栈溢出"); 返回码 = 5; goto 结束; }
                处理器栈[处理器顶].目标 = (uint32_t)(参 & 0xFFFFFF);
                处理器栈[处理器顶].种类 = (参 >> 30) & 3;
                memset(&处理器栈[处理器顶].退出, 0, sizeof(sy_值));
                处理器栈[处理器顶].退出.标签 = SY_标签_空;
                if (处理器栈[处理器顶].种类 == 2) {
                    int 槽 = (参 >> 24) & 0x3F;
                    if (局部基 + 槽 < (int)(SY_栈深 * SY_局部深)) {
                        处理器栈[处理器顶].退出 = 局部空间[局部基 + 槽];
                    }
                }
                处理器栈[处理器顶].栈顶 = 栈顶;
                处理器栈[处理器顶].局部基 = 局部基;
                处理器栈[处理器顶].帧顶 = 帧顶;
                处理器栈[处理器顶].单元偏移 = 单元偏移;
                处理器顶++;
                break;
            case SY_操作_弹出处理器:
                if (处理器顶 > 0) 处理器顶--;
                break;
            case SY_操作_异常分派: {
                int 模式, 目标, 失败目标, 绑定;
                sy_值 类型, 异常;
                int 匹配 = 0;
                if (参 < 0 || (uint32_t)(参 * 4 + 3) >= 程序->异常项数 * 4) { 报错(程序, (int)指, "异常表下标越界"); 返回码 = 4; goto 结束; }
                模式 = 程序->异常表[参 * 4];
                目标 = 程序->异常表[参 * 4 + 1];
                失败目标 = 程序->异常表[参 * 4 + 2];
                绑定 = 程序->异常表[参 * 4 + 3];
                if (栈顶 < 1) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                类型 = 值栈[--栈顶];
                异常 = 值栈[栈顶 - 1];
                if (模式 == 1) {
                    匹配 = 1;
                } else if (异常.标签 == SY_标签_异常组 && 类型.标签 == SY_标签_错误类型) {
                    匹配 = (类型.数据.错误类型.种类 == SY_错_异常);
                } else if (异常.标签 == SY_标签_错误 && 类型.标签 == SY_标签_错误类型) {
                    匹配 = (异常.数据.错误.种类 == 类型.数据.错误类型.种类) ||
                           (类型.数据.错误类型.种类 == SY_错_异常);
                }
                if (!匹配) { 指 = (uint32_t)失败目标; continue; }
                if (绑定 >= 0) {
                    int 基 = 帧顶 > 0 ? 局部基 : 0;
                    if (基 + 绑定 < (int)(sizeof 局部空间 / sizeof 局部空间[0])) {
                        局部空间[基 + 绑定] = 异常;
                    }
                }
                指 = (uint32_t)目标;
                continue;
            }
            case SY_操作_抛出: {
                sy_值 v;
                if (栈顶 < 1) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                v = 值栈[--栈顶];
                if (v.标签 == SY_标签_错误) {
                    抛出错误(v.数据.错误.种类, v.数据.错误.消息);
                } else if (v.标签 == SY_标签_异常组) {
                    异常种类 = SY_错_异常;
                    异常消息 = (v.数据.异常组.个数 > 0 && v.数据.异常组.元素[0].标签 == SY_标签_错误)
                                   ? v.数据.异常组.元素[0].数据.错误.消息
                                   : "异常组";
                    异常值 = v;
                    异常是组 = 1;
                    有异常 = 1;
                } else {
                    抛出错误(SY_错_类型, "只能抛出错误对象");
                }
                break;
            }
            case SY_操作_弹出异常:
                break;
            case SY_操作_断言失败: {
                sy_值 v;
                const char *消 = "断言失败";
                if (栈顶 < 1) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                v = 值栈[--栈顶];
                if (v.标签 == SY_标签_文本) 消 = v.数据.文本;
                抛出错误(SY_错_断言, 消);
                break;
            }
            case SY_操作_检查星号: {
                int 下标 = 参, 目标, 失败目标, 绑定, 剩余;
                sy_值 类型, 异常v, 认领[16], 其余[16], 余值;
                int 认领数 = 0, 其余数 = 0, k, 基;
                if (下标 < 0 || (uint32_t)(下标 * 4 + 3) >= 程序->星号项数 * 4) {
                    报错(程序, (int)指, "星号表下标越界"); 返回码 = 4; goto 结束;
                }
                目标 = 程序->星号表[下标 * 4];
                失败目标 = 程序->星号表[下标 * 4 + 1];
                绑定 = 程序->星号表[下标 * 4 + 2];
                剩余 = 程序->星号表[下标 * 4 + 3];
                if (栈顶 < 2) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                类型 = 值栈[--栈顶];
                异常v = 值栈[栈顶 - 1];
                基 = 帧顶 > 0 ? 局部基 : 0;
                if (类型.标签 == SY_标签_错误类型) {
                    uint32_t 要 = 类型.数据.错误类型.种类;
                    if (异常v.标签 == SY_标签_异常组) {
                        for (k = 0; k < (int)异常v.数据.异常组.个数 && k < 16; k++) {
                            sy_值 项 = 异常v.数据.异常组.元素[k];
                            int 匹配 = (项.标签 == SY_标签_错误) &&
                                       (项.数据.错误.种类 == 要 || 要 == SY_错_异常);
                            if (匹配) 认领[认领数++] = 项; else 其余[其余数++] = 项;
                        }
                    } else if (异常v.标签 == SY_标签_错误) {
                        int 匹配 = (异常v.数据.错误.种类 == 要) || (要 == SY_错_异常);
                        if (匹配) 认领[认领数++] = 异常v; else 其余[其余数++] = 异常v;
                    }
                }
                if (认领数 == 0) { 指 = (uint32_t)失败目标; continue; }
                if (列表偏移 + (unsigned)(认领数 + 其余数) > SY_列表槽) {
                    报错(程序, (int)指, "列表池溢出"); 返回码 = 5; goto 结束;
                }
                for (k = 0; k < 其余数; k++) 列表池[列表偏移 + k] = 其余[k];
                列表偏移 += (unsigned)其余数;
记列表(列表偏移);
                for (k = 0; k < 认领数; k++) 列表池[列表偏移 + k] = 认领[k];
                局部空间[基 + 绑定] = (认领数 == 1) ? 认领[0] : 值_异常组(列表池 + 列表偏移, (uint32_t)认领数);
                列表偏移 += (unsigned)认领数;
记列表(列表偏移);
                if (其余数 == 0) {
                    余值 = 值_空();
                } else if (其余数 == 1) {
                    余值 = 其余[0];
                } else {
                    /* 其余元素已拷进 列表池 尾部，这里直接指向新的切片 */
                    if (列表偏移 + (unsigned)其余数 > SY_列表槽) {
                        报错(程序, (int)指, "列表池溢出"); 返回码 = 5; goto 结束;
                    }
                    for (k = 0; k < 其余数; k++) 列表池[列表偏移 + k] = 其余[k];
                    余值 = 值_异常组(列表池 + 列表偏移, (uint32_t)其余数);
                    列表偏移 += (unsigned)其余数;
记列表(列表偏移);
                }
                值栈[栈顶 - 1] = 余值;
                局部空间[基 + 剩余] = 余值;
                指 = (uint32_t)目标;
                continue;
            }
            case SY_操作_星号结束: {
                int 基 = 帧顶 > 0 ? 局部基 : 0;
                sy_值 v;
                (void)基;
                if (栈顶 < 1) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                v = 值栈[--栈顶];
                if (v.标签 == SY_标签_错误) {
                    /* 桌面语义：`捕获*` 的收尾把剩余异常包成组再抛。 */
                    if (列表偏移 + 1 > SY_列表槽) { 报错(程序, (int)指, "列表池溢出"); 返回码 = 5; goto 结束; }
                    列表池[列表偏移] = v;
                    异常种类 = SY_错_异常;
                    异常消息 = v.数据.错误.消息;
                    异常值 = 值_异常组(列表池 + 列表偏移, 1);
                    列表偏移 += 1;
记列表(列表偏移);
                    异常是组 = 1;
                    有异常 = 1;
                } else if (v.标签 == SY_标签_异常组 && v.数据.异常组.个数 > 0) {
                    异常种类 = SY_错_异常;
                    异常消息 = "异常组";
                    异常值 = v;
                    异常是组 = 1;
                    有异常 = 1;
                }
                break;
            }
            default:
                报错(程序, (int)指, "未知操作码");
                返回码 = 4;
                goto 结束;
        }
        指++;
        if (栈顶 > (int)SY_栈深) { 报错(程序, (int)指, "值栈溢出"); 返回码 = 3; goto 结束; }
    }

结束:
#if SY_统计内存
    {
        char 缓冲[96];
        int 长 = snprintf(缓冲, sizeof(缓冲),
                          "[内存] 文本峰值 %u / %u 字节，列表峰值 %u / %u 槽，单元峰值 %u / %u 槽\n",
                          文本峰值, (unsigned)SY_文本池大小,
                          列表峰值, (unsigned)SY_列表槽,
                          单元峰值, (unsigned)SY_单元槽);
        if (长 > 0) {
            fwrite(缓冲, 1, (size_t)长, stdout);
        }
    }
#endif
    fflush(stdout);
    return 返回码;
}
