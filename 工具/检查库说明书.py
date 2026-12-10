# -*- coding: utf-8 -*-
"""检查每个基础包都有独立说明书，且说明书覆盖该包的全部导出项。

对应需求：「每个包都有独立的说明书，怎么用」。

用法：
    python 工具\检查库说明书.py              # 检查并打印总表
    python 工具\检查库说明书.py --清单        # 额外导出 文档/库/清单.md（包索引）

规则：
1. `源码/标准库/标准库.rs` 的 `内建模块表` 里登记的每个模块，都必须有
   `文档/库/<模块名>.md`；
2. 说明书里必须出现该模块的全部导出名（中文名与英文名都要写出来）；
3. 说明书要有「怎么用」的 `源语言` 示例代码块；
4. 说明书里不能还留着「（待补）」——骨架没填完不算数。

退出码：0 = 全过；1 = 有缺失或漏项。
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
    """扫源码，返回 [(模块名, [(中文名, 英文名), ...]), ...]。"""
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
                        结果.append((m.group(1), 当前, 路径))
                    当前 = []
            if 当前:
                兜底 = 名.replace(".rs", "")
                结果.append((兜底, 当前, 路径))
    结果.sort(key=lambda x: x[0])
    # 同名模块只留导出更多的那份：历史上 `正则引擎.rs` 与 `通配符正则.rs` 都写了
    # `.完成("正则")`，后者是给 `通配符.rs` 用的旧引擎，不对外登记。
    去重 = {}
    for 名, 导出, 路径 in 结果:
        if 名 not in 去重 or len(导出) > len(去重[名][1]):
            去重[名] = (名, 导出, 路径)
    return list(去重.values())


def 登记模块名():
    """从 `内建模块表` 读出真正对外登记的模块名。"""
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


def 取简介(文本):
    """取说明书标题后面的第一段非空文字（就是一句话简介）。"""
    行们 = [行.strip() for 行 in 文本.splitlines()]
    for 号, 行 in enumerate(行们):
        if 行.startswith("# "):
            后面 = [x for x in 行们[号 + 1:] if x and not x.startswith(">")]
            return 后面[0] if 后面 else ""
    return ""


def 主():
    登记 = 登记模块名()
    模块们 = 扫模块()
    手册目录 = 文档库
    if not os.path.isdir(手册目录):
        os.makedirs(手册目录)

    只想 = [a for a in sys.argv[1:] if not a.startswith("-")]
    缺说明书 = []
    漏项 = []
    合格 = 0
    总项 = 0

    打印行 = []
    合并 = {}
    for 名字, 导出, 路径 in 模块们:
        if 只想 and 名字 not in 只想:
            continue
        条 = 合并.setdefault(名字, ([], []))
        条[0].extend(导出)
        if 路径 not in 条[1]:
            条[1].append(路径)
    for 名字 in sorted(合并):
        导出, 路径们 = 合并[名字]
        手册 = os.path.join(手册目录, 名字 + ".md")
        if not os.path.isfile(手册):
            if 名字 in 登记:
                缺说明书.append(名字)
            continue
        文本 = io.open(手册, encoding="utf-8").read()
        漏 = []
        for 中, 英 in 导出:
            总项 += 1
            if ("`%s`" % 中) not in 文本 or ("`%s`" % 英) not in 文本:
                漏.append("%s(%s)" % (中, 英))
        if "```源语言" not in 文本:
            漏.append("（缺「怎么用」的源语言示例代码块）")
        if "（待补）" in 文本:
            漏.append("（还有没补完的（待补））")
        if not 文本.startswith("# %s 包说明书" % 名字):
            漏.append("（标题应该是「# %s 包说明书」）" % 名字)
        简介 = 取简介(文本)
        if not 简介:
            漏.append("（开头没写一句话简介）")
        if 漏:
            漏项.append((名字, 漏))
        else:
            合格 += 1
        打印行.append((名字, len(导出), len(漏), os.path.relpath(手册, 根), 简介))

    print("基础包说明书检查：")
    print("  登记模块 %d 个；扫到实现 %d 个" % (len(登记), len(模块们)))
    打印行.sort()
    for 名字, 项数, 漏数, 路径, 简介 in 打印行:
        标 = "OK " if 漏数 == 0 else "缺 %d" % 漏数
        print("  [%s] %-10s 导出 %3d 项  %s" % (标, 名字, 项数, 路径))

    if 缺说明书:
        print("\n缺说明书的模块（%d 个）：%s" % (len(缺说明书), "、".join(缺说明书)))
    if 漏项:
        print("\n说明书有漏项的模块（%d 个）：" % len(漏项))
        for 名字, 漏 in 漏项:
            print("  %s：%s" % (名字, "、".join(漏[:12]) + ("…" if len(漏) > 12 else "")))
    print("\n合计：合格说明书 %d 份，覆盖导出项 %d/%d。" % (合格, 总项 - sum(len(m[1]) for m in 漏项), 总项))

    if not 只想 and not 缺说明书 and not 漏项:
        print("全部基础包都有说明书，且导出项全覆盖。")

    if "--清单" in sys.argv:
        清单 = os.path.join(手册目录, "清单.md")
        行 = ["# 基础包说明书清单", "",
              "> 55 个基础包，每个一份独立说明书，写清「怎么用 / API 一览 / 详细说明 / 与 CPython 对照 / 注意事项」。",
              "> 由 `python 工具\\检查库说明书.py --清单` 生成。", "",
              "| 包 | 导出项 | 说明 | 说明书 |", "|---|---|---|---|"]
        for 名字, 项数, 漏数, 路径, 简介 in 打印行:
            短 = 简介 if 简介 else "（待补）"
            行.append("| `%s` | %d | %s | [查看](%s) |" % (名字, 项数, 短, os.path.basename(路径)))
        io.open(清单, "w", encoding="utf-8", newline="\n").write("\n".join(行) + "\n")
        print("已生成 %s" % 清单)

    if 缺说明书 or 漏项:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(主())
