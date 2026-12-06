/* 源语言插件：数据库.c —— 用宽运行时表实现内建 `数据库` 迷你 SQL 模块
 *
 * 行为对齐 `源码/标准库补充.rs` 的 数据库执行语句（建表/插入/查询/更新/删除/表名/清空），
 * 用于验证「有状态重模块外置」：同名插件模块覆盖内建模块。
 */
#include "源语言_宽.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

static const 源语言_插件运行时* g_表;

/* ---------------- 单元与表 ---------------- */

enum { 单元_空 = 0, 单元_整数 = 1, 单元_浮点 = 2, 单元_文本 = 3 };

typedef struct {
    int 种类;
    long long 整数;
    double 浮点;
    char* 文本; /* 堆内存，进程内不释放（插件示例规模小） */
} 单元;

typedef struct {
    char* 名;
    int 列数;
    char** 列;
    int 行数;
    int 行容;
    单元** 行;
} 表;

typedef struct {
    char* 名;
    表* 表集;
    int 表数;
    int 表容;
} 库;

static 库* g_库集 = 0;
static int g_库数 = 0;
static int g_库容 = 0;

/* ---------------- 小工具 ---------------- */

static char* 复制(const char* s) {
    size_t n = strlen(s);
    char* p = (char*)malloc(n + 1);
    if (p) memcpy(p, s, n + 1);
    return p;
}

static int 是空白(char c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r';
}

static int 是分隔(char c) {
    return 是空白(c) || c == ',' || c == '(' || c == ')';
}

/* 分词：空白与 ,() 分隔；返回词数，* 出 为 malloc 的 char* 数组 */
static int 分词(const char* s, char*** 出) {
    size_t n = strlen(s);
    char** 表 = 0;
    int 数 = 0;
    int 容 = 0;
    size_t i = 0;
    while (i < n) {
        while (i < n && 是分隔(s[i])) i++;
        if (i >= n) break;
        size_t 起 = i;
        while (i < n && !是分隔(s[i])) i++;
        if (数 == 容) {
            容 = 容 ? 容 * 2 : 8;
            表 = (char**)realloc(表, (size_t)容 * sizeof(char*));
        }
        size_t 长 = i - 起;
        char* 词 = (char*)malloc(长 + 1);
        memcpy(词, s + 起, 长);
        词[长] = 0;
        表[数++] = 词;
    }
    *出 = 表;
    return 数;
}

static void 释放词(char** 表, int 数) {
    if (!表) return;
    for (int i = 0; i < 数; i++) free(表[i]);
    free(表);
}

static int 是整数词(const char* s) {
    if (!*s) return 0;
    char* 尾 = 0;
    strtoll(s, &尾, 10);
    return 尾 && *尾 == 0;
}

static 单元 解析值(const char* 词) {
    单元 v;
    v.种类 = 单元_空;
    v.整数 = 0;
    v.浮点 = 0;
    v.文本 = 0;
    if (是整数词(词)) {
        v.种类 = 单元_整数;
        v.整数 = strtoll(词, 0, 10);
    } else {
        v.种类 = 单元_文本;
        v.文本 = 复制(词);
    }
    return v;
}

static int 单元相等(const 单元* a, const 单元* b) {
    if (a->种类 != b->种类) return 0;
    if (a->种类 == 单元_空) return 1;
    if (a->种类 == 单元_整数) return a->整数 == b->整数;
    if (a->种类 == 单元_浮点) return a->浮点 == b->浮点;
    return strcmp(a->文本, b->文本) == 0;
}

/* 返回 -1/0/1；不可比较返回 2 */
static int 单元比较(const 单元* a, const 单元* b) {
    if (a->种类 == 单元_整数 && b->种类 == 单元_整数) {
        return a->整数 < b->整数 ? -1 : (a->整数 > b->整数 ? 1 : 0);
    }
    if (a->种类 == 单元_文本 && b->种类 == 单元_文本) {
        int c = strcmp(a->文本, b->文本);
        return c < 0 ? -1 : (c > 0 ? 1 : 0);
    }
    if (a->种类 == 单元_整数 && b->种类 == 单元_浮点) {
        double x = (double)a->整数;
        return x < b->浮点 ? -1 : (x > b->浮点 ? 1 : 0);
    }
    if (a->种类 == 单元_浮点 && b->种类 == 单元_整数) {
        double y = (double)b->整数;
        return a->浮点 < y ? -1 : (a->浮点 > y ? 1 : 0);
    }
    if (a->种类 == 单元_浮点 && b->种类 == 单元_浮点) {
        return a->浮点 < b->浮点 ? -1 : (a->浮点 > b->浮点 ? 1 : 0);
    }
    return 2;
}

