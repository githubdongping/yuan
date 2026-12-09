# -*- coding: utf-8 -*-
"""把每份基础包说明书里「## 怎么用」下面的第一个 ```源语言 代码块真跑一遍。

说明书不能只是好看：示例必须能跑通，否则照着抄的用户会踩坑。
所以本工具把代码块写成临时 `.y` 文件，交给 `源语言` 执行，
按退出码判断通过与否，并检查输出里有没有 `错误` / `回溯`。

用法：
    python 工具\跑说明书示例.py              # 跑全部
    python 工具\跑说明书示例.py 数学 正则     # 只跑指定几个包
"""

import io
import os
import re
import subprocess
import sys
import tempfile

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
手册目录 = os.path.join(根, "文档", "库")

块正则 = re.compile(r"```源语言[ \t]*\n(.*?)```", re.S)


def 找解释器():
    候选 = [
        os.path.join(根, "target", "release", "源语言.exe"),
        os.path.join(根, "target", "release", "源语言"),
        os.path.join(根, "target", "debug", "源语言.exe"),
    ]
    for 路径 in 候选:
        if os.path.isfile(路径):
            return 路径
    return None


def 取示例(手册路径):
    文本 = io.open(手册路径, encoding="utf-8").read()
    位置 = 文本.find("## 怎么用")
    if 位置 < 0:
        return None, "没有「## 怎么用」这一节"
    之后 = 文本[位置:]
    m = 块正则.search(之后)
    if not m:
        return None, "「## 怎么用」下面没有 ```源语言 代码块"
    return m.group(1), ""


def 跑一个(手册路径, 解释器):
    代码, 错 = 取示例(手册路径)
    if 代码 is None:
        return False, 错
    # 临时文件名必须唯一：几个进程同时跑这个脚本时共用一个名字会互相覆盖
    临时 = os.path.join(tempfile.gettempdir(),
                        "_说明书示例_%d_%d.y" % (os.getpid(), len(代码)))
    try:
        io.open(临时, "w", encoding="utf-8", newline="\n").write(代码)
        进程 = subprocess.run([解释器, 临时], capture_output=True, text=True,
                              encoding="utf-8", errors="replace", timeout=60)
    except Exception as 异:
        return False, "跑不起来：%s" % 异
    finally:
        try:
            os.remove(临时)
        except OSError:
            pass
    输出 = (进程.stdout or "") + (进程.stderr or "")
    if 进程.returncode != 0:
        末尾 = 输出.strip().splitlines()[-3:]
        return False, "退出码 %d：%s" % (进程.returncode, " / ".join(末尾))
    if "回溯" in 输出 or "错误：" in 输出:
        return False, "运行期报错：%s" % 输出.strip().splitlines()[-1]
    return True, ""


def 主():
    解释器 = 找解释器()
    if not 解释器:
        print("找不到 源语言 可执行文件，先 cargo build --release")
        return 2
    if not os.path.isdir(手册目录):
        print("没有 文档/库 目录")
        return 2
    名字们 = sys.argv[1:]
    手册们 = []
    for 名 in sorted(os.listdir(手册目录)):
        if not 名.endswith(".md") or 名 == "清单.md":
            continue
        if 名字们 and os.path.splitext(名)[0] not in 名字们:
            continue
        手册们.append(os.path.join(手册目录, 名))

    通过 = 0
    失败 = []
    for 手册 in 手册们:
        名 = os.path.splitext(os.path.basename(手册))[0]
        好, 原因 = 跑一个(手册, 解释器)
        if 好:
            通过 += 1
        else:
            失败.append((名, 原因))
    print("说明书示例：%d / %d 通过" % (通过, 通过 + len(失败)))
    for 名, 原因 in 失败:
        print("  [失败] %s：%s" % (名, 原因))
    return 1 if 失败 else 0


if __name__ == "__main__":
    sys.exit(主())
