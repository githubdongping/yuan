/* 网络请求：内建 `网络请求` 的重模块外置（宽 ABI v1）。
 *
 * 对齐内建语义（`源码/标准库/网络调度选择器.rs`）：
 *   解析网址(网址)                  -> {方案, 主机, 端口, 路径, 查询}
 *   打开(网址[, 超时毫秒])           -> {状态, 头, 正文}（只支持 http://）
 *   获取(网址[, 超时毫秒])           -> 正文文本
 *
 * 构建：gcc -shared -std=c99 -O2 -I 插件\示例 -o 插件\构建\网络请求.dll 插件\示例\网络请求.c -lws2_32
 */
#include "源语言_宽.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#else
#include <netdb.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

static const 源语言_插件运行时* g_表 = NULL;

/* ---- 小型动态缓冲 ---- */
typedef struct {
    char* 数据;
    size_t 长;
    size_t 容;
} 缓冲;

static void 缓冲初始化(缓冲* b) { b->数据 = NULL; b->长 = 0; b->容 = 0; }

static void 缓冲追加(缓冲* b, const char* 段, size_t n) {
    if (b->长 + n + 1 > b->容) {
        size_t 新容 = b->容 ? b->容 * 2 : 256;
        while (新容 < b->长 + n + 1) 新容 *= 2;
        b->数据 = (char*)realloc(b->数据, 新容);
        b->容 = 新容;
    }
    memcpy(b->数据 + b->长, 段, n);
    b->长 += n;
    b->数据[b->长] = '\0';
}

static char* 缓冲取走(缓冲* b) {
    char* s = b->数据 ? b->数据 : (char*)calloc(1, 1);
    b->数据 = NULL;
    return s;
}

static void* 错(const char* 消息) {
    return g_表->抛出("OSError", 消息);
}

/* 取实参文本；NULL 表示类型不符。 */
static const char* 取文(void* v) {
    if (!v || !g_表->是种类(v, 4)) return NULL;
    return g_表->取文本(v);
}

/* 把 `http://主机[:端口]/路径` 拆开；成功时写入 host/port/path（调用者 free）。 */
static int 拆网址(const char* 网址, char** host, int* port, char** path, char* 错消息, size_t 错长) {
    if (strncmp(网址, "http://", 7) != 0) {
        snprintf(错消息, 错长, "只支持 http:// 网址：%s", 网址);
        return 0;
    }
    const char* 其余 = 网址 + 7;
    const char* 斜杠 = strchr(其余, '/');
    size_t 权长 = 斜杠 ? (size_t)(斜杠 - 其余) : strlen(其余);
    char* 权 = (char*)malloc(权长 + 1);
    memcpy(权, 其余, 权长);
    权[权长] = '\0';
    const char* 冒号 = strrchr(权, ':');
    if (冒号) {
        *port = atoi(冒号 + 1);
        if (*port <= 0) *port = 80;
        size_t 主长 = (size_t)(冒号 - 权);
        权[主长] = '\0';
    } else {
        *port = 80;
    }
    *host = 权;
    *path = strdup(斜杠 ? 斜杠 : "/");
    return 1;
}

