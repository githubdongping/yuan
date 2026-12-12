# -*- coding: utf-8 -*-
"""行为对拍：量出「每个标准包 vs CPython 对应模块」的**能力面**差距。

`工具/对拍账本.py` 只比内建函数/内建类型方法这些**语言级**的东西；
这个工具往下一层，逐包比「模块级函数 + 类 + 类方法」这些**库级**能力：

1. 扫 `源码/标准库/**`：每个包的导出（中文名 ↔ 英文名），以及包里自定义的
   运行时类型及其方法（`新建类型("记录器", …)` 前面那张方法表）。
2. 拿本机 CPython 的对应模块当参照：`dir(模块)` 里的公开名，
   每个公开类的公开方法。
3. 用英文名自动认出「我们的包 ↔ CPython 的哪个模块」（按英文名重合度打分）。
4. 逐项对：有 / 没有 / 名字对不上。

结果写到 `文档/与Python的能力差距.md`。

用法：
    python 工具\\行为对拍.py              # 生成报告
    python 工具\\行为对拍.py --包 日志 枚举   # 只看几个包，打印明细
"""

import importlib
import inspect
import io
import json
import os
import re
import sys

for _流 in (sys.stdout, sys.stderr):
    try:
        _流.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码 = os.path.join(根, "源码")
标准库 = os.path.join(源码, "标准库")
报告路径 = os.path.join(根, "文档", "与Python的能力差距.md")

函数正则 = re.compile(r'\.(?:函数|值|常量)\(\s*"([^"]*)"\s*,\s*"([^"]*)"')
完成正则 = re.compile(r'\.完成\(\s*"([^"]*)"')
类型正则 = re.compile(r'新建类型\(\s*"([^"]+)"')
造类型正则 = re.compile(r'造类型\(\s*[^,]+,\s*&?[^,]+,\s*"([^"]+)"')
方法对正则 = re.compile(r'"([^"]*)"\s*,\s*"([^"]*)"\s*,\s*[^,)]+')
方法值正则 = re.compile(r'方法值\(\s*"([^"]*)"\s*,\s*"([^"]*)"')

# 不要在导入时做怪事的模块
跳过模块 = {
    "antigravity", "this", "__hello__", "__phello__", "idlelib", "ensurepip",
    "pydoc_data", "turtledemo", "turtle", "tkinter", "lib2to3", "test",
    "site", "venv", "ensurepip", "zipapp", "msilib", "distutils",
}

# 我们的包名有时看不出该对谁，这里补几个提示（英文名 -> 候选模块）
提示 = {
    "编解码": ["codecs"],
    "文本": ["string"],
    "集合工具": ["collections"],
    "迭代工具": ["itertools"],
    "函数工具": ["functools"],
    "运算符": ["operator"],
    "数据交换": ["json"],
    "序列化": ["pickle"],
    "打包序列化": ["struct"],
    "结构化": ["struct"],
    "唯一标识": ["uuid"],
    "哈希": ["hashlib"],
    "正则": ["re"],
    "日期": ["datetime"],
    "日期时间": ["datetime"],
    "时间跨度": ["datetime"],
    "时间": ["time"],
    "日历": ["calendar"],
    "随机": ["random"],
    "统计": ["statistics"],
    "数学": ["math"],
    "文件": ["io"],
    "文件工具": ["shutil"],
    "路径": ["os.path"],
    "路径库": ["pathlib"],
    "通配符": ["glob"],
    "临时文件": ["tempfile"],
    "压缩": ["zlib"],
    "压缩包": ["zipfile"],
    "归档": ["tarfile"],
    "二进制打包": ["struct"],
    "编码": ["base64"],
    "网络请求": ["urllib.request"],
    "网络套接字": ["socket"],
    "网络服务": ["http.server"],
    "线程": ["threading"],
    "队列": ["queue"],
    "子进程": ["subprocess"],
    "调度": ["sched"],
    "选择器": ["selectors"],
    "日志": ["logging"],
    "警告": ["warnings"],
    "回溯": ["traceback"],
    "调试": ["pdb"],
    "单元测试": ["unittest"],
    "性能分析": ["cProfile"],
    "反汇编": ["dis"],
    "行缓存": ["linecache"],
    "持久字典": ["dbm"],
    "数据库": ["sqlite3"],
    "配置": ["configparser"],
    "命令行参数": ["argparse"],
    "选项解析": ["getopt"],
    "虚拟环境": ["venv"],
    "平台": ["platform"],
    "系统": ["os", "sys"],
    "输入输出": ["io"],
    "上下文": ["contextlib"],
    "垃圾回收": ["gc"],
    "标记": ["xml.etree.ElementTree"],
    "标记语言": ["xml.etree.ElementTree"],
    "差异比较": ["difflib"],
    "文本包装": ["textwrap"],
    "文本模板": ["string"],
    "字符串常量": ["string"],
    "美化打印": ["pprint"],
    "排版": ["textwrap"],
    "表格": ["csv"],
    "类型注解": ["typing"],
    "数据类": ["dataclasses"],
    "枚举": ["enum"],
    "抽象基类": ["abc"],
    "复制": ["copy"],
    "动态库": ["ctypes"],
    "货架": ["shelve"],
    "密钥": ["secrets"],
    "签名": ["hmac"],
    "检查": ["inspect"],
    "词法": ["tokenize"],
    "翻译": ["gettext"],
    "退出处理": ["atexit"],
    "异步工具": ["asyncio"],
    "数组": ["array"],
    "二分": ["bisect"],
    "堆": ["heapq"],
    "源包管理": [],
}


