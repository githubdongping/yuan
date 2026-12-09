# -*- coding: utf-8 -*-
"""给还没写说明书的基础包生成骨架（API 一览表自动填好，其余留待人补）。

用法：
    python 工具\生成说明书骨架.py            # 只补缺文件的模块
    python 工具\生成说明书骨架.py --重建      # 缺文件才补（默认）；--重建 会覆盖已有文件
    python 工具\生成说明书骨架.py --清单      # 顺带生成 文档/库/清单.md

骨架里凡是标了「（待补）」的地方，都必须补齐 —— 门禁的检查库说明书.py
会拒绝还带「（待补）」的说明书。
"""

import io
import json
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码目录 = os.path.join(根, "源码")
文档库 = os.path.join(根, "文档", "库")

函数正则 = re.compile(r'\.函数\("([^"]*)",\s*"([^"]*)"')
常量正则 = re.compile(r'\.值\("([^"]*)",\s*"([^"]*)"')
完成正则 = re.compile(r'\.完成\("([^"]*)"\)')


def 扫模块():
    """扫源码，返回 [(模块名, [(中文名, 英文名), ...], [源码路径, ...]), ...]。"""
    结果 = []
    for 目录, _, 名们 in os.walk(源码目录):
        for 名 in sorted(名们):
            if not 名.endswith(".rs"):
                continue
            路径 = os.path.join(目录, 名)
            文本 = io.open(路径, encoding="utf-8").read()
            当前 = []
            for 行 in 文本.splitlines():
                m = 函数正则.search(行) or 常量正则.search(行)
                if m:
                    当前.append((m.group(1), m.group(2)))
                    continue
                m = 完成正则.search(行)
                if m:
                    if 当前:
                        结果.append((m.group(1), 当前, [路径]))
                    当前 = []
            if 当前:
                结果.append((名.replace(".rs", ""), 当前, [路径]))
    return 结果


def 登记模块名():
    路径 = os.path.join(源码目录, "标准库", "标准库.rs")
    文本 = io.open(路径, encoding="utf-8").read()
    名字们 = []
    块里 = False
    for 行 in 文本.splitlines():
        if "内建模块表" in 行 and "[" in 行:
            块里 = True
            continue
        if 块里:
            if 行.strip().startswith("]"):
                break
            m = re.match(r'\s*\("([^"]+)"\s*,', 行)
            if m:
                名字们.append(m.group(1))
    return 名字们


def 骨架(名字, 导出, 路径们):
    源码行 = "、".join("`%s`" % os.path.relpath(p, 根).replace("\\", "/") for p in 路径们)
    行 = []
    行.append("# %s 包说明书" % 名字)
    行.append("")
    行.append("（待补：一句话说明这个包是干什么的）")
    行.append("")
    行.append("> 源码：%s" % 源码行)
    行.append("")
    行.append("## 怎么用")
    行.append("")
    行.append("（待补：写一个能跑通的最小例子，代码块语言标记用 `源语言`）")
    行.append("")
    行.append("## API 一览")
    行.append("")
    行.append("| 功能（中文） | 英文名 | 说明 | CPython 对应 |")
    行.append("|---|---|---|---|")
    for 中, 英 in 导出:
        行.append("| `%s` | `%s` | （待补） | （待补） |" % (中, 英))
    行.append("")
    行.append("## 详细说明")
    行.append("")
    行.append("（待补：逐项写清楚参数顺序、返回什么、出错时报什么）")
    行.append("")
    行.append("## 与 CPython 对照")
    行.append("")
    行.append("（待补：列出对应关系，并写明 CPython 有、我们还没有的能力）")
    行.append("")
    行.append("## 注意事项")
    行.append("")
    行.append("（待补：坑、边界、返回值类型）")
    行.append("")
    return "\n".join(行)


def 主():
    if not os.path.isdir(文档库):
        os.makedirs(文档库)
    重建 = "--重建" in sys.argv
    结果 = 扫模块()
    合并 = {}
    for 名字, 导出, 路径们 in 结果:
        条 = 合并.setdefault(名字, ([], []))
        条[0].extend(导出)
        for p in 路径们:
            if p not in 条[1]:
                条[1].append(p)
    登记 = set(登记模块名())
    新写 = []
    for 名字 in sorted(合并):
        if 名字 not in 登记:
            continue
        导出, 路径们 = 合并[名字]
        手册 = os.path.join(文档库, 名字 + ".md")
        if os.path.isfile(手册) and not 重建:
            continue
        io.open(手册, "w", encoding="utf-8", newline="\n").write(骨架(名字, 导出, 路径们))
        新写.append((名字, len(导出)))
    print("已写骨架 %d 份：" % len(新写))
    for 名字, 项数 in 新写:
        print("  %s（%d 项）" % (名字, 项数))
    return 0


if __name__ == "__main__":
    sys.exit(主())
