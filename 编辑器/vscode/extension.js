// 源语言 VS Code 扩展：语法高亮由 TextMate 语法提供，语言智能走 `源语言 --lsp`。
// 这里不依赖 vscode-languageclient（npm 依赖），手写一个最小的 LSP 客户端：
// Content-Length 分帧 + 请求/响应 id 匹配 + 通知回调。

const vscode = require('vscode');
const cp = require('child_process');
const fs = require('fs');
const path = require('path');
const 运行支持 = require('./运行支持');

let 子进程 = null;
let 下个编号 = 1;
const 等待中 = new Map();
const 诊断集合 = vscode.languages.createDiagnosticCollection('源语言');
let 就绪 = null;

function 可执行名() {
  return process.platform === 'win32' ? '源语言.exe' : '源语言';
}

// 配置里的路径可能写 `${workspaceFolder}/target/release/源语言.exe` 或 `~/bin/源语言`。
function 展开路径(文本) {
  let 值 = String(文本 == null ? '' : 文本).trim();
  if (!值) return '';
  for (const 目录 of vscode.workspace.workspaceFolders || []) {
    值 = 值.split('${workspaceFolder}').join(目录.uri.fsPath);
    值 = 值.split('${workspaceRoot}').join(目录.uri.fsPath);
  }
  if (值 === '~' || 值.startsWith('~/') || 值.startsWith('~\\')) {
    值 = path.join(process.env.USERPROFILE || process.env.HOME || '', 值.slice(1));
  }
  return 值;
}

// PATH 里的解释器（Windows 用 where，其它平台用 which）。
function 找PATH里的() {
  try {
    const 工具 = process.platform === 'win32' ? 'where' : 'which';
    const 输出 = cp.execFileSync(工具, [可执行名()], { encoding: 'utf8', timeout: 3000, windowsHide: true });
    const 首行 = String(输出).split(/\r?\n/).map((行) => 行.trim()).filter(Boolean)[0];
    return 首行 || '';
  } catch (e) {
    return '';
  }
}

// 所有能找到的解释器，附「从哪来的」，供「选择解释器」下拉用。
function 候选解释器() {
  const 结果 = [];
  const 逐项 = (文件, 来源) => {
    const 真 = 展开路径(文件);
    if (!真 || !fs.existsSync(真)) return;
    if (结果.some((项) => path.normalize(项.文件).toLowerCase() === path.normalize(真).toLowerCase())) return;
    结果.push({ 文件: 真, 来源 });
  };
  const 配置 = vscode.workspace.getConfiguration('源语言');
  逐项(配置.get('可执行文件', ''), '配置（源语言.可执行文件）');
  逐项(process.env.源语言可执行, '环境变量 源语言可执行');
  for (const 目录 of vscode.workspace.workspaceFolders || []) {
    逐项(path.join(目录.uri.fsPath, 'target', 'release', 可执行名()), '工作区 release 构建');
    逐项(path.join(目录.uri.fsPath, 'target', 'debug', 可执行名()), '工作区 debug 构建');
  }
  逐项(找PATH里的(), 'PATH');
  return 结果;
}

function 找解释器() {
  const 有 = 候选解释器();
  if (有.length) return 有[0].文件;
  return 可执行名();   // 交给 shell 按 PATH 解析。
}

