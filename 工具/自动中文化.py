import io, os, re, sys, collections

# 自动把自有英文标识符改成中文。
# 规则：① 局部变量/参数按文件处理，目标中文名若在同文件已存在则跳过；
#       ② 结构体/枚举字段名跨文件统一改名（定义 + 所有使用点）；
#       ③ 跳过 Rust 宏调用（名字后面跟 '!'）与标准库 API。
ROOT = r'D:\8\源语言'; SRC = os.path.join(ROOT, '源码')

MAP = {
 'vm': '虚机', 'it': '迭代项', 'idx': '下标', 'src': '来源', 'parts': '片段',
 'part': '部分', 'piece': '块', 'pieces': '片段集', 'key': '键', 'keys': '键集', 'name': '名称',
 'names': '名称集', 'end': '结束', 'ends': '结束集', 'pat': '模式', 'data': '数据',
 'base': '基准', 'buf': '缓冲', 'cur': '当前', 'start': '起点', 'line': '行',
 'lines': '行集', 'body': '主体', 'result': '结果', 'res': '结果2', 'reg': '寄存器', 'regs': '寄存器集',
 'sep': '分隔符', 'inner': '内部', 'code': '代码', 'target': '目标', 'lst': '列表值', 'list': '列表项',
 'module': '模块', 'acc': '累加器', 'fields': '字段集', 'field': '字段', 'slot': '槽位', 'slots': '槽位集',
 'this': '自身', 'vals': '值集', 'val': '值项', 'at': '位置', 'pairs': '对组',
 'pair': '对', 'bv': '字节值', 'ch': '字符', 'raw': '原文',
 'count': '计数', 'table': '表', 'tables': '表集', 'rest': '其余', 'total': '合计', 'op': '操作',
 'width': '宽度', 'all': '全部', 'st': '状态', 'vt': '值类型', 'dir': '目录',
 'exe': '可执行文件', 'kw': '关键字', 'row': '行项', 'rows': '行集', 'exc': '异常', 'days': '天数',
 'subject': '主体文本', 'shown': '已显示', 'den': '分母', 'num': '分子', 'hit': '命中',
 'addr': '地址', 'sec': '秒', 'secs': '秒集', 'head': '头部', 'to': '终点', 'child': '子项',
 'item': '条目', 'items': '条目集', 'limit': '限制', 'cond': '条件', 'ctx': '上下文', 'text': '文本',
 'msg': '消息', 'err': '错误', 'tmp': '临时', 'pos': '位置2',
 'n': '数量', 'size': '大小', 'off': '偏移', 'step': '步长',
 'body': '主体', 'orelse': '否则分支', 'op': '操作', 'lower': '下界', 'upper': '上界',
 'is_async': '是异步', 'names': '名称集', 'end': '结束', 'depth': '深度', 'conv': '转换',
 'spec': '说明', 'attr': '属性', 'operand': '操作数', 'comparators': '比较器集', 'elt': '元素',
 'generators': '生成器集', 'targets': '目标集', 'annotation': '注解', 'module': '模块',
 'level': '层级', 'finalbody': '最终主体', 'exc': '异常', 'msg': '消息', 'subject': '主体文本',
 'cases': '分支集', 'left': '左侧', 'right': '右侧', 'index': '下标',
 'key': '键值', 'pat': '模式值', 'code': '代码值', 'lst': '列表值2', 'src': '来源值',
 'line': '行号', 'result': '结果值', 'slot': '槽位值', 'addr': '地址值', 'at': '位置值',
 'buf': '缓冲区', 'digits': '数字集', 'keep': '保留值', 'bases': '基类集', 'dst': '目标缓冲',
 'order': '顺序值', 'factory': '工厂值', 'has': '已有值', 'sec': '秒值', 'err': '错误值',
 'exe': '可执行路径', 'handle': '句柄', 'shape': '形状', 'borrowed': '借用值', 'ok': '成功值',
 'sign': '符号值', 'ty': '类型值', 'pad': '填充值', 'done': '完成值', 'mro': '方法序',
 'hex': '十六进制值', 'rel': '相对值', 'elem': '元素值', 'full': '完整值', 'back': '回退值',
 'meta': '元信息', 'tok': '记号值', 'elts': '元素集', 'va': '可变参数', 'cmd': '命令值',
 'waiters': '等待集', 'state': '状态值', 'type_t': '类型标记', 'lt': '小于值', 'seqs': '序列集',
 'cs': '字符集', 'fill': '填充字符', 'maxsplit': '最大分割数', 'child': '子节点值',
 'message': '消息值', 'rem': '余数', 'part': '片段值', 'ch': '字符值', 'group': '分组值',
 'hi': '高位值', 'item': '条目值', 'same': '相同值', 'stop': '停止值', 'sel': '选择器值',
 'after': '之后值', 'width': '宽度值', 'gi': '分组索引', 'alias': '别名值', 'saved': '已保存值',
 'sig': '签名值', 'ctx': '上下文值', 'code_idx': '代码下标', 'fin': '最终值', 'code_obj': '代码对象',
 'expr': '表达式值', 'argv': '参数集', 'jit': '即时值', 'me': '自身值', 'tail': '尾部值',
 'f': '函数值', 'set': '集合值2',
 'pel': '可执行头值', 'nbytes': '字节数', 'strides': '跨距集', 'split': '分割值',
 'scale': '比例值', 'coeff': '系数值', 'reverse': '反转值', 'keyed': '带键值',
 'negative': '负向值', 'owner': '拥有者', 'merged': '合并值', 'fc': '文件计数',
 'shift': '移位值', 'nm': '名称值', 'before': '之前值', 'filename': '文件名值',
 'argcount': '实参数', 'posonlyargcount': '仅位置实参数', 'kwonlyargcount': '仅关键字实参数',
 'argnames': '实参名称集', 'kwonlynames': '仅关键字名称集', 'varargname': '可变参数名',
 'kwargname': '关键字参数名', 'zh': '中文值', 'yday': '年内第几天', 'ti': '时间索引',
 'consumed': '已消耗', 'nxt': '下一项值', 'extra': '额外值', 'pred': '谓词值',
 'alts': '备选集', 'atom': '原子值', 'ranges': '范围集', 'case': '分支值',
 'et': '否则分支值', 'else_start': '否则起点', 'for_iter': '循环迭代值',
 'body_start': '主体起点', 'fl': '标记值', 'fails': '失败集', 'ok_end': '成功终点',
 'fail_label': '失败标签', 'stream': '流值', 'sched': '调度值', 'tb': '回溯值',
 'callee': '被调者', 'mname': '方法名值', 'kn': '已知数量', 're': '正则值',
 'stmts': '语句集', 'lit': '字面量值', 'segs': '段集', 'to_end': '到结尾值',
 'syms': '符号集值', 'rva': '相对虚拟地址', 'ent': '条目值2', 'dirs': '目录集',
 'task': '任务值', 'stride': '跨距值', 'le': '小于等于值', 'en': '英文值',
 'cn': '中文值2', 'coro': '协程值', 'best': '最优值', 'swap': '交换值',
 'nd': '数值维度', 'class': '类值', 'getter': '取值器', 'setter': '设值器',
 'tuple_type': '元组类型', 'sd': '标准差值', 'maxs': '最大值集', 'cut': '截断值',
 'prec': '精度值', 'padded': '已填充', 's2': '序列值2', 'mapping': '映射值2',
 'first': '首项', 'last': '末项', 'next': '下一项', 'prev': '上一项',
 'top': '栈顶', 'bottom': '栈底', 'depth': '深度值', 'level': '层级值', 'index': '下标2',
 'found': '已找到', 'out': '输出', 'input': '输入', 'mode': '模式2', 'kind': '种类2',
 'type': '类型2', 'id': '标识', 'ident': '标识2', 'tag': '标签', 'node': '节点',
 'nodes': '节点集', 'tree': '树', 'parent': '父节点', 'leaf': '叶节点',
 'stmt': '语句', 'expr': '表达式', 'ret': '返回值',
 'spec': '说明', 'fmt': '格式2', 'prefix': '前缀', 'suffix': '后缀', 'root': '根',
 'col': '列', 'sp': '空格', 'ws': '空白', 'nl': '换行', 'tab': '制表符', 'quote': '引号',
 'arg': '实参', 'param': '形参', 'other': '对方', 'lhs': '左侧', 'rhs': '右侧',
 'neg': '负值', 'zero': '零值', 'arr': '数组值', 'vec': '向量值',
 'obj': '对象值', 'inst': '实例值', 'cls': '类值', 'func': '函数值', 'args': '实参集',
 'kwargs': '关键字实参', 'opt': '选项', 'opts': '选项集', 'flag': '标志', 'flags': '标志集',
 'min': '最小值', 'max': '最大值', 'avg': '平均值', 'sum': '求和值', 'prod': '乘积值',
 'seq': '序列值', 'path': '路径', 'file': '文件', 'url': '网址', 'host': '主机', 'port': '端口2',
 'bits': '位集', 'bytes': '字节集', 'word': '词', 'words': '词集', 'token': '记号', 'tokens': '记号集',
 'lex': '词法', 'parse': '解析结果', 'frame': '帧值', 'pc': '程序计数器',
 'tbl': '表值', 'map': '映射值', 'set': '集合值', 'left': '左侧值', 'right': '右侧值',
 'val2': '值项4', 'loc': '位置3', 'src2': '来源2', 'def': '默认', 'default': '默认值',
 'opt2': '选项2', 'info': '信息', 'msg2': '消息2', 'err2': '错误2', 'buf2': '缓冲2',
}

