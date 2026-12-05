import io, os, re, collections

ROOT = r'D:\8\源语言'; SRC = os.path.join(ROOT, '源码')
RE_COMMENT = re.compile(r'//[^\n]*', re.M)
RE_STR = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'', re.S)

# 标准库 trait 方法白名单
STD_TRAIT = set('''clone into_iter from_iter eq ne cmp partial_cmp hash ord partial_ord fmt default drop as_ref as_mut
borrow borrow_mut deref deref_mut try_into unwrap unwrap_or unwrap_or_else expect map map_err ok_or ok_or_else
len is_empty push pop insert remove contains get get_mut iter iter_mut keys values entries clone_into
to_owned to_string as_str as_slice as_ref as_mut split_at split_at_checked strip_prefix strip_suffix
truncate retain resize extend extend_from_slice clear first last push_str write_str
finish build build_with_capacity with_capacity capacity into_bytes into_inner
send recv try_recv spawn join is_finished await
take put get_mut_or_default with_mut with extend_ref
call_once_ref call_once_mut
get_or_insert_with get_or_insert_default
min max cmp
next prev step advance nth
send_oneshot
into_iter
from_iter
'''.split())

def strip(t):
    t = RE_COMMENT.sub(' ', t)
    t = RE_STR.sub('""', t)
    return t

fns = collections.Counter(); fnloc = {}
fields = collections.Counter(); fieldloc = {}
for dp, _, fs in os.walk(SRC):
    for f in fs:
        if not f.endswith('.rs'):
            continue
        p = os.path.join(dp, f)
        raw = io.open(p, encoding='utf-8', errors='replace').read()
        t = strip(raw)
        rel = os.path.relpath(p, ROOT)
        for i, line in enumerate(t.split('\n')):
            m = re.match(r'\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([a-z_][a-z0-9_]*)', line)
            if m:
                name = m.group(1)
                if name in STD_TRAIT:
                    continue
                fns[name] += 1; fnloc.setdefault(name, f'{rel}:{i+1}')
            # 结构体/枚举字段：行首缩进后 name: 形式
            m2 = re.match(r'\s{4}(?:pub(?:\([^)]*\))?\s+)?([a-z_][a-z0-9_]*)\s*:', line)
            if m2:
                name = m2.group(1)
                if name in STD_TRAIT:
                    continue
                fields[name] += 1; fieldloc.setdefault(name, f'{rel}:{i+1}')

print('=== 自有 fn（英文）', len(fns), '===')
for n, c in fns.most_common(60):
    print(f'  fn {n}  x{c}  {fnloc[n]}')
print('=== 字段（英文）', len(fields), '===')
for n, c in fields.most_common(60):
    print(f'  {n}  x{c}  {fieldloc[n]}')
