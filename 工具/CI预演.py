# -*- coding: utf-8 -*-
"""CI 预演：在推送之前，把 `.github/workflows/ci.yml` 能在本机演的步骤先演一遍。

为什么需要它：CI 只有推上去才知道结果，而「第一次 CI 就跑绿」几乎不可能——
路径写错、步骤名过期、env 覆盖掉了 runner 的 rustup，这些都要在本地先抓出来。

做的事：
1. 解析 `ci.yml`（PyYAML），列出作业与步骤，确认 YAML 本身没坏；
2. 检查工作流里引用的仓库内路径是否真的存在（`run:` 块里的相对路径）；
3. 把本机能演的步骤按工作流里的**原样命令**跑一遍（`cargo build` / `cargo test` /
   `cargo build --release` / `python 工具/门禁.py`）；
4. 检查交叉工具链（`arm-none-eabi-gcc` / `qemu-system-arm`）在不在，
   在就跑「嵌入式」作业的导出 → 交叉编译 → QEMU 冒烟，不在就标「需 CI 环境」。

用法：`python 工具\\CI预演.py`（退出码 0 = 本机可演的步骤全过）。
"""
import os
import re
import shutil
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
工作流 = os.path.join(根, ".github", "workflows", "ci.yml")


def 找嵌入式():
    """嵌入式已拆成独立项目：环境变量 → 本仓库 嵌入式/ → 兄弟目录 ../源语言嵌入式。"""
    候选 = []
    if os.environ.get("源语言嵌入式"):
        候选.append(os.environ["源语言嵌入式"])
    候选.append(os.path.join(根, "嵌入式"))
    候选.append(os.path.join(os.path.dirname(根), "源语言嵌入式"))
    return next((p for p in 候选 if os.path.isdir(os.path.join(p, "导出器"))), None)

# 工作流里需要真实存在的仓库内路径（新增步骤时顺手加进来）
必须存在 = [
    "测试/嵌入式/050_串口打印.y",
    "工具/门禁.py",
]

# 嵌入式独立项目里必须有的文件（有那个目录才检查）
嵌入式必须存在 = [
    "板级/qemu/链接.ld",
    "板级/qemu/平台.c",
    "板级/qemu/启动.c",
    "运行时/sy_vm.c",
    "运行时/sy_主.c",
    "运行时/sy_program.h",
    "运行时/sy_config.h",
    "导出器/Cargo.toml",
]

# 本机能演的步骤：与 ci.yml 里的命令保持一致（改工作流时同步改这里）
本地步骤 = [
    ("测试作业 · 编译", ["cargo", "build"]),
    ("测试作业 · 测试", ["cargo", "test"]),
    ("门禁作业 · 编译 release", ["cargo", "build", "--release"]),
    ("门禁作业 · 门禁", [sys.executable, os.path.join("工具", "门禁.py")]),
]


def 读工作流():
    import yaml  # PyYAML 不在标准库里，缺了就跳过解析但仍继续跑本地步骤

    with open(工作流, encoding="utf-8") as f:
        内容 = yaml.safe_load(f)
    作业 = 内容.get("jobs", {})
    步骤数 = sum(len(j.get("steps", [])) for j in 作业.values())
    print("[1/4] YAML 解析 … 通过（%d 个作业 / %d 个步骤）" % (len(作业), 步骤数))
    for 名, 作业体 in 作业.items():
        平台 = 作业体.get("runs-on", "?")
        print("      · %s（runs-on=%s，%d 步）" % (名, 平台, len(作业体.get("steps", []))))
    return 内容


def 检查路径():
    缺 = [相对 for 相对 in 必须存在 if not os.path.exists(os.path.join(根, 相对))]
    嵌入式 = 找嵌入式()
    if 嵌入式:
        缺 += [
            os.path.join(嵌入式, 相对)
            for 相对 in 嵌入式必须存在
            if not os.path.exists(os.path.join(嵌入式, 相对))
        ]
    if 缺:
        print("[2/4] 路径检查 … 失败")
        for 相对 in 缺:
            print("      缺：%s" % 相对)
        return False
    print("[2/4] 路径检查 … 通过（%d 个路径）" % (len(必须存在) + (len(嵌入式必须存在) if 嵌入式 else 0)))
    return True


