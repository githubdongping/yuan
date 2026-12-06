/* 源语言插件：文本包装.c（用宽运行时表实现 textwrap 子集）
 *
 * 与内建 `文本包装` 行为一致（换行/填充/缩进/去缩进/截断），
 * 用于验证「重模块外置」流程：同名插件模块会覆盖内建模块。
 */
#include "源语言_宽.h"
#include <stdlib.h>
#include <string.h>

static const 源语言_插件运行时* g_表;

/* ---------- UTF-8 工具 ---------- */

static int 码位宽(unsigned char c) {
    if (c < 0x80) return 1;
    if ((c >> 5) == 0x06) return 2;
    if ((c >> 4) == 0x0E) return 3;
    if ((c >> 3) == 0x1E) return 4;
    return 1;
}

static long 码位数(const char* s, size_t n) {
    long 数 = 0;
    size_t i = 0;
    while (i < n) {
        i += (size_t)码位宽((unsigned char)s[i]);
        数++;
    }
    return 数;
}

static size_t 码位偏移(const char* s, size_t n, long cp) {
    size_t i = 0;
    while (cp-- > 0 && i < n) {
        i += (size_t)码位宽((unsigned char)s[i]);
    }
    return i;
}

/* UTF-8 空白：ASCII isspace + 全角空格 U+3000（对齐 Rust split_whitespace 常用集） */
static int 是空白(const char* s, size_t n, size_t i) {
    unsigned char c = (unsigned char)s[i];
    if (c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f') return 1;
    if (i + 2 < n && (unsigned char)s[i] == 0xE3 && (unsigned char)s[i + 1] == 0x80 &&
        (unsigned char)s[i + 2] == 0x80) {
        return 1;
    }
    return 0;
}

/* ---------- 缓冲 ---------- */

typedef struct {
    char* 数据;
    size_t 长;
    size_t 容;
} 缓冲;

static int 追(缓冲* b, const char* s, size_t n) {
    if (b->长 + n + 1 > b->容) {
        size_t 新容 = b->容 ? b->容 * 2 : 64;
        while (新容 < b->长 + n + 1) 新容 *= 2;
        char* p = (char*)realloc(b->数据, 新容);
        if (!p) return 0;
        b->数据 = p;
        b->容 = 新容;
    }
    if (n) memcpy(b->数据 + b->长, s, n);
    b->长 += n;
    b->数据[b->长] = 0;
    return 1;
}

static void 缓冲释放(缓冲* b) {
    free(b->数据);
    b->数据 = 0;
    b->长 = b->容 = 0;
}

/* 把超长词按宽度切成多行。
 *
 * 注意：这里用宏而不是独立函数——MinGW gcc 在 -O2 下做 IPA 常量传播时，
 * 会把独立函数的 `宽` 参数错误特化成 1（表现为整个词被逐字符切开）；
 * -O0/-O1 正常。宏内联后行为稳定。 */
#define 切长词到缓冲(出, 词文, 词长, 宽)                        \
    do {                                                       \
        long 余 = 码位数((词文), (词长));                      \
        size_t j = 0;                                          \
        int 首片 = 1;                                          \
        while (余 > 0) {                                       \
            long 取 = (宽) < 余 ? (宽) : 余;                    \
            size_t 片长 = 码位偏移((词文) + j, (词长) - j, 取); \
            if (片长 == 0) 片长 = (词长) - j;                   \
            if (!首片 && !追((出), "\n", 1)) break;            \
            if (!追((出), (词文) + j, 片长)) break;             \
            首片 = 0;                                          \
            j += 片长;                                         \
            余 -= 取;                                          \
        }                                                      \
    } while (0)

/* 断词换行：结果以 '\n' 连接写入 出。行为对齐 源码/标准库_美化打印.rs 的 文本包装_断词。 */
static int 破词(缓冲* 出, const char* s, long 宽, int* 写过行) {
    if (宽 < 1) 宽 = 1;
    size_t n = strlen(s);
    size_t i = 0;
    缓冲 行 = {0, 0, 0};
    long 行长 = 0;
    int 成功 = 1;
    int 有行 = 0;
    while (i < n) {
        while (i < n && 是空白(s, n, i)) i += (size_t)码位宽((unsigned char)s[i]);
        if (i >= n) break;
        size_t 起 = i;
        while (i < n && !是空白(s, n, i)) i += (size_t)码位宽((unsigned char)s[i]);
        long 宽长 = 码位数(s + 起, i - 起);
        if (行长 == 0) {
            if (宽长 <= 宽) {
                成功 = 追(&行, s + 起, i - 起);
                行长 = 宽长;
            } else {
                if (有行 && !追(出, "\n", 1)) 成功 = 0;
                有行 = 1;
                切长词到缓冲(出, s + 起, i - 起, 宽);
            }
            continue;
        }
        if (行长 + 1 + 宽长 <= 宽) {
            成功 = 追(&行, " ", 1) && 追(&行, s + 起, i - 起);
            行长 += 1 + 宽长;
            continue;
        }
        if (有行 && !追(出, "\n", 1)) 成功 = 0;
        有行 = 1;
        成功 = 成功 && 追(出, 行.数据 ? 行.数据 : "", 行.长);
        缓冲释放(&行);
        行长 = 0;
        if (宽长 <= 宽) {
            成功 = 成功 && 追(&行, s + 起, i - 起);
            行长 = 宽长;
        } else {
            if (成功 && !追(出, "\n", 1)) 成功 = 0;
            切长词到缓冲(出, s + 起, i - 起, 宽);
        }
    }
    if (成功 && 行长 > 0) {
        if (有行) 成功 = 追(出, "\n", 1);
        有行 = 1;
        成功 = 成功 && 追(出, 行.数据 ? 行.数据 : "", 行.长);
    }
    缓冲释放(&行);
    if (写过行) *写过行 = 有行;
    return 成功;
}

static long 取宽(void** 实参, uint32_t 个数, long 缺省) {
    if (个数 < 2) return 缺省;
    long v = (long)g_表->取整数(实参[1]);
    return v < 1 ? 1 : v;
}

static const char* 取文(void** 实参, uint32_t 个数, uint32_t 位) {
    if (个数 <= 位) return 0;
    return g_表->取文本(实参[位]);
}

/* 把以 '\n' 连接的文本转成列表 */
static void* 拆成列表(const char* s) {
    void* 列表 = g_表->分配列表();
    size_t n = strlen(s);
    size_t 起 = 0;
    for (size_t i = 0; i <= n; i++) {
        if (i == n || s[i] == '\n') {
            char* 段 = (char*)malloc(i - 起 + 1);
            if (!段) return 列表;
            memcpy(段, s + 起, i - 起);
            段[i - 起] = 0;
            列表 = g_表->列表追加(列表, g_表->分配文本(段));
            free(段);
            起 = i + 1;
        }
    }
    return 列表;
}

/* ---------- 五个函数 ---------- */

static void* 换行(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* s = 取文(实参, 个数, 0);
    if (!s) return g_表->抛出("TypeError", "换行 的参数必须是文本");
    long 宽 = 取宽(实参, 个数, 70);
    缓冲 出 = {0, 0, 0};
    int 有行 = 0;
    if (!破词(&出, s, 宽, &有行)) {
        缓冲释放(&出);
        return g_表->抛出("MemoryError", "文本包装：内存不足");
    }
    void* 列表 = 拆成列表(出.数据 ? 出.数据 : "");
    缓冲释放(&出);
    return 列表;
}

static void* 填充(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* s = 取文(实参, 个数, 0);
    if (!s) return g_表->抛出("TypeError", "填充 的参数必须是文本");
    long 宽 = 取宽(实参, 个数, 70);
    缓冲 出 = {0, 0, 0};
    if (!破词(&出, s, 宽, 0)) {
        缓冲释放(&出);
        return g_表->抛出("MemoryError", "文本包装：内存不足");
    }
    void* v = g_表->分配文本(出.数据 ? 出.数据 : "");
    缓冲释放(&出);
    return v;
}

static void* 缩进(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* s = 取文(实参, 个数, 0);
    if (!s) return g_表->抛出("TypeError", "缩进 的参数必须是文本");
    const char* 前缀 = 取文(实参, 个数, 1);
    if (!前缀) 前缀 = "  ";
    size_t 前缀长 = strlen(前缀);
    size_t n = strlen(s);
    缓冲 出 = {0, 0, 0};
    size_t 起 = 0;
    for (size_t i = 0; i <= n; i++) {
        if (i == n || s[i] == '\n') {
            size_t 段长 = i - 起;
            /* 空行（全空白）不缩进，与内建一致 */
            int 全空白 = 1;
            for (size_t k = 起; k < i; k++) {
                if (!是空白(s, n, k)) {
                    全空白 = 0;
                    break;
                }
            }
            if (!全空白 && !追(&出, 前缀, 前缀长)) {
                缓冲释放(&出);
                return g_表->抛出("MemoryError", "文本包装：内存不足");
            }
            if (!追(&出, s + 起, 段长)) {
                缓冲释放(&出);
                return g_表->抛出("MemoryError", "文本包装：内存不足");
            }
            if (i < n && !追(&出, "\n", 1)) {
                缓冲释放(&出);
                return g_表->抛出("MemoryError", "文本包装：内存不足");
            }
            起 = i + 1;
        }
    }
    void* v = g_表->分配文本(出.数据 ? 出.数据 : "");
    缓冲释放(&出);
    return v;
}

static void* 去缩进(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* s = 取文(实参, 个数, 0);
    if (!s) return g_表->抛出("TypeError", "去缩进 的参数必须是文本");
    size_t n = strlen(s);
    long 最小 = -1;
    size_t i = 0;
    while (i <= n) {
        size_t 起 = i;
        while (i < n && s[i] != '\n') i++;
        size_t 止 = i;
        int 空白行 = 1;
        for (size_t k = 起; k < 止; k++) {
            if (!是空白(s, n, k)) {
                空白行 = 0;
                break;
            }
        }
        if (!空白行) {
            long 缩 = 0;
            size_t k = 起;
            while (k < 止 && (s[k] == ' ' || s[k] == '\t')) {
                k++;
                缩++;
            }
            if (最小 < 0 || 缩 < 最小) 最小 = 缩;
        }
        i = 止 + 1;
    }
    if (最小 < 0) 最小 = 0;
    缓冲 出 = {0, 0, 0};
    i = 0;
    while (i <= n) {
        size_t 起 = i;
        while (i < n && s[i] != '\n') i++;
        size_t 止 = i;
        size_t 去 = 码位偏移(s + 起, 止 - 起, 最小);
        if (!追(&出, s + 起 + 去, 止 - 起 - 去)) {
            缓冲释放(&出);
            return g_表->抛出("MemoryError", "文本包装：内存不足");
        }
        if (i < n && !追(&出, "\n", 1)) {
            缓冲释放(&出);
            return g_表->抛出("MemoryError", "文本包装：内存不足");
        }
        i = 止 + 1;
    }
    void* v = g_表->分配文本(出.数据 ? 出.数据 : "");
    缓冲释放(&出);
    return v;
}

static void* 截断(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* s = 取文(实参, 个数, 0);
    if (!s) return g_表->抛出("TypeError", "截断 的参数必须是文本");
    long 宽 = 取宽(实参, 个数, 70);
    const char* 占位 = 取文(实参, 个数, 2);
    if (!占位) 占位 = " [...]";
    size_t n = strlen(s);
    /* 折叠空白为单个空格 */
    缓冲 折叠 = {0, 0, 0};
    size_t i = 0;
    int 有词 = 0;
    while (i < n) {
        while (i < n && 是空白(s, n, i)) i += (size_t)码位宽((unsigned char)s[i]);
        if (i >= n) break;
        size_t 起 = i;
        while (i < n && !是空白(s, n, i)) i += (size_t)码位宽((unsigned char)s[i]);
        if (有词 && !追(&折叠, " ", 1)) break;
        if (!追(&折叠, s + 起, i - 起)) break;
        有词 = 1;
    }
    const char* 折 = 折叠.数据 ? 折叠.数据 : "";
    long 合计 = 码位数(折, 折叠.长);
    long 占长 = 码位数(占位, strlen(占位));
    if (合计 <= 宽) {
        void* v = g_表->分配文本(折);
        缓冲释放(&折叠);
        return v;
    }
    if (宽 <= 占长) {
        缓冲释放(&折叠);
        return g_表->分配文本("");
    }
    /* 第一个词放不下：只回占位符（去前导空格） */
    size_t 首止 = 0;
    while (首止 < 折叠.长 && 折[首止] != ' ') 首止++;
    long 首长 = 码位数(折, 首止);
    if (首长 > 宽 - 占长) {
        缓冲释放(&折叠);
        const char* p = 占位;
        while (*p == ' ') p++;
        return g_表->分配文本(p);
    }
    缓冲 行 = {0, 0, 0};
    long 行长 = 0;
    size_t pos = 0;
    while (pos <= 折叠.长) {
        size_t 起 = pos;
        while (pos < 折叠.长 && 折[pos] != ' ') pos++;
        long 词长 = 码位数(折 + 起, pos - 起);
        if (行长 == 0) {
            追(&行, 折 + 起, pos - 起);
            行长 = 词长;
        } else if (行长 + 1 + 词长 <= 宽 - 占长) {
            追(&行, " ", 1);
            追(&行, 折 + 起, pos - 起);
            行长 += 1 + 词长;
        } else {
            break;
        }
        pos++;
    }
    缓冲 结果 = {0, 0, 0};
    追(&结果, 行.数据 ? 行.数据 : "", 行.长);
    追(&结果, 占位, strlen(占位));
    void* v = g_表->分配文本(结果.数据 ? 结果.数据 : "");
    缓冲释放(&行);
    缓冲释放(&结果);
    缓冲释放(&折叠);
    return v;
}

static const 源语言_宽函数 函数表[] = {
    {"换行", "wrap", 1, 2, 换行},
    {"填充", "fill", 1, 2, 填充},
    {"缩进", "indent", 1, 2, 缩进},
    {"去缩进", "dedent", 1, 1, 去缩进},
    {"截断", "shorten", 1, 3, 截断},
};

static const 源语言_宽模块 模块 = {
    "文本包装",
    1,
    5,
    函数表,
    0,
    0,
};

__declspec(dllexport) int 源语言_插件入口_宽(const 源语言_插件运行时* 运行时,
                                            const 源语言_宽模块** 输出) {
    g_表 = 运行时;
    *输出 = &模块;
    return 0;
}
