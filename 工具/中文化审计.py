import io, os, re, collections

ROOT = r'D:\8\源语言'; SRC = os.path.join(ROOT, '源码')
WHITE = set('''self super crate let mut pub fn impl match if else for while loop return struct enum trait type const static use mod async await move dyn ref where unsafe extern true false
Some None Ok Err Vec String Rc RefCell HashMap HashSet Box Option Result usize u8 u32 u64 i64 i128 f32 f64 bool str char isize i8 i16 i32 u16
vec println print format write writeln panic assert dbg include_str include_bytes env
std core alloc io fs path thread time collections process net sync mem ptr slice iter into from new fmt ops cmp hash error cell rc any num unicode
Clone Copy Debug Default Eq PartialEq PartialOrd Ord Hash Send Sync Drop Fn FnMut FnOnce Iterator IntoIterator FromStr Display Error
as ref in of'''.split())

RE_COMMENT = re.compile(r'//[^\n]*|/\*.*?\*/', re.S)
RE_STR = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'', re.S)
RE_ID = re.compile(r'\b([a-z_][a-z0-9_]{2,})\b')

counter = collections.Counter(); loc = {}
for dp, _, fs in os.walk(SRC):
    for f in fs:
        if not f.endswith('.rs'):
            continue
        p = os.path.join(dp, f)
        t = io.open(p, encoding='utf-8', errors='replace').read()
        t = RE_COMMENT.sub(' ', t)
        t = RE_STR.sub('""', t)
        for i, line in enumerate(t.split('\n')):
            for m in RE_ID.finditer(line):
                name = m.group(1)
                if name in WHITE:
                    continue
                counter[name] += 1
                loc.setdefault(name, f'{os.path.relpath(p, ROOT)}:{i+1}')

lines = ['# 中文化审计报告', '',
         '本报告统计 `源码/` 中仍未中文化的英文标识符（已排除注释、字符串、Rust 关键字与常见标准库名）。', '',
         f'总计：**{len(counter)}** 个不同标识符，出现 **{sum(counter.values())}** 次。', '',
         '| 标识符 | 次数 | 示例位置 |', '| --- | --- | --- |']
for name, n in counter.most_common(80):
    lines.append(f'| `{name}` | {n} | {loc[name]} |')
lines.append('')
lines.append('说明：字段名优先按结构体逐个处理；枚举变体字段需要模式匹配感知的脚本；`clone/drop/into_iter` 等 trait 实现与标准库 API 保留英文。')

out = os.path.join(ROOT, '中文化审计报告.md')
io.open(out, 'w', encoding='utf-8', newline='').write('\n'.join(lines))
print('identifiers', len(counter), 'total', sum(counter.values()))
print('top:', counter.most_common(12))