// 起语言服务（惰性）。**永远返回 Promise**：服务起不来、或刚起就退出，
// 都由 Promise 的 reject 表达 —— 调用方不必再判空，也不该因此崩掉编辑器。
function 启动() {
  if (子进程 && 就绪) return 就绪;
  const 本次 = new Promise((完成, 失败) => {
    const 解释器 = 找解释器();
    const 额外 = vscode.workspace.getConfiguration('源语言').get('语言服务参数', []);
    const 参数 = ['--lsp'].concat(Array.isArray(额外) ? 额外.map(String) : []);
    子进程 = cp.spawn(解释器, 参数, { stdio: ['pipe', 'pipe', 'pipe'] });
    if (process.env.调试语言服务) console.error('[调试] spawn pid=' + 子进程.pid + ' ' + 解释器 + ' ' + 参数.join(' '));
    子进程.on('error', (e) => 失败(new Error('无法启动语言服务：' + e.message)));
    // 子进程的 stdin 可能已经关了（服务刚退出），写进去会抛 EPIPE；
    // 这里必须吃掉，否则整个扩展进程会被未处理的 error 事件带走。
    子进程.stdin.on('error', () => {});
    子进程.on('exit', (码, 号) => {
      if (process.env.调试语言服务) console.error('[调试] exit code=' + 码 + ' signal=' + 号);
      子进程 = null;
      if (就绪 === 本次) 就绪 = null;   // 下次请求重新拉起服务。
      for (const [, 挂起] of 等待中) 挂起.失败(new Error('语言服务已退出'));
      等待中.clear();
    });

    let 缓冲 = Buffer.alloc(0);
    子进程.stdout.on('data', (块) => {
      缓冲 = Buffer.concat([缓冲, 块]);
      while (true) {
        const 头尾 = 缓冲.indexOf('\r\n\r\n');
        if (头尾 < 0) break;
        const 头 = 缓冲.slice(0, 头尾).toString('ascii');
        const 匹配 = /Content-Length:\s*(\d+)/i.exec(头);
        if (!匹配) {
          缓冲 = 缓冲.slice(头尾 + 4);
          continue;
        }
        const 长 = parseInt(匹配[1], 10);
        const 起 = 头尾 + 4;
        if (缓冲.length < 起 + 长) break;
        const 体 = 缓冲.slice(起, 起 + 长).toString('utf8');
        缓冲 = 缓冲.slice(起 + 长);
        try {
          收到(JSON.parse(体));
        } catch (e) {
          console.error('源语言语言服务返回了无法解析的消息', e);
        }
      }
    });

    const 根 = vscode.workspace.workspaceFolders && vscode.workspace.workspaceFolders[0];
    发请求('initialize', {
      processId: process.pid,
      rootUri: 根 ? 根.uri.toString() : null,
      capabilities: {
        textDocument: {
          completion: { completionItem: { snippetSupport: false } },
          hover: { contentFormat: ['markdown', 'plaintext'] },
          documentSymbol: { hierarchicalDocumentSymbolSupport: false },
        },
      },
    }).then(() => {
      通知('initialized', {});
      完成();
    }).catch(失败);
  });
  就绪 = 本次;
  return 本次;
}

// 把 启动 包成「一定是 Promise」：同步抛错也转成 reject。
function 确保启动() {
  try {
    return Promise.resolve(启动());
  } catch (e) {
    return Promise.reject(e);
  }
}

function 写入(对象) {
  if (!子进程 || !子进程.stdin || 子进程.stdin.destroyed) return;
  const 体 = Buffer.from(JSON.stringify(对象), 'utf8');
  子进程.stdin.write('Content-Length: ' + 体.length + '\r\n\r\n');
  子进程.stdin.write(体);
}

// 发一帧请求并等对应 id 的响应。**前提是 子进程 已经起好**。
// 之所以单独拆出来：`启动()` 里的握手必须走这个「不再启动」的版本，
// 否则握手请求会回头调 `启动()`（那时 `就绪` 还没赋值）—— 轻则拿到 null，
// 重则无限自我启动（每个子进程都起一个新的，机器当场卡死）。
function 发请求(方法, 参数) {
  return new Promise((完成, 失败) => {
    if (!子进程) {
      失败(new Error('语言服务没起来'));
      return;
    }
    const id = 下个编号++;
    等待中.set(id, { 完成, 失败 });
    写入({ jsonrpc: '2.0', id, method: 方法, params: 参数 });
  });
}

function 请求(方法, 参数) {
  return 确保启动().then(() => 发请求(方法, 参数));
}

function 通知(方法, 参数) {
  if (!子进程) return;
  写入({ jsonrpc: '2.0', method: 方法, params: 参数 });
}

function 收到(消息) {
  if (消息.method === 'textDocument/publishDiagnostics') {
    const 参数 = 消息.params || {};
    诊断集合.set(把地址转成URI(参数.uri), (参数.diagnostics || []).map(转诊断));
    return;
  }
  if (消息.id !== undefined && 等待中.has(消息.id)) {
    const 挂起 = 等待中.get(消息.id);
    等待中.delete(消息.id);
    if (消息.error) {
      挂起.失败(new Error(消息.error.message || '语言服务错误'));
    } else {
      挂起.完成(消息.result);
    }
  }
}

function 把地址转成URI(地址) {
  try {
    return vscode.Uri.parse(地址);
  } catch (e) {
    return vscode.Uri.file(地址);
  }
}

