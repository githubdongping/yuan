# -*- coding: utf-8 -*-
"""编辑器支持端到端冒烟：直接用 stdio 跟 `源语言 --lsp` 对话，把语言服务当 LSP 服务器测。

测的是「插件依赖的那一侧」：
  initialize 能力声明 → didOpen → publishDiagnostics → 补全 → 悬停 → 文档大纲 →
  跳转定义 → 文档高亮 → 重命名 → 格式化 → 快速修复 → shutdown/exit
另外用 `node --check` 检查插件脚本语法（没有 node 就跳过）。

用法：
    python 工具/测试编辑器.py
退出码：0 全部通过；1 有失败；2 跳过（没有 release 可执行文件）。
"""

import io
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
临时 = os.path.join(根, "工具", ".编辑器测试")

样本 = """定义 问候(名字):
    返回 "你好，" + 名字

甲 = 1
打印(问候("世界"))
打印(甲)
"""


def 找解释器():
    for 名 in ("源语言.exe", "源语言"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            return 路
    return None


class 语言服务:
    """最小 LSP 客户端（stdio + Content-Length 分帧）。"""

    def __init__(self, exe):
        self.进程 = subprocess.Popen(
            [exe, "--lsp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self.下个编号 = 1
        self.通知集 = []
        self.错误集 = []

        def 读错误():
            for 行 in iter(self.进程.stderr.readline, b""):
                self.错误集.append(行.decode("utf-8", "replace").rstrip())

        self.读错误线程 = threading.Thread(target=读错误, daemon=True)
        self.读错误线程.start()

    def 写(self, 对象):
        体 = json.dumps(对象, ensure_ascii=False).encode("utf-8")
        self.进程.stdin.write(b"Content-Length: %d\r\n\r\n" % len(体))
        self.进程.stdin.write(体)
        self.进程.stdin.flush()

    def 读一条(self, 超时秒=15):
        头 = b""
        while b"\r\n\r\n" not in 头:
            块 = self.进程.stdout.read(1)
            if not 块:
                return None
            头 += 块
        匹配 = re.search(rb"Content-Length:\s*(\d+)", 头)
        if not 匹配:
            return None
        长 = int(匹配.group(1))
        体 = b""
        while len(体) < 长:
            块 = self.进程.stdout.read(长 - len(体))
            if not 块:
                break
            体 += 块
        return json.loads(体.decode("utf-8"))

    def 请求(self, 方法, 参数):
        编号 = self.下个编号
        self.下个编号 += 1
        self.写({"jsonrpc": "2.0", "id": 编号, "method": 方法, "params": 参数})
        while True:
            消息 = self.读一条()
            if 消息 is None:
                return None
            if 消息.get("id") == 编号:
                return 消息.get("result")
            if "method" in 消息:
                self.通知集.append(消息)

    def 通知(self, 方法, 参数):
        self.写({"jsonrpc": "2.0", "method": 方法, "params": 参数})

    def 等通知(self, 方法, 超时秒=15):
        """等某个通知到达（先看已收到的，没有就继续从管道读）。"""
        for i, 消息 in enumerate(self.通知集):
            if 消息.get("method") == 方法:
                return self.通知集.pop(i)
        截止 = time.time() + 超时秒
        while time.time() < 截止:
            消息 = self.读一条()
            if 消息 is None:
                return None
            if 消息.get("method") == 方法:
                return 消息
            if "method" in 消息:
                self.通知集.append(消息)
        return None

    def 关(self):
        try:
            self.进程.stdin.close()
        except Exception:
            pass
        try:
            self.进程.wait(timeout=5)
        except Exception:
            self.进程.kill()


def 主():
    exe = 找解释器()
    if not exe:
        print("[编辑器] 跳过：找不到 target/release/源语言")
        return 2
    检查 = []

    def 记(名, 通过, 说明=""):
        检查.append((名, bool(通过), 说明))

    地址 = "file:///工作区/测试.y"
    服务 = 语言服务(exe)
    try:
        能力 = 服务.请求("initialize", {
            "processId": os.getpid(),
            "rootUri": "file:///工作区",
            "capabilities": {},
        })
        能力集 = (能力 or {}).get("capabilities", {})
        记("initialize 返回能力声明", bool(能力集), str(能力集)[:120])
        for 项 in ("hoverProvider", "definitionProvider", "renameProvider",
                   "documentHighlightProvider", "documentFormattingProvider",
                   "codeActionProvider", "documentSymbolProvider"):
            记("声明了 " + 项, 能力集.get(项) is True)
        记("声明了补全能力", bool(能力集.get("completionProvider")))
        记("serverInfo 有名字", bool((能力 or {}).get("serverInfo", {}).get("name")))

        服务.通知("initialized", {})

        # 打开文档 → 应当收到诊断通知。
        服务.通知("textDocument/didOpen", {
            "textDocument": {"uri": 地址, "languageId": "源语言", "version": 1, "text": 样本},
        })
        诊断消息 = 服务.等通知("textDocument/publishDiagnostics")
        记("打开文档收到诊断通知", 诊断消息 is not None)
        诊断集 = ((诊断消息 or {}).get("params", {}) or {}).get("diagnostics", [])
        记("正常代码没有诊断", not 诊断集, "收到 %d 条：%s" % (len(诊断集), 诊断集))

        # 语法错误 → 诊断里应有条目。
        坏文本 = "定义 问候(:\n"
        服务.通知("textDocument/didChange", {
            "textDocument": {"uri": 地址, "version": 2},
            "contentChanges": [{"text": 坏文本}],
        })
        坏诊断 = 服务.等通知("textDocument/publishDiagnostics")
        坏集 = ((坏诊断 or {}).get("params", {}) or {}).get("diagnostics", [])
        记("语法错误有诊断", len(坏集) >= 1, "收到 %d 条" % len(坏集))

        # 换回正常文本。
        服务.通知("textDocument/didChange", {
            "textDocument": {"uri": 地址, "version": 3},
            "contentChanges": [{"text": 样本}],
        })
        服务.等通知("textDocument/publishDiagnostics")

        # 补全：空行处应给出关键字与本文件标识符。
        补全 = 服务.请求("textDocument/completion", {
            "textDocument": {"uri": 地址},
            "position": {"line": 6, "character": 0},
        })
        标签集 = [项.get("label") for 项 in (补全 or [])]
        记("补全给候选", len(标签集) > 5, "共 %d 个" % len(标签集))
        记("补全含关键字「定义」", "定义" in 标签集)
        记("补全含本文件标识符「问候」", "问候" in 标签集)

        # 悬停：关键字。
        悬停 = 服务.请求("textDocument/hover", {
            "textDocument": {"uri": 地址},
            "position": {"line": 0, "character": 1},
        })
        悬停文本 = ((悬停 or {}).get("contents", {}) or {}).get("value", "")
        记("悬停给关键字说明", "关键字" in 悬停文本, 悬停文本[:60])

        # 文档大纲：函数与类。
        大纲 = 服务.请求("textDocument/documentSymbol", {"textDocument": {"uri": 地址}})
        名字集 = [项.get("name") for 项 in (大纲 or [])]
        记("大纲列出函数「问候」", "问候" in 名字集, str(名字集))

        # 跳转定义：第 4 行第 3 列的「问候」应跳到第 0 行。
        定义 = 服务.请求("textDocument/definition", {
            "textDocument": {"uri": 地址},
            "position": {"line": 4, "character": 3},
        })
        记("跳转定义有结果", isinstance(定义, dict) and "range" in 定义, str(定义)[:120])
        if isinstance(定义, dict):
            起 = 定义.get("range", {}).get("start", {})
            记("跳到定义所在行", 起.get("line") == 0, str(起))
            记("跳到定义所在列", 起.get("character") == 3, str(起))

        # 文档高亮：「问候」在文件里出现两次。
        高亮 = 服务.请求("textDocument/documentHighlight", {
            "textDocument": {"uri": 地址},
            "position": {"line": 4, "character": 3},
        })
        记("高亮列出全部出现", len(高亮 or []) == 2, "共 %d 处" % len(高亮 or []))

        # 重命名：整词替换两处。
        重命名 = 服务.请求("textDocument/rename", {
            "textDocument": {"uri": 地址},
            "position": {"line": 4, "character": 3},
            "newName": "问好",
        })
        改动集 = ((重命名 or {}).get("changes", {}) or {}).get(地址, [])
        记("重命名给出改动", len(改动集) == 2, "共 %d 处" % len(改动集))
        记("重命名改的是整词", all(改.get("newText") == "问好" for 改 in 改动集))

        # 格式化：脏文档要给出编辑，规范文档不给编辑。
        脏 = "定义 问候(名字):   \n    返回 1\n\n\n\n结束\n"
        服务.通知("textDocument/didChange", {
            "textDocument": {"uri": 地址, "version": 4},
            "contentChanges": [{"text": 脏}],
        })
        服务.等通知("textDocument/publishDiagnostics")
        格式 = 服务.请求("textDocument/formatting", {"textDocument": {"uri": 地址}})
        记("脏文档要格式化", len(格式 or []) == 1, "编辑 %d 条" % len(格式 or []))
        if 格式:
            新文本 = 格式[0].get("newText", "")
            记("格式化去掉行尾空白", "名字):\n" in 新文本, repr(新文本[:60]))
            记("格式化压掉多余空行", "\n\n\n\n" not in 新文本, repr(新文本[:60]))
            记("格式化补结尾换行", 新文本.endswith("\n"))

        服务.通知("textDocument/didChange", {
            "textDocument": {"uri": 地址, "version": 5},
            "contentChanges": [{"text": "甲 = 1\n"}],
        })
        服务.等通知("textDocument/publishDiagnostics")
        格式2 = 服务.请求("textDocument/formatting", {"textDocument": {"uri": 地址}})
        记("规范文档不改动", len(格式2 or []) == 0, "编辑 %d 条" % len(格式2 or []))

        # 未定义名诊断：这才是快速修复真正的入口。
        服务.通知("textDocument/didChange", {
            "textDocument": {"uri": 地址, "version": 6},
            "contentChanges": [{"text": "甲 = 1\n打印(丙)\n"}],
        })
        未定义诊断消息 = 服务.等通知("textDocument/publishDiagnostics")
        未定义集 = ((未定义诊断消息 or {}).get("params", {}) or {}).get("diagnostics", [])
        记("未定义名报诊断", len(未定义集) == 1, "收到 %d 条：%s" % (len(未定义集), 未定义集))
        if 未定义集:
            一条 = 未定义集[0]
            记("诊断消息是运行期口径", "名字 “丙” 没有定义" in (一条.get("message") or ""),
               一条.get("message"))
            记("诊断级别是错误", 一条.get("severity") == 1, str(一条.get("severity")))
            记("诊断来自语言服务", 一条.get("source") == "源语言语言服务", 一条.get("source"))
            位置 = (一条.get("range") or {}).get("start", {})
            记("诊断指向名字所在行列", 位置.get("line") == 1 and 位置.get("character") == 3,
               str(位置))

        # 快速修复：把**真实**诊断原样回传（客户端就是这么做的）。
        动作集 = 服务.请求("textDocument/codeAction", {
            "textDocument": {"uri": 地址},
            "range": (未定义集[0].get("range") if 未定义集 else
                      {"start": {"line": 1, "character": 3}, "end": {"line": 1, "character": 4}}),
            "context": {"diagnostics": 未定义集},
        })
        记("快速修复给出建议", len(动作集 or []) == 1, str(动作集)[:160])
        if 动作集:
            动作 = 动作集[0]
            记("快速修复标题带名字", "丙" in (动作.get("title") or ""), 动作.get("title"))
            编辑集 = ((动作.get("edit", {}) or {}).get("changes", {}) or {}).get(地址, [])
            记("快速修复带插入内容",
               bool(编辑集) and "让 丙 = 0" in (编辑集[0].get("newText") or ""),
               str(编辑集)[:120])

        # 没名字的诊断不该出建议。
        空动作 = 服务.请求("textDocument/codeAction", {
            "textDocument": {"uri": 地址},
            "range": {"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 0}},
            "context": {"diagnostics": []},
        })
        记("没有诊断就没有建议", not 空动作)

        # 收尾：shutdown 要回响应，exit 后进程结束。
        服务.请求("shutdown", {})
        服务.通知("exit", {})
        服务.进程.wait(timeout=10)
        记("exit 后进程退出", 服务.进程.poll() is not None, "退出码 %s" % 服务.进程.poll())
    finally:
        服务.关()

    # 插件脚本语法检查（node 在就用，不在就跳过）。
    插件 = os.path.join(根, "编辑器", "vscode", "extension.js")
    if shutil.which("node"):
        码 = subprocess.run(["node", "--check", 插件], capture_output=True, text=True)
        记("插件脚本语法检查通过", 码.returncode == 0, (码.stderr or "").strip()[:160])
    else:
        print("[编辑器] 跳过 node 语法检查：没装 node")

    # 清单文件齐全。
    插件目录 = os.path.join(根, "编辑器", "vscode")
    for 相对 in ("package.json", "extension.js", "language-configuration.json",
                 os.path.join("syntaxes", "源语言.tmLanguage.json"), "README.md"):
        记("插件文件齐全：" + 相对, os.path.exists(os.path.join(插件目录, 相对)))
    with io.open(os.path.join(插件目录, "package.json"), encoding="utf-8") as f:
        清单 = json.load(f)
    记("清单版本与工程一致", 清单.get("version") == "0.9.0", 清单.get("version"))

    失败 = [t for t in 检查 if not t[1]]
    for 名, _, 说明 in 失败:
        print("[失败] %s：%s" % (名, 说明))
    print("编辑器冒烟：通过 %d / %d" % (len(检查) - len(失败), len(检查)))
    shutil.rmtree(临时, ignore_errors=True)
    return 0 if not 失败 else 1


if __name__ == "__main__":
    sys.exit(主())