static int 找列(表* t, const char* 名) {
    for (int i = 0; i < t->列数; i++) {
        if (strcmp(t->列[i], 名) == 0) return i;
    }
    return -1;
}

static 表* 找表(库* 库值, const char* 名) {
    for (int i = 0; i < 库值->表数; i++) {
        if (strcmp(库值->表集[i].名, 名) == 0) return &库值->表集[i];
    }
    return 0;
}

static 表* 建表(库* 库值, const char* 名, char** 列, int 列数) {
    for (int i = 0; i < 库值->表数; i++) {
        if (strcmp(库值->表集[i].名, 名) == 0) {
            /* 复用时只清行，列保留（与内建「先删后建」等价） */
            库值->表集[i].行数 = 0;
            return &库值->表集[i];
        }
    }
    if (库值->表数 == 库值->表容) {
        库值->表容 = 库值->表容 ? 库值->表容 * 2 : 4;
        库值->表集 = (表*)realloc(库值->表集, (size_t)库值->表容 * sizeof(表));
    }
    表* t = &库值->表集[库值->表数++];
    memset(t, 0, sizeof(*t));
    t->名 = 复制(名);
    t->列数 = 列数;
    t->列 = (char**)malloc((size_t)列数 * sizeof(char*));
    for (int i = 0; i < 列数; i++) t->列[i] = 复制(列[i]);
    t->行 = 0;
    t->行数 = 0;
    t->行容 = 0;
    return t;
}

static void 清空表(库* 库值, const char* 名) {
    for (int i = 0; i < 库值->表数; i++) {
        if (strcmp(库值->表集[i].名, 名) == 0) {
            库值->表集[i].行数 = 0;
            return;
        }
    }
}

static void 追加行(表* t, 单元* 行) {
    if (t->行数 == t->行容) {
        t->行容 = t->行容 ? t->行容 * 2 : 8;
        t->行 = (单元**)realloc(t->行, (size_t)t->行容 * sizeof(单元*));
    }
    t->行[t->行数++] = 行;
}

/* 满足「列 运算符 值」 */
static int 满足(表* t, 单元* 行, const char* 列, const char* 运算符, const 单元* 值) {
    int 序 = 找列(t, 列);
    if (序 < 0) return 0;
    if (strcmp(运算符, "=") == 0 || strcmp(运算符, "==") == 0) {
        return 单元相等(&行[序], 值);
    }
    if (strcmp(运算符, "!=") == 0 || strcmp(运算符, "<>") == 0) {
        return !单元相等(&行[序], 值);
    }
    int c = 单元比较(&行[序], 值);
    if (c == 2) return 0;
    if (strcmp(运算符, ">") == 0) return c > 0;
    if (strcmp(运算符, "<") == 0) return c < 0;
    if (strcmp(运算符, ">=") == 0) return c >= 0;
    if (strcmp(运算符, "<=") == 0) return c <= 0;
    return 0;
}

/* ---------------- 取值与错误 ---------------- */

static 库* 取库(const char* 名) {
    for (int i = 0; i < g_库数; i++) {
        if (strcmp(g_库集[i].名, 名) == 0) return &g_库集[i];
    }
    if (g_库数 == g_库容) {
        g_库容 = g_库容 ? g_库容 * 2 : 4;
        g_库集 = (库*)realloc(g_库集, (size_t)g_库容 * sizeof(库));
    }
    库* 库值 = &g_库集[g_库数++];
    memset(库值, 0, sizeof(*库值));
    库值->名 = 复制(名);
    return 库值;
}

static const char* 取文参(void** 实参, uint32_t 个数, uint32_t 位) {
    if (个数 <= 位) return 0;
    return g_表->取文本(实参[位]);
}

/* 第一个实参是连接（字典 或 文本）→ 库名 */
static const char* 库名(void** 实参, uint32_t 个数) {
    if (个数 < 1) return 0;
    if (g_表->是种类(实参[0], 8)) {
        void* 名值 = g_表->字典获取(实参[0], g_表->分配文本("名字"));
        if (!名值) return 0;
        return g_表->取文本(名值);
    }
    return g_表->取文本(实参[0]);
}

static void* 抛(const char* 消息) {
    return g_表->抛出("值错误", 消息);
}

static void* 文本值(const char* s) {
    return g_表->分配文本(s);
}

static void* 列表值(void) {
    return g_表->分配列表();
}