def 读(路径):
    return io.open(路径, encoding="utf-8", errors="ignore").read()


# ---------------------------------------------------------------- 我们这一侧

def 扫我们的():
    """返回 {包名: {"导出": {中文: 英文}, "类型": {类型名: {中文: 英文}}}}"""
    包 = {}
    类型池 = []          # (文件, 行号, 类型名, {中文: 英文})

    for 目录, _, 文件们 in os.walk(标准库):
        for 名 in sorted(文件们):
            if not 名.endswith(".rs") or "_旧" in 名:
                continue
            路径 = os.path.join(目录, 名)
            行们 = 读(路径).splitlines()

            当前包 = None
            当前导出 = {}
            完成位置 = []      # [(行号, 包名)]

            for i, 行 in enumerate(行们):
                m = 完成正则.search(行)
                if m:
                    完成位置.append((i, m.group(1)))
                    if 当前导出:
                        包.setdefault(m.group(1), {"导出": {}, "类型": {}})["导出"].update(当前导出)
                        当前导出 = {}
                    当前包 = m.group(1)
                    continue
                for mm in 函数正则.finditer(行):
                    当前导出[mm.group(1)] = mm.group(2)

            # 文件末尾没 .完成 的导出，归到最近一个 .完成 的包
            if 当前导出 and 完成位置:
                包.setdefault(完成位置[-1][1], {"导出": {}, "类型": {}})["导出"].update(当前导出)

            # 类型：从 `fn 名(` 起，到建类型的调用止，抽方法对
            for i, 行 in enumerate(行们):
                类型名 = None
                if "新建类型(" in 行:
                    m = 类型正则.search(行)
                    类型名 = m.group(1) if m else None
                elif "造类型(" in 行:
                    # 名字在实参里：`造类型(虚机, &缓存, "名字", vec![…])`，可能跨行
                    窗口 = "\n".join(行们[i:i + 5])
                    m2 = re.search(r'造类型\(\s*[^,]*,\s*&?[^,]*,\s*"([^"]+)"', 窗口)
                    类型名 = m2.group(1) if m2 else None
                if not 类型名:
                    continue
                起 = i
                while 起 > 0 and not re.match(r'\s*(pub\(crate\)\s+)?fn\s', 行们[起]):
                    起 -= 1
                止 = i + 1
                if "造类型(" in 行:
                    j = i + 1
                    while j < len(行们) and 行们[j].strip() != ")":
                        j += 1
                    止 = min(j + 1, len(行们))
                段 = "\n".join(行们[起:止])
                方法 = {}
                for mm in 方法值正则.finditer(段):
                    方法[mm.group(1)] = mm.group(2)
                for mm in 方法对正则.finditer(段):
                    中文, 英 = mm.group(1), mm.group(2)
                    if 中文 and 英 and re.match(r'^[A-Za-z_][A-Za-z0-9_]*$', 英):
                        方法.setdefault(中文, 英)
                # 归到最近的 .完成
                最近 = min(完成位置, key=lambda x: abs(x[0] - i)) if 完成位置 else (0, os.path.basename(路径)[:-3])
                包.setdefault(最近[1], {"导出": {}, "类型": {}})["类型"][类型名] = 方法

    return 包


# -------------------------------------------------------------- CPython 一侧

