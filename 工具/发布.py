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
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(根)

版本 = "0.9.0"
for 行 in io.open("Cargo.toml", encoding="utf-8"):
    if 行.startswith("version"):
        版本 = 行.split("=")[1].strip().strip('"')
        break

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__))))
from 平台 import 后缀 as 平台后缀  # noqa: E402

可执行 = os.path.join("target", "release", "源语言" + 平台后缀)
源包可执行 = os.path.join("target", "release", "源包" + 平台后缀)
源包库可执行 = os.path.join("target", "release", "源包库" + 平台后缀)
if "--构建" in sys.argv or not os.path.exists(可执行):
    结果 = subprocess.run(["cargo", "build", "--release"])
    if 结果.returncode != 0:
        sys.exit("cargo build --release 失败")

if not os.path.exists(可执行):
    sys.exit("缺少 target/release/源语言%s、源包%s 或 源包库%s，请先 cargo build --release"
         % (平台后缀, 平台后缀, 平台后缀))

携带 = [
    (可执行, "源语言" + 平台后缀),
    (源包可执行, "源包" + 平台后缀),
    (源包库可执行, "源包库" + 平台后缀),
    ("README.md", "README.md"),
    ("文档/用户手册.md", "文档/用户手册.md"),
    ("文档/库参考.md", "文档/库参考.md"),
    ("文档/名称对照表.md", "文档/名称对照表.md"),
    ("文档/后续规划.md", "文档/后续规划.md"),
    ("示例/中文示例.y", "示例/中文示例.y"),
    ("示例/中文模块.y", "示例/中文模块.y"),
    ("示例/源包/汉字数字/源包清单.json", "示例/源包/汉字数字/源包清单.json"),
    ("示例/源包/汉字数字/__初始化__.y", "示例/源包/汉字数字/__初始化__.y"),
    ("示例/源包/汉字数字/单位.y", "示例/源包/汉字数字/单位.y"),
    ("示例/源包/汉字数字/自测.y", "示例/源包/汉字数字/自测.y"),
    ("示例/源包/汉字数字自测.y", "示例/源包/汉字数字自测.y"),
    ("插件/示例/源语言_宽.h", "插件/示例/源语言_宽.h"),
    ("插件/示例/问候.c", "插件/示例/问候.c"),
]
缺失 = [源 for 源, _ in 携带 if not os.path.exists(源)]
if 缺失:
    sys.exit("缺少待打包文件：" + "、".join(缺失))

os.makedirs("发布", exist_ok=True)

# ---- 先把示例源包打成可安装的 .yb（源包 发布 会顺带写 发布.json）----
示例源目录 = os.path.join("示例", "源包", "汉字数字")
示例清单 = json.load(io.open(os.path.join(示例源目录, "源包清单.json"), encoding="utf-8"))
示例包名 = f"{示例清单['名称']}-{示例清单['版本']}.yb"
示例输出目录 = os.path.join("发布", "源包")
os.makedirs(示例输出目录, exist_ok=True)
结果 = subprocess.run([源包可执行, "发布", 示例源目录, 示例输出目录], capture_output=True)
if 结果.returncode != 0:
    sys.exit("示例源包打包失败：" + 结果.stderr.decode("utf-8", "replace"))
携带.append((os.path.join(示例输出目录, 示例包名), "源包/" + 示例包名))

# ---- 给发布目录里的 .yb 建仓库索引（用户拿到包就能 源包 搜索/安装）----
结果 = subprocess.run([源包库可执行, "索引", 示例输出目录], capture_output=True)
if 结果.returncode != 0:
    sys.exit("示例源包建索引失败：" + 结果.stderr.decode("utf-8", "replace"))
携带.append((os.path.join(示例输出目录, "索引.json"), "源包/索引.json"))

# ---- C 扩展（可选件）：TLS 是 dll，等价于 CPython 的 _ssl.pyd ----
# 编不出来（比如离线机器缺 crates）不算发布失败：扩展只影响 https，其余照旧。
扩展源 = os.path.join("扩展", "tls", "target", "release", "源语言_tls.dll")
if not os.path.exists(扩展源):
    print("提示：没有 扩展/tls 的 dll，发布包不带 TLS 扩展（先跑 python 工具\\构建扩展.py）")
else:
    携带.append((扩展源, "扩展/源语言_tls.dll"))

# ---- 顺带把 VS Code 插件打成 .vsix（用户装了就有高亮、诊断、跳转、快速修复）----
结果 = subprocess.run(
    [sys.executable, os.path.join("工具", "打包vscode.py")], capture_output=True, text=True
)
if 结果.returncode != 0:
    sys.exit("VS Code 插件打包失败：" + (结果.stdout or "") + (结果.stderr or ""))
插件包 = os.path.join("发布", f"源语言-vscode-{版本}.vsix")
if not os.path.exists(插件包):
    sys.exit("VS Code 插件没生成：" + 插件包)
