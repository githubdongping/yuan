"""测量嵌入式用例的运行时池峰值，并写入 嵌入式/项目规划.md 的「内存预算」段。

用法：python 工具/测量嵌入式内存.py [--写文档]
"""

import io
import os
import re
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(根)

gcc = os.path.join(r"D:\msys64\ucrt64\bin", "gcc.exe")
if not os.path.exists(gcc):
    gcc = "gcc"
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__))))
from 平台 import 后缀 as 平台后缀  # noqa: E402

导出器 = os.path.join("嵌入式", "导出器", "target", "debug", "导出器" + 平台后缀)
运行时 = os.path.join("嵌入式", "运行时")
os.makedirs("构建", exist_ok=True)

模式 = re.compile(r"文本峰值 (\d+) / (\d+) 字节，列表峰值 (\d+) / (\d+) 槽，单元峰值 (\d+) / (\d+) 槽")
行集 = []
for 文件 in sorted(os.listdir(os.path.join("测试", "嵌入式"))):
    if not 文件.endswith(".y"):
        continue
    源 = os.path.join("测试", "嵌入式", 文件)
    c = os.path.join("构建", "内存_程序.c")
    结果 = subprocess.run([导出器, 源, "--输出", c], capture_output=True)
    if 结果.returncode != 0:
        行集.append((文件, "导出失败", "", ""))
        continue
    exe = os.path.join("构建", "内存_程序" + 平台后缀)
    编译 = subprocess.run(
        [
            gcc, "-std=c99", "-O1", "-w", "-DSY_统计内存=1", "-I", 运行时, c,
            os.path.join(运行时, "sy_vm.c"), os.path.join(运行时, "sy_主.c"),
            os.path.join(运行时, "sy_平台_主机.c"), "-o", exe,
        ],
        capture_output=True,
    )
    if 编译.returncode != 0:
        行集.append((文件, "编译失败", "", ""))
        continue
    try:
        输出 = subprocess.run([exe], capture_output=True, timeout=30).stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        行集.append((文件, "运行超时", "", ""))
        continue
    命中 = 模式.search(输出)
    if not 命中:
        行集.append((文件, "无统计输出", "", ""))
        continue
    行集.append((文件, 命中.group(1), 命中.group(3), 命中.group(5)))

表 = ["| 用例 | 文本池峰值（字节） | 列表池峰值（槽） | 单元池峰值（槽） |", "|---|---:|---:|---:|"]
for 文件, 文, 列, 单 in 行集:
    表.append(f"| `{文件}` | {文} | {列} | {单} |")
表.append("")
表.append(f"预算口径：文本池 {4096} 字节、列表池 {256} 槽（16 字节/槽）、单元池 {256} 槽（16 字节/槽）；" "统计开关 `-DSY_统计内存=1`（默认关闭，无开销）。")
表文 = "\n".join(表)

if "--写文档" in sys.argv:
    p = os.path.join("嵌入式", "项目规划.md")
    s = io.open(p, encoding="utf-8").read()
    开始 = "<!-- 内存预算开始 -->"
    结束 = "<!-- 内存预算结束 -->"
    块 = f"{开始}\n\n{表文}\n\n{结束}"
    if 开始 in s and 结束 in s:
        s = re.sub(r"<!-- 内存预算开始 -->.*?<!-- 内存预算结束 -->", 块, s, flags=re.S)
    else:
        anchor = "## M7"
        assert anchor in s
        s = s.replace(anchor, f"## 内存预算（实测）\n\n{块}\n\n{anchor}", 1)
    io.open(p, "w", encoding="utf-8", newline="\n").write(s)
    print("已写入 嵌入式/项目规划.md")

print(表文)
