# -*- coding: utf-8 -*-
"""把剩余英文名字的翻译结果并入 工具/自动中文化.py 的 MAP 表。"""
import io, re, sys, importlib.util

ROOT = r'D:\8\源语言'
spec = importlib.util.spec_from_file_location('cy', ROOT + r'\工具\构词翻译.py')
cy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cy)

spec2 = importlib.util.spec_from_file_location('zc', ROOT + r'\工具\自动中文化.py')
zc = importlib.util.module_from_spec(spec2)
sys.argv = ['zc', 'none']
spec2.loader.exec_module(zc)

# 收集剩余英文局部名
import subprocess
out = subprocess.run([sys.executable, ROOT + r'\工具\剩余英文_局部.py'], capture_output=True, text=True, encoding='utf-8').stdout
names = []
for line in out.split('\n')[1:]:
    parts = line.split()
    if len(parts) >= 2:
        names.append(parts[0])

skip = set(zc.ATTR) | {'crate', 'self', 'super', 'std', 'core', 'alloc', 'exit', 'cfg', 'test'}
new = {}
missing = []
for n in sorted(set(names)):
    if n in skip or n in zc.MAP or len(n) < 2:
        continue
    zh = cy.生成(n)
    if '未知' in zh:
        missing.append((n, zh))
        continue
    new[n] = zh

print('新增映射', len(new), '条；缺成分', len(missing), '条')
for n, zh in missing:
    print('  缺:', n, '->', zh, file=sys.stderr)

path = ROOT + r'\工具\自动中文化.py'
src = io.open(path, encoding='utf-8').read()
lines = []
for n, zh in sorted(new.items()):
    lines.append(" '%s': '%s'," % (n, zh))
block = '\n'.join(lines)
marker = "}\n\nRE_COMMENT"
assert marker in src, '找不到 MAP 结束标记'
src = src.replace(marker, block + '\n' + marker, 1)
io.open(path, 'w', encoding='utf-8', newline='').write(src)
print('已写入 工具/自动中文化.py')