function 转范围(范围) {
  const 起 = 范围.start;
  const 止 = 范围.end;
  return new vscode.Range(起.line, 起.character, 止.line, 止.character);
}

function 转诊断(诊断) {
  const 起 = 诊断.range.start;
  const 止 = 诊断.range.end;
  const 范围 = new vscode.Range(起.line, 起.character, 止.line, 止.character);
  const 等级 = 诊断.severity === 1 ? vscode.DiagnosticSeverity.Error
    : 诊断.severity === 2 ? vscode.DiagnosticSeverity.Warning
    : vscode.DiagnosticSeverity.Information;
  const 项 = new vscode.Diagnostic(范围, 诊断.message, 等级);
  项.source = 诊断.source || '源语言';
  return 项;
}

// ---------- 运行（一键跑、解释器选择、主模块提示）----------

const 终端表 = new Map();      // 文件路径 → 终端，同一个文件重复运行就复用同一个终端
let 上一次运行 = null;
let 运行中 = false;
let 状态栏 = null;
let 入口装饰 = null;

function 取装饰() {
  if (!入口装饰) {
    入口装饰 = vscode.window.createTextEditorDecorationType({
      after: { contentText: '   ← 主模块入口', color: new vscode.ThemeColor('editorCodeLens.foreground') },
    });
  }
  return 入口装饰;
}

function 刷新运行上下文() {
  vscode.commands.executeCommand('setContext', '源语言.正在运行', 运行中);
}

async function 选择解释器() {
  const 列表 = 候选解释器().map((项) => ({ label: 项.文件, description: 项.来源 }));
  列表.push({ label: '$(edit) 手动输入路径…', description: '比如 D:\\源语言\\target\\release\\源语言.exe', 手动: true });
  const 选 = await vscode.window.showQuickPick(列表, {
    placeHolder: '选择用哪个 源语言.exe（运行与语言服务都用它）',
    matchOnDescription: true,
  });
  if (!选) return;
  let 路径 = 选.label;
  if (选.手动) {
    路径 = await vscode.window.showInputBox({
      prompt: '源语言.exe 的完整路径（支持 ${workspaceFolder} 与 ~）',
      value: vscode.workspace.getConfiguration('源语言').get('可执行文件', ''),
    });
    if (!路径 || !路径.trim()) return;
  }
  await vscode.workspace.getConfiguration('源语言').update('可执行文件', 路径.trim(), vscode.ConfigurationTarget.Global);
  // 语言服务换进程，否则还抱着旧的解释器。
  if (子进程) {
    try { 子进程.kill(); } catch (e) { /* 忽略 */ }
    子进程 = null;
    就绪 = null;
  }
  vscode.window.showInformationMessage('源语言解释器已切换：' + 路径.trim());
}

