"""构建 C 扩展（窄 ABI）：`扩展/<名字>/` 各是一个独立 crate，产物拷到 `target/release/扩展/`。

    python 工具\\构建扩展.py            # 编全部
    python 工具\\构建扩展.py tls        # 只编 tls

为什么要单独写这个脚本：

1. 扩展要编 C 代码（rustls 的 ring），本机 gcc 由 Rust 拉起后**写不了系统 Temp**
   （报 `Cannot create temporary file in ...\\Temp: Permission denied`），
   所以必须把 `TEMP`/`TMP` 指到仓库里的 `构建/临时/`。
2. 扩展各有自己的 `Cargo.toml`（彼此独立、也独立于主 crate），要按目录逐个编。
3. 编完要拷到 `<exe目录>\\扩展\\`，因为主程序只从那里扫 dll。
"""

import os
import shutil
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
扩展根 = os.path.join(根, "扩展")
临时 = os.path.join(根, "构建", "临时")
产物目录 = os.path.join(根, "target", "release", "扩展")


def 环境():
    环境 = os.environ.copy()
    os.makedirs(临时, exist_ok=True)
    环境["TEMP"] = 临时
    环境["TMP"] = 临时
    环境.setdefault("CARGO_HOME", r"D:\rust\cargo")
    环境.setdefault("RUSTUP_HOME", r"D:\rust\rustup")
    路 = 环境.get("PATH") or 环境.get("Path") or ""
    if r"D:\rust\cargo\bin" not in 路:
        路 = 路 + r";D:\rust\cargo\bin"
    环境["PATH"] = 路
    环境["Path"] = 路
    return 环境


def 扩展列表():
    if not os.path.isdir(扩展根):
        return []
    结果 = []
    for 项 in sorted(os.listdir(扩展根)):
        目录 = os.path.join(扩展根, 项)
        if os.path.isfile(os.path.join(目录, "Cargo.toml")):
            结果.append(项)
    return 结果


def 编一个(名字):
    目录 = os.path.join(扩展根, 名字)
    清单 = os.path.join(目录, "Cargo.toml")
    print(f"== 编扩展 {名字} ==")
    货 = os.path.join(
        os.environ.get("CARGO_HOME", r"D:\rust\cargo"), "bin", "cargo.exe"
    )
    if not os.path.exists(货):
        货 = shutil.which("cargo") or "cargo"
    结果 = subprocess.run(
        [货, "build", "--release", "--manifest-path", 清单],
        env=环境(),
        cwd=目录,
    )
    if 结果.returncode != 0:
        return f"扩展 {名字} 编译失败（退出码 {结果.returncode}）"
    目标 = os.path.join(目录, "target", "release")
    dll集 = []
    if os.path.isdir(目标):
        for 项 in os.listdir(目标):
            if 项.endswith(".dll") or 项.endswith(".so") or 项.endswith(".dylib"):
                dll集.append(os.path.join(目标, 项))
    if not dll集:
        return f"扩展 {名字} 编译成功但没找到动态库（target/release 下没有 dll）"
    os.makedirs(产物目录, exist_ok=True)
    for 源 in dll集:
        目标路径 = os.path.join(产物目录, os.path.basename(源))
        shutil.copy2(源, 目标路径)
        大小 = os.path.getsize(目标路径) / (1024 * 1024)
        print(f"   已拷出 {目标路径}（{大小:.2f} MB）")
    return None


def 主(实参):
    全部 = 扩展列表()
    if not 全部:
        print("扩展/ 目录下没有可编的 crate")
        return 0
    要编 = 实参 or 全部
    失败 = []
    for 名字 in 要编:
        if 名字 not in 全部:
            失败.append(f"没有这个扩展：{名字}（有：{', '.join(全部)}）")
            continue
        错 = 编一个(名字)
        if 错:
            失败.append(错)
    覆盖 = os.environ.get("源语言_覆盖", "").lower()
    print(f"扩展产物目录：{产物目录}")
    if 失败:
        for 错 in 失败:
            print("失败：", 错)
        if 覆盖 == "1":
            return 0
        return 1
    print(f"扩展构建通过：{len(要编)} 个")
    return 0


if __name__ == "__main__":
    sys.exit(主(sys.argv[1:]))
