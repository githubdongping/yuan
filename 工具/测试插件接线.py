# -*- coding: utf-8 -*-
"""插件接线冒烟：用假的 vscode 模块把 extension.js 加载起来，验证命令注册与「一键运行」真的把命令行送进终端。

不用开 VS Code：把 require('vscode') 换成假模块，其余逻辑（找解释器、拼命令、终端复用）都是真的。
"""

import io
import json
import os
import subprocess
import sys


根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
插件 = os.path.join(根, "编辑器", "vscode")
临时 = os.path.join(根, "工具", ".编辑器测试", "假运行")


假模块 = r"""
const 记录 = { 命令: {}, 终端: [], 状态栏: null, 消息: [] };

class 可弃 {
  dispose() {}
}

function 配置对象(初值) {
  const 值 = Object.assign({}, 初值);
  return {
    get(键, 缺) { return 键 in 值 ? 值[键] : 缺; },
    async update(键, 新值) { 值[键] = 新值; },
  };
}

const 假vscode = {
  用于记录: 记录,
  StatusBarAlignment: { Left: 1, Right: 2 },
  DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2, Hint: 3 },
  SymbolKind: { Function: 11, Class: 4 },
  CompletionItemKind: { Text: 0, Function: 2, Class: 4, Variable: 5, Keyword: 13 },
  DocumentHighlightKind: { Text: 0, Read: 1, Write: 2 },
  CodeActionKind: { QuickFix: { value: 'quickfix' } },
  ConfigurationTarget: { Global: 1 },
  Range: class { constructor(a, b, c, d) { this.start = { line: a, character: b }; this.end = { line: c, character: d }; } },
  Location: class { constructor(uri, range) { this.uri = uri; this.range = range; } },
  Uri: {
    file(路) { return { scheme: 'file', fsPath: 路, toString: () => 'file:///' + 路.replace(/\\/g, '/') }; },
    parse(文) { return { scheme: 'file', fsPath: String(文).replace('file:///', ''), toString: () => String(文) }; },
  },
  ThemeColor: class { constructor(名) { this.名 = 名; } },
  MarkdownString: class { constructor(值) { this.value = 值; } },
  Hover: class { constructor(内容, 范围) { this.contents = 内容; this.range = 范围; } },
  Diagnostic: class { constructor(范围, 消息, 级别) { this.range = 范围; this.message = 消息; this.severity = 级别; } },
  TextEdit: { replace: (范围, 文本) => ({ range: 范围, newText: 文本 }) },
  WorkspaceEdit: class { constructor() { this.changes = {}; } replace() {} },
  CodeAction: class { constructor(标题, 种类) { this.title = 标题; this.kind = 种类; } },
  CompletionItem: class { constructor(名, 种) { this.label = 名; this.kind = 种; } },
  SymbolInformation: class { constructor(...a) { this.args = a; } },
  DocumentHighlight: class { constructor(范围, 种) { this.range = 范围; this.kind = 种; } },
  languages: {
    createDiagnosticCollection() { return { set() {}, delete() {}, dispose() {} }; },
    registerCompletionItemProvider() { return new 可弃(); },
    registerHoverProvider() { return new 可弃(); },
    registerDocumentSymbolProvider() { return new 可弃(); },
    registerDefinitionProvider() { return new 可弃(); },
    registerRenameProvider() { return new 可弃(); },
    registerDocumentFormattingEditProvider() { return new 可弃(); },
    registerCodeActionsProvider() { return new 可弃(); },
    registerDocumentHighlightProvider() { return new 可弃(); },
  },
  commands: {
    registerCommand(名, 处理) { 记录.命令[名] = 处理; return new 可弃(); },
    async executeCommand(名, ...参数) {
      if (名 === 'setContext') { 记录.上下文 = 参数; return; }
      if (记录.命令[名]) return 记录.命令[名](...参数);
    },
  },
  workspace: {
    workspaceFolders: [{ uri: { fsPath: process.env.假工作区 || process.cwd(), toString: () => 'file:///' } }],
    getConfiguration() {
      return 配置对象({
        可执行文件: process.env.假解释器 || '',
        运行参数: [],
        工作目录: '',
        运行前保存: false,
        主模块提示: true,
        语言服务参数: [],
      });
    },
    onDidOpenTextDocument() { return new 可弃(); },
    onDidChangeTextDocument() { return new 可弃(); },
    onDidSaveTextDocument() { return new 可弃(); },
    onDidCloseTextDocument() { return new 可弃(); },
    onDidChangeConfiguration() { return new 可弃(); },
    async openTextDocument() { return 假vscode.window.activeTextEditor.document; },
  },
  window: {
    activeTextEditor: null,
    visibleTextEditors: [],
    createDiagnosticCollection: null,
    createStatusBarItem() {
      const 项 = { 文本: '', tooltip: '', command: '', show() { 记录.状态栏 = 项.text; }, hide() { 记录.状态栏 = null; }, dispose() {} };
      Object.defineProperty(项, 'text', { get() { return 项.文本; }, set(值) { 项.文本 = 值; } });
      return 项;
    },
    createTextEditorDecorationType() { return new 可弃(); },
    createTerminal(选项) {
      const 终端 = {
        名: 选项.name,
        cwd: 选项.cwd,
        送出: [],
        show() {},
        sendText(文本) { 终端.送出.push(文本); },
        dispose() { 终端.已关 = true; },
      };
      记录.终端.push(终端);
      return 终端;
    },
    onDidCloseTerminal() { return new 可弃(); },
    onDidChangeActiveTextEditor() { return new 可弃(); },
    async showQuickPick() { return undefined; },
    async showInputBox() { return undefined; },
    showInformationMessage(文本) { 记录.消息.push(文本); },
    showWarningMessage(文本) { 记录.消息.push(文本); return undefined; },
    showErrorMessage(文本) { 记录.消息.push('错误：' + 文本); },
    setStatusBarMessage(文本) { 记录.消息.push(文本); },
    async showTextDocument() { return 假vscode.window.activeTextEditor; },
  },
};

// 用假的 document 顶上去
const 文档 = {
  languageId: '源语言',
  isDirty: false,
  version: 1,
  uri: 假vscode.Uri.file(process.env.假文件),
  getText() { return require('fs').readFileSync(process.env.假文件, 'utf8'); },
  async save() {},
};

假vscode.window.activeTextEditor = { document: 文档, setDecorations() {} };
module.exports = 假vscode;
"""