RE_COMMENT = re.compile(r'//[^\n]*', re.M)
RE_STR_D = re.compile(r'"(?:\\.|[^"\\\n])*"')
RE_STR_S = re.compile(r"'(?:\\.|[^'\\\n])*'")
RE_LIFE = re.compile(r"'[A-Za-z_][A-Za-z0-9_]*")
STD = set('''self super crate let mut pub fn impl match if else for while loop return struct enum trait type const static use mod async await move dyn ref where unsafe extern true false
Some None Ok Err Vec String Rc RefCell HashMap HashSet Box Option Result usize u8 u32 u64 i64 i128 f32 f64 bool str char isize i8 i16 i32 u16
vec println print format write writeln panic assert dbg include_str include_bytes env std core alloc io fs path thread time collections process net sync mem ptr slice iter into from new fmt ops cmp hash error cell rc any num unicode
clone into_iter from_iter eq ne cmp partial_cmp hash ord partial_ord fmt default drop as_ref as_mut borrow borrow_mut deref deref_mut try_into unwrap unwrap_or unwrap_or_else expect map map_err ok_or ok_or_else
len is_empty push pop insert remove contains get get_mut iter iter_mut keys values entries clone_into to_owned to_string as_str as_slice as_mut split_at strip_prefix strip_suffix truncate retain resize extend extend_from_slice clear first last push_str write_str
finish build with_capacity capacity into_bytes into_inner send recv try_recv spawn join is_finished await take put get_or_insert_with get_or_insert_default min max next prev step advance nth send_oneshot
abs ceil floor trunc round sqrt powf powi exp ln log log2 log10 sin cos tan asin acos atan atan2 hypot radians degrees gcd lcm factorial isnan isinf isfinite signum copysign fmod frexp ldexp
to_f64 to_f32 to_i64 to_i32 to_u32 to_usize chars bytes lines char_indices clone_from
'''.split())

