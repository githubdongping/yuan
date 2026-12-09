# -*- coding: utf-8 -*-
"""给写说明书的子代理准备分组清单（含导出项与源码路径）。"""
import io
import os
import re
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码目录 = os.path.join(根, "源码")
输出目录 = os.path.join(根, "构建", "说明书分组")

组 = {
    "G1": ["文件", "文件工具", "临时文件", "路径", "路径库", "通配符"],
    "G2": ["时间", "日期", "日历", "调度", "队列", "线程"],
    "G3": ["迭代工具", "集合工具", "函数工具", "复制", "结构化", "数据类", "类型注解"],
    "G4": ["数据交换", "序列化", "表格", "数据库", "标记", "枚举"],
    "G5": ["系统", "子进程", "命令行参数", "输入输出", "日志", "调试"],
    "G6": ["网络套接字", "网络请求", "网络服务", "唯一标识", "密钥", "动态库"],
    "G7": ["正则", "字符串常量", "文本包装", "文本模板", "美化打印", "性能分析"],
    "G8": ["压缩", "压缩包", "单元测试", "反汇编", "虚拟环境", "选择器", "配置"],
}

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
                    结果.setdefault(m.group(1), ([], []))[0].extend(当前)
                    if 路径 not in 结果[m.group(1)][1]:
                        结果[m.group(1)][1].append(路径)
                    当前 = []
            if 当前:
                兜底 = 名.replace(".rs", "")
                结果.setdefault(兜底, ([], []))[0].extend(当前)
                结果[兜底][1].append(路径)
    return 结果


def 主():
    结果 = 扫()
    if not os.path.isdir(输出目录):
        os.makedirs(输出目录)
    for 组名, 模块们 in 组.items():
        行 = ["# %s 待写说明书的模块\n" % 组名]
        for 模块 in 模块们:
            项, 路径们 = 结果.get(模块, ([], []))
            行.append("## %s（%d 项）" % (模块, len(项)))
            行.append("源码：")
            for 路径 in 路径们:
                行.append("  %s" % os.path.relpath(路径, 根).replace("\\", "/"))
            行.append("导出项（中文名 | 英文名）：")
            for 中, 英 in 项:
                行.append("  %s | %s" % (中, 英))
            行.append("")
        路径 = os.path.join(输出目录, "%s.md" % 组名)
        io.open(路径, "w", encoding="utf-8", newline="\n").write("\n".join(行) + "\n")
        print("已写", os.path.relpath(路径, 根))


if __name__ == "__main__":
    主()
