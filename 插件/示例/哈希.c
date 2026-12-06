/* 源语言插件：哈希.c —— 用宽运行时表实现内建 `哈希` 模块（SHA-256 / SHA-1 / MD5）
 *
 * 与内建 `源码/标准库_哈希.rs` 的 `摘要`/`摘要字节` 行为一致：
 * 默认算法 sha256，算法名去空白并转小写，未知算法抛 ValueError。
 * 输入接受 文本 / 字节串（字节数组经宽表 `取字节` 也支持）。
 */
#include "源语言_宽.h"
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stdio.h>

static const 源语言_插件运行时* g_表;

/* ---------------- SHA-256 ---------------- */

static const uint32_t K256[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u,
};

static uint32_t 右旋(uint32_t x, int n) { return (x >> n) | (x << (32 - n)); }

static void 填充(const unsigned char* 数据, size_t 长度, int 大端, unsigned char** 出, size_t* 出长) {
    size_t 总 = 长度 + 1;
    while (总 % 64 != 56) 总++;
    总 += 8;
    unsigned char* 消息 = (unsigned char*)calloc(总, 1);
    if (长度) memcpy(消息, 数据, 长度);
    消息[长度] = 0x80;
    uint64_t 位长 = (uint64_t)长度 * 8u;
    for (int i = 0; i < 8; i++) {
        unsigned char b = (unsigned char)((位长 >> (8 * (大端 ? (7 - i) : i))) & 0xFF);
        消息[总 - 8 + i] = b;
    }
    *出 = 消息;
    *出长 = 总;
}

static void sha256(const unsigned char* 数据, size_t 长度, unsigned char 出[32]) {
    uint32_t h[8] = {0x6a09e667u, 0xbb67ae85u, 0x3c6ef372u, 0xa54ff53au,
                     0x510e527fu, 0x9b05688cu, 0x1f83d9abu, 0x5be0cd19u};
    unsigned char* 消息 = 0;
    size_t 总 = 0;
    填充(数据, 长度, 1, &消息, &总);
    for (size_t 偏移 = 0; 偏移 < 总; 偏移 += 64) {
        uint32_t w[64];
        for (int i = 0; i < 16; i++) {
            const unsigned char* p = 消息 + 偏移 + 4 * i;
            w[i] = ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | (uint32_t)p[3];
        }
        for (int i = 16; i < 64; i++) {
            uint32_t 序列零 = 右旋(w[i - 15], 7) ^ 右旋(w[i - 15], 18) ^ (w[i - 15] >> 3);
            uint32_t 序列一 = 右旋(w[i - 2], 17) ^ 右旋(w[i - 2], 19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16] + 序列零 + w[i - 7] + 序列一;
        }
        uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], 头二 = h[7];
        for (int i = 0; i < 64; i++) {
            uint32_t 序列一 = 右旋(e, 6) ^ 右旋(e, 11) ^ 右旋(e, 25);
            uint32_t 字符值 = (e & f) ^ ((~e) & g);
            uint32_t 临时一 = 头二 + 序列一 + 字符值 + K256[i] + w[i];
            uint32_t 序列零 = 右旋(a, 2) ^ 右旋(a, 13) ^ 右旋(a, 22);
            uint32_t 主值 = (a & b) ^ (a & c) ^ (b & c);
            uint32_t 临时二 = 序列零 + 主值;
            头二 = g;
            g = f;
            f = e;
            e = d + 临时一;
            d = c;
            c = b;
            b = a;
            a = 临时一 + 临时二;
        }
        h[0] += a;
        h[1] += b;
        h[2] += c;
        h[3] += d;
        h[4] += e;
        h[5] += f;
        h[6] += g;
        h[7] += 头二;
    }
    free(消息);
    for (int i = 0; i < 8; i++) {
        出[4 * i] = (unsigned char)(h[i] >> 24);
        出[4 * i + 1] = (unsigned char)(h[i] >> 16);
        出[4 * i + 2] = (unsigned char)(h[i] >> 8);
        出[4 * i + 3] = (unsigned char)(h[i]);
    }
}

/* ---------------- SHA-1 ---------------- */

static uint32_t 左旋(uint32_t x, int n) { return (x << n) | (x >> (32 - n)); }

