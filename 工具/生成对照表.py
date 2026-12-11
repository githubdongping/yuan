# -*- coding: utf-8 -*-
"""从源码自动生成「Python 名称 → 源语言名称」对照表。

只做机械抽取：方法注册表 `("中文", "english", 函数)` 与模块函数
`.函数("中文", "english", …)`。生成结果写入 `文档/名称对照表.md`，请勿手改。
"""
import io
import os
import re

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
源码 = os.path.join(根, '源码')

英文 = re.compile(r'^[A-Za-z_][A-Za-z0-9_]*$')


def 读(p):
    return io.open(p, encoding='utf-8').read()


def 扫方法():
    对 = 读(os.path.join(源码, '运行时', '内建类型.rs'))
    出 = []
    for m in re.finditer(r'\("([^"]+)",\s*"([^"]+)"\s*,', 对):
        中文, 英 = m.group(1), m.group(2)
        if 英文.match(英) and not 英.startswith('__') or 英 in ('__init__', '__repr__', '__str__', '__len__', '__iter__', '__next__', '__getitem__', '__setitem__', '__call__', '__eq__', '__hash__', '__enter__', '__exit__'):
            出.append((英, 中文))
    return 出


def 扫模块():
    """递归扫 源码/标准库/**：函数先收集，遇到 .完成("模块名") 时归到该模块；文末再兜底一次。"""
    结果 = {}
    根 = os.path.join(源码, '标准库')
    for 目录, _, 文件们 in os.walk(根):
        for 名 in sorted(文件们):
            if not 名.endswith('.rs'):
                continue
            文本 = 读(os.path.join(目录, 名))
            当前 = None
            项 = []
            for 行 in 文本.splitlines():
                m = re.search(r'\.完成\(\s*"([^"]+)"', 行)
                if m:
                    if 项:
                        结果.setdefault(m.group(1), []).extend(项)
                    项 = []
                    当前 = m.group(1)
                    continue
                for mm in re.finditer(r'\.函数\(\s*"([^"]+)"\s*,\s*"([^"]+)"', 行):
                    项.append((mm.group(2), mm.group(1)))
            if 项 and 当前:
                结果.setdefault(当前, []).extend(项)
    return 结果


def main():
    行 = ['# 名称对照表（自动生成）', '',
          '本表由 `工具/生成对照表.py` 从源码机械抽取：左列是 Python 名称，右列是本项目的中文名。',
          '两边都合法；只是提醒——本项目**以中文名为准**，英文名作为兼容别名保留。', '']
    行.append('## 内建类型方法')
    行.append('')
    行.append('| Python | 源语言 |')
    行.append('| --- | --- |')
    for 英, 中 in sorted(set(扫方法())):
        行.append(f'| `{英}` | `{中}` |')
    模块 = 扫模块()
    for 名 in sorted(模块):
        行 += ['', f'## 模块 `{名}`', '', '| Python | 源语言 |', '| --- | --- |']
        for 英, 中 in sorted(set(模块[名])):
            行.append(f'| `{英}` | `{中}` |')
    行.append('')
    目标 = os.path.join(根, '文档', '名称对照表.md')
    io.open(目标, 'w', encoding='utf-8', newline='\n').write('\n'.join(行))
    print(f'wrote 文档/名称对照表.md（{sum(len(v) for v in 模块.values())} 个模块函数）')


if __name__ == '__main__':
    main()
