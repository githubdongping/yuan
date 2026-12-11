# -*- coding: utf-8 -*-
"""扫出源语言现在的功能清单（给「功能总览」文档用）。

从仓库里自动读：
- `源码/标准库/**` 每个文件里的 `.完成("模块名")` → 这个文件建了哪些模块；
- 同文件里的 `.函数("中文","英文",…)` / `.值("中文","英文",…)` → 模块里有哪些导出；
- `源码/标准库/标准库.rs` 的 `内建模块表` → 登记在册的模块；
- `源码/运行时/对照表.rs` → 关键字、内建函数、异常、双下划线名的分类计数；
- `源码/前端/语法/表.rs` → 关键字表与异常表。

输出 Markdown（stdout）。
"""

import io
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def 读(p):
    return io.open(os.path.join(根, p), encoding="utf-8").read()


def 扫登记模块():
    文本 = 读("源码/标准库/标准库.rs")
    起 = 文本.find("const 内建模块表")
    m = re.search(r"\n\s*\];", 文本[起:])
    止 = 起 + (m.start() if m else len(文本))
    段 = 文本[起:止]
    # 表里每项形如 ("模块名", 构造函数)。这里只取第一个引号里的名字，
    # 不去匹配第二个字段（那个字段是 Rust 函数名，写法各不相同）。
    名字 = [a for a, _b in re.findall(r'\("([^"]+)",\s*([^)]+)\)', 段)]
    return 名字


def 扫标准库():
    """返回 {模块名: (相对路径, [(中文, 英文), …])}。"""
    基 = os.path.join(根, "源码", "标准库")
    结果 = {}
    for 目录, _子, 文件们 in os.walk(基):
        for 文件名 in 文件们:
            if not 文件名.endswith(".rs"):
                continue
            路径 = os.path.join(目录, 文件名)
            相对 = os.path.relpath(路径, 根).replace("\\", "/")
            文本 = io.open(路径, encoding="utf-8").read()
            模块名 = re.findall(r'\.完成\("([^"]+)"\)', 文本)
            导出 = [
                (m.group(1), m.group(2))
                for m in re.finditer(r'\.(?:函数|值)\("([^"]+)",\s*"([^"]+)"', 文本)
            ]
            for 名 in 模块名:
                结果.setdefault(名, (相对, []))[1].extend(导出)
    return 结果


def 扫对照():
    文本 = 读("源码/运行时/对照表.rs")
    计数 = {}
    for 分类, _中, _英, _说 in re.findall(
        r'\("([^"]+)",\s*"([^"]*)",\s*"([^"]*)",\s*"([^"]*)"\)', 文本
    ):
        计数[分类] = 计数.get(分类, 0) + 1
    return 计数


def 扫关键字与异常():
    文本 = 读("源码/前端/语法/表.rs")
    起 = 文本.find("pub const 关键字表")
    止 = 文本.find("];", 起)
    关键字 = re.findall(r'\("([^"]+)",\s*"([^"]+)"\)', 文本[起:止])
    起 = 文本.find("pub const 异常表")
    止 = 文本.find("];", 起)
    异常 = re.findall(r'\("([^"]+)",\s*"([^"]+)"', 文本[起:止])
    return 关键字, 异常


def 主():
    登记 = 扫登记模块()
    标准库 = 扫标准库()
    计数 = 扫对照()
    关键字, 异常 = 扫关键字与异常()

    导出总数 = 0
    行 = ["| 模块 | 导出数 | 成员（前几个） |", "| --- | --- | --- |"]
    for 名 in 登记:
        条目 = 标准库.get(名, ("", []))[1]
        导出总数 += len(条目)
        成员 = "、".join(中 for 中, _ in 条目[:6])
        if len(条目) > 6:
            成员 += " …"
        行.append("| `%s` | %d | %s |" % (名, len(条目), 成员))
    print("\n".join(行))
    print()
    print("登记模块：%d ；导出条目合计：%d ；标准库文件里建出的模块：%d"
          % (len(登记), 导出总数, len(标准库)))
    print("对照表分类：" + "；".join("%s=%d" % (k, v) for k, v in sorted(计数.items())))
    print("关键字 %d 个：%s" % (len(关键字), "、".join(中 for 中, _ in 关键字)))
    print("异常 %d 个：%s" % (len(异常), "、".join(中 for 中, _ in 异常)))
    return 0


if __name__ == "__main__":
    sys.exit(主())