主脚本 = r"""
// 把 require('vscode') 换成假模块，再正常加载 extension.js。
const Module = require('module');
const 原加载 = Module._load;
Module._load = function (请求, 父, 是主) {
  if (请求 === 'vscode') return require(process.env.假模块路径);
  return 原加载.apply(this, arguments);
};

const vscode = require('vscode');
const 扩展 = require(process.env.扩展路径);
const 上下文 = { subscriptions: [] };
(async () => {
  await 扩展.activate(上下文);
  const 注册的命令 = Object.keys(vscode.用于记录.命令);
  // 点一下「运行当前文件」
  await vscode.commands.executeCommand('源语言.运行');
  await new Promise((r) => setTimeout(r, 300));
  const 终端 = vscode.用于记录.终端;
  // 再点一次：同一个文件要复用终端（不再新建）
  await vscode.commands.executeCommand('源语言.运行');
  await new Promise((r) => setTimeout(r, 300));
  const 状态栏 = vscode.用于记录.状态栏;
  // 停止
  await vscode.commands.executeCommand('源语言.停止');
  await new Promise((r) => setTimeout(r, 200));
  扩展.deactivate();
  console.log('@@' + JSON.stringify({
    命令: 注册的命令,
    终端数: 终端.length,
    送出: 终端.map((t) => t.送出),
    已关: 终端.map((t) => !!t.已关),
    工作目录: 终端.map((t) => t.cwd),
    状态栏,
    上下文: vscode.用于记录.上下文,
    消息: vscode.用于记录.消息,
  }));
})();
"""


