# -*- coding: utf-8 -*-
"""对拍账本：量出「源语言 vs CPython」的差距清单。

只做测量，不改代码。它读三处真源：

1. `源码/运行时/内建类型.rs`   —— 内建类型的方法表（按中文类型名分组）
2. `源码/运行时/内建函数_01.rs` —— 内建函数的注册表（中文名 ↔ 英文名）
3. `源码/前端/语法/表.rs`      —— 异常表（英文名）

再拿本机 CPython 的 `dir(builtins)` / `dir(str)` 之类当参照，算出：

* 内建函数覆盖了多少、缺哪些
* 异常类覆盖了多少、缺哪些
* 每种内建类型的方法覆盖了多少、缺哪些

结果写到 `文档/与Python的差距.md`，同时打印一行摘要。

用法：
    python 工具/对拍账本.py            # 生成报告
    python 工具/对拍账本.py --检查      # 只检查，不写文件；覆盖率低于基线则退出码 1

「全面汉化」的约定：源语言只认中文名，所以账本里的**缺口**指的是
「CPython 有这个能力，源语言还没有对应的中文 API」，与拼写无关。
"""

import builtins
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
报告路径 = os.path.join(根, "文档", "与Python的差距.md")
基线路径 = os.path.join(根, "工具", "对拍基线.json")

# 源语言的中文类型名 → CPython 的类型
类型对照 = {
    "文本": str,
    "字节串": bytes,
    "字节数组": bytearray,
    "列表": list,
    "字典": dict,
    "集合": set,
    "冻结集合": frozenset,
    "元组": tuple,
    "整数": int,
    "浮点数": float,
    "复数": complex,
    "内存视图": memoryview,
}


def 读(路径):
    return io.open(路径, encoding="utf-8", errors="ignore").read()


def 扫内建类型():
    """返回 {中文类型名: set(英文方法名)}。"""
    文本 = 读(os.path.join(源码, "运行时", "内建类型.rs"))
    结果 = {}
    # 每个 `方法表!(d, [ ... ]);` 块之后紧跟 `创建("类型名", …`
    块正则 = re.compile(r"方法表!\(d,\s*\[(.*?)\]\);", re.S)
    for 匹配 in 块正则.finditer(文本):
        块 = 匹配.group(1)
        方法 = set(re.findall(r'\("([^"]*)",\s*"([^"]*)",', 块))
        方法 = set(英 for _, 英 in 方法)
        后面 = 文本[匹配.end():匹配.end() + 200]
        名匹配 = re.search(r'创建\(\s*"([^"]+)"', 后面)
        if 名匹配:
            结果[名匹配.group(1)] = 方法
    return 结果


def 扫内建函数():
    """返回 [(中文名, 英文名)]（内建函数 + 类型构造器）。"""
    文本 = ""
    目录 = os.path.join(源码, "运行时")
    for 名 in sorted(os.listdir(目录)):
        if 名.startswith("内建函数") and 名.endswith(".rs"):
            文本 += 读(os.path.join(目录, 名))
    项 = re.findall(r'注册函数\(&mut\s*b,\s*"([^"]*)",\s*"([^"]*)"', 文本)
    额外 = re.findall(r'\.函数\(\s*"([^"]*)",\s*"([^"]*)"', 文本)
    # 单例值（Ellipsis / NotImplemented 这类）也占内建名，
    # 它们是 `b.insert("英文名", …)` 登记的，不是函数。
    单例 = re.findall(r'b\.insert\(\s*"([A-Za-z][A-Za-z0-9_]*)"[^,]*,', 文本)
    单例项 = [(名, 名) for 名 in 单例]
    return 项 + 额外 + 单例项


def 扫类型构造器():
    """返回注册为类型的构造器英文名（int/str/bool/…）。"""
    文本 = ""
    目录 = os.path.join(源码, "运行时")
    for 名 in sorted(os.listdir(目录)):
        if 名.startswith("内建函数") and 名.endswith(".rs"):
            文本 += 读(os.path.join(目录, 名))
    return set(re.findall(r'注册类型\(&mut\s*b,\s*"[^"]*",\s*"([^"]*)"', 文本))


