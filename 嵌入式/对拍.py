"""源语言嵌入式 · 对拍脚本（M0 + M1）

M0：逐用例比较「桌面反汇编」与「导出器反汇编」是否逐字节一致。
M1：逐用例把 `测试/嵌入式/*.y` 导出成 C、用 gcc 编译成宿主程序，
    比较「桌面解释器」与「C 版运行时」的 stdout 与退出码。
两者共用同一份编译器；任何差异都说明导出器/运行时接错了管线。
"""
import pathlib
import shutil
import subprocess
import sys
import tempfile

根 = pathlib.Path(__file__).resolve().parent.parent
语言 = 根 / "target" / "debug" / "源语言.exe"
导出器 = 根 / "嵌入式" / "导出器" / "target" / "debug" / "导出器.exe"
运行时 = 根 / "嵌入式" / "运行时"

if not 语言.exists():
    sys.exit(f"找不到解释器：{语言}\n先 `cargo build`")
if not 导出器.exists():
    sys.exit(f"找不到导出器：{导出器}\n先 `cargo build --manifest-path 嵌入式/导出器/Cargo.toml`")


def 跑(命令, 工作目录=None):
    p = subprocess.run(
        命令, capture_output=True, encoding="utf-8", errors="replace", cwd=工作目录
    )
    出 = (p.stdout or "").replace("\r\n", "\n")
    错 = (p.stderr or "").replace("\r\n", "\n")
    return p.returncode, 出, 错


def 对拍反汇编() -> tuple[int, list]:
    用例目录 = 根 / "测试" / "一致性"
    用例 = sorted(用例目录.glob("*.y"))
    if len(sys.argv) > 1:
        用例 = [p for p in 用例 if sys.argv[1] in p.name]
    通过 = 0
    失败 = []
    for y in 用例:
        甲 = 跑([str(语言), "--反汇编", str(y)])
        乙 = 跑([str(导出器), "--反汇编", str(y)])
        if 甲[0] == 乙[0] and 甲[1] == 乙[1]:
            通过 += 1
        else:
            原因 = []
            if 甲[0] != 乙[0]:
                原因.append(f"退出码 {甲[0]} vs {乙[0]}")
            if 甲[1] != 乙[1]:
                原因.append("反汇编文本不同")
            失败.append((y.name, "；".join(原因), 甲, 乙))
    print(f"M0 反汇编对拍：通过 {通过} / {len(用例)}")
    return 通过, 失败


# 仅作为 `导入` 模块使用、不能单独当主程序的用例
辅助模块 = {"工具库.y"}


def 对拍M1() -> tuple[int, list]:
    gcc = shutil.which("gcc")
    if not gcc:
        print("M1 对拍：跳过（找不到 gcc）")
        return 0, []
    用例目录 = 根 / "测试" / "嵌入式"
    用例 = [y for y in sorted(用例目录.glob("*.y")) if y.name not in 辅助模块]
    if len(sys.argv) > 1:
        用例 = [p for p in 用例 if sys.argv[1] in p.name]
    通过 = 0
    失败 = []
    临时 = 根 / "嵌入式" / "duipai"
    shutil.rmtree(临时, ignore_errors=True)
    临时.mkdir(parents=True, exist_ok=True)
    # 产物名必须**纯 ASCII**：Windows 上 mingw 的 ld 在非 ASCII 路径/文件名上会报
    # `cannot open output file …: Invalid argument`（CI 的 runner 就是这种情况），
    # 而用例名是中文的，所以这里按序号生成 caseNNN。
    for 序号, y in enumerate(用例):
        文件基 = f"case{序号:03d}"
        program_c = 临时 / f"{文件基}.c"
        exe = 临时 / f"{文件基}.exe"
        r, _, e = 跑([str(导出器), str(y), "--输出", str(program_c)])
        if r != 0:
            失败.append((y.name, f"导出失败：{e.strip()[:120]}", None, None))
            continue
        r, _, e = 跑(
            [
                gcc,
                "-std=c99",
                "-O1",
                "-w",
                f"-I{运行时}",
                str(program_c),
                str(运行时 / "sy_vm.c"),
                str(运行时 / "sy_主.c"),
                str(运行时 / "sy_平台_主机.c"),
                "-o",
                str(exe),
            ]
        )
        if r != 0:
            失败.append((y.name, f"编译失败：{e.strip()[:1200]}", None, None))
            continue
        甲 = 跑([str(语言), str(y)])
        乙 = 跑([str(exe)])
        if 甲[0] == 乙[0] and 甲[1] == 乙[1]:
            通过 += 1
        else:
            原因 = []
            if 甲[0] != 乙[0]:
                原因.append(f"退出码 {甲[0]} vs {乙[0]}")
            if 甲[1] != 乙[1]:
                原因.append("stdout 不同")
            失败.append((y.name, "；".join(原因), 甲, 乙))
    print(f"M1 C 运行时对拍：通过 {通过} / {len(用例)}")
    return 通过, 失败


import os
import re as _re
import sys


def 检查格式版本() -> bool:
    """字节码格式版本：本目录 txt 必须等于 运行时/sy_config.h 的宏。

    桌面仓库另有自己的一份（仓库根 `字节码格式版本.txt`）。这边这份管的是
    「C 运行时」的认知；两边对不上就先别跑对拍——那种错配在板子上只会
    表现为「结果不对」，比编译失败难查得多。
    """
    这里 = os.path.dirname(os.path.abspath(__file__))
    txt = os.path.join(这里, "字节码格式版本.txt")
    头 = os.path.join(这里, "运行时", "sy_config.h")
    if not os.path.isfile(txt):
        print("缺少 字节码格式版本.txt")
        return False
    with open(txt, encoding="utf-8") as f:
        期望 = f.read().strip()
    with open(头, encoding="utf-8") as f:
        m = _re.search(r"#define\s+SY_字节码格式版本\s+(\d+)", f.read())
    if not m:
        print("运行时/sy_config.h 里没有 SY_字节码格式版本")
        return False
    if m.group(1) != 期望:
        print("字节码格式版本不一致：字节码格式版本.txt=%s，sy_config.h=%s" % (期望, m.group(1)))
        return False
    print("字节码格式：v%s（txt 与 sy_config.h 一致）" % 期望)
    return True


if not 检查格式版本():
    sys.exit(1)

总通过, 总失败 = 对拍反汇编()
M1通过, M1失败 = 对拍M1()

if 总失败 or M1失败:
    全部 = 总失败 + M1失败
    print(f"失败 {len(全部)} 个：")
    for 名, 原因, *_ in 全部[:5]:
        print(f"  - {名}：{原因}")
    名, _, 甲, 乙 = 全部[0]
    if 甲 and 乙:
        print(f"\n首个差异（{名}）——")
        print("  桌面：", repr(甲[1][:200]))
        print("  C 版：", repr(乙[1][:200]))
    sys.exit(1)
