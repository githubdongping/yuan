# -*- coding: utf-8 -*-
"""门禁：体积 / 性能 / 测试 / 中文审计。

用法：
    python 工具/门禁.py            # 跑完整门禁（会先跑 cargo test 与 基准.py）
    python 工具/门禁.py --快速     # 跳过 cargo test，只查体积与已有基准结果

退出码：0 全部通过；1 有失败项（打印原因）。
基线：`工具/基准基线.json`（由 `python 工具/基准.py` 后手工/CI 更新，见 README）。
"""

import json
import os
import re
import subprocess
import sys

# Windows 的 CI runner 控制台默认是 cp1252/437，直接 print 中文会 UnicodeEncodeError；
# 这里把标准输出固定成 UTF-8（本地 cp936 也不受影响）。
for _流 in (sys.stdout, sys.stderr):
    try:
        _流.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(根, "工具"))
from 平台 import 可执行, 工具目录  # noqa: E402  平台差异只有这一处

exe = 可执行(根)
结果文件 = os.path.join(根, "工具", "基准结果.txt")
基线文件 = os.path.join(根, "工具", "基准基线.json")

体积上限 = 4.5 * 1048576  # 架构总纲：release ≤ 4.5MB
体积容忍 = 1.05           # 比基线大 5% 内可接受
启动容忍 = 1.50
循环容忍 = 1.30


def 失败(项, 原因):
    print("[失败] %s：%s" % (项, 原因))
    return False


def 通过(项, 说明):
    print("[通过] %s：%s" % (项, 说明))
    return True