def cpython_面(模块名):
    """返回 {"模块级": {名: 种类}, "类": {类名: [方法名]}}, 或 None（导不进来）。"""
    try:
        m = importlib.import_module(模块名)
    except Exception:
        return None
    模块级 = {}
    类 = {}
    for n in dir(m):
        if n.startswith("_"):
            continue
        try:
            o = getattr(m, n)
        except Exception:
            continue
        if inspect.ismodule(o):
            continue
        if isinstance(o, type):
            if not 定义在本模块(o, getattr(m, "__name__", "")):
                continue
            方法 = [x for x in dir(o) if not x.startswith("_")]
            类[n] = 方法
            模块级[n] = "类"
        elif callable(o):
            if not 定义在本模块(o, getattr(m, "__name__", "")):
                continue
            模块级[n] = "函数"
        else:
            模块级[n] = "常量"
    return {"模块级": 模块级, "类": 类}


def 候选模块():
    名们 = set(getattr(sys, "stdlib_module_names", set()))
    名们 |= set(提示值 for 值 in 提示.values() for 提示值 in 值)
    返回 = []
    for 名 in sorted(名们):
        if 名.split(".")[0] in 跳过模块:
            continue
        返回.append(名)
    return 返回


def 认模块(导出英文, 候选面):
    """按英文名重合度给候选模块打分，返回 [(得分, 模块名)]。"""
    分 = []
    for 名, 面 in 候选面.items():
        公开 = set(面["模块级"])
        命中 = len(导出英文 & 公开)
        if 命中:
            分.append((命中, 名))
    分.sort(key=lambda x: (-x[0], len(x[1])))
    return 分


# ------------------------------------------------------------------ 对比

# 我们的类型用**实例字段**而不是方法实现的能力（CPython 那边是方法）
属性对方法 = {
    "日期": {
        "year": "年", "month": "月", "day": "日", "hour": "时", "minute": "分",
        "second": "秒", "microsecond": "微秒", "weekday": "星期几",
    },
}

# 我们的类型 ↔ CPython 的类（类型名对类名，不靠猜）
类型对类 = {
    "日期": ("datetime", "datetime"),
    "时间跨度": ("datetime", "timedelta"),
    "数组": ("array", "array"),
    "链式映射": ("collections", "ChainMap"),
    "记录器": ("logging", "Logger"),
    "处理器": ("logging", "Handler"),
    "格式化器": ("logging", "Formatter"),
}

# 我们的「函数式模块」该跟 CPython 的哪个**类**比（我们的包里没有对应类型对象时用）
类式包 = {
    "日期": ("datetime", "date"),
}


def 定义在本模块(对象, 模块名):
    """判断 `对象` 是不是「这个模块自己的东西」。

    C 实现的模块（`operator`、`_bisect`、`datetime` 的部分）会把 `__module__`
    报成 `_operator` / `datetime` 之类的名字，所以私有的 C 加速模块也算本模块。
    """
    家 = getattr(对象, "__module__", None)
    if not 家:
        return True
    短 = 模块名.split(".")[-1]
    return 家 == 模块名 or 家 == "_" + 短 or 家.lstrip("_") == 短


