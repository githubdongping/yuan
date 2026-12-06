import glob
# -*- coding: utf-8 -*-
"""从源码生成库参考（模块 → 函数/常量；内建类型 → 方法）。"""
import io
import os
import re

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码 = os.path.join(根, "源码")
输出 = os.path.join(根, "文档", "库参考.md")

文件们 = []
for 目录, _, 名们 in os.walk(源码):
    for 名 in 名们:
        if 名.endswith(".rs") and "_旧" not in 名:
            文件们.append(os.path.join(目录, 名))
文件们.sort()

模块 = []
函数正则 = re.compile(r'\.函数\("([^"]*)",\s*"([^"]*)"')
常量正则 = re.compile(r'\.常量\("([^"]*)",\s*"([^"]*)"')
完成正则 = re.compile(r'\.完成\("([^"]*)"\)')
for 路径 in 文件们:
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
                模块.append((m.group(1), 当前))
                当前 = []
    if 当前:
        兜底 = os.path.basename(路径).replace("标准库_", "").replace(".rs", "")
        模块.append((兜底, 当前))
模块.sort(key=lambda x: x[0])

内建 = []
正则 = re.compile(r'注册函数\(&mut b, "([^"]*)", "([^"]*)"')
# 内建函数按 A4 拆分后分布在 `运行时/内建函数_*.rs`，全部扫一遍。
for inner in sorted(glob.glob(os.path.join(源码, "运行时", "内建函数*.rs"))):
    if not os.path.exists(inner):
        continue
    for 行 in io.open(inner, encoding="utf-8").read().splitlines():
        m = 正则.search(行)
        if m:
            内建.append((m.group(1), m.group(2)))

方法 = []          # [(中文, 英文)] 去重
类型路径 = os.path.join(源码, "运行时", "内建类型.rs")
方法正则 = re.compile(r'^\s*\("([^"]*[\u4e00-\u9fff][^"]*)",\s*"([a-z_][^"]*)",')
if os.path.exists(类型路径):
    见过 = set()
    for 行 in io.open(类型路径, encoding="utf-8").read().splitlines():
        m = 方法正则.match(行)
        if m and (m.group(1), m.group(2)) not in 见过:
            见过.add((m.group(1), m.group(2)))
            方法.append((m.group(1), m.group(2)))

行们 = ["# 库参考（自动生成）\n",
        "> 本文件由 `工具/生成库参考.py` 从源码生成，请勿手改。\n",
        "总览：%d 个模块、%d 个内建函数、%d 个内建方法名。\n" % (len(模块), len(内建), len(方法)),
        "## 内建函数\n"]
for 中, 英 in 内建:
    行们.append("- `%s`（%s）" % (中, 英))
行们.append("")
行们.append("## 内建方法名（跨类型汇总）\n")
for 中, 英 in 方法:
    行们.append("- `%s`（%s）" % (中, 英))
行们.append("")
for 名, 函数们 in 模块:
    行们.append("## %s（%d）\n" % (名, len(函数们)))
    for 中, 英 in 函数们:
        行们.append("- `%s`（%s）" % (中, 英))
    行们.append("")

io.open(输出, "w", encoding="utf-8", newline="\n").write("\n".join(行们) + "\n")
print("模块 %d 个、内建 %d 个、方法 %d 个、函数 %d 个" % (
    len(模块), len(内建), len(方法), sum(len(f) for _, f in 模块)))
