# 源语言 VS Code 扩展

语法高亮 + 语言服务（LSP），**零 npm 依赖**（不装 `vscode-languageclient`，自己实现 Content-Length 分帧与请求匹配）。

## 功能

| 能力 | 说明 |
|---|---|
| 语法高亮 | TextMate 语法（`syntaxes/源语言.tmLanguage.json`），关键字/字符串/注释/数字 |
| 补全 | `Ctrl+空格`：关键字 + 本文件里出现过的中文标识符 + 内建函数（`.` 触发） |
| 悬停 | 鼠标停在词上：关键字说明 / 内建函数 / 词本身 |
| 跳转定义 | `F12`：跳到 `定义 名字(` / `类 名字:` / `名字 = ` 处 |
| 重命名 | `F2`：整词替换（文件内全部出现） |
| 格式化 | `Shift+Alt+F`：只整理空白（去行尾空白、连续空行压到 2 行、保证结尾换行），不改语义 |
| 快速修复 | 诊断「名字 “X” 没有定义」→ 「补充变量 `X` 的赋值」 |
| 文档高亮 | 标出光标处单词的全部出现 |
| 文档大纲 | 视图里列出函数与类 |
| 诊断 | 边写边报：语法错误与类型错误（红波浪线） |

## 安装

**方式一：打包安装（推荐）**

```powershell
python 工具\打包vscode.py          # 生成 发布\源语言-vscode-0.9.0.vsix
code --install-extension 发布\源语言-vscode-0.9.0.vsix
```

**方式二：直接拷贝（开发调试用）**

```powershell
Copy-Item -Recurse 编辑器\vscode "$env:USERPROFILE\.vscode\extensions\yuanyu-vscode-0.9.0"
```

**方式三：从源码目录开 VS Code**

在仓库根目录执行 `code .`，VS Code 会自动把 `编辑器/vscode` 当扩展加载（需要 `--extensionDevelopmentPath`）。

## 配置

| 设置项 | 默认 | 说明 |
|---|---|---|
| `源语言.可执行文件` | 空 | 指向 `源语言.exe`；留空则依次找工作区 `target/debug`、`target/release`、`PATH` |
| `源语言.语言服务参数` | `[]` | 启动语言服务时附加的参数 |

也可以用环境变量 `源语言可执行` 覆盖可执行文件路径。

找不到可执行文件时，在 VS Code 里执行命令 **「源语言：重启语言服务」** 重新拉起。

## 语言服务协议

扩展直接与 `源语言 --lsp` 通信，用的是标准 LSP 的 Content-Length 分帧：

`initialize` / `initialized` / `textDocument/didOpen` / `didChange` / `didSave` / `didClose` /
`completion` / `hover` / `definition` / `rename` / `formatting` / `codeAction` /
`documentHighlight` / `documentSymbol` / `shutdown` / `exit`

协议细节见 `架构/契约/语言服务契约-v1.md`。
