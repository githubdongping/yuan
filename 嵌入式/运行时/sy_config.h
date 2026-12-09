// 源语言运行时 · 编译期配置
//
// 运行时是 C99、零依赖、可裁剪的。所有尺寸都在这里用宏定死，
// 改宏就能把同一份运行时塞进 8KB / 16KB / 32KB 的芯片。
#ifndef SY_CONFIG_H
#define SY_CONFIG_H

// 字节码格式版本：必须与桌面主仓 `源码/编译/字节码格式.rs` 的 `版本`
// 以及两仓根的 `字节码格式版本.txt` 完全相等。
// 什么时候 +1：见 `源码/编译/字节码格式.rs` 里的「什么时候必须 +1」。
#ifndef SY_字节码格式版本
#define SY_字节码格式版本 1u
#endif

// 运行时堆大小（字节）。bump 分配器从这里切，帧结束整体回收。
//   STM32F0（8KB RAM）建议 4096
//   STM32F4（128KB RAM）建议 16384
//   ESP32（320KB RAM）建议 65536
#ifndef SY_堆大小
#define SY_堆大小 16384u
#endif

// 解释器栈深度。每层调用占一个槽；递归上限 = SY_栈深 - 2。
#ifndef SY_栈深
#define SY_栈深 128u
#endif

// 同名变量哈希桶数量。2 的幂；变量名越多越大。
// 内存统计：为 1 时在程序结束把文本池/列表池/单元池峰值打到 stdout。
// 默认 0（不统计、无开销）；门禁/预算测量时用 `-DSY_统计内存=1` 覆盖。
#ifndef SY_统计内存
#define SY_统计内存 0
#endif
#ifndef SY_字典容量
#define SY_字典容量 64u
#endif

// 单次分配上限（防止 8KB 芯片上误判成「内存泄漏」）。
#ifndef SY_单块上限
#define SY_单块上限 (SY_堆大小)

/* 类（M4）：类对象个数 / 每个类的方法数 / 实例个数 / 每个实例的属性数 */
#define SY_类槽 8u
#define SY_类项数 16u
#define SY_实例槽 16u
#define SY_处理器深 16u
#define SY_实例属性数 8u
#endif

// 列表元素池槽数（每槽 16 字节；`[a, b, c]` 与 append 类构造从这里切）。
#ifndef SY_列表槽
#define SY_单元槽 256
#define SY_列表槽 256u
#endif

// 每层调用帧的局部槽数（函数参数 + 临时变量）。
#ifndef SY_局部深
#define SY_局部深 8u
#endif

// 文本拼接池（M1 的 `+` 与 构建文本 从这里切；只增不减）。
#ifndef SY_文本池大小
#define SY_文本池大小 4096u
#endif

// 是否开启运行时自检（边界检查、未初始化检测）。发布时可关。
#ifndef SY_自检
#define SY_自检 1
#endif

// 回调：板级把这段文本送到串口 / 屏幕。由板级实现（BSP）。
// 运行时只调用它，不假设任何 I/O 设备。
void 板级_写(const char *文本, unsigned 长度);

// 板级初始化（时钟、串口）。运行时启动时调用一次。
void 板级_初始化(void);

// 毫秒时钟（用于 `时间.单调毫秒` 之类）。板级实现。
unsigned long 板级_毫秒(void);

#endif // SY_CONFIG_H
