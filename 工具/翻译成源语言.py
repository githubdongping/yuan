# -*- coding: utf-8 -*-
"""把 Python 源码翻译成源语言源码（**只做机械改名**）。

路线 A（全面汉化）的配套工具：Python 代码**不能直接跑**，先翻译成中文源码。

它只改三类名字，不碰逻辑：

1. **语言关键字**：`if` → `如果`，`for` → `循环`，`def` → `定义` …
2. **内建函数**：`print` → `打印`，`len` → `长度`，`range` → `范围` …
3. **库成员**：`x.append(y)` → `x.添加(y)`，`math.sqrt` → `数学.开方`，
   `except ValueError` → `捕获 值错误`，`__init__` → `__初始化__`，
   `print(x, end="")` → `打印(x, 结束="")`。

用户自己起的名字（变量名、函数名、类名）**原样保留** —— 那是代码的意思，
不是语言的名字。字符串、注释、数字、缩进一个不动。

用法：

    python 工具\\翻译成源语言.py 输入.py            # 打印到屏幕
    python 工具\\翻译成源语言.py 输入.py -o 输出.y  # 写文件
    python 工具\\翻译成源语言.py 输入.py --列出未映射  # 顺带报出没翻到的名字

对照表的来源（都是仓库里自动生成的，不手抄）：

- 关键字：`源码/编译/语法/表.rs` 的 `关键字表`；
- 内建函数 / 方法 / 异常 / 双下划线名：`源码/运行时/对照表.rs`；
- 模块函数：`文档/名称对照表.md`（由 `工具/生成对照表.py` 生成）；
- 关键字实参名：`源码/运行时/内建形参.rs` 的 `关键字表`。
"""

import io
import keyword
import os
import re
import sys
import tokenize

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# ————————————————————————————————————————————————————————————
# Python 模块名 → 源语言模块名
#
# 源语言的模块名是中文的，对应 CPython 的模块。这里列常用的一部分；
# 遇到没列的模块，翻译器会保留英文名并在「未映射」里报出来。
# ——————————————————————————————————————————————————————————

模块对照 = {
    "math": "数学",
    "time": "时间",
    "calendar": "日历",
    "datetime": "日期",
    "random": "随机",
    "statistics": "统计",
    "queue": "队列",
    "heapq": "堆",
    "bisect": "二分",
    "array": "数组",
    "operator": "运算符",
    "itertools": "迭代工具",
    "collections": "集合工具",
    "functools": "函数工具",
    "contextlib": "上下文",
    "inspect": "检查",
    "copy": "复制",
    "difflib": "差异比较",
    "textwrap": "文本包装",
    "logging": "日志",
    "argparse": "命令行参数",
    "struct": "结构化",
    "json": "数据交换",
    "hashlib": "哈希",
    "pathlib": "路径库",
    "os.path": "路径",
    "os": "系统",
    "sys": "系统",
    "re": "正则",
    "glob": "通配符",
    "filecmp": "文件工具",
    "tempfile": "临时文件",
    "shutil": "文件工具",
    "subprocess": "子进程",
    "socket": "网络套接字",
    "http.client": "网络请求",
    "http.server": "网络服务",
    "threading": "线程",
    "zlib": "压缩",
    "gzip": "压缩",
    "csv": "表格",
    "decimal": "十进制",
    "fractions": "分数",
    "cmath": "复数",
    "unicodedata": "编码",
    "string": "字符串常量",
    "pprint": "美化打印",
    "pickle": "序列化",
    "tabulate": "表格",
    "typing": "类型注解",
    "unittest": "单元测试",
}

# CPython 的关键字实参 → 源语言的中文形参名。
# 源语言的内建函数用中文形参名（`打印(x, 结束="")`）。
关键字实参对照 = {
    "sep": "分隔",
    "end": "结束",
    "file": "文件",
    "flush": "刷新",
    "key": "键",
    "reverse": "逆序",
    "default": "默认",
    "ndigits": "位数",
    "start": "起始",
    "stop": "停止",
    "step": "步长",
    "prompt": "提示",
    "mode": "模式",
    "encoding": "编码",
    "newline": "换行",
    "errors": "错误",
}


def 读(p):
    return io.open(p, encoding="utf-8").read()


# ————————————————————————————————————————————————————————————
# 对照表
# ————————————————————————————————————————————————————————————

def 读关键字():
    """`源码/编译/语法/表.rs` 的 `关键字表` → {英文: 中文}。"""
    文本 = 读(os.path.join(根, "源码", "编译", "语法", "表.rs"))
    起 = 文本.find("pub const 关键字表")
    止 = 文本.find("];", 起)
    段 = 文本[起:止]
    表 = {}
    for 中文, 英文 in re.findall(r'\("([^"]+)",\s*"([^"]+)"\)', 段):
        表[英文] = 中文
    return 表


