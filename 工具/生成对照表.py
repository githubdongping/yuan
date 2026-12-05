import io, os, re, json

ROOT = r'D:\8\源语言'
SRC = os.path.join(ROOT, '源码')

rows = []  # (分类, 中文名, 英文名, 说明)
seen = set()

def add(cat, zh, en, note):
    key = (cat, zh, en)
    if key in seen:
        return
    seen.add(key)
    rows.append((cat, zh, en, note))

def read(p):
    with io.open(p, encoding='utf-8') as f:
        return f.read().replace('\r\n', '\n')

# 关键字与异常：源码/语法/tables.rs
tab = read(os.path.join(SRC, '语法', 'tables.rs'))
kw = re.findall(r'^\s*\("([^"]+)", "([^"]+)"\),', tab, re.M)
# 前段是 KEYWORDS（中文, 英文），后段是 EXCEPTIONS（英文, 中文）；用是否含 ASCII 判断
for a, b in kw:
    if re.fullmatch(r'[A-Za-z_ ]+', a) and not re.fullmatch(r'[A-Za-z_ ]+', b):
        add('异常', b, a, '内建异常')
    elif re.fullmatch(r'[A-Za-z_ ]+', b) and not re.fullmatch(r'[A-Za-z_ ]+', a):
        if a.startswith('__'):
            add('特殊名', a, b, '双下划线名字')
        else:
            add('关键字', a, b, '语言关键字')

# 标准库与内建：源码/*.rs 的 .func("中文", "英文", f)
for name in sorted(os.listdir(SRC)):
    if not name.endswith('.rs'):
        continue
    p = os.path.join(SRC, name)
    txt = read(p)
    if name == 'stdlib.rs':
        # 记录模块上下文：最近的 build_xxx / "xxx" 模块名
        for m in re.finditer(r'\.func\("([^"]+)", "([^"]+)"', txt):
            add('标准库函数', m.group(1), m.group(2), '源码/stdlib.rs')
    else:
        for m in re.finditer(r'\.func\("([^"]+)", "([^"]+)"', txt):
            add('标准库函数', m.group(1), m.group(2), '源码/' + name)

# 内建函数：reg_func(&mut b, "中文", "英文", …)
b = read(os.path.join(SRC, 'builtins.rs')) + read(os.path.join(SRC, 'builtin_types.rs'))
for m in re.finditer(r'reg_func\(&mut b, "([^"]+)", "([^"]+)"', b):
    add('内建函数', m.group(1), m.group(2), '内建作用域')

# 方法：builtin_types.rs 里 ("中文", "英文", fn)，用最近的「—— 类型 ——」注释归类
bt = read(os.path.join(SRC, 'builtin_types.rs'))
cur_type = '内建方法'
for line in bt.split('\n'):
    cm = re.search(r'——\s*([^\s—]+)\s*——', line)
    if cm:
        cur_type = cm.group(1)
        continue
    mm = re.match(r'\s*\("([^"]+)", "([^"]+)", ', line)
    if mm and re.fullmatch(r'[A-Za-z_]+', mm.group(2)):
        add('方法·' + cur_type, mm.group(1), mm.group(2), '类型方法')

rows.sort(key=lambda r: (r[0], r[1]))
out = []
out.append('//! 名称对照表：源码名（中文）↔ 英文名（Python 参考）。')
out.append('//! 由 工具/生成对照表.py 自动生成，请勿手改。')
out.append('')
out.append('/// （分类, 中文名, 英文名, 说明）')
out.append('pub const 对照表: &[(&str, &str, &str, &str)] = &[')
for cat, zh, en, note in rows:
    out.append('    (%s, %s, %s, %s),' % (json.dumps(cat, ensure_ascii=False), json.dumps(zh, ensure_ascii=False), json.dumps(en, ensure_ascii=False), json.dumps(note, ensure_ascii=False)))
out.append('];')
out.append('')
out.append('/// 按分类计数。')
out.append('pub fn 分类计数() -> Vec<(String, usize)> {')
out.append('    let mut m: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();')
out.append('    for (cat, _, _, _) in 对照表 { *m.entry(cat).or_insert(0) += 1; }')
out.append('    m.into_iter().map(|(k, v)| (k.to_string(), v)).collect()')
out.append('}')

with io.open(os.path.join(SRC, '对照表.rs'), 'w', encoding='utf-8') as f:
    f.write('\n'.join(out))
print('rows', len(rows))
