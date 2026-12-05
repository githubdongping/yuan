# -*- coding: utf-8 -*-
"""基准：冷启动、整数循环、release 体积。

用法：python 工具/基准.py [--次数 N]
输出：终端表格 + `工具/基准结果.txt`（人读表 + 一行 JSON 供门禁读取）。
说明：
  - 循环基准用同一个 300 万次整数循环，分别跑 release 版源语言与 CPython，比较整进程耗时；
  - CPython 不存在时自动跳过对比（门禁在无 CPython 的机器上视为「未知」，不判失败）。
"""

import json
import os
import subprocess
import sys
import time

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
exe = os.path.join(根, "target", "release", "源语言.exe")
结果文件 = os.path.join(根, "工具", "基准结果.txt")

启动代码 = "打印(1)"

循环代码 = """定义 累加():
    和 = 0
    循环 i 在 范围(3000000):
        和 = 和 + i
    返回 和
打印(累加())
"""

循环代码_py = """def 累加():
    和 = 0
    for i in range(3000000):
        和 = 和 + i
    return 和
print(累加())
"""


def 跑一次(命令, cwd=None):
    开始 = time.perf_counter()
    r = subprocess.run(命令, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    耗时 = time.perf_counter() - 开始
    if r.returncode != 0:
        raise RuntimeError("命令失败：%r\n%s" % (命令, r.stderr.decode("utf-8", "replace")))
    return 耗时


def 取最快(命令, 次数):
    return min(跑一次(命令) for _ in range(次数))


def 主():
    次数 = 5
    if "--次数" in sys.argv:
        次数 = int(sys.argv[sys.argv.index("--次数") + 1])
    if not os.path.exists(exe):
        print("缺少 release 可执行文件：%s（先 cargo build --release）" % exe)
        return 2
    体积 = os.path.getsize(exe)
    启动 = 取最快([exe, "-c", 启动代码], 次数) * 1000.0

    临时 = os.path.join(根, "_基准循环.y")
    with open(临时, "w", encoding="utf-8") as f:
        f.write(循环代码)
    try:
        循环 = 取最快([exe, 临时], 次数)
    finally:
        os.remove(临时)

    python = "python"
    p循环 = None
    p启动 = None
    try:
        启动p = 取最快([python, "-c", "print(1)"], 次数) * 1000.0
        临时p = os.path.join(根, "_基准循环.py")
        with open(临时p, "w", encoding="utf-8") as f:
            f.write(循环代码_py)
        try:
            循环p = 取最快([python, 临时p], 次数)
        finally:
            os.remove(临时p)
    except Exception:
        启动p = None
        循环p = None

    倍率 = (循环 / 循环p) if 循环p else None
    行 = []
    行.append("源语言 基准结果（%s）" % time.strftime("%Y-%m-%d %H:%M:%S"))
    行.append("可执行：%s" % exe)
    行.append("体积：%.2f MB（%d 字节）" % (体积 / 1048576.0, 体积))
    行.append("冷启动（-c 打印(1)，最快 %d 次）：%.1f ms" % (次数, 启动))
    行.append("整数循环 300 万次：%.2f s" % 循环)
    if 循环p:
        行.append("整数循环 300 万次（CPython）：%.2f s" % 循环p)
        行.append("冷启动（CPython）：%.1f ms" % 启动p)
        行.append("相对 CPython 倍率：%.2f×" % 倍率)
    else:
        行.append("CPython：未找到，跳过对比")
    文本 = "\n".join(行) + "\n\n" + json.dumps(
        {
            "体积字节": 体积,
            "启动毫秒": round(启动, 1),
            "循环秒": round(循环, 3),
            "循环秒_cpython": round(循环p, 3) if 循环p else None,
            "倍率": round(倍率, 2) if 倍率 else None,
        },
        ensure_ascii=False,
    ) + "\n"
    with open(结果文件, "w", encoding="utf-8") as f:
        f.write(文本)
    print(文本)
    return 0


if __name__ == "__main__":
    sys.exit(主())
