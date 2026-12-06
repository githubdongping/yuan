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
                if (y == 0) return -1;
                *出 = 值_整数(x / y);
                return 0;
            case SY_二元_取模:
                if (y == 0) return -1;
                *出 = 值_整数(x % y);
                return 0;
            case SY_二元_除: {
                sy_值 f;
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
            case SY_二元_除: f.数据.浮点 = xf / yf; break;
            case SY_二元_整除: f.数据.浮点 = floor(xf / yf); break;
            case SY_二元_取模: f.数据.浮点 = fmod(xf, yf); break;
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

static int 找内建(const char *名) {
    if (strcmp(名, "打印") == 0) return SY_内建_打印;
    if (strcmp(名, "范围") == 0) return SY_内建_范围;
    if (strcmp(名, "长度") == 0) return SY_内建_长度;
    return -1;
}

int sy_运行(const sy_程序 *程序) {
    uint32_t 指 = 0;
    int 返回码 = 0;

    while (指 < 程序->指令数) {
        unsigned char 码 = 程序->操作码[指];
        int 参 = 程序->操作数[指];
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
                if (v.标签 == SY_标签_空) {
                    int 内建号 = 找内建(程序->名表[参]);
                    if (内建号 < 0) { 报错(程序, (int)指, "名字未定义"); 返回码 = 3; goto 结束; }
                    v = 值_内建(内建号);
                }
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_存储名称:
                if (栈顶 <= 0) { 报错(程序, (int)指, "栈下溢"); 返回码 = 3; goto 结束; }
                全局空间[参] = 值栈[--栈顶];
                break;
            case SY_操作_装载全局: {
                sy_值 v = 全局空间[参];
                if (v.标签 == SY_标签_空) {
                    int 内建号 = 找内建(程序->名表[参]);
                    if (内建号 < 0) { 报错(程序, (int)指, "全局名未定义"); 返回码 = 3; goto 结束; }
                    v = 值_内建(内建号);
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
                if (被调.标签 == SY_标签_函数) {
                    const sy_函数 *f;
                    int 基, i;
                    if (被调.数据.函数.序号 >= 程序->函数数) {
                        报错(程序, (int)指, "函数序号越界"); 返回码 = 4; goto 结束;
                    }
                    f = &程序->函数表[被调.数据.函数.序号];
                    if (参数量 != (int)f->参数数) {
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
                    帧顶++;
                    局部基 += (int)f->局部数;
                    for (i = 0; i < 参数量; i++) {
                        局部空间[局部基 + i] = 值栈[基 + 1 + i];
                    }
                    for (i = 参数量; i < (int)f->局部数; i++) {
                        局部空间[局部基 + i] = 值_空();
                    }
                    /* 帧单元数组：[自由变量..., 闭包单元...] */
                    {
                        uint32_t k;
                        unsigned 新基 = 单元偏移;
                        帧栈[帧顶 - 1].单元基 = 新基;
                        帧栈[帧顶 - 1].自由数 = f->自由数;
                        帧栈[帧顶 - 1].单元数 = f->单元数;
                        for (k = 0; k < f->自由数; k++) {
                            单元池[新基 + k] = (k < 被调.数据.函数.捕获数)
                                                    ? 单元池[被调.数据.函数.捕获基 + k]
                                                    : 值_空();
                        }
                        for (k = 0; k < f->单元数; k++) {
                            单元池[新基 + f->自由数 + k] = 值_空();
                        }
                        单元偏移 = 新基 + f->自由数 + f->单元数;
                        /* 被内层捕获的形参直接写进单元槽（桌面语义）。 */
                        for (k = 0; f->参数单元 && k < f->参数单元数 && k < (uint32_t)参数量; k++) {
                            if (f->参数单元[k] != 0) {
                                单元池[新基 + f->自由数 + f->参数单元[k] - 1] = 值栈[基 + 1 + k];
                            }
                        }
                    }
                    栈顶 = 基;
                    指 = f->入口;
                    continue;
                }
                if (被调.标签 != SY_标签_内建) { 报错(程序, (int)指, "只能调用函数或内建函数"); 返回码 = 4; goto 结束; }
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
                栈顶 = 帧栈[帧顶].栈基;
                值栈[栈顶++] = v;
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
                栈顶 = 起;
                值栈[栈顶++] = v;
                break;
            }
            case SY_操作_取项: {
                sy_值 下标值 = 值栈[--栈顶];
                sy_值 容器 = 值栈[--栈顶];
                sy_值 出;
                long long 位置;
                if (下标值.标签 != SY_标签_整数) { 报错(程序, (int)指, "下标必须是整数"); 返回码 = 4; goto 结束; }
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
                    if (起 >= 长 || 剩余 < 0) { 报错(程序, (int)指, "下标越界"); 返回码 = 4; goto 结束; }
                    {
                        size_t 宽 = (p[起] & 0xF8) == 0xF0 ? 4 : (p[起] & 0xF0) == 0xE0 ? 3 : (p[起] & 0xE0) == 0xC0 ? 2 : 1;
                        char *目;
                        if (文本偏移 + 宽 + 1 > sizeof 文本池) { 报错(程序, (int)指, "文本池溢出"); 返回码 = 5; goto 结束; }
                        目 = 文本池 + 文本偏移;
                        memcpy(目, p + 起, 宽);
                        目[宽] = '\0';
                        文本偏移 += 宽 + 1;
                        memset(&出, 0, sizeof 出);
                        出.标签 = SY_标签_文本;
                        出.数据.文本 = 目;
                    }
                } else if (容器.标签 == SY_标签_列表 || 容器.标签 == SY_标签_元组) {
                    uint32_t 个数 = 容器.标签 == SY_标签_列表 ? 容器.数据.列表.个数 : 容器.数据.元组.个数;
                    sy_值 *元素 = 容器.标签 == SY_标签_列表 ? 容器.数据.列表.元素 : (sy_值 *)容器.数据.元组.元素;
                    long long i = 位置;
                    if (i < 0) i += (long long)个数;
                    if (i < 0 || i >= (long long)个数) { 报错(程序, (int)指, "下标越界"); 返回码 = 4; goto 结束; }
                    出 = 元素[i];
                } else {
                    报错(程序, (int)指, "该类型不支持下标"); 返回码 = 4; goto 结束;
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
                if (容器.标签 != SY_标签_列表) { 报错(程序, (int)指, "只有列表支持下标赋值"); 返回码 = 4; goto 结束; }
                if (下标值.标签 != SY_标签_整数) { 报错(程序, (int)指, "下标必须是整数"); 返回码 = 4; goto 结束; }
                i = 下标值.数据.整数;
                if (i < 0) i += (long long)容器.数据.列表.个数;
                if (i < 0 || i >= (long long)容器.数据.列表.个数) { 报错(程序, (int)指, "下标越界"); 返回码 = 4; goto 结束; }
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
            case SY_操作_装载属性: {
                sy_值 *容器 = &值栈[栈顶 - 1];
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
                }
                报错(程序, (int)指, "模块没有该属性");
                返回码 = 4;
                goto 结束;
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
            default:
                报错(程序, (int)指, "未知操作码");
                返回码 = 4;
                goto 结束;
        }
        指++;
        if (栈顶 > (int)SY_栈深) { 报错(程序, (int)指, "值栈溢出"); 返回码 = 3; goto 结束; }
    }

结束:
    fflush(stdout);
    return 返回码;
}