携带.append((插件包, f"源语言-vscode-{版本}.vsix"))

zip名 = f"发布/源语言-{版本}-windows-x86_64.zip"


def 落盘(目标名, 生成, 备用名):
    """写文件并尽量替换旧文件：旧文件被资源管理器/预览窗口占用时也能发布。"""
    临时名 = 目标名 + ".构建中"
    生成(临时名)
    try:
        os.replace(临时名, 目标名)
        return 目标名
    except PermissionError:
        pass
    try:
        os.replace(目标名, 目标名 + ".旧")
    except PermissionError:
        pass
    else:
        try:
            os.replace(临时名, 目标名)
        except PermissionError:
            pass
        else:
            try:
                os.remove(目标名 + ".旧")
            except OSError:
                pass
            return 目标名
    # 还是被占用：换个名字发布，别让流程卡死。
    os.replace(临时名, 备用名)
    print("提示：%s 正被其他程序占用（多半是打开着它的窗口），本次产物写到了 %s" % (目标名, 备用名))
    return 备用名


def 写zip(临时名):
    with zipfile.ZipFile(临时名, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as 包:
        for 源, 目标 in 携带:
            包.write(源, 目标)


戳 = __import__("time").strftime("%Y%m%d-%H%M%S")
zip名 = 落盘(zip名, 写zip, f"发布/源语言-{版本}-windows-x86_64-{戳}.zip")
print("已生成", zip名)

# 源码 tarball（不含 target/.git/发布）
排除目录 = {"target", ".git", "发布", "__源缓存__", "__pycache__"}
tar名 = f"发布/源语言-{版本}-源码.tar.gz"


def 写tar(临时名):
    with tarfile.open(临时名, "w:gz") as 包:
        for 根目录, 目录集, 文件集 in os.walk("."):
            目录集[:] = [d for d in 目录集 if d not in 排除目录 and not d.startswith("_")]
            for 文件 in 文件集:
                if 文件.startswith("_") or 文件.endswith(".exe") or 文件.endswith(".dll"):
                    continue
                路径 = os.path.join(根目录, 文件)
                包.add(路径, arcname=os.path.normpath(路径))


tar名 = 落盘(tar名, 写tar, f"发布/源语言-{版本}-源码-{戳}.tar.gz")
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

# 自检 2：把示例源包装上，再用装好的那一份跑一遍自测。
源包exe = os.path.join(临时, "源包" + 平台后缀)
环境 = dict(os.environ)
环境["源包根"] = os.path.join(临时, "安装根")
结果 = subprocess.run([源包exe, "安装", os.path.join(临时, "源包", 示例包名)],
                      capture_output=True, env=环境)
if 结果.returncode != 0:
    sys.exit("发布包自检失败（安装 " + 示例包名 + "）："
             + 结果.stderr.decode("utf-8", "replace"))
安装测试 = os.path.join(临时, "安装自测")
os.makedirs(安装测试, exist_ok=True)
shutil.copy(os.path.join(临时, "示例", "源包", "汉字数字自测.y"),
            os.path.join(安装测试, "自测.y"))
结果 = subprocess.run([exe, os.path.join(安装测试, "自测.y")], capture_output=True, env=环境)
输出 = 结果.stdout.decode("utf-8", "replace").strip()
if 结果.returncode != 0 or "自测通过" not in 输出:
    sys.exit("发布包自检失败（示例源包自测）："
             + 输出 + " " + 结果.stderr.decode("utf-8", "replace"))
print("发布包自检：装上 " + 示例包名 + " 后自测 →", 输出.replace("\n", " | "))

# 自检 3：发布目录里的仓库索引能用（用户拿包就能 源包 搜索 / 源包 安装 汉字数字）
结果 = subprocess.run([源包exe, "搜索", "汉字"], capture_output=True, env=环境, cwd=临时)
输出 = 结果.stdout.decode("utf-8", "replace").strip()
if 结果.returncode != 0 or "汉字数字" not in 输出:
    sys.exit("发布包自检失败（仓库索引搜索）："
             + 输出 + " " + 结果.stderr.decode("utf-8", "replace"))
print("发布包自检：源包 搜索 汉字 →", 输出.replace("\n", " | "))

结果 = subprocess.run([源包exe, "安装", "汉字数字"], capture_output=True, env=环境, cwd=临时)
输出 = (结果.stdout.decode("utf-8", "replace") + 结果.stderr.decode("utf-8", "replace")).strip()
if 结果.returncode != 0 or "已安装 汉字数字" not in 输出:
    sys.exit("发布包自检失败（按名字从仓库安装）："
             + 输出)
print("发布包自检：源包 安装 汉字数字（按名字）→", 输出.replace("\n", " | "))
shutil.rmtree(临时, ignore_errors=True)

for 文件 in (zip名, tar名):
    print(f"  {文件}：{os.path.getsize(文件) / 1024:.1f} KB")
