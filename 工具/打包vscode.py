#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""把 `编辑器/vscode/` 打成 VS Code 扩展（.vsix），**不需要 npm / vsce**。

.vsix 本质是一个 zip，结构固定：
    [Content_Types].xml
    extension.vsixmanifest
    extension/<扩展文件…>

用法：
    python 工具/打包vscode.py            # 生成 发布/源语言-vscode-<版本>.vsix
    python 工具/打包vscode.py --预演      # 只检查，不落盘
"""

import io
import json
import os
import sys
import zipfile

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(根)

扩展目录 = os.path.join("编辑器", "vscode")
清单路径 = os.path.join(扩展目录, "package.json")


def 读清单():
    with io.open(清单路径, encoding="utf-8") as f:
        return json.load(f)


def 收集文件():
    """扩展要打包的文件（相对扩展目录）。"""
    要 = []
    for 根目录, 目录名, 文件名 in os.walk(扩展目录):
        目录名[:] = [d for d in 目录名 if d not in (".git", "node_modules")]
        for 名 in 文件名:
            if 名.endswith((".vsix", ".zip")):
                continue
            全 = os.path.join(根目录, 名)
            要.append(os.path.relpath(全, 扩展目录).replace("\\", "/"))
    return sorted(要)


def 内容类型():
    return """<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="json" ContentType="application/json" />
  <Default Extension="js" ContentType="application/javascript" />
  <Default Extension="md" ContentType="text/markdown" />
  <Default Extension="txt" ContentType="text/plain" />
  <Default Extension="xml" ContentType="text/xml" />
  <Default Extension="vsixmanifest" ContentType="text/xml" />
</Types>
"""


def 清单xml(包):
    名字 = 包["name"]
    版本 = 包["version"]
    出版 = 包["publisher"]
    描述 = 包["description"]
    引擎 = 包.get("engines", {}).get("vscode", "*")
    仓库 = 包.get("repository", {}).get("url", "")
    标签 = " ".join(包.get("keywords", []) + [名字])
    return """<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="zh-CN" Id="{名字}" Version="{版本}" Publisher="{出版}" />
    <DisplayName>{显示名}</DisplayName>
    <Description xml:space="preserve">{描述}</Description>
    <Tags>{标签}</Tags>
    <Categories>Programming Languages</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{引擎}" />
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace" />
      <Property Id="Microsoft.VisualStudio.Services.Links.Source" Value="{仓库}" />
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true" />
  </Assets>
</PackageManifest>
""".format(
        名字=名字, 版本=版本, 出版=出版, 描述=描述, 引擎=引擎, 仓库=仓库,
        显示名=包.get("displayName", 名字), 标签=标签,
    )


def 检查(包):
    问题 = []
    for 键 in ("name", "displayName", "version", "publisher", "engines", "main"):
        if 键 not in 包:
            问题.append("package.json 缺字段：%s" % 键)
    if not re_版本(包.get("version", "")):
        问题.append("版本号格式不对：%r" % 包.get("version"))
    主文件 = os.path.join(扩展目录, 包.get("main", ""))
    if not os.path.exists(主文件):
        问题.append("主文件不存在：%s" % 包.get("main"))
    for 语言 in 包.get("contributes", {}).get("languages", []):
        配 = 语言.get("configuration")
        if 配 and not os.path.exists(os.path.join(扩展目录, 配)):
            问题.append("language-configuration 不存在：%s" % 配)
    for 语法 in 包.get("contributes", {}).get("grammars", []):
        if not os.path.exists(os.path.join(扩展目录, 语法.get("path", ""))):
            问题.append("语法文件不存在：%s" % 语法.get("path"))
    贡献 = 包.get("contributes", {})
    命令名 = set(c.get("command") for c in 贡献.get("commands", []))
    引用 = set()
    for 项集 in (贡献.get("menus") or {}).values():
        for 项 in 项集:
            引用.add(项.get("command"))
    for 键 in 贡献.get("keybindings", []):
        引用.add(键.get("command"))
    悬空 = sorted(名 for 名 in 引用 if 名 not in 命令名)
    if 悬空:
        问题.append("菜单或快捷键引用了没声明的命令：%s" % "、".join(悬空))
    for 键 in 贡献.get("keybindings", []):
        if not 键.get("key") or not 键.get("command"):
            问题.append("快捷键缺 key 或 command：%r" % 键)
    return 问题


def re_版本(文本):
    段 = str(文本).split(".")
    if len(段) != 3:
        return False
    return all(p.isdigit() for p in 段)


def 主():
    包 = 读清单()
    问题 = 检查(包)
    if 问题:
        for 条 in 问题:
            print("[失败] " + 条)
        return 1
    文件 = 收集文件()
    if "package.json" not in 文件:
        print("[失败] package.json 没被收进包里")
        return 1
    目标 = os.path.join("发布", "源语言-vscode-%s.vsix" % 包["version"])
    if "--预演" in sys.argv:
        print("预演：会打包 %d 个文件" % len(文件))
        for 名 in 文件:
            print("  extension/" + 名)
        print("预演：会生成 %s" % 目标)
        return 0
    os.makedirs("发布", exist_ok=True)
    with zipfile.ZipFile(目标, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", 内容类型())
        z.writestr("extension.vsixmanifest", 清单xml(包))
        for 名 in 文件:
            z.write(os.path.join(扩展目录, 名.replace("/", os.sep)), "extension/" + 名)
    大小 = os.path.getsize(目标)
    print("已生成 %s（%d 个文件，%.1f KB）" % (目标, len(文件), 大小 / 1024.0))
    print("安装：code --install-extension %s" % 目标.replace("\\", "/"))
    return 0


if __name__ == "__main__":
    sys.exit(主())