async function 运行(文档) {
  const 编辑器 = vscode.window.activeTextEditor;
  const 目标 = 文档 || (编辑器 && 编辑器.document);
  if (!目标) {
    vscode.window.showWarningMessage('先打开一个 .y 文件再运行');
    return;
  }
  if (目标.uri.scheme !== 'file') {
    vscode.window.showWarningMessage('只能运行磁盘上的 .y 文件（先把文件存下来）');
    return;
  }
  const 配置 = vscode.workspace.getConfiguration('源语言');
  if (配置.get('运行前保存', true) && 目标.isDirty) await 目标.save();

  const 文件 = 目标.uri.fsPath;
  const 解释器 = 找解释器();
  if (!fs.existsSync(解释器)) {
    const 去选 = await vscode.window.showWarningMessage('找不到 源语言 解释器：' + 解释器, '选择解释器');
    if (去选) await 选择解释器();
    else if (!/\\|\//.test(解释器)) vscode.window.showInformationMessage('PATH 里也没有 源语言.exe，配一下「源语言.可执行文件」'); 
    return;
  }
  const 参数 = (配置.get('运行参数', []) || []).map(String);
  const 工作目录 = 展开路径(配置.get('工作目录', '')) || path.dirname(文件);

  let 终端 = 终端表.get(文件);
  if (!终端) {
    终端 = vscode.window.createTerminal({ name: '源语言：' + path.basename(文件), cwd: 工作目录 });
    终端表.set(文件, 终端);
  }
  终端.show(true);
  终端.sendText(运行支持.拼命令(解释器, 文件, 参数), true);
  上一次运行 = { 文件, 工作目录 };
  运行中 = true;
  刷新运行上下文();
}

function 停止运行() {
  if (!终端表.size) return;
  for (const [文件, 终端] of Array.from(终端表.entries())) {
    try { 终端.dispose(); } catch (e) { /* 已经关了 */ }
    终端表.delete(文件);
  }
  运行中 = false;
  刷新运行上下文();
  vscode.window.setStatusBarMessage('已停止运行', 2000);
}

// 状态栏与行内提示：这个文件是「主模块入口」还是「库文件」。
function 更新主模块提示() {
  const 配置 = vscode.workspace.getConfiguration('源语言');
  const 开 = 配置.get('主模块提示', true);
  if (!状态栏) {
    状态栏 = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
    状态栏.command = '源语言.运行';
  }
  const 编辑 = vscode.window.activeTextEditor;
  if (!开 || !编辑 || 编辑.document.languageId !== '源语言') {
    for (const 可见 of vscode.window.visibleTextEditors) 可见.setDecorations(取装饰(), []);
    状态栏.hide();
    return;
  }
  const 判 = 运行支持.是主模块(编辑.document.getText());
  if (判.主模块) {
    状态栏.text = '$(play) 主模块';
    状态栏.tooltip = '第 ' + (判.行 + 1) + ' 行有 `__名称__` 守卫：直接运行会执行守卫里的代码，被 导入 时不会。点这里运行。';
    编辑.setDecorations(取装饰(), [new vscode.Range(判.行, 0, 判.行, 0)]);
  } else if (判.写错) {
    状态栏.text = '$(warning) 守卫不生效';
    状态栏.tooltip = '第 ' + (判.行 + 1) + ' 行判的主模块名不对：运行期 `__名称__` 是 "__主程序__"，'
      + '写成 "__main__" / "__主模块__" 永远不成立，这段不会执行。改成 如果 __名称__ == "__主程序__":';
    编辑.setDecorations(取装饰(), [new vscode.Range(判.行, 0, 判.行, 0)]);
  } else {
    状态栏.text = '$(library) 库文件';
    状态栏.tooltip = '没找到 `__名称__ == "__主程序__"` 守卫：被 导入 时不会自动执行，直接运行照样能跑。点这里运行。';
    编辑.setDecorations(取装饰(), []);
  }
  状态栏.show();
}


function 激活(上下文) {
  const 选择器 = { language: '源语言', scheme: 'file' };
  确保启动().catch((e) => vscode.window.showErrorMessage(e.message));

  // 打开/修改/保存/关闭 → 转发给语言服务。
  上下文.subscriptions.push(vscode.workspace.onDidOpenTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    确保启动().then(() => 通知('textDocument/didOpen', {
      textDocument: { uri: 文档.uri.toString(), languageId: '源语言', version: 文档.version, text: 文档.getText() },
    }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidChangeTextDocument((事件) => {
    if (事件.document.languageId !== '源语言') return;
    确保启动().then(() => 通知('textDocument/didChange', {
      textDocument: { uri: 事件.document.uri.toString(), version: 事件.document.version },
      contentChanges: [{ text: 事件.document.getText() }],
    }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidSaveTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    确保启动().then(() => 通知('textDocument/didSave', { textDocument: { uri: 文档.uri.toString() } }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidCloseTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    通知('textDocument/didClose', { textDocument: { uri: 文档.uri.toString() } });
    诊断集合.delete(文档.uri);
  }));

  // 补全。
  上下文.subscriptions.push(vscode.languages.registerCompletionItemProvider(选择器, {
    provideCompletionItems(文档, 位置) {
      return 确保启动().then(() => 请求('textDocument/completion', {
        textDocument: { uri: 文档.uri.toString() },
        position: { line: 位置.line, character: 位置.character },
      })).then((项) => (项 || []).map((候选) => {
        const 图 = new vscode.CompletionItem(候选.label, 转种类(候选.kind));
        图.detail = 候选.detail || '';
        return 图;
      }));
    },
  }, '.'));

  // 悬停。
  上下文.subscriptions.push(vscode.languages.registerHoverProvider(选择器, {
    provideHover(文档, 位置) {
      return 确保启动().then(() => 请求('textDocument/hover', {
        textDocument: { uri: 文档.uri.toString() },
        position: { line: 位置.line, character: 位置.character },
      })).then((结果) => {
        if (!结果 || !结果.contents) return null;
        const 内容 = 结果.contents.value || 结果.contents;
        const 范围 = 结果.range
          ? new vscode.Range(结果.range.start.line, 结果.range.start.character, 结果.range.end.line, 结果.range.end.character)
          : undefined;
        return new vscode.Hover(new vscode.MarkdownString(内容), 范围);
      });
    },
  }));

  // 文档大纲。
  上下文.subscriptions.push(vscode.languages.registerDocumentSymbolProvider(选择器, {
    provideDocumentSymbols(文档) {
      return 确保启动().then(() => 请求('textDocument/documentSymbol', {
        textDocument: { uri: 文档.uri.toString() },
      })).then((列表) => (列表 || []).map((符) => {
        const 名 = new vscode.SymbolInformation(
          符.name,
          符.kind === 5 ? vscode.SymbolKind.Class : vscode.SymbolKind.Function,
          '',
          new vscode.Location(文档.uri, 转范围(符.range)),
        );
        return 名;
      }));
    },
  }));

  // 跳转定义。
  上下文.subscriptions.push(vscode.languages.registerDefinitionProvider(选择器, {
    provideDefinition(文档, 位置) {
      return 确保启动().then(() => 请求('textDocument/definition', {
        textDocument: { uri: 文档.uri.toString() },
        position: { line: 位置.line, character: 位置.character },
      })).then((结果) => {
        if (!结果 || !结果.uri || !结果.range) return null;
        return new vscode.Location(vscode.Uri.parse(结果.uri), 转范围(结果.range));
      });
    },
  }));

  // 重命名（整词替换）。
  上下文.subscriptions.push(vscode.languages.registerRenameProvider(选择器, {
    provideRenameEdits(文档, 位置, 新名) {
      return 确保启动().then(() => 请求('textDocument/rename', {
        textDocument: { uri: 文档.uri.toString() },
        position: { line: 位置.line, character: 位置.character },
        newName: 新名,
      })).then((工作区编辑) => {
        const 编辑 = new vscode.WorkspaceEdit();
        let 有改动 = false;
        for (const [地址, 改集] of Object.entries((工作区编辑 && 工作区编辑.changes) || {})) {
          const 目标 = vscode.Uri.parse(地址);
          for (const 改 of 改集 || []) {
            编辑.replace(目标, 转范围(改.range), 改.newText || '');
            有改动 = true;
          }
        }
        return 有改动 ? 编辑 : null;
      });
    },
  }));

  // 格式化（空白整理，不改语义）。
  上下文.subscriptions.push(vscode.languages.registerDocumentFormattingEditProvider(选择器, {
    provideDocumentFormattingEdits(文档) {
      return 确保启动().then(() => 请求('textDocument/formatting', {
        textDocument: { uri: 文档.uri.toString() },
      })).then((改集) => (改集 || []).map(
        (改) => vscode.TextEdit.replace(转范围(改.range), 改.newText || '')));
    },
  }));

  // 快速修复（把「未定义名」变成「补充 `让 名字 = 0`」）。
  上下文.subscriptions.push(vscode.languages.registerCodeActionsProvider(选择器, {
    provideCodeActions(文档, 范围, 上下文参数) {
      const 诊断集 = (上下文参数 && 上下文参数.diagnostics) || [];
      if (!诊断集.length) return [];
      return 确保启动().then(() => 请求('textDocument/codeAction', {
        textDocument: { uri: 文档.uri.toString() },
        range: {
          start: { line: 范围.start.line, character: 范围.start.character },
          end: { line: 范围.end.line, character: 范围.end.character },
        },
        context: { diagnostics: 诊断集 },
      })).then((动作集) => (动作集 || []).map((动作) => {
        const 动作项 = new vscode.CodeAction(动作.title, vscode.CodeActionKind.QuickFix);
        const 编辑 = new vscode.WorkspaceEdit();
        for (const [地址, 改集] of Object.entries((动作.edit && 动作.edit.changes) || {})) {
          const 目标 = vscode.Uri.parse(地址);
          for (const 改 of 改集 || []) {
            编辑.replace(目标, 转范围(改.range), 改.newText || '');
          }
        }
        动作项.edit = 编辑;
        动作项.diagnostics = 诊断集;
        return 动作项;
      }));
    },
  }));

  // 文档高亮（标出光标处单词的全部出现）。
  上下文.subscriptions.push(vscode.languages.registerDocumentHighlightProvider(选择器, {
    provideDocumentHighlights(文档, 位置) {
      return 确保启动().then(() => 请求('textDocument/documentHighlight', {
        textDocument: { uri: 文档.uri.toString() },
        position: { line: 位置.line, character: 位置.character },
      })).then((项集) => (项集 || []).map(
        (项) => new vscode.DocumentHighlight(
          转范围(项.range), 项.kind === 1 ? vscode.DocumentHighlightKind.Read : vscode.DocumentHighlightKind.Write)));
    },
  }));

  // 命令：重启语言服务（服务崩了或换了可执行文件时用）。
  上下文.subscriptions.push(vscode.commands.registerCommand('源语言.重启语言服务', async () => {
    if (子进程) {
      try { 子进程.kill(); } catch (e) { /* 忽略 */ }
      子进程 = null;
      就绪 = null;
    }
    try {
      await 启动();
      vscode.window.showInformationMessage('源语言语言服务已重启');
    } catch (e) {
      vscode.window.showErrorMessage('源语言语言服务启动失败：' + e.message);
    }
  }));

  // 命令：运行当前文件 / 运行上一次 / 停止 / 选择解释器。
  上下文.subscriptions.push(vscode.commands.registerCommand('源语言.运行', () => 运行()));
  上下文.subscriptions.push(vscode.commands.registerCommand('源语言.运行上一次', async () => {
    if (!上一次运行) {
      vscode.window.showInformationMessage('还没有运行过任何文件，先按 Ctrl+F5 跑一次');
      return;
    }
    const 文档 = await vscode.workspace.openTextDocument(vscode.Uri.file(上一次运行.文件));
    await vscode.window.showTextDocument(文档, { preview: false });
    await 运行(文档);
  }));
  上下文.subscriptions.push(vscode.commands.registerCommand('源语言.停止', 停止运行));
  上下文.subscriptions.push(vscode.commands.registerCommand('源语言.选择解释器', 选择解释器));

  // 终端被用户关掉时，把「运行中」状态收回来。
  上下文.subscriptions.push(vscode.window.onDidCloseTerminal((终端) => {
    for (const [文件, 表项] of Array.from(终端表.entries())) {
      if (表项 === 终端) 终端表.delete(文件);
    }
    if (!终端表.size && 运行中) {
      运行中 = false;
      刷新运行上下文();
    }
  }));

  // 主模块提示：切文件、改内容、保存后都刷新一次（改内容加个短延时，别每敲一下算一遍）。
  let 计时 = null;
  const 稍后刷新 = () => {
    if (计时) clearTimeout(计时);
    计时 = setTimeout(() => { 计时 = null; 更新主模块提示(); }, 300);
  };
  上下文.subscriptions.push(vscode.window.onDidChangeActiveTextEditor(() => 更新主模块提示()));
  上下文.subscriptions.push(vscode.workspace.onDidChangeTextDocument((事件) => {
    if (事件.document.languageId === '源语言') 稍后刷新();
  }));
  上下文.subscriptions.push(vscode.workspace.onDidOpenTextDocument((文档) => {
    if (文档.languageId === '源语言') 稍后刷新();
  }));
  上下文.subscriptions.push(vscode.workspace.onDidChangeConfiguration((事件) => {
    if (事件.affectsConfiguration('源语言')) 更新主模块提示();
  }));
  上下文.subscriptions.push({ dispose: () => { if (状态栏) 状态栏.dispose(); } });
  刷新运行上下文();
  更新主模块提示();
}

function 转种类(种类) {
  switch (种类) {
    case 14: return vscode.CompletionItemKind.Keyword;
    case 3: return vscode.CompletionItemKind.Function;
    case 5: return vscode.CompletionItemKind.Class;
    case 6: return vscode.CompletionItemKind.Variable;
    default: return vscode.CompletionItemKind.Text;
  }
}

function 停用() {
  if (子进程) {
    try {
      通知('shutdown', {});
      通知('exit', {});
    } catch (e) {
      // 忽略：进程可能已经退出。
    }
    子进程.kill();
    子进程 = null;
    就绪 = null;
  }
  诊断集合.dispose();
}

module.exports = { activate: 激活, deactivate: 停用 };
