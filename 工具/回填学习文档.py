# -*- coding: utf-8 -*-
"""把学习文档里 ```源语言 代码块的运行结果，回填到紧跟其后的 ```输出 块。

写文档时先写代码、输出块随便留一行，跑这个脚本让真实输出填进去，
再用 工具\\检查学习文档.py 复核。

    python 工具\\回填学习文档.py            # 全部
    python 工具\\回填学习文档.py 05         # 只处理文件名含 05 的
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


def 跑(代码: str, 临时目录: str, 序号: int):
    路径 = os.path.join(临时目录, f"回填{序号}.y")
    with open(路径, "w", encoding="utf-8", newline="\n") as f:
        f.write(代码)
    进程 = subprocess.run([可执行, 路径], cwd=临时目录, capture_output=True, timeout=60)
    出 = 进程.stdout.decode("utf-8", "replace").replace("\r\n", "\n").strip("\n")
    if 进程.returncode != 0:
        错 = 进程.stderr.decode("utf-8", "replace").replace("\r\n", "\n").strip()
        return None, f"退出码 {进程.returncode}：{错[:400]}"
    return 出, None


def 主():
    参数 = [a for a in sys.argv[1:] if not a.startswith("--")]
    过滤 = 参数[0] if 参数 else None
    改动 = []
    失败 = []

    with tempfile.TemporaryDirectory(prefix="回填", dir=临时根()) as 临时目录:
        for 名 in sorted(os.listdir(文档目录)):
            if not 名.endswith(".md") or (过滤 and 过滤 not in 名):
                continue
            路径 = os.path.join(文档目录, 名)
            文本 = open(路径, encoding="utf-8").read()
            行们 = 文本.split("\n")
            块们 = 切块(文本)
            if not 块们:
                continue

            新行们 = []
            上次 = 0
            序号 = 0
            for 块 in 块们:
                序号 += 1
                出, 错 = 跑(块["代码"], 临时目录, 序号)
                if 错:
                    失败.append(f"{名} 第 {序号} 块：{错}")
                    continue
                新行们.extend(行们[上次:块["输出起"]])
                新行们.append("```输出")
                新行们.extend(出.split("\n") if 出 else [])
                新行们.append("```")
                上次 = 块["输出止"] + 1
            新行们.extend(行们[上次:])
            结果 = "\n".join(新行们)

            if 结果 != 文本:
                open(路径, "w", encoding="utf-8", newline="\n").write(结果)
                改动.append(名)

    for 条 in 失败:
        print("✗ " + 条)
    if 改动:
        print("已回填：" + "、".join(改动))
    print(f"回填完成：{len(改动)} 个文件改过，{len(失败)} 块失败")
    return 0 if not 失败 else 1


if __name__ == "__main__":
    sys.exit(主())