def 扫单例():
    """返回等价于 CPython 单例的关键字（True/False/None 对应中文）。"""
    文本 = 读(os.path.join(源码, "前端", "语法", "表.rs"))
    匹配 = re.search(r"pub const 关键字表[^=]*=\s*&\[(.*?)\n\];", 文本, re.S)
    表 = {}
    if 匹配:
        for 中, 英 in re.findall(r'\("([^"]*)",\s*"([^"]*)"\)', 匹配.group(1)):
            表[英] = 中
    return {英: 表[英] for 英 in ("True", "False", "None") if 英 in 表}


def 扫异常():
    文本 = 读(os.path.join(源码, "前端", "语法", "表.rs"))
    匹配 = re.search(r"pub const 异常表[^=]*=\s*&\[(.*?)\n\];", 文本, re.S)
    if not 匹配:
        return []
    return [英 for 英, _中 in re.findall(r'\("([^"]*)",\s*"([^"]*)"\)', 匹配.group(1))]


def cpython_内建():
    全部 = [n for n in dir(builtins) if not n.startswith("_")]
    异常 = []
    普通 = []
    for 名 in 全部:
        对象 = getattr(builtins, 名)
        if isinstance(对象, type) and issubclass(对象, BaseException):
            异常.append(名)
        else:
            普通.append(名)
    return 普通, 异常


def cpython_方法(类型):
    return sorted(n for n in dir(类型) if not n.startswith("_"))


def 算缺口(我们, 他们):
    缺的 = sorted(set(他们) - set(我们))
    覆盖率 = 0.0 if not 他们 else round(100.0 * (len(他们) - len(缺的)) / len(他们), 1)
    return 缺的, 覆盖率


def 扫属性(类型标记, 结束标记):
    """从 虚拟机_属性.rs 里切出某个类型分支，抽出属性名（中文/英文）。"""
    文本 = io.open(os.path.join(源码, '运行时', '虚拟机_属性.rs'), encoding='utf-8').read()
    起 = 文本.find(类型标记)
    if 起 < 0:
        return set()
    止 = 文本.find(结束标记, 起 + len(类型标记))
    段 = 文本[起: 止 if 止 > 0 else len(文本)]
    英文 = set(re.findall(r'"([a-z_][a-z0-9_]*)"\s*(?:\|\s*"[^"]+"\s*)?=>', 段))
    return 英文


def 收集():
    我们的类型 = 扫内建类型()
    我们的函数 = 扫内建函数()
    我们的异常 = 扫异常()

    函数英文 = set(英 for _, 英 in 我们的函数)
    函数中文 = {}
    for 中, 英 in 我们的函数:
        函数中文.setdefault(英, 中)
    构造器 = 扫类型构造器()
    单例 = 扫单例()

    py_普通, py_异常 = cpython_内建()
    # 类型构造器与单例在源语言里是「类型名 / 关键字」，也算覆盖
    覆盖集合 = set(函数英文) | 构造器 | set(单例.keys())
    函数缺, 函数覆盖 = 算缺口(覆盖集合, py_普通)

    异常缺, 异常覆盖 = 算缺口(我们的异常, py_异常)

    类型结果 = []
    for 中文名, py类型 in 类型对照.items():
        我们方法 = set(我们的类型.get(中文名, set()))
        if 中文名 == "内存视图":
            # CPython 的 contiguous/ndim/obj/readonly/strides/suboffsets 是属性，
            # 源语言同样做成属性（见 虚拟机_属性.rs 的 值::内存视图 分支）。
            我们方法 |= 扫属性("值::内存视图(m) =>", "值::文本(_)")
        py方法 = cpython_方法(py类型)
        缺, 覆盖 = 算缺口(我们方法, py方法)
        类型结果.append(
            {
                "中文": 中文名,
                "python": py类型.__name__,
                "我们": len(我们方法),
                "他们": len(py方法),
                "缺": 缺,
                "覆盖率": 覆盖,
            }
        )

    return {
        "函数": {"缺": 函数缺, "覆盖率": 函数覆盖, "我们": len(覆盖集合 & set(py_普通)), "他们": len(py_普通)},
        "异常": {"缺": 异常缺, "覆盖率": 异常覆盖, "我们": len(set(我们的异常)), "他们": len(py_异常)},
        "类型": 类型结果,
        "函数中文": 函数中文,
        "单例": 单例,
        "构造器": sorted(构造器),
    }


