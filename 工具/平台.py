# -*- coding: utf-8 -*-
"""平台差异的唯一落点：可执行文件后缀、工具链目录。

CI 三平台跑同一份门禁时，只有这里需要知道「自家产物的名字叫什么」。
Windows 上是 `源语言.exe`，Linux / macOS 上是 `源语言`。
"""

import os

后缀 = ".exe" if os.name == "nt" else ""


def 可执行(根):
    """`target/release/源语言[.exe]` 的绝对路径。"""
    return os.path.join(根, "target", "release", "源语言" + 后缀)


def 工具目录():
    """本地开发机的 rust 安装目录（不在 D 盘 / 非 Windows 时返回空串）。"""
    候选 = os.environ.get("YUANYU_RUST_DIR", r"D:\rust")
    return 候选 if os.path.isdir(候选) else ""
