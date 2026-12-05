import io, os, re, sys

# 用法: python _ren2.py <文件相对路径> '旧名=新名,...'
# 跳过字符串字面量、字符字面量与注释；Rust 生命周期 'a 先掩码，避免误判成字符字面量。
# 注意：每替换一个名字都要重新计算区间（替换会改变长度）。
RE_STR_D = re.compile(r'"(?:\\.|[^"\\\n])*"')
RE_STR_S = re.compile(r"'(?:\\.|[^'\\\n])*'")
RE_COMMENT = re.compile(r'//[^\n]*', re.M)
RE_LIFE = re.compile(r"'[A-Za-z_][A-Za-z0-9_]*")

p = os.path.join(r'D:\8\源语言', sys.argv[1])
pairs = [kv.split('=') for kv in sys.argv[2].split(',') if kv]
s = io.open(p, encoding='utf-8').read()
orig = s

def spans_of(text):
    masked = RE_LIFE.sub(lambda m: 'L' * len(m.group(0)), text)
    out = []
    for rx in (RE_STR_D, RE_STR_S, RE_COMMENT):
        for m in rx.finditer(masked):
            out.append((m.start(), m.end()))
    return out

for old, new in pairs:
    spans = spans_of(s)
    def lit(pos, spans=spans):
        return any(a <= pos < b for a, b in spans)
    pat = re.compile(r'(?<![\w\u4e00-\u9fff])' + re.escape(old) + r'(?![\w])')
    out = []
    last = 0
    for m in pat.finditer(s):
        if lit(m.start()):
            continue
        out.append(s[last:m.start()])
        out.append(m.group(0).replace(old, new))
        last = m.end()
    out.append(s[last:])
    s = ''.join(out)

if s != orig:
    io.open(p, 'w', encoding='utf-8', newline='').write(s)
    print('ok', sys.argv[1], len(pairs))
else:
    print('no change', sys.argv[1])
