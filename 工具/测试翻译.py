# -*- coding: utf-8 -*-
"""翻译器（Python 源码 → 源语言源码）的主线测试。

测三件事：

1. **只做机械改名**：关键字、内建函数、库成员翻成中文；用户自己起的名字、
   字符串、注释、数字、缩进一个不动。
2. **翻得准**：`except ValueError` → `捕获 值错误`，`xs.append(4)` → `xs.添加(4)`，
   `print(x, end="")` → `打印(x, 结束="")`，`math.sqrt` → `数学.开方`。
3. **翻完能跑**：翻译出来的源码用 `源语言` 跑，输出与 CPython 跑原文件**逐字相同**。

跑法：`python 工具\\测试翻译.py`（不需要 release 可执行文件时，第 3 组会跳过）。
"""

import io
import os
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(根, "工具"))

import 翻译成源语言 as 翻译  # noqa: E402

通过数 = [0]
失败数 = [0]


def 检查(名, 条件, 细节=""):
    if 条件:
        通过数[0] += 1
    else:
        失败数[0] += 1
        print("  [失败] %s%s" % (名, ("：" + 细节) if 细节 else ""))


def 译(源码):
    映射 = 翻译.建映射()
    return 翻译.翻译(源码, 映射)


def 主():
    print("翻译器测试")

    # —— 1. 关键字 ——
    出 = 译("if x:\n    pass\nfor i in y:\n    continue\nwhile a:\n    break\n")
    检查("关键字 如果", "如果 x:" in 出, 出)
    检查("关键字 循环", "循环 i 在 y:" in 出, 出)
    检查("关键字 当", "当 a:" in 出, 出)
    检查("关键字 继续/跳出", "继续" in 出 and "跳出" in 出, 出)

    出 = 译("def f(a, b=1, *args, **kw):\n    return a\n")
    检查("关键字 定义", "定义 f(a, b=1, *args, **kw):" in 出, 出)
    检查("关键字 返回", "返回 a" in 出, 出)

    出 = 译("class A:\n    pass\n")
    检查("关键字 类", "类 A:" in 出, 出)

    出 = 译("try:\n    pass\nexcept ValueError as e:\n    pass\n")
    检查("关键字 尝试", "尝试:" in 出, 出)
    检查("异常名 值错误", "捕获 值错误 作为 e:" in 出, 出)

    出 = 译("x = 1 if a else 2\n")
    检查("关键字 如果表达式", "如果 a 否则 2" in 出, 出)

    出 = 译("with open('a') as f:\n    pass\n")
    检查("关键字 使用", "使用" in 出, 出)

    出 = 译("x = not a and b or c\n")
    检查("关键字 非/与/或", "非 a 与 b 或 c" in 出, 出)

    出 = 译("assert x in y\n")
    检查("关键字 断言", "断言 x 在 y" in 出, 出)

    出 = 译("del x\n")
    检查("关键字 删除", "删除 x" in 出, 出)

    出 = 译("lambda x: x + 1\n")
    检查("关键字 匿名函数", "函数" in 出 or "匿名" in 出, 出)

    # —— 2. 内建函数 ——
    出 = 译("print(len(xs))\n")
    检查("内建 打印/长度", "打印(长度(xs))" in 出, 出)

    出 = 译("y = sorted(xs, reverse=True)\n")
    检查("内建 排序", "排序(xs" in 出, 出)
    检查("关键字实参 逆序", "逆序=真" in 出, 出)

    出 = 译("print(x, end='')\n")
    检查("关键字实参 结束", "结束=''" in 出, 出)

    出 = 译("z = list(range(3))\n")
    检查("内建 列表/范围", "列表(范围(3))" in 出, 出)

    # —— 3. 方法与成员 ——
    出 = 译("xs.append(4)\n")
    检查("方法 添加", "xs.添加(4)" in 出, 出)

    出 = 译("s = ','.join(xs)\n")
    检查("方法 连接", "连接" in 出, 出)

    出 = 译("t = s.upper()\n")
    检查("方法 大写", "s.大写()" in 出, 出)

    出 = 译("d = {}\nd['k'] = 1\nv = d.get('k')\n")
    检查("方法 取", "d.获取('k')" in 出, 出)

    出 = 译("class A:\n    def __init__(self):\n        pass\n")
    检查("双下划线 初始化", "__初始化__" in 出, 出)

    # —— 4. 模块与模块函数 ——
    出 = 译("import math\ny = math.sqrt(16)\n")
    检查("模块 数学", "导入 数学" in 出, 出)
    检查("模块函数 开方", "数学.开方(16)" in 出, 出)

    出 = 译("from math import sqrt\ny = sqrt(16)\n")
    检查("从…导入", "从 数学 导入" in 出, 出)

    # —— 5. 不该动的东西 ——
    原文 = 'name = "print"\n# 注释里的 print 不翻\nprint(name)\n'
    出 = 译(原文)
    检查("字符串不动", 'name = "print"' in 出, 出)
    检查("注释不动", "# 注释里的 print 不翻" in 出, 出)
    检查("变量名不动", "print(name)" in 出.replace("打印(", "print("), 出)

    出 = 译("def greet(name):\n    return name\n")
    检查("自定义名不动", "定义 greet(name):" in 出 and "返回 name" in 出, 出)

    出 = 译("x = 3.14\ny = 0x1f\n")
    检查("数字不动", "3.14" in 出 and "0x1f" in 出, 出)

    # —— 6. 端到端：翻译后用 源语言 跑，输出与 CPython 相同 ——
    样例 = '''import math

def greet(name, times=1):
    text = "hello " + name
    for _ in range(times):
        print(text)
    return math.sqrt(16)

class Dog:
    def __init__(self, name):
        self.name = name

    def speak(self):
        return self.name + " says"

try:
    greet("x")
except ValueError as e:
    print("err", e)

xs = [3, 1, 2]
xs.append(4)
print(sorted(xs, reverse=True))
print(len(xs))
print("done")
'''
    临时 = os.path.join(根, "构建", "临时")
    if not os.path.isdir(临时):
        os.makedirs(临时)
    py路径 = os.path.join(临时, "_翻译样例.py")
    y路径 = os.path.join(临时, "_翻译样例.y")
    io.open(py路径, "w", encoding="utf-8", newline="\n").write(样例)
    io.open(y路径, "w", encoding="utf-8", newline="\n").write(译(样例))

    py结果 = subprocess.run([sys.executable, py路径], capture_output=True, text=True)
    可执行 = os.path.join(根, "target", "release", "源语言.exe")
    if not os.path.exists(可执行):
        可执行 = os.path.join(根, "target", "release", "源语言")
    if os.path.exists(可执行):
        y结果 = subprocess.run([可执行, y路径], capture_output=True, text=True)
        检查("端到端 输出与 CPython 相同",
              y结果.stdout == py结果.stdout,
              "CPython=%r 源语言=%r" % (py结果.stdout, y结果.stdout))
        检查("端到端 退出码相同", y结果.returncode == py结果.returncode)
    else:
        print("  [跳过] 没有 release 可执行文件，端到端那组没跑")

    print("翻译器测试：通过 %d / %d" % (通过数[0], 通过数[0] + 失败数[0]))
    return 0 if 失败数[0] == 0 else 1


if __name__ == "__main__":
    sys.exit(主())