/* 把单元转成值 */
static void* 单元值(const 单元* v) {
    if (v->种类 == 单元_整数) return g_表->分配整数(v->整数);
    if (v->种类 == 单元_浮点) return g_表->分配浮点(v->浮点);
    if (v->种类 == 单元_文本) return g_表->分配文本(v->文本);
    return 0; /* 空 */
}

/* ---------------- SQL ---------------- */

static void* 执行语句(库* 库值, const char* sql) {
    char** 记号 = 0;
    int 数 = 分词(sql, &记号);
    if (数 == 0) {
        释放词(记号, 数);
        return 0;
    }
    void* 结果 = 0;

    if (strcmp(记号[0], "建表") == 0 || strcmp(记号[0], "CREATE") == 0) {
        if (数 < 3) {
            结果 = 抛("建表 语法：建表 表名 (列1, 列2, ...)");
        } else {
            建表(库值, 记号[1], 记号 + 2, 数 - 2);
        }
    } else if (strcmp(记号[0], "插入") == 0 || strcmp(记号[0], "INSERT") == 0) {
        if (数 < 4) {
            结果 = 抛("插入 语法：插入 表名 (列1, 列2) 值 (v1, v2)");
        } else {
            const char* 名 = 记号[1];
            int i = 2;
            int 列起 = 2;
            while (i < 数 && strcmp(记号[i], "值") != 0 && strcmp(记号[i], "VALUES") != 0 &&
                   strcmp(记号[i], "values") != 0) {
                i++;
            }
            int 列止 = i;
            i++;
            int 值起 = i;
            int 值数 = 数 - 值起;
            表* t = 找表(库值, 名);
            if (!t) {
                结果 = 抛("没有表 “%s”");
                /* 占位，下面统一格式化 */
            }
            if (!结果) {
                单元* 行 = (单元*)calloc((size_t)t->列数, sizeof(单元));
                int k = 0;
                for (int c = 列起; c < 列止; c++, k++) {
                    int 下标 = 找列(t, 记号[c]);
                    if (下标 >= 0 && k < 值数) 行[下标] = 解析值(记号[值起 + k]);
                }
                追加行(t, 行);
            }
        }
    } else if (strcmp(记号[0], "查询") == 0 || strcmp(记号[0], "SELECT") == 0) {
        int i = 1;
        int 列起 = 1;
        while (i < 数 && strcmp(记号[i], "从") != 0 && strcmp(记号[i], "FROM") != 0 &&
               strcmp(记号[i], "from") != 0) {
            i++;
        }
        int 列止 = i;
        i++;
        if (i >= 数) {
            结果 = 抛("查询 缺少表名");
        } else {
            const char* 名 = 记号[i++];
            int 有条 = 0, 有排 = 0;
            char 条件列[128] = {0}, 条件符[8] = {0};
            单元 条件值 = {0};
            char 排序列[128] = {0};
            int 降序 = 0;
            int 出错 = 0;
            while (i < 数) {
                if (strcmp(记号[i], "排序") == 0 || strcmp(记号[i], "顺序") == 0 ||
                    strcmp(记号[i], "ORDER") == 0) {
                    i++;
                    if (i < 数 && (strcmp(记号[i], "BY") == 0 || strcmp(记号[i], "by") == 0)) i++;
                    if (i >= 数) {
                        if (有条) {
                            snprintf(排序列, sizeof(排序列), "%s", 条件列);
                            有排 = 1;
                            break;
                        }
                        结果 = 抛("排序 缺少列名");
                        出错 = 1;
                        break;
                    }
                    snprintf(排序列, sizeof(排序列), "%s", 记号[i]);
                    i++;
                    有排 = 1;
                    if (i < 数 && (strcmp(记号[i], "降序") == 0 || strcmp(记号[i], "DESC") == 0)) {
                        降序 = 1;
                        i++;
                    } else if (i < 数 && (strcmp(记号[i], "升序") == 0 || strcmp(记号[i], "ASC") == 0)) {
                        i++;
                    }
                } else if (i + 1 < 数 && (strcmp(记号[i + 1], "排序") == 0 ||
                                          strcmp(记号[i + 1], "顺序") == 0 ||
                                          strcmp(记号[i + 1], "ORDER") == 0)) {
                    snprintf(排序列, sizeof(排序列), "%s", 记号[i]);
                    i += 2;
                    有排 = 1;
                    if (i < 数 && (strcmp(记号[i], "降序") == 0 || strcmp(记号[i], "DESC") == 0)) {
                        降序 = 1;
                        i++;
                    }
                } else if (i + 2 < 数 &&
                           (strcmp(记号[i + 1], "=") == 0 || strcmp(记号[i + 1], "==") == 0 ||
                            strcmp(记号[i + 1], "!=") == 0 || strcmp(记号[i + 1], "<>") == 0 ||
                            strcmp(记号[i + 1], ">") == 0 || strcmp(记号[i + 1], "<") == 0 ||
                            strcmp(记号[i + 1], ">=") == 0 || strcmp(记号[i + 1], "<=") == 0)) {
                    snprintf(条件列, sizeof(条件列), "%s", 记号[i]);
                    snprintf(条件符, sizeof(条件符), "%s", 记号[i + 1]);
                    条件值 = 解析值(记号[i + 2]);
                    有条 = 1;
                    i += 3;
                } else {
                    char 消息[256];
                    snprintf(消息, sizeof(消息), "查询：无法理解的条件 “%s”", 记号[i]);
                    结果 = 抛(消息);
                    出错 = 1;
                    break;
                }
            }
            if (!出错) {
                表* t = 找表(库值, 名);
                if (!t) {
                    结果 = 抛("没有表 “%s”");
                } else {
                    /* 选中行下标 */
                    int* 选中 = (int*)malloc(sizeof(int) * (size_t)(t->行数 ? t->行数 : 1));
                    int 选中数 = 0;
                    for (int r = 0; r < t->行数; r++) {
                        int 保留 = 1;
                        if (有条) 保留 = 满足(t, t->行[r], 条件列, 条件符, &条件值);
                        if (保留) 选中[选中数++] = r;
                    }
                    /* 稳定排序（插入排序） */
                    int 序 = 有排 ? 找列(t, 排序列) : -1;
                    if (序 >= 0) {
                        for (int a = 1; a < 选中数; a++) {
                            int 键 = 选中[a];
                            int b = a - 1;
                            while (b >= 0) {
                                int c = 单元比较(&t->行[选中[b]][序], &t->行[键][序]);
                                if (c == 2) c = 0;
                                if (降序) c = -c;
                                if (c <= 0) break;
                                选中[b + 1] = 选中[b];
                                b--;
                            }
                            选中[b + 1] = 键;
                        }
                    }
                    void* 行集 = 列表值();
                    int 全选 = 0;
                    if (列止 - 列起 == 1 &&
                        (strcmp(记号[列起], "*") == 0 || strcmp(记号[列起], "全部") == 0)) {
                        全选 = 1;
                    }
                    for (int s = 0; s < 选中数; s++) {
                        int r = 选中[s];
                        void* 出 = 列表值();
                        if (全选) {
                            for (int c = 0; c < t->列数; c++) {
                                void* v = 单元值(&t->行[r][c]);
                                g_表->列表追加(出, v ? v : 0);
                            }
                        } else {
                            for (int c = 列起; c < 列止; c++) {
                                int 下标 = 找列(t, 记号[c]);
                                if (下标 < 0) continue;
                                void* v = 单元值(&t->行[r][下标]);
                                g_表->列表追加(出, v ? v : 0);
                            }
                        }
                        g_表->列表追加(行集, 出);
                    }
                    free(选中);
                    结果 = 行集;
                }
            }
        }
    } else if (strcmp(记号[0], "更新") == 0 || strcmp(记号[0], "UPDATE") == 0) {
        if (数 < 4) {
            结果 = 抛("更新 语法：更新 表名 设 列 = 值 ...");
        } else {
            const char* 名 = 记号[1];
            int i = 2;
            if (strcmp(记号[i], "设") == 0 || strcmp(记号[i], "SET") == 0) i++;
            char 赋列[64][128];
            单元 赋值[64];
            int 赋值数 = 0;
            int 有条 = 0;
            char 条件列[128] = {0};
            单元 条件值 = {0};
            while (i < 数) {
                if (i + 2 < 数 && strcmp(记号[i + 1], "=") == 0) {
                    if (i + 3 >= 数) {
                        snprintf(条件列, sizeof(条件列), "%s", 记号[i]);
                        条件值 = 解析值(记号[i + 2]);
                        有条 = 1;
                        break;
                    }
                    if (赋值数 < 64) {
                        snprintf(赋列[赋值数], sizeof(赋列[0]), "%s", 记号[i]);
                        赋值[赋值数] = 解析值(记号[i + 2]);
                        赋值数++;
                    }
                    i += 3;
                } else {
                    i++;
                }
            }
            表* t = 找表(库值, 名);
            if (t) {
                for (int r = 0; r < t->行数; r++) {
                    int 保留 = 1;
                    if (有条) {
                        int 序 = 找列(t, 条件列);
                        保留 = 序 >= 0 && 单元相等(&t->行[r][序], &条件值);
                    }
                    if (保留) {
                        for (int k = 0; k < 赋值数; k++) {
                            int 序 = 找列(t, 赋列[k]);
                            if (序 >= 0) t->行[r][序] = 赋值[k];
                        }
                    }
                }
            }
        }
    } else if (strcmp(记号[0], "表名") == 0) {
        void* 名集 = 列表值();
        for (int i = 0; i < 库值->表数; i++) {
            g_表->列表追加(名集, 文本值(库值->表集[i].名));
        }
        结果 = 名集;
    } else if (strcmp(记号[0], "清空") == 0 || strcmp(记号[0], "DROP") == 0) {
        if (数 >= 2) {
            for (int i = 0; i < 库值->表数; i++) {
                if (strcmp(库值->表集[i].名, 记号[1]) == 0) {
                    库值->表集[i].行数 = 0;
                    break;
                }
            }
        }
    } else if (strcmp(记号[0], "删除") == 0 || strcmp(记号[0], "DELETE") == 0) {
        if (数 < 2) {
            结果 = 抛("删除 语法：删除 表名 列 运算符 值");
        } else {
            const char* 名 = 记号[1];
            int i = 2;
            if (i < 数 && (strcmp(记号[i], "从") == 0 || strcmp(记号[i], "FROM") == 0)) i++;
            int 有条 = 0;
            char 条件列[128] = {0}, 条件符[8] = {0};
            单元 条件值 = {0};
            if (i + 2 < 数 &&
                (strcmp(记号[i + 1], "=") == 0 || strcmp(记号[i + 1], "==") == 0 ||
                 strcmp(记号[i + 1], "!=") == 0 || strcmp(记号[i + 1], "<>") == 0 ||
                 strcmp(记号[i + 1], ">") == 0 || strcmp(记号[i + 1], "<") == 0 ||
                 strcmp(记号[i + 1], ">=") == 0 || strcmp(记号[i + 1], "<=") == 0)) {
                snprintf(条件列, sizeof(条件列), "%s", 记号[i]);
                snprintf(条件符, sizeof(条件符), "%s", 记号[i + 1]);
                条件值 = 解析值(记号[i + 2]);
                有条 = 1;
            } else if (i < 数) {
                char 消息[256];
                snprintf(消息, sizeof(消息), "删除：无法理解的条件 “%s”", 记号[i]);
                结果 = 抛(消息);
            }
            if (!结果) {
                表* t = 找表(库值, 名);
                if (t) {
                    int 写 = 0;
                    for (int r = 0; r < t->行数; r++) {
                        int 保留 = 1;
                        if (有条) 保留 = !满足(t, t->行[r], 条件列, 条件符, &条件值);
                        else 保留 = 0;
                        if (保留) t->行[写++] = t->行[r];
                    }
                    t->行数 = 写;
                }
            }
        }
    } else {
        char 消息[256];
        snprintf(消息, sizeof(消息), "不支持的 SQL 语句 “%s”", 记号[0]);
        结果 = 抛(消息);
    }

    释放词(记号, 数);
    return 结果 ? 结果 : g_表->分配空();
}

