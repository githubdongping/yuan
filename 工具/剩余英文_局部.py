import io, os, re, collections

ROOT = r'D:\8\源语言'; SRC = os.path.join(ROOT, '源码')
RE_COMMENT = re.compile(r'//[^\n]*', re.M)
RE_STR_D = re.compile(r'"(?:\\.|[^"\\\n])*"')
RE_STR_S = re.compile(r"'(?:\\.|[^'\\\n])*'")
RE_LIFE = re.compile(r"'[A-Za-z_][A-Za-z0-9_]*")
STD = set('''self super crate let mut pub fn impl match if else for while loop return struct enum trait type const static use mod async await move dyn ref where unsafe extern true false
Some None Ok Err Vec String Rc RefCell HashMap HashSet Box Option Result usize u8 u32 u64 i64 i128 f32 f64 bool str char isize i8 i16 i32 u16
vec println print format write writeln panic assert dbg include_str include_bytes env
std core alloc io fs path thread time collections process net sync mem ptr slice iter into from new fmt ops cmp hash error cell rc any num unicode
Clone Copy Debug Default Eq PartialEq PartialOrd Ord Hash Send Sync Drop Fn FnMut FnOnce Iterator IntoIterator FromStr Display Error
as ref in of clone into_iter from_iter eq ne cmp partial_cmp hash ord partial_ord fmt default drop as_ref as_mut
borrow borrow_mut deref deref_mut try_into unwrap unwrap_or unwrap_or_else expect map map_err ok_or ok_or_else
len is_empty push pop insert remove contains get get_mut iter iter_mut keys values entries clone_into
to_owned to_string as_str as_slice as_mut split_at strip_prefix strip_suffix truncate retain resize extend extend_from_slice clear first last push_str write_str
finish build with_capacity capacity into_bytes into_inner send recv try_recv spawn join is_finished await take put
get_or_insert_with get_or_insert_default min max next prev step advance nth send_oneshot
abs ceil floor trunc round sqrt powf powi exp ln log log2 log10 sin cos tan asin acos atan atan2 hypot radians degrees
gcd lcm factorial isnan isinf isfinite signum copysign fmod frexp ldexp isnan
to_f64 to_f32 to_i64 to_i32 to_u32 to_usize to_string chars bytes lines char_indices
clone_from into_iter'''.split())

RE_LET = re.compile(r'\blet\s+(?:mut\s+)?([a-z_][a-z0-9_]*)')
RE_FNARG = re.compile(r'\b([a-z_][a-z0-9_]*)\s*:\s*&?mut\s')
RE_FOR = re.compile(r'\bfor\s+([a-z_][a-z0-9_]*)\s+in\b')
RE_CLOSURE = re.compile(r'\|([a-z_][a-z0-9_]*)\|')

counter = collections.Counter(); loc = {}
for dp, _, fs in os.walk(SRC):
    for f in fs:
        if not f.endswith('.rs'):
            continue
        p = os.path.join(dp, f)
        raw = io.open(p, encoding='utf-8', errors='replace').read()
        masked = RE_LIFE.sub(lambda m: 'L' * len(m.group(0)), raw)
        t = RE_COMMENT.sub(' ', masked)
        t = RE_STR_D.sub('""', t)
        t = RE_STR_S.sub("''", t)
        rel = os.path.relpath(p, ROOT)
        for i, line in enumerate(t.split('\n')):
            names = []
            for rx in (RE_LET, RE_FNARG, RE_FOR, RE_CLOSURE):
                for m in rx.finditer(line):
                    names.append(m.group(1))
            for nm in names:
                if nm in STD or len(nm) < 2:
                    continue
                counter[nm] += 1; loc.setdefault(nm, f'{rel}:{i+1}')

print('局部英文标识符种类', len(counter), '共', sum(counter.values()))
for n, c in counter.most_common(80):
    print(f'  {n}  x{c}  {loc[n]}')