static void sha1(const unsigned char* 数据, size_t 长度, unsigned char 出[20]) {
    uint32_t h[5] = {0x67452301u, 0xEFCDAB89u, 0x98BADCFEu, 0x10325476u, 0xC3D2E1F0u};
    unsigned char* 消息 = 0;
    size_t 总 = 0;
    填充(数据, 长度, 1, &消息, &总);
    for (size_t 偏移 = 0; 偏移 < 总; 偏移 += 64) {
        uint32_t w[80];
        for (int i = 0; i < 16; i++) {
            const unsigned char* p = 消息 + 偏移 + 4 * i;
            w[i] = ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | (uint32_t)p[3];
        }
        for (int i = 16; i < 80; i++) w[i] = 左旋(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
        uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
        for (int i = 0; i < 80; i++) {
            uint32_t f, k;
            if (i < 20) { f = (b & c) | (~b & d); k = 0x5A827999u; }
            else if (i < 40) { f = b ^ c ^ d; k = 0x6ED9EBA1u; }
            else if (i < 60) { f = (b & c) | (b & d) | (c & d); k = 0x8F1BBCDCu; }
            else { f = b ^ c ^ d; k = 0xCA62C1D6u; }
            uint32_t 临时 = 左旋(a, 5) + f + e + k + w[i];
            e = d;
            d = c;
            c = 左旋(b, 30);
            b = a;
            a = 临时;
        }
        h[0] += a;
        h[1] += b;
        h[2] += c;
        h[3] += d;
        h[4] += e;
    }
    free(消息);
    for (int i = 0; i < 5; i++) {
        出[4 * i] = (unsigned char)(h[i] >> 24);
        出[4 * i + 1] = (unsigned char)(h[i] >> 16);
        出[4 * i + 2] = (unsigned char)(h[i] >> 8);
        出[4 * i + 3] = (unsigned char)(h[i]);
    }
}

/* ---------------- MD5 ---------------- */

static const uint32_t MD5位移[64] = {
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
};

static void MD5常量(uint32_t 表[64]) {
    /* floor(abs(sin(i+1)) * 2^32) 的标准表（与 Rust 侧 `MD5常量()` 同值） */
    static const uint32_t 标准[64] = {
        0xd76aa478u, 0xe8c7b756u, 0x242070dbu, 0xc1bdceeeu, 0xf57c0fafu, 0x4787c62au, 0xa8304613u, 0xfd469501u,
        0x698098d8u, 0x8b44f7afu, 0xffff5bb1u, 0x895cd7beu, 0x6b901122u, 0xfd987193u, 0xa679438eu, 0x49b40821u,
        0xf61e2562u, 0xc040b340u, 0x265e5a51u, 0xe9b6c7aau, 0xd62f105du, 0x02441453u, 0xd8a1e681u, 0xe7d3fbc8u,
        0x21e1cde6u, 0xc33707d6u, 0xf4d50d87u, 0x455a14edu, 0xa9e3e905u, 0xfcefa3f8u, 0x676f02d9u, 0x8d2a4c8au,
        0xfffa3942u, 0x8771f681u, 0x6d9d6122u, 0xfde5380cu, 0xa4beea44u, 0x4bdecfa9u, 0xf6bb4b60u, 0xbebfbc70u,
        0x289b7ec6u, 0xeaa127fau, 0xd4ef3085u, 0x04881d05u, 0xd9d4d039u, 0xe6db99e5u, 0x1fa27cf8u, 0xc4ac5665u,
        0xf4292244u, 0x432aff97u, 0xab9423a7u, 0xfc93a039u, 0x655b59c3u, 0x8f0ccc92u, 0xffeff47du, 0x85845dd1u,
        0x6fa87e4fu, 0xfe2ce6e0u, 0xa3014314u, 0x4e0811a1u, 0xf7537e82u, 0xbd3af235u, 0x2ad7d2bbu, 0xeb86d391u,
    };
    memcpy(表, 标准, sizeof(标准));
}

static void md5(const unsigned char* 数据, size_t 长度, unsigned char 出[16]) {
    uint32_t 常量[64];
    MD5常量(常量);
    uint32_t 状态[4] = {0x67452301u, 0xefcdab89u, 0x98badcfeu, 0x10325476u};
    unsigned char* 消息 = 0;
    size_t 总 = 0;
    填充(数据, 长度, 0, &消息, &总);
    for (size_t 偏移 = 0; 偏移 < 总; 偏移 += 64) {
        uint32_t m[16];
        for (int i = 0; i < 16; i++) {
            const unsigned char* p = 消息 + 偏移 + 4 * i;
            m[i] = (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
        }
        uint32_t a = 状态[0], b = 状态[1], c = 状态[2], d = 状态[3];
        for (int i = 0; i < 64; i++) {
            uint32_t f;
            int g;
            if (i < 16) { f = (b & c) | (~b & d); g = i; }
            else if (i < 32) { f = (d & b) | (~d & c); g = (5 * i + 1) % 16; }
            else if (i < 48) { f = b ^ c ^ d; g = (3 * i + 5) % 16; }
            else { f = c ^ (b | ~d); g = (7 * i) % 16; }
            uint32_t 临时 = d;
            d = c;
            c = b;
            b = b + 左旋(a + f + 常量[i] + m[g], (int)MD5位移[i]);
            a = 临时;
        }
        状态[0] += a;
        状态[1] += b;
        状态[2] += c;
        状态[3] += d;
    }
    free(消息);
    for (int i = 0; i < 4; i++) {
        出[4 * i] = (unsigned char)(状态[i]);
        出[4 * i + 1] = (unsigned char)(状态[i] >> 8);
        出[4 * i + 2] = (unsigned char)(状态[i] >> 16);
        出[4 * i + 3] = (unsigned char)(状态[i] >> 24);
    }
}

/* ---------------- 参数与返回 ---------------- */

static void* 抛(const char* 异常, const char* 消息) { return g_表->抛出(异常, 消息); }

/* 输入数据：文本 → UTF-8 字节；字节串 → 取字节；其它报 TypeError */
static int 取输入(void* 实参, const unsigned char** 数据, size_t* 长度) {
    if (g_表->是种类(实参, 4)) {
        const char* s = g_表->取文本(实参);
        if (!s) s = "";
        *数据 = (const unsigned char*)s;
        *长度 = strlen(s);
        return 1;
    }
    if (g_表->是种类(实参, 5)) {
        size_t n = 0;
        const void* p = g_表->取字节(实参, &n);
        if (!p) return 0;
        *数据 = (const unsigned char*)p;
        *长度 = n;
        return 1;
    }
    return -1; /* 类型错误 */
}

/* 算法名：去首尾空白、转小写；缺省 sha256；非文本报 TypeError */
static int 取算法(void** 实参, uint32_t 个数, char* 出, size_t 出容) {
    const char* 名 = "sha256";
    if (个数 > 1 && !g_表->是种类(实参[1], 0)) {
        const char* s = g_表->取文本(实参[1]);
        if (!s) return 0; /* TypeError */
        名 = s;
    }
    size_t 起 = 0, 止 = strlen(名);
    while (起 < 止 && (名[起] == ' ' || 名[起] == '\t' || 名[起] == '\n' || 名[起] == '\r')) 起++;
    while (止 > 起 && (名[止 - 1] == ' ' || 名[止 - 1] == '\t' || 名[止 - 1] == '\n' || 名[止 - 1] == '\r')) 止--;
    size_t 长 = 止 - 起;
    if (长 >= 出容) 长 = 出容 - 1;
    for (size_t i = 0; i < 长; i++) {
        char c = 名[起 + i];
        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        出[i] = c;
    }
    出[长] = 0;
    return 1;
}

/* 计算摘要；返回 0 表示成功，-1 未知算法 */
static int 摘要字节(const unsigned char* 数据, size_t 长度, const char* 算法, unsigned char* 出, size_t* 出长) {
    if (strcmp(算法, "sha256") == 0) {
        sha256(数据, 长度, 出);
        *出长 = 32;
        return 0;
    }
    if (strcmp(算法, "sha1") == 0) {
        sha1(数据, 长度, 出);
        *出长 = 20;
        return 0;
    }
    if (strcmp(算法, "md5") == 0) {
        md5(数据, 长度, 出);
        *出长 = 16;
        return 0;
    }
    return -1;
}

static void* 摘要(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时; (void)自身;
    if (个数 < 1) return 抛("类型错误", "摘要 需要一个数据参数");
    const unsigned char* 数据 = 0;
    size_t 长度 = 0;
    int r = 取输入(实参[0], &数据, &长度);
    if (r == -1) return 抛("类型错误", "哈希函数只接受文本或字节数据");
    if (r == 0) return 抛("类型错误", "取字节失败");
    char 算法[32];
    if (!取算法(实参, 个数, 算法, sizeof(算法))) return 抛("类型错误", "哈希算法名必须是文本");
    unsigned char 出[32];
    size_t 出长 = 0;
    if (摘要字节(数据, 长度, 算法, 出, &出长) != 0) {
        char 消息[96];
        snprintf(消息, sizeof(消息), "不支持的哈希算法：%s", 算法);
        return 抛("值错误", 消息);
    }
    char 十六[65];
    for (size_t i = 0; i < 出长; i++) snprintf(十六 + 2 * i, 3, "%02x", 出[i]);
    return g_表->分配文本(十六);
}

static void* 摘要值(const 源语言_运行时* 运行时, void* 自身, uint32_t 个数, void** 实参) {
    (void)运行时; (void)自身;
    if (个数 < 1) return 抛("类型错误", "摘要字节 需要一个数据参数");
    const unsigned char* 数据 = 0;
    size_t 长度 = 0;
    int r = 取输入(实参[0], &数据, &长度);
    if (r == -1) return 抛("类型错误", "哈希函数只接受文本或字节数据");
    if (r == 0) return 抛("类型错误", "取字节失败");
    char 算法[32];
    if (!取算法(实参, 个数, 算法, sizeof(算法))) return 抛("类型错误", "哈希算法名必须是文本");
    unsigned char 出[32];
    size_t 出长 = 0;
    if (摘要字节(数据, 长度, 算法, 出, &出长) != 0) {
        char 消息[96];
        snprintf(消息, sizeof(消息), "不支持的哈希算法：%s", 算法);
        return 抛("值错误", 消息);
    }
    return g_表->分配字节(出, 出长);
}

static const 源语言_宽函数 函数表[] = {
    {"摘要", "sha256", 1, 2, 摘要},
    {"摘要字节", "digest", 1, 2, 摘要值},
};

static const 源语言_宽模块 模块 = {
    "哈希",
    1,
    2,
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
