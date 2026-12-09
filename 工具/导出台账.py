# -*- coding: utf-8 -*-
"""导出各基础包的导出项清单（给写说明书和补 API 时用）。

用法：
    python 工具\导出台账.py            # 打印全部模块的清单
    python 工具\导出台账.py 数学 随机    # 只打印指定模块
"""
import io
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码目录 = os.path.join(根, "源码")

函数正则 = re.compile(r'\.函数\("([^"]*)",\s*"([^"]*)"')
常量正则 = re.compile(r'\.值\("([^"]*)",\s*"([^"]*)"')
完成正则 = re.compile(r'\.完成\("([^"]*)"\)')


def 扫():
    结果 = {}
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
                    结果.setdefault(m.group(1), []).extend(当前)
                    当前 = []
            if 当前:
                结果.setdefault(名.replace(".rs", ""), []).extend(当前)
    return 结果


def 主():
    结果 = 扫()
    想要 = sys.argv[1:]
    for 名 in sorted(结果):
        if 想要 and 名 not in 想要:
            continue
        项 = 结果[名]
        print("## %s（%d 项）" % (名, len(项)))
        for 中, 英 in 项:
            print("  %s  |  %s" % (中, 英))


if __name__ == "__main__":
    主()
