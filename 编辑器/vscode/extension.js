// 源语言 VS Code 扩展：语法高亮由 TextMate 语法提供，语言智能走 `源语言 --lsp`。
// 这里不依赖 vscode-languageclient（npm 依赖），手写一个最小的 LSP 客户端：
// Content-Length 分帧 + 请求/响应 id 匹配 + 通知回调。

const vscode = require('vscode');
const cp = require('child_process');
const fs = require('fs');
const path = require('path');

let 子进程 = null;
let 下个编号 = 1;
const 等待中 = new Map();
const 诊断集合 = vscode.languages.createDiagnosticCollection('源语言');
let 就绪 = null;

function 找解释器() {
  const 配置 = vscode.workspace.getConfiguration('源语言');
  const 显式 = 配置.get('可执行文件', '');
  if (显式 && fs.existsSync(显式)) return 显式;
  const 候选 = [];
  for (const 目录 of vscode.workspace.workspaceFolders || []) {
    候选.push(path.join(目录.uri.fsPath, 'target', 'debug', '源语言.exe'));
    候选.push(path.join(目录.uri.fsPath, 'target', 'release', '源语言.exe'));
  }
  for (const 文件 of 候选) if (fs.existsSync(文件)) return 文件;
  return '源语言';
}

function 启动() {
  if (子进程) return 就绪;
  就绪 = new Promise((完成, 失败) => {
    const 解释器 = 找解释器();
    子进程 = cp.spawn(解释器, ['--lsp'], { stdio: ['pipe', 'pipe', 'pipe'] });
    子进程.on('error', (e) => 失败(new Error('无法启动语言服务：' + e.message)));
    子进程.on('exit', () => {
      子进程 = null;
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
    请求('initialize', {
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
  return 就绪;
}

function 写入(对象) {
  if (!子进程) return;
  const 体 = Buffer.from(JSON.stringify(对象), 'utf8');
  子进程.stdin.write('Content-Length: ' + 体.length + '\r\n\r\n');
  子进程.stdin.write(体);
}

function 请求(方法, 参数) {
  return 启动().then(() => new Promise((完成, 失败) => {
    const id = 下个编号++;
    等待中.set(id, { 完成, 失败 });
    写入({ jsonrpc: '2.0', id, method: 方法, params: 参数 });
  }));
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

function 激活(上下文) {
  const 选择器 = { language: '源语言', scheme: 'file' };
  启动().catch((e) => vscode.window.showErrorMessage(e.message));

  // 打开/修改/保存/关闭 → 转发给语言服务。
  上下文.subscriptions.push(vscode.workspace.onDidOpenTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    启动().then(() => 通知('textDocument/didOpen', {
      textDocument: { uri: 文档.uri.toString(), languageId: '源语言', version: 文档.version, text: 文档.getText() },
    }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidChangeTextDocument((事件) => {
    if (事件.document.languageId !== '源语言') return;
    启动().then(() => 通知('textDocument/didChange', {
      textDocument: { uri: 事件.document.uri.toString(), version: 事件.document.version },
      contentChanges: [{ text: 事件.document.getText() }],
    }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidSaveTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    启动().then(() => 通知('textDocument/didSave', { textDocument: { uri: 文档.uri.toString() } }));
  }));
  上下文.subscriptions.push(vscode.workspace.onDidCloseTextDocument((文档) => {
    if (文档.languageId !== '源语言') return;
    通知('textDocument/didClose', { textDocument: { uri: 文档.uri.toString() } });
    诊断集合.delete(文档.uri);
  }));

  // 补全。
  上下文.subscriptions.push(vscode.languages.registerCompletionItemProvider(选择器, {
    provideCompletionItems(文档, 位置) {
      return 启动().then(() => 请求('textDocument/completion', {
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
      return 启动().then(() => 请求('textDocument/hover', {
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
      return 启动().then(() => 请求('textDocument/documentSymbol', {
        textDocument: { uri: 文档.uri.toString() },
      })).then((列表) => (列表 || []).map((符) => {
        const 名 = new vscode.SymbolInformation(
          符.name,
          符.kind === 5 ? vscode.SymbolKind.Class : vscode.SymbolKind.Function,
          '',
          new vscode.Location(文档.uri, new vscode.Range(
            符.range.start.line, 符.range.start.character, 符.range.end.line, 符.range.end.character)),
        );
        return 名;
      }));
    },
  }));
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
  }
  诊断集合.dispose();
}

module.exports = { activate: 激活, deactivate: 停用 };
