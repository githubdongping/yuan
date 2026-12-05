"""源语言嵌入式 · 对拍脚本（M0）

逐用例比较「桌面反汇编」与「导出器反汇编」是否逐字节一致。
两者共用同一份编译器，因此任何差异都说明导出器接错了管线——
这是后面 M1 逐条对拍的地基。
"""
import pathlib
import subprocess
import sys

根 = pathlib.Path(__file__).resolve().parent.parent
语言 = 根 / "target" / "debug" / "源语言.exe"
导出器 = 根 / "嵌入式" / "导出器" / "target" / "debug" / "导出器.exe"

if not 语言.exists():
    sys.exit(f"找不到解释器：{语言}\n先 `cargo build`")
if not 导出器.exists():
    sys.exit(f"找不到导出器：{导出器}\n先 `cargo build --manifest-path 嵌入式/导出器/Cargo.toml`")


def 跑(命令):
    p = subprocess.run(命令, capture_output=True, encoding="utf-8", errors="replace")
    出 = (p.stdout or "").replace("\r\n", "\n")
    错 = (p.stderr or "").replace("\r\n", "\n")
    return p.returncode, 出, 错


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

print(f"对拍完成：通过 {通过} / {len(用例)}")
if 失败:
    print(f"失败 {len(失败)} 个：")
    for 名, 原因, 甲, 乙 in 失败[:5]:
        print(f"  - {名}：{原因}")
    名, _, 甲, 乙 = 失败[0]
    print(f"\n首个差异（{名}）——")
    print("  桌面：", repr(甲[1][:200]))
    print("  导出：", repr(乙[1][:200]))
    sys.exit(1)
