import re, os, sys, json

cfg = json.load(open(r'D:\8\源语言\_enums.json', encoding='utf-8'))
target = sys.argv[1]
pairs = cfg[target]

def rename_decl(text, enum_name, pairs):
    pat = re.compile(r'enum\s+' + re.escape(enum_name) + r'\s*\{')
    m = pat.search(text)
    if not m:
        return text, 0
    start = m.end()
    depth = 1
    i = start
    while i < len(text) and depth:
        if text[i] == '{':
            depth += 1
        elif text[i] == '}':
            depth -= 1
        i += 1
    block = text[start:i]
    n = 0
    for old, new in pairs:
        pat2 = re.compile(r'(?m)(^|[^A-Za-z0-9_\u4e00-\u9fff])' + old + r'(?=\s*(?:\(|,|\{|\}|=|$))')
        block, k = pat2.subn(lambda mm: mm.group(1) + new, block)
        n += k
    return text[:start] + block + text[i:], n

root = r'D:\8\源语言\源码'
changed = []
total = 0
for dirpath, _, files in os.walk(root):
    for f in files:
        if not f.endswith('.rs'):
            continue
        p = os.path.join(dirpath, f)
        s = open(p, encoding='utf-8').read()
        orig = s
        s, n = rename_decl(s, target, pairs)
        total += n
        for old, new in pairs:
            s = s.replace(target + '::' + old, target + '::' + new)
        if s != orig:
            open(p, 'w', encoding='utf-8', newline='').write(s)
            changed.append(f)
print(target, 'decl-renames', total, 'files', len(changed))