/* ---------------- 模块函数 ---------------- */

static void* 连接(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* 名 = "默认";
    if (个数 >= 1) {
        const char* s = g_表->取文本(实参[0]);
        if (s) 名 = s;
    }
    取库(名);
    void* d = g_表->分配字典();
    g_表->字典设置(d, 文本值("名字"), 文本值(名));
    return d;
}

static void* 执行(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* 名 = 库名(实参, 个数);
    if (!名) return 抛("需要一个数据库连接");
    const char* sql = 取文参(实参, 个数, 1);
    if (!sql) return 抛("执行 需要 SQL 文本");
    库* 库值 = 取库(名);
    return 执行语句(库值, sql);
}

static void* 表名(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时;
    (void)自身;
    const char* 名 = 库名(实参, 个数);
    if (!名) return 抛("需要一个数据库连接");
    库* 库值 = 取库(名);
    void* 名集 = 列表值();
    for (int i = 0; i < 库值->表数; i++) g_表->列表追加(名集, 文本值(库值->表集[i].名));
    return 名集;
}

static const 源语言_宽函数 函数表[] = {
    {"连接", "connect", 0, 1, 连接},
    {"执行", "execute", 2, 2, 执行},
    {"表名", "tables", 1, 1, 表名},
};

static const 源语言_宽模块 模块 = {
    "数据库",
    1,
    3,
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