RE_LET = re.compile(r'\blet\s+(?:mut\s+)?([a-z_][a-z0-9_]*)')
RE_FOR = re.compile(r'\bfor\s+([a-z_][a-z0-9_]*)\s+in\b')
RE_CLOSURE = re.compile(r'\|([a-z_][a-z0-9_]*)\|')
RE_ARG = re.compile(r'\b([a-z_][a-z0-9_]*)\s*:\s*&?(?:mut\s+)?[A-Za-z_]')
RE_MACRO = re.compile(r'\b([a-z_][a-z0-9_]*)!')
ATTR = set('''cfg test allow warn deny forbid derive inline cold hot must_use deprecated repr
link no_mangle export_name doc path should_panic ignore bench track_caller feature
non_exhaustive crate'''.split())
RE_ATTR = re.compile(r'#\[\s*([a-z_][a-z0-9_]*)')

def scan(text):
    """一次扫描，标出注释 / 字符串 / 字符字面量 的区间（生命周期不算字面量）。"""
    spans = []
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == '/' and i + 1 < n and text[i + 1] == '/':
            j = text.find('\n', i)
            if j == -1:
                j = n
            spans.append((i, j))
            i = j
            continue
        if c == '"':
            j = i + 1
            while j < n:
                if text[j] == '\\':
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            spans.append((i, j))
            i = j
            continue
        if c == "'":
            m = re.match(r"'[A-Za-z_][A-Za-z0-9_]*", text[i:])
            if m and not (i + m.end() < n and text[i + m.end()] == "'"):
                i += m.end()          # 生命周期
                continue
            j = i + 1
            while j < n:
                if text[j] == '\\':
                    j += 2
                    continue
                if text[j] == "'":
                    j += 1
                    break
                j += 1
            spans.append((i, j))
            i = j
            continue
        i += 1
    return spans

def spans_of(text):
    return scan(text)

