"""基准：冷启动、整数循环、方法调用、字典、字符串拼接、release 体积。

用法：python 工具/基库.py [--次数 N]   （旧名 基准.py 仍可用）
输出：终端表格 + `工具/基准结果.txt`（人读表 + 一行 JSON 供门禁读取）。
说明：
  - 每项都是整进程耗时，与 CPython 同机对比；CPython 缺失时跳过对比（门禁视为「未知」）。
"""

import json
import os
import subprocess
import sys
import time

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(根, "工具"))
from 平台 import 可执行  # noqa: E402

exe = 可执行(根)
结果文件 = os.path.join(根, "工具", "基准结果.txt")

用例 = {}

用例["启动"] = ("打印(1)", "print(1)")

用例["循环"] = (
    """定义 累加():
    和 = 0
    循环 i 在 范围(3000000):
        和 = 和 + i
    返回 和
打印(累加())
""",
    """def 累加():
    和 = 0
    for i in range(3000000):
        和 = 和 + i
    return 和
print(累加())
""",
)

用例["方法调用"] = (
    """类 计数器:
    定义 __初始化__(自身):
        自身.值 = 0
    定义 加(自身, n):
        自身.值 = 自身.值 + n
        返回 自身.值

c = 计数器()
i = 0
循环 i 在 范围(1000000):
    c.加(1)
打印(c.值)
""",
    """class 计数器:
    def __init__(self):
        self.值 = 0
    def 加(self, n):
        self.值 = self.值 + n
        return self.值

c = 计数器()
for i in range(1000000):
    c.加(1)
print(c.值)
""",
)

用例["字典"] = (
    """d = {}
循环 i 在 范围(300000):
    d[i % 1000] = i
和 = 0
循环 k 在 d:
    和 = 和 + d[k]
打印(和)
""",
    """d = {}
for i in range(300000):
    d[i % 1000] = i
和 = 0
for k in d:
    和 = 和 + d[k]
print(和)
""",
)

用例["字符串拼接"] = (
    """部分 = []
循环 i 在 范围(50000):
    部分.添加("项" + 文本(i % 10))
合并 = \"\".拼接(部分)
打印(长度(合并))
""",
    """部分 = []
for i in range(50000):
    部分.append("项" + str(i % 10))
合并 = \"\".拼接(部分)
print(len(合并))
""",
)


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
    python = "python"

    结果 = {}
    for 名, (代码, 代码py) in 用例.items():
        if 名 == "启动":
            结果[名] = {"源语言": 取最快([exe, "-c", 代码], 次数) * 1000.0}
            try:
                结果[名]["CPython"] = 取最快([python, "-c", 代码py], 次数) * 1000.0
            except Exception:
                结果[名]["CPython"] = None
            结果[名]["单位"] = "ms"
            continue
        临时 = os.path.join(根, "_基准_%s.y" % 名)
        with open(临时, "w", encoding="utf-8") as f:
            f.write(代码)
        try:
            甲 = 取最快([exe, 临时], 次数)
        finally:
            os.remove(临时)
        临时p = os.path.join(根, "_基准_%s.py" % 名)
        with open(临时p, "w", encoding="utf-8") as f:
            f.write(代码py)
        try:
            乙 = 取最快([python, 临时p], 次数)
        except Exception:
            乙 = None
        finally:
            if os.path.exists(临时p):
                os.remove(临时p)
        结果[名] = {"源语言": 甲, "CPython": 乙, "单位": "s"}

    行 = []
    行.append("源语言 基准结果（%s）" % time.strftime("%Y-%m-%d %H:%M:%S"))
    行.append("可执行：%s" % exe)
    行.append("体积：%.2f MB（%d 字节）" % (体积 / 1048576.0, 体积))
    行.append("")
    行.append("| 项目 | 源语言 | CPython | 倍率 |")
    行.append("|---|---:|---:|---:|")
    json结果 = {"体积字节": 体积}
    for 名, 项 in 结果.items():
        单位 = 项["单位"]
        甲 = 项["源语言"]
        乙 = 项["CPython"]
        倍率 = (甲 / 乙) if 乙 else None
        行.append(
            "| %s | %.3f %s | %s | %s |"
            % (
                名,
                甲,
                "ms" if 单位 == "ms" else "秒",
                (("%.3f ms" if 单位 == "ms" else "%.3f 秒") % 乙) if 乙 else "跳过",
                ("%.2f×" % 倍率) if 倍率 else "—",
            )
        )
        json结果[名] = round(甲, 3)
        json结果[名 + "_cpython"] = round(乙, 3) if 乙 else None
        json结果[名 + "_倍率"] = round(倍率, 2) if 倍率 else None

    # 兼容字段：门禁读「启动毫秒 / 循环秒 / 倍率」
    json结果["启动毫秒"] = round(结果["启动"]["源语言"], 1)
    json结果["循环秒"] = round(结果["循环"]["源语言"], 3)
    json结果["循环秒_cpython"] = round(结果["循环"]["CPython"], 3) if 结果["循环"]["CPython"] else None
    json结果["倍率"] = round(结果["循环"]["源语言"] / 结果["循环"]["CPython"], 2) if 结果["循环"]["CPython"] else None

    文本 = "\n".join(行) + "\n\n" + json.dumps(json结果, ensure_ascii=False) + "\n"
    with open(结果文件, "w", encoding="utf-8") as f:
        f.write(文本)
    print(文本)
    return 0


if __name__ == "__main__":
    sys.exit(主())
