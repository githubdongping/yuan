# -*- coding: utf-8 -*-
"""插件冒烟测试：构建 插件/示例/*.c → 跑 测试/插件/*.y → 比较标准输出。

用法：
    python 工具/测试插件.py
退出码：0 全部通过；1 有失败；2 跳过（没有 gcc 或没有 release 可执行文件）。
"""

import json
import os
import shutil
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
输出目录 = os.path.join(根, "插件", "构建")
用例目录 = os.path.join(根, "测试", "插件")
运行时 = os.path.join(根, "扩展", "示例")

def 找gcc():
    for 名 in ("gcc", "D:\\msys64\\ucrt64\\bin\\gcc.exe", "C:\\msys64\\ucrt64\\bin\\gcc.exe"):
        if 名 == "gcc":
            路 = shutil.which("gcc")
        else:
            路 = 名 if os.path.exists(名) else None
        if 路:
            return 路
    return None

def 找解释器():
    for 名 in ("源语言.exe", "源语言"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            return 路
    return None

# 用例 → 期望输出（行列表）
期望 = {
    "问候.y": ["你好，插件", "源语言"],
    "文本统计.y": ["5", "4", "2"],
    "容器演示.y": ["4", "[0, 1, 2]", "容器演示", "1"],
    "文本包装.y": [
        "源语言 是一门|动态语言 支持 中文|标识符",
        "源语言 是一门",
        "动态语言 支持 中文",
        "标识符",
        "abc|def|ghi|j",
        "> 甲",
        "> 乙",
        "甲",
        "  乙",
        "源语言 [...]",
    ],
    "哈希.y": [
        "4968bbcf1aff9e7a28a332c2b9e07cc55100ffd9d3100627b5a45751b8c63f47",
        "a9993e364706816aba3e25717850c26c9cd0d89d",
        "900150983cd24fb0d6963f7d28e17f72",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "900150983cd24fb0d6963f7d28e17f72",
        "ba7816bf",
        "未知算法： 不支持的哈希算法：crc32",
    ],
    "网络请求.y": [
        "200",
        "你好，网络",
        "你好，网络",
        "甲",
        "8080",
        "/乙",
        "q=1",
    ],
    "数据库.y": [
        '表名 ["人"]',
        '全部 [["甲"], ["乙"], ["丙"], ["丁"]]',
        '大于 [["甲"], ["丙"], ["丁"]]',
        '小于等于 [["乙"], ["丙"]]',
        '升序 [["乙"], ["丙"], ["甲"], ["丁"]]',
        '更新后 [["乙"]]',
        '删除后 [["甲"], ["乙"], ["丙"]]',
        "删空后 []",
    ],
}

def 主():
    gcc = 找gcc()
    if not gcc:
        print("[插件] 跳过：找不到 gcc")
        return 2
    解释器 = 找解释器()
    if not 解释器:
        print("[插件] 跳过：找不到 target/release/源语言")
        return 2

    os.makedirs(输出目录, exist_ok=True)
    for 文件 in sorted(os.listdir(os.path.join(根, "插件", "示例"))):
        if not 文件.endswith(".c"):
            continue
        源 = os.path.join(根, "插件", "示例", 文件)
        目标 = os.path.join(输出目录, 文件[:-2] + ".dll")
        额外 = ["-lws2_32"] if 文件 == "网络请求.c" else []
        r = subprocess.run(
            [gcc, "-shared", "-std=c99", "-O2", "-I", 运行时, 源, "-o", 目标] + 额外,
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            print("[失败] 插件构建：%s\n%s" % (文件, r.stderr[-400:]))
            return 1

    环境 = dict(os.environ)
    环境["源语言插件路径"] = 输出目录
    通过 = 0
    失败 = []
    # 本地 HTTP 服务（网络请求用例用）：127.0.0.1 随机端口，响应固定正文。
    import threading
    from http.server import BaseHTTPRequestHandler, HTTPServer

    class 处理器(BaseHTTPRequestHandler):
        def do_GET(self):
            体 = "你好，网络".encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(体)))
            self.end_headers()
            self.wfile.write(体)

        def log_message(self, *args):
            pass

    服务 = HTTPServer(("127.0.0.1", 0), 处理器)
    线程 = threading.Thread(target=服务.serve_forever, daemon=True)
    线程.start()
    环境["源语言测试网址"] = "http://127.0.0.1:%d/页" % 服务.server_port

    for 名, 预期 in 期望.items():
        源 = os.path.join(用例目录, 名)
        if not os.path.exists(源):
            失败.append("%s（缺文件）" % 名)
            continue
        r = subprocess.run([解释器, 源], capture_output=True, text=True, env=环境)
        实际 = [行.rstrip("\r") for 行 in r.stdout.splitlines() if 行.strip() != ""]
        if r.returncode == 0 and 实际 == 预期:
            通过 += 1
        else:
            失败.append("%s（退出码 %d，实际 %r）" % (名, r.returncode, 实际))

    for 项 in 失败:
        print("[失败] %s" % 项)
    总项 = len(期望)
    # 白名单：`插件/允许.txt` 只写「问候」时，其它插件应被跳过。
    白名单 = os.path.join(根, "插件", "允许.txt")
    原内容 = None
    if os.path.exists(白名单):
        原内容 = open(白名单, "rb").read()
    try:
        open(白名单, "w", encoding="utf-8", newline="\n").write("问候\n")
        r = subprocess.run(
            [解释器, os.path.join(根, "测试", "插件", "文本统计.y")],
            capture_output=True,
            text=True,
            env=环境,
            cwd=根,
        )
        if r.returncode == 0:
            失败.append("白名单未生效：文本统计 仍被加载")
        elif "跳过 文本统计" not in (r.stderr or ""):
            失败.append("白名单缺提示：%r" % ((r.stderr or "")[-200:],))
        else:
            通过 += 1
        总项 += 1
    finally:
        if 原内容 is None:
            if os.path.exists(白名单):
                os.remove(白名单)
        else:
            open(白名单, "wb").write(原内容)

    print("插件冒烟：通过 %d / %d" % (通过, 总项))
    return 0 if not 失败 else 1

if __name__ == "__main__":
    sys.exit(主())