/* 发一个 GET，拿回完整响应；成功返回 1。 */
static int 发请求(const char* 网址, int 超时毫秒, 缓冲* 响应, char* 错消息, size_t 错长) {
    char *host = NULL, *path = NULL;
    int port = 80;
    if (!拆网址(网址, &host, &port, &path, 错消息, 错长)) return 0;

#ifdef _WIN32
    static int 已启动 = 0;
    if (!已启动) {
        WSADATA w;
        if (WSAStartup(MAKEWORD(2, 2), &w) != 0) {
            snprintf(错消息, 错长, "初始化套接字失败");
            free(host);
            free(path);
            return 0;
        }
        已启动 = 1;
    }
#endif

    char 端口文本[16];
    snprintf(端口文本, sizeof 端口文本, "%d", port);
    struct addrinfo 提示;
    memset(&提示, 0, sizeof 提示);
    提示.ai_family = AF_UNSPEC;
    提示.ai_socktype = SOCK_STREAM;
    struct addrinfo* 结果 = NULL;
    int 码 = getaddrinfo(host, 端口文本, &提示, &结果);
    if (码 != 0) {
        snprintf(错消息, 错长, "解析主机 %s 失败", host);
        free(host);
        free(path);
        return 0;
    }

    int 套 = -1;
    for (struct addrinfo* p = 结果; p; p = p->ai_next) {
        套 = (int)socket(p->ai_family, p->ai_socktype, p->ai_protocol);
        if (套 < 0) continue;
#ifdef _WIN32
        DWORD 超时 = (DWORD)超时毫秒;
        setsockopt(套, SOL_SOCKET, SO_RCVTIMEO, (const char*)&超时, sizeof 超时);
        setsockopt(套, SOL_SOCKET, SO_SNDTIMEO, (const char*)&超时, sizeof 超时);
#else
        struct timeval 超时;
        超时.tv_sec = 超时毫秒 / 1000;
        超时.tv_usec = (超时毫秒 % 1000) * 1000;
        setsockopt(套, SOL_SOCKET, SO_RCVTIMEO, &超时, sizeof 超时);
        setsockopt(套, SOL_SOCKET, SO_SNDTIMEO, &超时, sizeof 超时);
#endif
        if (connect(套, p->ai_addr, (int)p->ai_addrlen) == 0) break;
#ifdef _WIN32
        closesocket(套);
#else
        close(套);
#endif
        套 = -1;
    }
    freeaddrinfo(结果);
    if (套 < 0) {
        snprintf(错消息, 错长, "连接 %s:%d 失败", host, port);
        free(host);
        free(path);
        return 0;
    }

    缓冲 请求;
    缓冲初始化(&请求);
    char 头一段[1024];
    snprintf(头一段, sizeof 头一段, "GET %s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n", path, host);
    缓冲追加(&请求, 头一段, strlen(头一段));
    size_t 已发 = 0;
    while (已发 < 请求.长) {
        int n = (int)send(套, 请求.数据 + 已发, (int)(请求.长 - 已发), 0);
        if (n <= 0) break;
        已发 += (size_t)n;
    }
    free(请求.数据);
    free(host);
    free(path);

    缓冲初始化(响应);
    char 段[4096];
    for (;;) {
        int n = (int)recv(套, 段, (int)sizeof 段, 0);
        if (n <= 0) break;
        缓冲追加(响应, 段, (size_t)n);
    }
#ifdef _WIN32
    closesocket(套);
#else
    close(套);
#endif
    if (响应->长 == 0) {
        snprintf(错消息, 错长, "读取响应失败");
        return 0;
    }
    return 1;
}

/* ---- 模块函数 ---- */

static void* 函数_解析网址(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时; (void)自身;
    if (个数 < 1) return 错("解析网址() 需要 1 个参数");
    const char* 网址 = 取文(实参[0]);
    if (!网址) return 错("解析网址() 的第一个参数必须是文本");

    const char* 方案起 = strstr(网址, "://");
    char 方案[32] = "";
    const char* 其余 = 网址;
    if (方案起) {
        size_t n = (size_t)(方案起 - 网址);
        if (n >= sizeof 方案) n = sizeof 方案 - 1;
        memcpy(方案, 网址, n);
        方案[n] = '\0';
        其余 = 方案起 + 3;
    }
    const char* 斜杠 = strchr(其余, '/');
    size_t 权长 = 斜杠 ? (size_t)(斜杠 - 其余) : strlen(其余);
    char* 权 = (char*)malloc(权长 + 1);
    memcpy(权, 其余, 权长);
    权[权长] = '\0';
    char* 路径段 = strdup(斜杠 ? 斜杠 : "/");
    char 主机[256];
    strncpy(主机, 权, sizeof 主机 - 1);
    主机[sizeof 主机 - 1] = '\0';
    long 端口 = 0;
    char* 冒号 = strrchr(主机, ':');
    if (冒号) {
        *冒号 = '\0';
        端口 = atol(冒号 + 1);
    }
    free(权);

    char* 问号 = strchr(路径段, '?');
    char* 查询 = strdup("");
    if (问号) {
        *问号 = '\0';
        查询 = strdup(问号 + 1);
    }

    void* d = g_表->分配字典();
    g_表->字典设置(d, g_表->分配文本("方案"), g_表->分配文本(方案));
    g_表->字典设置(d, g_表->分配文本("主机"), g_表->分配文本(主机));
    g_表->字典设置(d, g_表->分配文本("端口"), 端口 > 0 ? g_表->分配整数((int64_t)端口) : g_表->分配空());
    g_表->字典设置(d, g_表->分配文本("路径"), g_表->分配文本(路径段));
    g_表->字典设置(d, g_表->分配文本("查询"), g_表->分配文本(查询));
    free(路径段);
    free(查询);
    return d;
}