def 读对照表():
    """`源码/运行时/对照表.rs` → (内建函数, 方法, 异常, 双下划线名)。"""
    文本 = 读(os.path.join(根, "源码", "运行时", "对照表.rs"))
    行 = re.findall(r'\("([^"]+)",\s*"([^"]*)",\s*"([^"]*)",\s*"([^"]*)"\)', 文本)
    内建 = {}
    方法 = {}
    异常 = {}
    双下划线 = {}
    for 分类, 中文, 英文, _说明 in 行:
        if 分类 == "内建函数":
            内建[英文] = 中文
        elif 分类.startswith("方法·"):
            方法.setdefault(英文, 中文)
        elif 分类 == "异常":
            异常[英文] = 中文
        elif 分类 == "特殊名" and 英文.startswith("__"):
            双下划线[英文] = 中文
    return 内建, 方法, 异常, 双下划线


def 读模块函数():
    """`文档/名称对照表.md` 的各模块节 → {模块中文名: {英文: 中文}}。"""
    文本 = 读(os.path.join(根, "文档", "名称对照表.md"))
    表 = {}
    当前 = None
    for 行 in 文本.split("\n"):
        节 = re.match(r"^## 模块 `([^`]+)`", 行)
        if 节:
            当前 = 节.group(1)
            表.setdefault(当前, {})
            continue
        if 行.startswith("## "):
            当前 = None
            continue
        格 = re.match(r"^\| `([^`]+)` \| `([^`]+)` \|$", 行)
        if 格 and 当前:
            英, 中 = 格.group(1), 格.group(2)
            if 英 != 中:
                表[当前].setdefault(英, 中)
    return 表


def 读内建关键字实参():
    """`源码/运行时/内建形参.rs` 的登记表 → {英文: 中文}。"""
    路径 = os.path.join(根, "源码", "运行时", "内建形参.rs")
    if not os.path.exists(路径):
        return {}
    文本 = 读(路径)
    表 = {}
    for 中文, 英文 in re.findall(r'说明!\("([^"]+)",\s*"([^"]+)"\)', 文本):
        表.setdefault(英文, 中文)
    return 表


def 建映射():
    关键字 = 读关键字()
    内建, 方法, 异常, 双下划线 = 读对照表()
    模块函数 = 读模块函数()

    全部函数 = {}
    for 模块, 表 in 模块函数.items():
        for 英, 中 in 表.items():
            全部函数.setdefault(英, 中)

    关键字实参 = dict(关键字实参对照)
    关键字实参.update(读内建关键字实参())

    return {
        "关键字": 关键字,
        "内建": 内建,
        "方法": 方法,
        "异常": 异常,
        "双下划线": 双下划线,
        "模块函数": 全部函数,
        "模块表": 模块函数,
        "关键字实参": 关键字实参,
    }


# ————————————————————————————————————————————————————————————
# 翻译
# ————————————————————————————————————————————————————————————

def 用户自定义名(源码):
    """源文件里 `def` / `class` 定义的名字 —— 这些不翻（是代码的意思）。"""
    名 = set()
    for m in re.finditer(r"^\s*(?:async\s+)?(?:def|class)\s+([A-Za-z_][A-Za-z0-9_]*)",
                         源码, re.M):
        名.add(m.group(1))
    return 名


def 行偏移(源码):
    """每行的起始偏移（行号从 1 起）。"""
    偏移 = [0]
    for 行 in 源码.split("\n"):
        偏移.append(偏移[-1] + len(行) + 1)
    return 偏移


def 位置偏移(偏移, 行列):
    行, 列 = 行列
    return 偏移[行 - 1] + 列


