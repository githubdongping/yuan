# -*- coding: utf-8 -*-
"""把某个（或某几个）基础包的导出项细节打印出来，写说明书时照着抄。

对每个导出项打印：中文名 / 英文名 / 定义行 / 紧贴在函数上的文档注释 /
函数体里所有 `运行时错误::新建("…", "…")` 与 `文本错误("…")` 的字符串。

用法：
    python 工具\导出细节.py 数学 随机         # 只看这两个包
    python 工具\导出细节.py                   # 全部
"""

import io
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码根 = os.path.join(根, "源码")

注册正则 = re.compile(r'\.(函数|值|完成)\(\s*"([^"]+)"\s*(?:,\s*"([^"]+)")?')
定义正则 = re.compile(r"^pub\(crate\) fn (\S+?)\(")
错误正则 = re.compile(r'(?:运行时错误::新建|文本错误)\(\s*(?:"([^"]*)"\s*,\s*)?"([^"]*)"')


def 收集():
    """返回 {模块名: {"文件": 相对路径, "行": 行号, "项": [...]}}。"""
    模块表 = {}
    实现 = {}  # 符号名 -> (文档注释, 行号)
    for 目录, _, 文件们 in os.walk(源码根):
        for 名 in 文件们:
            if not 名.endswith(".rs"):
                continue
            路径 = os.path.join(目录, 名)
            相对 = os.path.relpath(路径, 根).replace("\\", "/")
            行们 = io.open(路径, encoding="utf-8", errors="replace").read().splitlines()
            # 先抓文档注释与函数体
            当前注释 = []
            i = 0
            while i < len(行们):
                行 = 行们[i]
                if 行.startswith("///"):
                    当前注释.append(行[3:].strip())
                    i += 1
                    continue
                m = 定义正则.match(行)
                if m:
                    符号 = m.group(1)
                    体 = []
                    j = i
                    层 = 0
                    起 = False
                    while j < len(行们):
                        体.append(行们[j])
                        层 += 行们[j].count("{") - 行们[j].count("}")
                        if "{" in 行们[j]:
                            起 = True
                        if 起 and 层 <= 0:
                            break
                        j += 1
                    实现[符号] = (当前注释, i + 1, "\n".join(体), 相对)
                    当前注释 = []
                    i = j + 1
                    continue
                if 行.strip() and not 行.startswith("//"):
                    当前注释 = []
                i += 1
            # 再抓注册表
            for 序, 行 in enumerate(行们):
                m = 注册正则.search(行)
                if not m:
                    continue
                种类 = m.group(1)
                中 = m.group(2)
                英 = m.group(3) or ""
                if 种类 == "完成":
                    模块表.setdefault(中, {"文件": 相对, "行": 序 + 1, "项": []})
                    continue
                # 找到最近的 `fn 建XXX()` 判断模块名
                模块名 = None
                for 上 in range(序, max(-1, 序 - 400), -1):
                    mm = re.search(r"fn 建(\S+?)\(\)", 行们[上])
                    if mm:
                        模块名 = mm.group(1)
                        break
                模块名 = 模块名 or "?"
                模块表.setdefault(模块名, {"文件": 相对, "行": 序 + 1, "项": []})
                符号 = 行[m.end():].strip()
                符号 = 符号.lstrip(",").strip()
                符号 = 符号.split(",")[0].strip().rstrip(");").strip()
                模块表[模块名]["项"].append(
                    {"中": 中, "英": 英, "符号": 符号, "种类": 种类}
                )
    return 模块表, 实现


def 打印(模块名, 项们, 实现):
    print("=" * 70)
    print("## %s（%d 项）" % (模块名, len(项们)))
    见过的文件 = []
    for 项 in 项们:
        信息 = 实现.get(项["符号"])
        if 信息:
            记号 = 信息[3]
            if 记号 not in 见过的文件:
                见过的文件.append(记号)
    for 文件 in 见过的文件:
        print("   源码：%s" % 文件)
    for 项 in 项们:
        信息 = 实现.get(项["符号"])
        print("")
        print("  —— %s / %s   [%s]" % (项["中"], 项["英"] or "-", 项["符号"]))
        if not 信息:
            print("     （找不到实现，可能是别名或值）")
            continue
        注释, 行号, 体, _ = 信息
        if 注释:
            for 行 in 注释:
                print("    # %s" % 行)
        错误们 = []
        for m in 错误正则.finditer(体):
            异常名 = m.group(1) or ""
            文本 = m.group(2)
            条目 = ("%s: %s" % (异常名, 文本)) if 异常名 else 文本
            if 条目 not in 错误们:
                错误们.append(条目)
        # 把所有含中文的字符串字面量也抓出来：报错话术都藏在这里
        for 字面 in re.finditer(r'"([^"\\]*[\u4e00-\u9fff][^"\\]*)"', 体):
            文本 = 字面.group(1)
            if 文本 not in 错误们:
                错误们.append(文本)
        异常们 = []
        for 字面 in re.finditer(r'运行时错误::新建\(\s*"([^"]+)"', 体):
            if 字面.group(1) not in 异常们:
                异常们.append(字面.group(1))
        if 异常们:
            print("    异常：%s" % "、".join(异常们))
        if 错误们:
            print("    报错：")
            for 条目 in 错误们:
                print("      - %s" % 条目)
        else:
            print("    报错：（无显式报错）")


def 主():
    模块表, 实现 = 收集()
    想要 = sys.argv[1:]
    名字们 = sorted(模块表) if not 想要 else [n for n in 想要 if n in 模块表]
    缺 = [n for n in 想要 if n not in 模块表]
    for 名 in 名字们:
        打印(名, 模块表[名]["项"], 实现)
    if 缺:
        print("没找到这些模块：%s" % "、".join(缺))
    return 0


if __name__ == "__main__":
    sys.exit(主())