static void* 函数_打开(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时; (void)自身;
    if (个数 < 1) return 错("打开() 需要至少 1 个参数");
    const char* 网址 = 取文(实参[0]);
    if (!网址) return 错("打开() 的第一个参数必须是文本");
    int 超时 = 5000;
    if (个数 >= 2 && 实参[1] && g_表->是种类(实参[1], 2)) {
        超时 = (int)g_表->取整数(实参[1]);
        if (超时 <= 0) 超时 = 5000;
    }

    缓冲 响应;
    char 错消息[512];
    if (!发请求(网址, 超时, &响应, 错消息, sizeof 错消息)) return 错(错消息);

    char* 全 = 缓冲取走(&响应);
    char* 分界 = strstr(全, "\r\n\r\n");
    char* 正文 = strdup("");
    if (分界) {
        *分界 = '\0';
        正文 = strdup(分界 + 4);
    }
    long 状态 = 0;
    {
        char* 空格 = strchr(全, ' ');
        if (空格) 状态 = atol(空格 + 1);
    }
    void* d = g_表->分配字典();
    g_表->字典设置(d, g_表->分配文本("状态"), g_表->分配整数((int64_t)状态));
    g_表->字典设置(d, g_表->分配文本("头"), g_表->分配文本(全));
    g_表->字典设置(d, g_表->分配文本("正文"), g_表->分配文本(正文));
    free(全);
    free(正文);
    return d;
}

static void* 函数_获取(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时; (void)自身;
    if (个数 < 1) return 错("获取() 需要至少 1 个参数");
    const char* 网址 = 取文(实参[0]);
    if (!网址) return 错("获取() 的第一个参数必须是文本");
    int 超时 = 5000;
    if (个数 >= 2 && 实参[1] && g_表->是种类(实参[1], 2)) {
        超时 = (int)g_表->取整数(实参[1]);
        if (超时 <= 0) 超时 = 5000;
    }
    缓冲 响应;
    char 错消息[512];
    if (!发请求(网址, 超时, &响应, 错消息, sizeof 错消息)) return 错(错消息);
    char* 全 = 缓冲取走(&响应);
    char* 正文 = strdup("");
    char* 分界 = strstr(全, "\r\n\r\n");
    if (分界) {
        free(正文);
        正文 = strdup(分界 + 4);
    }
    void* r = g_表->分配文本(正文);
    free(全);
    free(正文);
    return r;
}

static const 源语言_宽函数 函数表[] = {
    {"解析网址", "parse_url", 1, 1, 函数_解析网址},
    {"打开", "open", 1, 2, 函数_打开},
    {"获取", "get", 1, 2, 函数_获取},
};

static const 源语言_宽模块 模块 = {
    "网络请求", 1, sizeof 函数表 / sizeof 函数表[0], 函数表, NULL, NULL,
};

int 源语言_插件入口_宽(const 源语言_插件运行时* 运行时, const 源语言_宽模块** 输出) {
    if (!运行时 || 运行时->版本 < 1) return 1;
    g_表 = 运行时;
    if (输出) *输出 = &模块;
    return 0;
}