def 比一个包(包名, 数据, 面们, 指定模块=None):
    导出 = 数据["导出"]                  # 中文 -> 英文
    英文到中文 = {}
    for 中, 英 in 导出.items():
        英文到中文.setdefault(英, 中)

    候选 = []
    for 名 in (指定模块 or []):
        if 名 in 面们:
            候选.append(名)
    if not 候选:
        for 得分, 名 in 认模块(set(英文到中文), 面们):
            候选.append(名)
            if len(候选) >= 3:
                break
    if not 候选:
        return None

    结果 = {
        "包": 包名, "模块": 候选, "模块级": [], "类": [],
        "覆盖": 0, "总": 0, "我们多": [], "类型包": False,
    }

    # ---- 模块级：CPython 的公开名字（函数/类/常量），我们有没有同英文名的导出
    已用 = set()
    for 模块名 in 候选:
        for 名, 种 in sorted(面们[模块名]["模块级"].items()):
            if 名 in 已用:
                continue
            中文 = 英文到中文.get(名)
            结果["模块级"].append({"python": 名, "中文": 中文, "种类": 种, "有": 中文 is not None})
            if 中文:
                已用.add(名)
    结果["模块级"].sort(key=lambda x: (not x["有"], x["python"]))

    # ---- 类方法：先按「类型对类」精确配，再按方法英文名重合兜底
    已配 = set()
    待办 = []
    for 我们的类型 in 数据["类型"]:
        对 = 类型对类.get(我们的类型)
        if not 对:
            continue
        模块名, 类名 = 对
        if 模块名 in 面们 and 类名 in 面们[模块名]["类"]:
            待办.append((模块名, 类名, 我们的类型))
    for 模块名 in 候选:
        for 类名, 方法们 in sorted(面们[模块名]["类"].items()):
            if any(模块名 == a and 类名 == b for a, b, _ in 待办):
                continue
            最佳, 最佳分 = None, 0
            for 我们的名, 我们的方法 in 数据["类型"].items():
                if 我们的名 in 已配:
                    continue
                分 = len(set(我们的方法.values()) & set(方法们))
                if 分 > 最佳分:
                    最佳分, 最佳 = 分, 我们的名
            if 最佳 is None or 最佳分 < 3:
                continue
            待办.append((模块名, 类名, 最佳))

    for 模块名, 类名, 我们的类型 in 待办:
        if 我们的类型 in 已配:
            continue
        已配.add(我们的类型)
        英 = {v: k for k, v in 数据["类型"][我们的类型].items()}
        字段 = 属性对方法.get(我们的类型, {})
        项 = []
        for m in 面们[模块名]["类"][类名]:
            if m in 英:
                项.append({"python": m, "中文": 英[m], "有": True})
            elif m in 字段:
                项.append({"python": m, "中文": "字段 %s" % 字段[m], "有": True})
            else:
                项.append({"python": m, "中文": None, "有": False})
        项.sort(key=lambda x: (not x["有"], x["python"]))
        结果["类"].append({"python": "%s.%s" % (模块名, 类名), "我们": 我们的类型, "方法": 项})

    # ---- 类式包：我们的函数式模块 vs CPython 某个类的方法
    if 包名 in 类式包 and not 结果["类"]:
        模块名, 类名 = 类式包[包名]
        if 模块名 in 面们 and 类名 in 面们[模块名]["类"]:
            项 = [{"python": m, "中文": 英文到中文.get(m), "有": m in 英文到中文}
                  for m in 面们[模块名]["类"][类名]]
            项.sort(key=lambda x: (not x["有"], x["python"]))
            结果["类"].append({"python": "%s.%s" % (模块名, 类名), "我们": 包名, "方法": 项})
            结果["模块级"] = []

    # ---- 类型包：包里只有寥寥几个工厂函数，主体是类型对象；宿主模块的名字不算缺口
    结果["类型包"] = bool(结果["类"]) and len(导出) <= 8
    if 结果["类型包"]:
        结果["模块级"] = []

    # ---- 我们多出来的（CPython 对应模块里没有同英文名）
    结果["我们多"] = sorted(
        中 for 中, 英 in 导出.items()
        if 英 and all(英 not in 面们[m]["模块级"] for m in 候选)
    )

    总数 = 有数 = 0
    for x in 结果["模块级"]:
        总数 += 1
        有数 += 1 if x["有"] else 0
    for 类项 in 结果["类"]:
        for m in 类项["方法"]:
            总数 += 1
            有数 += 1 if m["有"] else 0
    结果["总"] = 总数
    结果["覆盖"] = 有数
    return 结果


def 主():
    我们 = 扫我们的()
    print("我们的包：%d 个" % len(我们))

    面们 = {}
    for 名 in 候选模块():
        面 = cpython_面(名)
        if 面 and (面["模块级"] or 面["类"]):
            面们[名] = 面
    print("CPython 模块：%d 个可读" % len(面们))

    只看 = []
    if "--包" in sys.argv:
        i = sys.argv.index("--包")
        只看 = sys.argv[i + 1:]

    结果们 = []
    for 包名 in sorted(我们):
        if 只看 and 包名 not in 只看:
            continue
        if 包名 in 提示 and not 提示[包名]:
            continue                     # 明确「没有对应模块」的包不比
        if 包名 in 提示 and 提示[包名] and not any(m in 面们 for m in 提示[包名]):
            continue                     # 指定了模块，但本机导不进来
        r = 比一个包(包名, 我们[包名], 面们, 提示.get(包名) or None)
        if r:
            结果们.append(r)

    结果们.sort(key=lambda r: (-(r["总"] - r["覆盖"]), r["包"]))

    for r in 结果们:
        覆盖率 = 100.0 if not r["总"] else 100.0 * r["覆盖"] / r["总"]
        print("%-10s ← %-26s %3d/%-3d %5.1f%%  缺 %-3d 我们多 %d"
              % (r["包"], ",".join(r["模块"])[:26], r["覆盖"], r["总"], 覆盖率,
                 r["总"] - r["覆盖"], len(r["我们多"])))

    if "--包" in sys.argv:
        打印明细(结果们)
    else:
        总 = sum(r["总"] for r in 结果们)
        有 = sum(r["覆盖"] for r in 结果们)
        总2 = sum(sum(1 for x in r["模块级"] if x["种类"] != "常量")
                 + sum(len(c["方法"]) for c in r["类"]) for r in 结果们)
        有2 = sum(sum(1 for x in r["模块级"] if x["种类"] != "常量" and x["有"])
                 + sum(1 for c in r["类"] for m in c["方法"] if m["有"]) for r in 结果们)
        低 = [r for r in 结果们 if r["总"] and r["覆盖"] * 2 < r["总"]]
        print("\n合计：CPython 公开名 %d 个，覆盖 %d（%.1f%%）"
              % (总, 有, 100.0 * 有 / 总 if 总 else 0.0))
        print("  其中函数/类 %d 个，覆盖 %d（%.1f%%）"
              % (总2, 有2, 100.0 * 有2 / 总2 if 总2 else 0.0))
        print("覆盖率不足一半的包：%d 个" % len(低))
        写报告(结果们)
        print("wrote 文档/与Python的能力差距.md")
    return 0