def 翻译(源码, 映射, 自定义名=None, 未映射=None):
    """把一段 Python 源码翻译成源语言源码（返回新源码）。

    做法是**按位置替换**：先算出每个要改的名字在原文里的起止偏移，
    再从后往前替换。这样空格、缩进、换行原样保留。
    """
    if 自定义名 is None:
        自定义名 = 用户自定义名(源码)
    if 未映射 is None:
        未映射 = set()

    关键字 = 映射["关键字"]
    内建 = 映射["内建"]
    方法 = 映射["方法"]
    异常 = 映射["异常"]
    双下划线 = 映射["双下划线"]
    模块函数 = 映射["模块函数"]
    关键字实参 = 映射["关键字实参"]

    记号 = list(tokenize.generate_tokens(io.StringIO(源码).readline))
    偏移 = 行偏移(源码)
    改动 = []  # (起, 止, 新文本)

    def 有效记号(下标, 方向):
        i = 下标 + 方向
        while 0 <= i < len(记号):
            t = 记号[i]
            if t.type in (tokenize.NL, tokenize.NEWLINE, tokenize.INDENT,
                          tokenize.DEDENT, tokenize.COMMENT):
                i += 方向
                continue
            return i
        return None

    i = 0
    while i < len(记号):
        t = 记号[i]
        if t.type != tokenize.NAME:
            i += 1
            continue

        英文 = t.string
        前 = 有效记号(i, -1)
        后 = 有效记号(i, 1)
        前名 = 记号[前].string if 前 is not None else None
        后名 = 记号[后].string if 后 is not None else None
        后记号 = 记号[后] if 后 is not None else None

        新 = None

        # —— 双词关键字：`not in` / `is not` ——
        if 英文 == "not" and 后 is not None:
            后后 = 有效记号(后, 1)
            if 后后 is not None and 记号[后后].string == "in":
                起 = 位置偏移(偏移, t.start)
                止 = 位置偏移(偏移, 记号[后后].end)
                改动.append((起, 止, 关键字.get("not in", "不在")))
                i = 后后 + 1
                continue
        if 英文 == "is" and 后名 == "not":
            起 = 位置偏移(偏移, t.start)
            止 = 位置偏移(偏移, 记号[后].end)
            改动.append((起, 止, 关键字.get("is not", "不是")))
            i = 后 + 1
            continue

        # —— `except ValueError` / `raise ValueError` 里的异常名 ——
        if 前名 in ("except", "raise") and 英文 in 异常:
            新 = 异常[英文]

        # —— 属性名（前面是 `.`）——
        elif 前名 == ".":
            if 英文.startswith("__") and 英文 in 双下划线:
                新 = 双下划线[英文]
            elif 英文 in 方法:
                新 = 方法[英文]
            elif 英文 in 模块函数:
                新 = 模块函数[英文]
            else:
                未映射.add(("成员", 英文))

        # —— 模块名（`import math` / `from math import …` / `math.sqrt`）——
        elif 前名 in ("import", "from") and 英文 in 模块对照:
            新 = 模块对照[英文]
        elif 英文 in 模块对照 and 后记号 is not None and 后记号.string == ".":
            新 = 模块对照[英文]

        # —— 关键字实参名（`f(x, end="")`）——
        elif 后记号 is not None and 后记号.string == "=" and 英文 in 关键字实参:
            新 = 关键字实参[英文]

        # —— 关键字 ——
        elif 英文 in 关键字 and 英文 not in 自定义名:
            新 = 关键字[英文]

        # —— 内建函数 ——
        elif 英文 in 内建 and 英文 not in 自定义名:
            新 = 内建[英文]

        # —— 双下划线名（类体内 `__init__` 这种）——
        elif 英文.startswith("__") and 英文 in 双下划线:
            新 = 双下划线[英文]

        if 新 is not None and 新 != 英文:
            起 = 位置偏移(偏移, t.start)
            止 = 位置偏移(偏移, t.end)
            改动.append((起, 止, 新))
        elif 英文 in keyword.kwlist:
            未映射.add(("关键字", 英文))

        i += 1

    # 从后往前替换
    改动.sort(key=lambda x: x[0], reverse=True)
    新源码 = 源码
    for 起, 止, 文 in 改动:
        新源码 = 新源码[:起] + 文 + 新源码[止:]
    return 新源码


def 主():
    参数 = sys.argv[1:]
    if not 参数:
        print(__doc__)
        return 1
    出文件 = None
    列出 = False
    位置 = []
    i = 0
    while i < len(参数):
        if 参数[i] == "-o":
            i += 1
            出文件 = 参数[i]
        elif 参数[i] == "--列出未映射":
            列出 = True
        else:
            位置.append(参数[i])
        i += 1
    if not 位置:
        print("没给输入文件")
        return 1

    映射 = 建映射()
    全部未映射 = set()
    for 路径 in 位置:
        源码 = 读(路径)
        未映射 = set()
        新源码 = 翻译(源码, 映射, 未映射=未映射)
        全部未映射 |= 未映射
        if 出文件:
            目录 = os.path.dirname(os.path.abspath(出文件))
            if 目录 and not os.path.isdir(目录):
                os.makedirs(目录)
            io.open(出文件, "w", encoding="utf-8", newline="\n").write(新源码)
            print("已写出：" + 出文件)
        else:
            sys.stdout.write(新源码)
    if 列出 and 全部未映射:
        print("—— 没翻到的名字 ——", file=sys.stderr)
        for 类, 名 in sorted(全部未映射):
            print(f"  {类}：{名}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(主())
