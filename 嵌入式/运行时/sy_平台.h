/* sy_平台.h —— 板级抽象（M6）：运行时只依赖这三个回调，板级各自实现。
 *
 * 约定：
 *   - `板级_*` 由板级文件（`嵌入式/板级/<板>/`）或宿主桩（`sy_平台_主机.c`）提供；
 *   - `sy_入口()` 由 `sy_主.c` 提供：初始化板级 → 跑 `SY_主程序` → 返回退出码；
 *   - MCU 的 `main()` / `Reset_Handler` 只调用 `sy_入口()`，不直接碰 VM。
 */
#ifndef SY_平台_H
#define SY_平台_H

#ifdef __cplusplus
extern "C" {
#endif

void 板级_初始化(void);

/* 输出一段 UTF-8 文本。嵌入式实现要么阻塞写完，要么进环形缓冲由中断冲刷。 */
void 板级_写(const char *文本, unsigned 长度);

/* 毫秒时基：可返回 0（不使用时间的程序不受影响）。 */
unsigned long 板级_毫秒(void);

int sy_入口(void);

#ifdef __cplusplus
}
#endif

#endif /* SY_平台_H */