def 打印明细(结果们):
    for r in 结果们:
        print("\n=== %s（CPython：%s）===" % (r["包"], "、".join(r["模块"])))
        for x in r["模块级"]:
            print("  %s %-24s %-8s %s" % ("✅" if x["有"] else "❌", x["python"], x["种类"], x["中文"] or ""))
        for 类项 in r["类"]:
            print("  [类 %s … 我们的 %s]" % (类项["python"], 类项["我们"]))
            for m in 类项["方法"]:
                print("    %s %-24s %s" % ("✅" if m["有"] else "❌", m["python"], m["中文"] or ""))
        if r["我们多"]:
            print("  我们多：%s" % "、".join(r["我们多"]))


def 写报告(结果们):
    行 = [
        "# 与 Python 的能力差距（库级，自动生成）",
        "",
        "本文件由 `工具/行为对拍.py` 机械生成，请勿手改。",
        "",
        "`工具/对拍账本.py` 管的是**语言级**（内建函数、内建类型的方法）；",
        "本文件管**库级**：每个标准包的模块级函数/类/常量，以及包里自定义类型的方法。",
        "",
        "- ✅ = CPython 有这个能力，我们也有（英文名对得上）；",
        "- ❌ = CPython 有，我们没有；",
        "- 「我们多」= 我们的导出里，CPython 对应模块没有同英文名的（自研或改名的部分）。",
        "",
        "## 总览",
        "",
        "| 包 | CPython 模块 | 覆盖 | CPython 有 | 覆盖率 | 缺 | 我们多 |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for r in 结果们:
        覆盖率 = 100.0 if not r["总"] else 100.0 * r["覆盖"] / r["总"]
        行.append("| `%s` | `%s` | %d | %d | %.1f%% | %d | %d |"
                 % (r["包"], "`、`".join(r["模块"]), r["覆盖"], r["总"], 覆盖率,
                    r["总"] - r["覆盖"], len(r["我们多"])))

    行 += ["", "## 明细（按缺口从大到小）", ""]
    for r in 结果们:
        缺 = r["总"] - r["覆盖"]
        if 缺 == 0 and not r["我们多"]:
            continue
        行 += ["### `%s`（CPython：`%s`）—— 缺 %d 项" % (r["包"], "`、`".join(r["模块"]), 缺), ""]
        if r["我们多"]:
            行 += ["我们多出来的：" + "、".join("`%s`" % x for x in r["我们多"]), ""]
        if r["模块级"]:
            行 += ["| CPython | 种类 | 源语言 | 状态 |", "| --- | --- | --- | --- |"]
            for x in r["模块级"]:
                行.append("| `%s` | %s | %s | %s |"
                         % (x["python"], x["种类"],
                            "`%s`" % x["中文"] if x["中文"] else "—",
                            "✅" if x["有"] else "❌"))
            行.append("")
        for 类项 in r["类"]:
            行 += ["**类 `%s`**（对应我们的 `%s`）" % (类项["python"], 类项["我们"]), ""]
            行 += ["| 方法 | 源语言 | 状态 |", "| --- | --- | --- |"]
            for m in 类项["方法"]:
                行.append("| `%s` | %s | %s |"
                         % (m["python"], "`%s`" % m["中文"] if m["中文"] else "—",
                            "✅" if m["有"] else "❌"))
            行.append("")

    io.open(报告路径, "w", encoding="utf-8", newline="\n").write("\n".join(行) + "\n")


if __name__ == "__main__":
    sys.exit(主())