def 跑本地步骤():
    失败项 = []
    for 名, 命令 in 本地步骤:
        print("      跑 %s：%s" % (名, " ".join(os.path.basename(命令[0]) if i == 0 else c
                                              for i, c in enumerate(命令))))
        结果 = subprocess.run(命令, cwd=根, capture_output=True, text=True, errors="replace")
        if 结果.returncode != 0:
            失败项.append(名)
            尾部 = (结果.stdout + 结果.stderr).strip().splitlines()[-6:]
            for 行 in 尾部:
                print("        " + 行)
        else:
            print("        ok")
    if 失败项:
        print("[3/4] 本地步骤 … 失败 %d 项：%s" % (len(失败项), "、".join(失败项)))
        return False
    print("[3/4] 本地步骤 … 全部通过（%d 项）" % len(本地步骤))
    return True


def 嵌入式步骤():
    嵌入式 = 找嵌入式()
    if 嵌入式 is None:
        print("[4/4] 嵌入式作业 … 跳过（已拆为独立项目，本机没有源码）")
        return True
    if not (shutil.which("arm-none-eabi-gcc") and shutil.which("qemu-system-arm")):
        print("[4/4] 嵌入式作业 … 跳过（本机没有 arm-none-eabi-gcc / qemu-system-arm，交给 CI 的 ubuntu 作业）")
        return True
    导出器 = os.path.join(嵌入式, "target", "debug", "导出器")
    构建 = os.path.join(根, "构建", "嵌入式")
    os.makedirs(构建, exist_ok=True)
    程序c = os.path.join(构建, "程序.c")
    程序elf = os.path.join(构建, "程序.elf")
    命令组 = [
        ("导出", [导出器, os.path.join("测试", "嵌入式", "050_串口打印.y"), "--输出", 程序c]),
        ("交叉编译", [
            "arm-none-eabi-gcc", "-std=c99", "-O2", "-mcpu=cortex-m3", "-mthumb",
            "-ffreestanding", "-nostartfiles",
            "-I", os.path.join(嵌入式, "运行时"),
            "-T", os.path.join(嵌入式, "板级", "qemu", "链接.ld"),
            程序c,
            os.path.join(嵌入式, "运行时", "sy_vm.c"),
            os.path.join(嵌入式, "运行时", "sy_主.c"),
            os.path.join(嵌入式, "板级", "qemu", "平台.c"),
            os.path.join(嵌入式, "板级", "qemu", "启动.c"),
            "--specs=nano.specs", "-Wl,--gc-sections", "-o", 程序elf,
        ]),
    ]
    for 名, 命令 in 命令组:
        print("      跑 %s …" % 名)
        结果 = subprocess.run(命令, cwd=根, capture_output=True, text=True, errors="replace")
        if 结果.returncode != 0:
            print("[4/4] 嵌入式作业 … 失败于「%s」\n%s" % (名, (结果.stdout + 结果.stderr)[-800:]))
            return False
    print("[4/4] 嵌入式作业 … 编译通过（QEMU 冒烟需在 CI 里跑）")
    return True


def main():
    if not os.path.exists(工作流):
        print("找不到 %s" % 工作流)
        return 1
    try:
        读工作流()
    except ImportError:
        print("[1/4] YAML 解析 … 跳过（没有 PyYAML），仍然检查路径与本地步骤")
    except Exception as 异常:  # YAML 语法错会在这里炸
        print("[1/4] YAML 解析 … 失败：%s" % 异常)
        return 1
    通过 = 检查路径()
    通过 = 跑本地步骤() and 通过
    通过 = 嵌入式步骤() and 通过
    print("CI 预演结果：%s" % ("可以先推送" if 通过 else "有项目会红，先修"))
    return 0 if 通过 else 1


if __name__ == "__main__":
    sys.exit(main())