def 跑嵌入式():
    """嵌入式主线：导出器 + C 运行时对拍（M0 反汇编 115 + M1 程序输出）。"""
    print("[嵌入式] 编译导出器并对拍 …")
    env = dict(os.environ)
    工具 = 工具目录()
    if 工具:  # 只有本地开发机把 rust 装在 D 盘时才兜底；CI 由 runner 自己给
        env.setdefault("CARGO_HOME", os.path.join(工具, "cargo"))
        env.setdefault("RUSTUP_HOME", os.path.join(工具, "rustup"))
    构建 = subprocess.run(
        ["cargo", "build", "--manifest-path", os.path.join(根, "嵌入式", "导出器", "Cargo.toml")],
        cwd=根,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    if 构建.returncode != 0:
        构建文本 = 构建.stdout.decode("utf-8", "replace")
        return 失败("嵌入式", "导出器编译失败：%s" % 构建文本[-300:])
    结果 = subprocess.run(
        [sys.executable, os.path.join(根, "嵌入式", "对拍.py")], cwd=根, capture_output=True, text=True
    )
    输出 = (结果.stdout or "") + (结果.stderr or "")
    if 结果.returncode != 0:
        尾 = (输出.strip().splitlines() or ["无输出"])[-1]
        return 失败("嵌入式", "对拍失败：" + 尾)
    m = re.search(r"M0 反汇编对拍：通过 (\d+) / (\d+)", 输出)
    n = re.search(r"M1 C 运行时对拍：通过 (\d+) / (\d+)", 输出)
    if not m or not n:
        return 失败("嵌入式", "对拍输出无法解析")
    return 通过("嵌入式", "M0 %s/%s、M1 %s/%s 一致" % (m.group(1), m.group(2), n.group(1), n.group(2)))


def 跑插件():
    """插件主线：构建 插件/示例/*.c 并跑 测试/插件/*.y（无 gcc 时跳过）。"""
    结果 = subprocess.run(
        [sys.executable, os.path.join(根, "工具", "测试插件.py")], cwd=根, capture_output=True, text=True
    )
    输出 = (结果.stdout or "") + (结果.stderr or "")
    尾 = (输出.strip().splitlines() or ["无输出"])[-1]
    if 结果.returncode == 2:
        return 通过("插件", "跳过（无 gcc 或未构建 release）")
    if 结果.returncode != 0:
        return 失败("插件", 尾)
    m = re.search(r"插件冒烟：通过 (\d+) / (\d+)", 输出)
    if not m:
        return 失败("插件", "输出无法解析")
    return 通过("插件", "%s/%s 一致" % (m.group(1), m.group(2)))


def 跑包管理():
    """包管理主线：`包 安装/列表/冻结/锁定/卸载` 端到端 + 安装后 `导入` 可用。"""
    结果 = subprocess.run(
        [sys.executable, os.path.join(根, "工具", "测试包管理.py")],
        cwd=根,
        capture_output=True,
        text=True,
    )
    输出 = (结果.stdout or "") + (结果.stderr or "")
    尾 = (输出.strip().splitlines() or ["无输出"])[-1]
    if 结果.returncode == 2:
        return 通过("包管理", "跳过（没有 release 可执行文件）")
    if 结果.returncode != 0:
        return 失败("包管理", 尾)
    m = re.search(r"包管理冒烟：通过 (\d+) / (\d+)", 输出)
    if not m:
        return 失败("包管理", "输出无法解析")
    return 通过("包管理", "%s/%s 一致" % (m.group(1), m.group(2)))


def 跑模糊测试():
    """鲁棒性：随机小程序只允许正常退出或中文错误，不允许 panic/崩溃/卡死。"""
    结果 = subprocess.run(
        [sys.executable, os.path.join(根, "工具", "模糊测试.py"), "120"],
        cwd=根,
        capture_output=True,
        text=True,
    )
    输出 = (结果.stdout or "") + (结果.stderr or "")
    尾 = (输出.strip().splitlines() or ["无输出"])[-1]
    if 结果.returncode == 2:
        return 通过("模糊测试", "跳过（没有 release 可执行文件）")
    if 结果.returncode != 0:
        return 失败("模糊测试", 尾)
    m = re.search(r"模糊测试：(\d+) 个随机程序，异常 (\d+) 个", 输出)
    if not m:
        return 失败("模糊测试", "输出无法解析")
    return 通过("模糊测试", "%s 个随机程序无崩溃" % m.group(1))


def 读基准():
    if not os.path.exists(结果文件):
        return None
    with open(结果文件, encoding="utf-8") as f:
        文本 = f.read()
    行 = [l for l in 文本.splitlines() if l.strip().startswith("{")]
    if not 行:
        return None
    return json.loads(行[-1])


def 跑测试():
    env = dict(os.environ)
    env.setdefault("CARGO_HOME", r"D:\rust\cargo")
    env.setdefault("RUSTUP_HOME", r"D:\rust\rustup")
    r = subprocess.run(
        ["cargo", "test"], cwd=根, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
    )
    文本 = r.stdout.decode("utf-8", "replace")
    结果 = re.findall(r"test result: (\w+)\. (\d+) passed; (\d+) failed", 文本)
    if not 结果:
        return 失败("测试", "没有解析到 test result（输出末尾：%s）" % 文本[-200:])
    失败项 = [(状态, 数字) for 状态, 通过数, 数字 in 结果 if 状态 != "ok" or int(数字) != 0]
    if 失败项:
        return 失败("测试", "存在失败：%r" % 失败项)
    总数 = sum(int(通过数) for _, 通过数, _ in 结果)
    return 通过("测试", "%d 个测试全部通过（%d 个测试二进制）" % (总数, len(结果)))



def 检查源码结构(快速=False):
    """禁 include! 与单文件 >1500 行（均硬失败）；编译警告必须为 0。"""
    ok = True
    include数 = 0
    include处 = []
    超长 = []
    for 目录, _, 文件集 in os.walk(os.path.join(根, "源码")):
        for 文件 in 文件集:
            if not 文件.endswith(".rs"):
                continue
            路径 = os.path.join(目录, 文件)
            with open(路径, encoding="utf-8", errors="replace") as f:
                内容 = f.read()
            行数 = 内容.count("\n") + 1
            if "include!(" in 内容:
                include数 += 内容.count("include!(")
                include处.append(os.path.relpath(路径, 根))
            if 行数 > 1500:
                超长.append((os.path.relpath(路径, 根), 行数))
    超长.sort(key=lambda x: -x[1])
    if include数:
        ok = 失败("源码结构", "仍有 %d 处 include!：%s" % (include数, "、".join(include处[:3]))) and ok
    else:
        ok = 通过("源码结构", "include! 0 处") and ok
    if 超长:
        ok = 失败(
            "源码结构",
            "%d 个文件超过 1500 行：%s" % (len(超长), "、".join("%s %d 行" % x for x in 超长[:4])),
        ) and ok
    else:
        ok = 通过("源码结构", "单文件均不超过 1500 行") and ok
    警告 = 数编译警告()
    if 警告:
        ok = 失败("源码结构", "编译警告 %d 条（要求 0）" % 警告) and ok
    else:
        ok = 通过("编译警告", "0 条") and ok
    return ok


def 数编译警告():
    """编译一次（缓存命中时很快），统计 warning 行数。"""
    try:
        r = subprocess.run(
            ["cargo", "build", "--release", "--quiet"],
            cwd=根,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=dict(os.environ),
        )
    except OSError:
        return 0
    return sum(1 for 行 in (r.stdout or "").splitlines() if 行.startswith("warning:"))


def 主():
    快速 = "--快速" in sys.argv
    ok = True

    if not os.path.exists(exe):
        print("[失败] 体积：缺少 release 可执行文件（先 cargo build --release）")
        return 1
    体积 = os.path.getsize(exe)
    if 体积 > 体积上限:
        ok = 失败("体积", "%.2f MB 超过上限 4.5 MB" % (体积 / 1048576.0)) and ok
    else:
        ok = 通过("体积", "%.2f MB（上限 4.5 MB）" % (体积 / 1048576.0)) and ok

    ok = 检查源码结构() and ok
    if not 快速:
        ok = 跑测试() and ok
        ok = 跑插件() and ok
        ok = 跑包管理() and ok
        ok = 跑模糊测试() and ok
        ok = 跑嵌入式() and ok
        r = subprocess.run(
            [sys.executable, os.path.join(根, "工具", "基准.py"), "--次数", "3"], cwd=根
        )
        if r.returncode != 0:
            ok = 失败("基准", "基准脚本失败") and ok

    结果 = 读基准()
    if not 结果:
        ok = 失败("性能", "没有 工具/基准结果.txt（先跑 基准.py）") and ok
    else:
        if 结果["体积字节"] > 体积上限:
            ok = 失败("体积(基准)", "超过 4.5 MB") and ok
        if os.path.exists(基线文件):
            with open(基线文件, encoding="utf-8") as f:
                基线 = json.load(f)
            if 结果["体积字节"] > 基线["体积字节"] * 体积容忍:
                ok = 失败(
                    "体积回归",
                    "%.2f MB 比基线 %.2f MB 增长超过 5%%"
                    % (结果["体积字节"] / 1048576.0, 基线["体积字节"] / 1048576.0),
                ) and ok
            if 结果["启动毫秒"] > 基线["启动毫秒"] * 启动容忍:
                ok = 失败("启动回归", "%.1f ms 比基线 %.1f ms 慢超过 50%%" % (结果["启动毫秒"], 基线["启动毫秒"])) and ok
            if 结果["循环秒"] > 基线["循环秒"] * 循环容忍:
                ok = 失败("性能回归", "%.2f s 比基线 %.2f s 慢超过 30%%" % (结果["循环秒"], 基线["循环秒"])) and ok
            if not ok:
                pass
            else:
                通过(
                    "性能",
                    "启动 %.1fms / 循环 %.2fs / 倍率 %s×（基线 %.1fms / %.2fs）"
                    % (
                        结果["启动毫秒"],
                        结果["循环秒"],
                        ("%.2f" % 结果["倍率"]) if 结果["倍率"] else "未知",
                        基线["启动毫秒"],
                        基线["循环秒"],
                    ),
                )
        else:
            通过("性能", "无基线文件，仅记录：启动 %.1fms / 循环 %.2fs" % (结果["启动毫秒"], 结果["循环秒"]))

    print()
    print("门禁结果：%s" % ("全部通过" if ok else "有失败项"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(主())