def mask_text(text):
    spans = scan(text)
    out = list(text)
    for a, b in spans:
        for k in range(a, b):
            out[k] = ' '
    return ''.join(out)

def apply_rename(text, old, new, skip_macro=True, skip_dot=False, skip_method=False):
    spans = spans_of(text)
    def lit(pos):
        return any(a <= pos < b for a, b in spans)
    pat = re.compile(r'(?<![\w\u4e00-\u9fff])' + re.escape(old) + r'(?![\w])')
    out = []; last = 0
    for m in pat.finditer(text):
        if lit(m.start()):
            continue
        if skip_macro and text[m.end():m.end()+1] == '!':
            continue
        if skip_dot and m.start() >= 1 and text[m.start()-1] == '.':
            # 范围运算符 .. 里的名字要改；其余「.名字」多半是方法调用，跳过
            if not (m.start() >= 2 and text[m.start()-2] == '.'):
                continue
        if skip_method and m.start() >= 1 and text[m.start()-1] == '.' and text[m.end():m.end()+1] == '(':
            continue
        if m.start() >= 2 and text[m.start()-2:m.start()] == '::':
            continue
        if m.start() >= 1 and text[m.start()-1] == ':':
            continue
        out.append(text[last:m.start()])
        out.append(m.group(0).replace(old, new))
        last = m.end()
    out.append(text[last:])
    return ''.join(out)

def plain_text(raw):
    t = mask_text(raw)
    return t

# —— 收集结构体/枚举字段名（跨文件共享，必须统一改） ——
RE_FIELD = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?([a-z_][a-z0-9_]*)\s*:')
field_names = collections.Counter()
files = []
for dp, _, fs in os.walk(SRC):
    for f in sorted(fs):
        if f.endswith('.rs'):
            p = os.path.join(dp, f)
            files.append(p)
            raw = io.open(p, encoding='utf-8').read()
            in_struct = False
            for line in raw.split('\n'):
                if re.match(r'\s*(pub\s+)?(struct|enum)\s+\w', line):
                    in_struct = True; continue
                if in_struct:
                    if line.strip() == '}':
                        in_struct = False; continue
                    m = RE_FIELD.match(line)
                    if m:
                        field_names[m.group(1)] += 1

mode = sys.argv[1] if len(sys.argv) > 1 else 'local'
if mode == 'local':
    for p in files:
        raw = io.open(p, encoding='utf-8').read()
        plain = plain_text(raw)
        names = set()
        for rx in (RE_LET, RE_FOR, RE_CLOSURE, RE_ARG):
            for m in rx.finditer(plain):
                names.add(m.group(1))
        macros = set(m.group(1) for m in RE_MACRO.finditer(plain))
        cand = [n for n in names if n not in STD and n not in macros and n in MAP and len(n) >= 2 and n not in field_names]
        # 内联格式捕获：字符串里出现 {名字} 时不改名（否则 format!("{raw}") 失效）
        inline = set()
        for m in RE_STR_D.finditer(plain_text(raw)):
            for cap in re.finditer(r'\{([a-z_][a-z0-9_]*)\}', m.group(0)):
                inline.add(cap.group(1))
        cand = [n for n in cand if n not in inline]
        attrs = set(m.group(1) for m in RE_ATTR.finditer(plain))
        cand = [n for n in cand if n not in attrs]
        ok = []
        for n in sorted(cand, key=lambda x: -len(x)):
            base = MAP[n]
            zh = base
            k = 2
            while re.search(r'(?<![\w\u4e00-\u9fff])' + re.escape(zh) + r'(?![\w])', plain):
                zh = base + str(k)
                k += 1
                if k > 99:
                    break
            if k > 99:
                continue
            ok.append((n, zh))
        if not ok:
            continue
        s = raw
        for n, zh in ok:
            s = apply_rename(s, n, zh, skip_dot=True)
        if s != raw:
            io.open(p, 'w', encoding='utf-8', newline='').write(s)
            print('  ', os.path.relpath(p, ROOT), len(ok))
elif mode == 'field':
    name = sys.argv[2]
    zh = MAP[name]
    for p in files:
        raw = io.open(p, encoding='utf-8').read()
        s = apply_rename(raw, name, zh, skip_macro=True, skip_dot=False, skip_method=True)
        if s != raw:
            io.open(p, 'w', encoding='utf-8', newline='').write(s)
    print('field renamed', name, '->', zh)
elif mode == 'list':
    print('英文结构字段：')
    for n, c in field_names.most_common():
        if n not in STD:
            print('  ', n, c, '->', MAP.get(n, '(无映射)'))