def 写报告(账):
    行 = [
        "# 与 Python 的差距（自动生成）",
        "",
        "本文件由 `工具/对拍账本.py` 机械生成，请勿手改。",
        "",
        "「缺口」= CPython 有这个能力，源语言还没有对应的**中文**API。",
        "拼写不是问题：源语言只认中文名，缺口说的是**能力有没有**。",
        "",
        "## 总览",
        "",
        "| 类别 | 源语言 | CPython | 覆盖率 |",
        "| --- | --- | --- | --- |",
        "| 内建函数 | %d | %d | %.1f%% |" % (账["函数"]["我们"], 账["函数"]["他们"], 账["函数"]["覆盖率"]),
        "| 异常类 | %d | %d | %.1f%% |" % (账["异常"]["我们"], 账["异常"]["他们"], 账["异常"]["覆盖率"]),
    ]
    for 项 in 账["类型"]:
        行.append(
            "| 方法·%s | %d | %d | %.1f%% |"
            % (项["中文"], 项["我们"], 项["他们"], 项["覆盖率"])
        )
    行 += ["", "## 内建函数缺口", ""]
    if 账["函数"]["缺"]:
        行.append("、".join("`%s`" % n for n in 账["函数"]["缺"]))
    else:
        行.append("（无）")
    行 += [
        "",
        "## 覆盖方式（全是中文名）",
        "",
        "| CPython | 源语言 |",
        "| --- | --- |",
    ]
    for 英 in sorted(账["构造器"]):
        行.append("| `%s` | `%s` |" % (英, 账["函数中文"].get(英, "（类型名）")))
    for 英, 中 in 账["单例"].items():
        行.append("| `%s` | `%s` |" % (英, 中))
    行 += [
        "",
        "内建函数的缺口里，除上面列出的以外，CPython 那些英文名在源语言里都有中文对应：",
        "名字解析先查中文表，查不到再在 `--兼容英文` 下查英文别名。",
        "",
    ]
    行 += ["", "## 异常类缺口", ""]
    if 账["异常"]["缺"]:
        行.append("、".join("`%s`" % n for n in 账["异常"]["缺"]))
    else:
        行.append("（无）")
    行 += ["", "## 内建类型方法缺口", ""]
    for 项 in 账["类型"]:
        行 += ["", "### %s（`%s`）" % (项["中文"], 项["python"]), ""]
        if 项["缺"]:
            行.append("、".join("`%s`" % n for n in 项["缺"]))
        else:
            行.append("（无）")
    行.append("")
    io.open(报告路径, "w", encoding="utf-8", newline="\n").write("\n".join(行))


def 主():
    账 = 收集()
    检查 = "--检查" in sys.argv
    if not 检查:
        写报告(账)
        print("wrote 文档/与Python的差距.md")
    摘要 = {
        "函数": 账["函数"]["覆盖率"],
        "异常": 账["异常"]["覆盖率"],
        "类型": {项["中文"]: 项["覆盖率"] for 项 in 账["类型"]},
    }
    print("内建函数 %d/%d（%.1f%%）" % (账["函数"]["我们"], 账["函数"]["他们"], 账["函数"]["覆盖率"]))
    print("异常类 %d/%d（%.1f%%）" % (账["异常"]["我们"], 账["异常"]["他们"], 账["异常"]["覆盖率"]))
    for 项 in 账["类型"]:
        print(
            "方法·%s %d/%d（%.1f%%）缺 %d"
            % (项["中文"], 项["我们"], 项["他们"], 项["覆盖率"], len(项["缺"]))
        )
    if 检查:
        基线 = {}
        if os.path.isfile(基线路径):
            基线 = json.loads(读(基线路径))
        差 = []
        if 基线:
            if 账["函数"]["覆盖率"] < 基线.get("函数", 0):
                差.append("内建函数")
            if 账["异常"]["覆盖率"] < 基线.get("异常", 0):
                差.append("异常")
            for 项 in 账["类型"]:
                旧 = 基线.get("类型", {}).get(项["中文"])
                if 旧 is not None and 项["覆盖率"] < 旧:
                    差.append("方法·%s" % 项["中文"])
        if 差:
            print("[失败] 覆盖率低于基线：%s" % "、".join(差))
            return 1
        print("[通过] 覆盖率不低于基线")
    return 0


if __name__ == "__main__":
    sys.exit(主())
