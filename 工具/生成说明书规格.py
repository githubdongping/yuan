# -*- coding: utf-8 -*-
"""给写说明书的子代理准备「规格卡」。

每个模块一张卡，放在 构建/说明书规格/<模块名>.md：
    - 模块名、源码文件路径
    - 全部导出项（中文名 | 英文名）
    - 每个导出项对应的实现函数名、在源码里的行号、实现函数签名

用法：
    python 工具\生成说明书规格.py            # 生成全部
    python 工具\生成说明书规格.py 数学 随机    # 只生成指定模块
"""
import io
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码目录 = os.path.join(根, "源码")
输出目录 = os.path.join(根, "构建", "说明书规格")

函数正则 = re.compile(r'\.函数\("([^"]*)",\s*"([^"]*)",\s*([^)]+)\)')
常量正则 = re.compile(r'\.值\("([^"]*)",\s*"([^"]*)"')
完成正则 = re.compile(r'\.完成\("([^"]*)"\)')
签名正则 = re.compile(r'^\s*(?:pub(?:\(crate\))?\s+)?fn\s+([A-Za-z_一-鿿][\w一-鿿]*)\s*\(')


def 扫源码():
    """返回 {模块名: [(中文, 英文, 实现符号, 源码路径, 行号)]}"""
    结果 = {}
    for 目录, _, 名们 in os.walk(源码目录):
        for 名 in sorted(名们):
            if not 名.endswith(".rs"):
                continue
            路径 = os.path.join(目录, 名)
            相对 = os.path.relpath(路径, 根).replace("\\", "/")
            文本 = io.open(路径, encoding="utf-8").read()
            行们 = 文本.splitlines()
            # 先收集每个实现函数的符号与行号
            符号行 = {}
            for 号, 行 in enumerate(行们, 1):
                m = 签名正则.match(行)
                if m:
                    符号行.setdefault(m.group(1), 号)
            当前 = []
            for 号, 行 in enumerate(行们, 1):
                m = 函数正则.search(行)
                if m:
                    当前.append((m.group(1), m.group(2), m.group(3), 相对, 号))
                    continue
                m = 常量正则.search(行)
                if m:
                    当前.append((m.group(1), m.group(2), "（常量）", 相对, 号))
                    continue
                m = 完成正则.search(行)
                if m:
                    结果.setdefault(m.group(1), []).extend(当前)
                    当前 = []
            if 当前:
                结果.setdefault(名.replace(".rs", ""), []).extend(当前)
    return 结果


def 主():
    os.makedirs(输出目录, exist_ok=True)
    全部 = 扫源码()
    想要 = sys.argv[1:]
    写了 = []
    for 模块名, 项 in sorted(全部.items()):
        if 想要 and 模块名 not in 想要:
            continue
        源码集 = []
        for (_, _, _, 路径, _) in 项:
            if 路径 not in 源码集:
                源码集.append(路径)
        行 = ["# %s 包 · 规格卡" % 模块名, "",
              "## 源码文件（**必须逐个读完再动笔**）", ""]
        for 路径 in 源码集:
            行.append("- `%s`" % 路径)
        行 += ["", "## 导出项（共 %d 项）" % len(项), "",
               "| 中文名 | 英文名 | 实现符号 | 源码位置 |", "|---|---|---|---|"]
        for 中, 英, 符号, 路径, 号 in 项:
            行.append("| `%s` | `%s` | `%s` | %s:%d |" % (中, 英, 符号, 路径, 号))
        行 += ["", "## 写说明书时的硬要求", "",
               "1. 文件写到 `文档/库/%s.md`（UTF-8）。" % 模块名,
               "2. 中文名和英文名都要**用反引号包起来**出现在说明书里（`%s` / `%s`）。"
               % (项[0][0], 项[0][1]),
               "3. 必须有一节 `## 怎么用`，里面**至少一个**代码块，语言标记写 `源语言`（不是 python）。",
               "4. 全文**不许出现**「（待补）」这三个字。",
               "5. 章节顺序：`# 标题` → 一句话简介 → `> 源码：…` → `## 怎么用` → `## API 一览`（表格，"
               "列：功能（中文）| 英文名 | 说明 | CPython 对应）→ `## 详细说明` → `## 与 CPython 对照` → `## 注意事项`。",
               "6. 「详细说明」里要写清：参数顺序、返回什么、报错时抛什么异常名。",
               "7. 不许编造源码里没有的功能；每个导出项都要能在源码里找到对应实现。",
               ""]
        目标 = os.path.join(输出目录, "%s.md" % 模块名)
        io.open(目标, "w", encoding="utf-8").write("\n".join(行))
        写了.append(模块名)
    print("规格卡 %d 张 -> %s" % (len(写了), os.path.relpath(输出目录, 根)))


if __name__ == "__main__":
    主()
