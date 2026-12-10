# -*- coding: utf-8 -*-
"""检查学习文档里的代码块。

约定：文档中一个 ```源语言 代码块后面紧跟一个 ```输出 代码块，
代码能跑通、输出与 ```输出 块逐行一致，就算通过。

    python 工具\\检查学习文档.py            # 检查全部
    python 工具\\检查学习文档.py 03         # 只检查文件名含 03 的
    python 工具\\检查学习文档.py --列出     # 只列出各文件有多少块
"""
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from 学习文档解析 import 切块  # noqa: E402

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def 临时根():
    """临时目录的父目录：放在仓库里，避开系统 TEMP 的权限问题。"""
    目录 = os.path.join(根, "工具", ".学习临时")
    os.makedirs(目录, exist_ok=True)
    return 目录
文档目录 = os.path.join(根, "文档", "学习")
可执行 = os.path.join(根, "target", "release", "源语言.exe")


def 跑一段(代码: str, 临时目录: str, 序号: int):
    路径 = os.path.join(临时目录, f"块{序号}.y")
    with open(路径, "w", encoding="utf-8", newline="\n") as f:
        f.write(代码)
    进程 = subprocess.run([可执行, 路径], cwd=临时目录, capture_output=True, timeout=60)
    输出 = 进程.stdout.decode("utf-8", "replace").replace("\r\n", "\n")
    if 进程.returncode != 0:
        错误 = 进程.stderr.decode("utf-8", "replace").replace("\r\n", "\n")
        return 输出, f"退出码 {进程.returncode}：{错误.strip()[:300]}"
    return 输出, None


def 主():
    参数 = [a for a in sys.argv[1:] if not a.startswith("--")]
    过滤 = 参数[0] if 参数 else None
    只看 = "--列出" in sys.argv

    文件们 = []
    if os.path.isdir(文档目录):
        for 名 in sorted(os.listdir(文档目录)):
            if 名.endswith(".md") and (not 过滤 or 过滤 in 名):
                文件们.append(os.path.join(文档目录, 名))
    if not 文件们:
        print("没有找到学习文档（文档/学习/*.md）")
        return 1

    总块 = 总过 = 0
    失败明细 = []
    with tempfile.TemporaryDirectory(prefix="学习文档", dir=临时根()) as 临时目录:
        for 路径 in 文件们:
            文本 = open(路径, encoding="utf-8").read()
            块们 = 切块(文本)
            名 = os.path.basename(路径)
            if 只看:
                print(f"{名}：{len(块们)} 块")
                continue
            过 = 0
            for i, 块 in enumerate(块们, 1):
                总块 += 1
                输出, 错误 = 跑一段(块["代码"], 临时目录, i)
                if 错误:
                    失败明细.append(f"{名} 第 {i} 块：{错误}")
                    continue
                实际 = [行.rstrip() for 行 in 输出.strip("\n").split("\n") if 行.strip() != ""]
                期望 = [行.rstrip() for 行 in 块["输出"] if 行.strip() != ""]
                if 实际 != 期望:
                    失败明细.append(
                        f"{名} 第 {i} 块：输出不一致\n  期望：{期望[:6]}\n  实际：{实际[:6]}"
                    )
                    continue
                过 += 1
            总过 += 过
            if 块们:
                print(f"[{'通过' if 过 == len(块们) else '失败'}] {名}：{过}/{len(块们)}")

    if 只看:
        return 0

    print()
    for 条 in 失败明细:
        print("✗ " + 条)
    print(f"\n学习文档检查：通过 {总过} / {总块}")
    return 0 if not 失败明细 else 1


if __name__ == "__main__":
    sys.exit(主())