def 主():
    检查 = []

    def 记(名, 好, 说明=""):
        检查.append((名, bool(好), 说明))

    os.makedirs(临时, exist_ok=True)
    假目录 = os.path.join(临时, "假vscode")
    os.makedirs(假目录, exist_ok=True)
    with io.open(os.path.join(假目录, "index.js"), "w", encoding="utf-8") as f:
        f.write(假模块)
    with io.open(os.path.join(假目录, "package.json"), "w", encoding="utf-8") as f:
        f.write('{"name":"假vscode","version":"1.0.0","main":"index.js"}')

    程序目录 = os.path.join(临时, "带 空格")
    os.makedirs(程序目录, exist_ok=True)
    程序 = os.path.join(程序目录, "程序.y")
    with io.open(程序, "w", encoding="utf-8") as f:
        f.write('如果 __名称__ == "__主程序__":\n    打印("跑起来了")\n')

    解释器 = None
    for 名 in ("源语言.exe", "源语言"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            解释器 = 路
            break
    if not 解释器:
        print("[插件接线] 跳过：没有 release 可执行文件")
        return 2

    主脚本路 = os.path.join(临时, "_接线.js")
    with io.open(主脚本路, "w", encoding="utf-8") as f:
        f.write(主脚本)

    环境 = dict(os.environ)
    环境.update({
        "假模块路径": 假目录,
        "扩展路径": os.path.join(插件, "extension.js"),
        "假文件": 程序,
        "假工作区": 根,
        "假解释器": 解释器,
        "源语言可执行": 解释器,
    })
    跑 = subprocess.run(["node", 主脚本路], capture_output=True, text=True,
                        encoding="utf-8", env=环境, timeout=180, cwd=临时)
    记("插件接线脚本能跑", 跑.returncode == 0,
       "returncode=%s stderr=%s" % (跑.returncode, (跑.stderr or "").strip()[:400]))
    果 = {}
    行们 = (跑.stdout or "").strip().splitlines()
    if 行们 and 行们[-1].startswith("@@"):
        果 = json.loads(行们[-1][2:])

    命令 = 果.get("命令") or []
    for 名 in ("源语言.运行", "源语言.停止", "源语言.选择解释器", "源语言.运行上一次", "源语言.重启语言服务"):
        记("激活后注册了 " + 名, 名 in 命令, str(命令))
    送出 = 果.get("送出") or []
    全部送出 = [命令 for 终端的 in 送出 for 命令 in 终端的]
    记("运行把命令行送进了终端", len(全部送出) == 2, str(送出)[:200])
    if 全部送出:
        第一条 = 全部送出[0]
        记("命令里带解释器与文件", 解释器 in 第一条 and 程序 in 第一条.replace('""', '"'), 第一条)
        记("带空格的路径加了引号", '"' + 程序 + '"' in 第一条, 第一条)
    记("同一文件复用终端", 果.get("终端数") == 1, str(果.get("终端数")))
    记("运行前用的工作目录", (果.get("工作目录") or [""])[0] == 程序目录, str(果.get("工作目录")))
    记("状态栏标出主模块", (果.get("状态栏") or "").find("主模块") >= 0, str(果.get("状态栏")))
    记("停止把终端关了", 果.get("已关") == [True], str(果.get("已关")))
    记("收回了运行中上下文", (果.get("上下文") or [None, False])[-1] is False, str(果.get("上下文")))

    # 最后：真的把记录下来的那条命令执行一次，证明它确实能跑。
    if 全部送出:
        真 = subprocess.run(全部送出[0], shell=True, capture_output=True, text=True,
                            encoding="utf-8", cwd=程序目录, timeout=120)
        记("插件拼出的命令行真能跑", "跑起来了" in (真.stdout or ""),
           ((真.stdout or "") + (真.stderr or "")).strip()[:200])

    失败 = [t for t in 检查 if not t[1]]
    for 名, _, 说明 in 失败:
        print("[失败] %s：%s" % (名, 说明))
    print("插件接线冒烟：通过 %d / %d" % (len(检查) - len(失败), len(检查)))
    return 0 if not 失败 else 1


if __name__ == "__main__":
    sys.exit(主())
