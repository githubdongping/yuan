"""扫描标准库模块构建器，找出「同名注册」——后一条会静默覆盖前一条。

第 459 轮的教训：给 `正则` 加 `搜索` 时，模块里早就有一条 `搜索`，后注册的把前一个覆盖，
`206_正则标志` 等 5 个用例立刻挂掉。这个脚本把这类问题在门禁阶段就挡住。

判据：同一个构建函数（`fn 建X() -> 值`）里，两条 `.函数("中","英",…)` 或 `.值("中","英",…)`
的中文名相同、或英文名相同，都算重名。

用法：python 工具\检查导出重名.py [目录]
"""
import io
import os
import re
import sys

根 = sys.argv[1] if len(sys.argv) > 1 else os.path.join("源码", "标准库")

函数头 = re.compile(r"^\s*(?:pub(?:\(crate\))?\s+)?fn\s+([A-Za-z_\u4e00-\u9fff][\w\u4e00-\u9fff]*)\s*\(")
注册 = re.compile(r'\.(?:函数|值)\(\s*"([^"]+)"\s*(?:,\s*"([^"]+)")?')
别名 = re.compile(r'\.别名\(\s*"([^"]+)"\s*,\s*"([^"]+)"')

问题 = []
文件数 = 0
for 根目录, _, 文件名们 in os.walk(根):
    for 文件名 in sorted(文件名们):
        if not 文件名.endswith(".rs"):
            continue
        路径 = os.path.join(根目录, 文件名)
        文件数 += 1
        当前函数 = None
        见到的 = {}
        for 行号, 行 in enumerate(io.open(路径, encoding="utf-8", errors="ignore"), 1):
            m = 函数头.match(行)
            if m:
                当前函数 = m.group(1)
                见到的 = {}
            for m2 in 别名.finditer(行):
                # 别名只登记一个英文别名，允许与已有中文名重复（它就是给同一函数起的第二个英文名）
                键 = ("别名", m2.group(2))
                if 键 in 见到的:
                    问题.append(
                        f"{路径}:{行号} 别名「{m2.group(2)}」重复（{当前函数} 第 {见到的[键]} 行）"
                    )
                else:
                    见到的[键] = 行号
            for m2 in 注册.finditer(行):
                中文 = m2.group(1)
                英文 = m2.group(2) or ""
                for 键 in [("中", 中文)] + ([("英", 英文)] if 英文 else []):
                    if 键 in 见到的:
                        上次 = 见到的[键]
                        问题.append(
                            f"{路径}:{行号} 重名（{键[0]}文「{键[1]}」）在 {当前函数} 里已注册于第 {上次} 行"
                        )
                    else:
                        见到的[键] = 行号

if 问题:
    print("发现导出重名：")
    for 项 in 问题:
        print("  " + 项)
    sys.exit(1)
print(f"导出重名检查通过（扫了 {文件数} 个文件）")
