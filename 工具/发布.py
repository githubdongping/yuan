"""打包发布：zip 与 tar.gz。

用法：
    python 工具/发布.py            # 用已构建的 release 二进制
    python 工具/发布.py --构建      # 先 cargo build --release

产物：
    发布/源语言-<版本>-windows-x86_64.zip
    发布/源语言-<版本>-源码.tar.gz

打包内容：可执行文件（源语言 + 源包）、README、用户手册、库参考、示例、插件示例与宽 ABI 头。
发布前自检：解开 zip 后直接运行 `<解压目录>/源语言.exe 示例/hello.y`。
"""

import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(根)

版本 = "0.1.0"
for 行 in io.open("Cargo.toml", encoding="utf-8"):
    if 行.startswith("version"):
        版本 = 行.split("=")[1].strip().strip('"')
        break

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__))))
from 平台 import 后缀 as 平台后缀  # noqa: E402

可执行 = os.path.join("target", "release", "源语言" + 平台后缀)
源包可执行 = os.path.join("target", "release", "源包" + 平台后缀)
if "--构建" in sys.argv or not os.path.exists(可执行):
    结果 = subprocess.run(["cargo", "build", "--release"])
    if 结果.returncode != 0:
        sys.exit("cargo build --release 失败")

if not os.path.exists(可执行):
    sys.exit("缺少 target/release/源语言%s 或 源包%s，请先 cargo build --release" % (平台后缀, 平台后缀))

携带 = [
    (可执行, "源语言" + 平台后缀),
    (源包可执行, "源包" + 平台后缀),
    ("README.md", "README.md"),
    ("文档/用户手册.md", "文档/用户手册.md"),
    ("文档/库参考.md", "文档/库参考.md"),
    ("文档/名称对照表.md", "文档/名称对照表.md"),
    ("文档/后续规划.md", "文档/后续规划.md"),
    ("示例/中文示例.y", "示例/中文示例.y"),
    ("示例/中文模块.y", "示例/中文模块.y"),
    ("插件/示例/源语言_宽.h", "插件/示例/源语言_宽.h"),
    ("插件/示例/问候.c", "插件/示例/问候.c"),
]
缺失 = [源 for 源, _ in 携带 if not os.path.exists(源)]
if 缺失:
    sys.exit("缺少待打包文件：" + "、".join(缺失))

os.makedirs("发布", exist_ok=True)
zip名 = f"发布/源语言-{版本}-windows-x86_64.zip"
with zipfile.ZipFile(zip名, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as 包:
    for 源, 目标 in 携带:
        包.write(源, 目标)
print("已生成", zip名)

# 源码 tarball（不含 target/.git/发布）
排除目录 = {"target", ".git", "发布", "__源缓存__", "__pycache__"}
tar名 = f"发布/源语言-{版本}-源码.tar.gz"
with tarfile.open(tar名, "w:gz") as 包:
    for 根目录, 目录集, 文件集 in os.walk("."):
        目录集[:] = [d for d in 目录集 if d not in 排除目录 and not d.startswith("_")]
        for 文件 in 文件集:
            if 文件.startswith("_") or 文件.endswith(".exe") or 文件.endswith(".dll"):
                continue
            路径 = os.path.join(根目录, 文件)
            包.add(路径, arcname=os.path.normpath(路径))
print("已生成", tar名)

# 自检：解压 zip 并运行示例（Windows 下 exe 占用会让临时目录删不掉，用固定目录 + 忽略清理失败）
临时 = os.path.join("构建", "发布自检")
shutil.rmtree(临时, ignore_errors=True)
os.makedirs(临时, exist_ok=True)
with zipfile.ZipFile(zip名) as 包:
    包.extractall(临时)
exe = os.path.join(临时, "源语言" + 平台后缀)
结果 = subprocess.run([exe, os.path.join(临时, "示例", "中文示例.y")], capture_output=True)
输出 = 结果.stdout.decode("utf-8", "replace").strip()
if 结果.returncode != 0:
    sys.exit(f"发布包自检失败（退出码 {结果.returncode}）：{结果.stderr.decode('utf-8', 'replace')}")
print("发布包自检：源语言.exe 示例/中文示例.y →", 输出.replace("\n", " | "))
shutil.rmtree(临时, ignore_errors=True)

for 文件 in (zip名, tar名):
    print(f"  {文件}：{os.path.getsize(文件) / 1024:.1f} KB")
