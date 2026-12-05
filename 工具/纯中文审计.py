# -*- coding: utf-8 -*-
import subprocess, io, os, tempfile
EXE = r'D:\8\源语言\target\debug\源语言.exe'
def run(src):
    fd, path = tempfile.mkstemp(suffix='.y', dir=r'D:\8')
    os.close(fd)
    io.open(path, 'w', encoding='utf-8', newline='').write(src)
    try:
        p = subprocess.run([EXE, path], capture_output=True)
        return p.returncode, (p.stdout + p.stderr).decode('utf-8', 'replace')
    finally:
        os.unlink(path)

names = ['len','print','range','list','dict','set','str','int','float','bool','tuple','sorted','sum','min','max','abs','enumerate','zip','map','filter','reversed','all','any','repr','iter','next','open','isinstance','getattr','setattr','hasattr','ord','chr','round','hash','callable','hex','oct','bin','globals','locals','dir','vars','divmod','pow','format','bytes','bytearray','memoryview','frozenset','complex','object','super','type']
bad = []
for n in names:
    rc, out = run('打印(%s)\n' % n)
    if rc == 0:
        bad.append(('builtin', n))

mods = ['math','json','os','sys','re','random','time','datetime','pathlib','itertools','collections','functools','csv','decimal','fractions','gzip','zipfile','sqlite3','socket','threading','subprocess','urllib','dis','venv','struct','copy','pickle','hashlib','base64','statistics','calendar','queue','logging','argparse','unittest','shutil','tempfile','glob','configparser','textwrap','pprint','string','enum','dataclasses','tracemalloc','gc','weakref','traceback','contextlib']
for m in mods:
    rc, out = run('导入 %s\n' % m)
    if rc == 0:
        bad.append(('module', m))

methods = [('[1].append(2)'),('[1].pop()'),('"a".upper()'),('"a".strip()'),('{}.keys()'),('{}.get(1)'),('"a".split()'),('"a".startswith("a")'),('[1].sort()'),('"a".format()'),('(1).bit_length()'),('{1}.add(2)'),('[].copy()')]
for expr in methods:
    rc, out = run('打印(%s)\n' % expr)
    if rc == 0:
        bad.append(('method', expr))

kws = ['for i in range(2):', 'if True:', 'def f():', 'class A:', 'while True:', 'try:', 'except:', 'finally:', 'import os', 'from os import path', 'with open("x"):', 'lambda x: x', 'yield 1', 'return', 'pass', 'None', 'True', 'False', 'and', 'or', 'not', 'in', 'is', 'del x', 'global x', 'nonlocal x', 'assert True', 'raise ValueError', 'async def f():', 'await x', 'break', 'continue', 'elif True:', 'else:']
for k in kws:
    rc, out = run(k + '\n' + ('    打印(1)\n' if k.endswith(':') else ''))
    if rc == 0:
        bad.append(('keyword', k))

print('TOTAL_BAD', len(bad))
for b in bad:
    print(b[0], b[1])
