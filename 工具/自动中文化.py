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
 'absolute': '绝对值',
 'ai': '别值',
 'align': '对齐值',
 'all_int': '全部整数',
 'all_num': '全部数值',
 'alt': '备选',
 'arg_tys': '实参类型集',
 'assigned': '已赋值',
 'assigns': '赋值集',
 'ast': '语法树',
 'auto': '自动值',
 'awaitable': '可等待值',
 'awaited': '已等待',
 'ba': '基础数组',
 'bb': '块集',
 'bind': '绑定',
 'bind_name': '绑定名称',
 'bind_slot': '绑定槽位',
 'blank': '空行',
 'blocks': '块集',
 'bm': '位图',
 'bool_type': '布尔类型',
 'btype': '基础类型',
 'buffer': '缓冲区',
 'by_en': '按英文值',
 'by_zh': '按中文值',
 'bytes_type': '字节集类型',
 'cache': '缓存',
 'cache_path': '缓存路径',
 'cacheable': '可缓存',
 'cached': '已缓存',
 'call_args': '调用实参集',
 'call_entry': '调用条目',
 'cand': '候选',
 'candidate': '候选值',
 'cc': '计数集',
 'cd': '代码段',
 'cd_offset': '代码段偏移',
 'cd_size': '代码段大小',
 'cellvars': '单元变量集',
 'central': '中央值',
 'changed': '已改变',
 'changes': '变更集',
 'chunk': '块值',
 'cj': '代码节',
 'ck': '检查值',
 'class_name': '类值名称',
 'cleared': '已清空',
 'cname': '类名值',
 'cnt': '计数',
 'collapsed': '已折叠',
 'cols': '列集',
 'comma': '逗号',
 'comment_len': '注释长度',
 'consts': '常量集',
 'cont': '继续值',
 'content': '内容',
 'context': '上下文',
 'converted': '已转换',
 'copied': '已复制',
 'counter': '计数器',
 'cp': '复制值',
 'crc': '校验值',
 'csize': '常量大小',
 'cslot': '子槽位',
 'cwd': '当前目录',
 'data_off': '数据偏移',
 'data_start': '数据起点',
 'day': '日值',
 'deadline': '截止时间',
 'declared': '已声明',
 'decorators': '装饰器集',
 'defaults': '默认值集',
 'defaults_v': '默认值集值项',
 'delay': '延迟值',
 'deleter': '删除器',
 'delim': '分隔符',
 'dflt': '默认值',
 'diags': '诊断集',
 'dict_items_type': '字典条目集类型',
 'dict_keys_type': '字典键集类型',
 'dict_slot': '字典槽位',
 'dict_type': '字典类型',
 'dict_value': '字典值',
 'dict_values_type': '字典值集类型',
 'digit': '数字',
 'dim': '维度',
 'dims': '维度集',
 'dir2': '目录值',
 'doe': '已判定',
 'dots': '点集',
 'doy': '年内第几天',
 'dropped': '已丢弃',
 'dst_dir': '目标缓冲目录',
 'dstart': '数据起点',
 'dstp': '目标指针',
 'e2': '第二值',
 'ed': '已编辑',
 'elapsed': '已用时',
 'elem_count': '元素数',
 'elems': '元素集',
 'end_j': '结束序号2',
 'end_jumps': '结束跳转集',
 'entry_idx': '条目下标',
 'eocd': '中央目录',
 'epilogue': '尾声值',
 'era': '纪元',
 'esc': '转义值',
 'exc_name': '异常名称',
 'exc_start': '异常起点',
 'exc_value': '异常值',
 'exception': '异常值',
 'expr_end': '表达式结束',
 'expr_src': '表达式来源',
 'expr_start': '表达式起点',
 'ext': '扩展值',
 'extra_kwargs': '额外值关键字实参集',
 'extra_len': '额外值长度',
 'field_list': '字段列表',
 'file_s': '文件集合值',
 'fillc': '填充字符值',
 'fired': '已触发',
 'firstlineno': '首行号',
 'fixups': '修补集',
 'flat': '扁平集',
 'flg': '标志值',
 'float_type': '浮点类型',
 'fname': '文件名',
 'fnum': '文件数',
 'frac': '分数值',
 'frames': '帧集',
 'freevars': '自由变量集',
 'from_b': '来自块',
 'func_s': '函数值集合值',
 'fx': '定界值',
 'generator_type': '生成器值类型',
 'gens': '生成器集',
 'globals': '全局表',
 'got': '已获得',
 'h0': '头零',
 'h1': '头一',
 'h12': '头十二',
 'h2': '头二',
 'handler': '处理',
 'handler_end_jumps': '处理结束跳转集',
 'handler_idx': '处理下标',
 'has_star': '已有值星号值',
 'hbody': '头体',
 'hdr': '头',
 'head_end': '头结束',
 'height': '高度值',
 'hexdigits': '十六进制数字',
 'hi_n': '高值数量',
 'hit_func': '命中值函数值',
 'hook': '钩子',
 'in_tail': '在尾部',
 'indent': '缩进',
 'inside': '内部值',
 'instr': '指令',
 'instrs': '指令集',
 'insts': '实例集',
 'int_type': '整数类型',
 'interactive': '交互式',
 'inv': '逆序值',
 'ip': '地址端口',
 'isinst': '是实例',
 'items_v': '条目集值项',
 'j2': '下标2',
 'jump': '跳转',
 'keepends': '保留结尾',
 'keyof': '键函数',
 'kinds': '种类集',
 'kk': '键数',
 'known': '已知集',
 'ks': '键集',
 'kt': '键类型',
 'kv': '键值',
 'kw_names': '关键字名称集',
 'kwd_attrs': '关键字属性集',
 'kwdefault_names': '关键字默认名称集',
 'kwdefaults': '关键字默认集',
 'kwdefaults_v': '关键字默认集值项',
 'kwnames': '关键字名集',
 'kwnames_v': '关键字名集值项',
 'kws': '关键字集',
 'kwvals': '关键字值集',
 'label': '标签',
 'layer': '层值',
 'lc': '小写值',
 'leap': '跨年值',
 'letters': '字母集',
 'levels': '层级集',
 'lextra_len': '剩余长度长度',
 'list_slot': '列表槽位',
 'list_type': '列表类型',
 'listener': '监听器',
 'lists': '列表集',
 'lname_len': '逻辑名长度',
 'lo': '低值',
 'lo_n': '低值数量',
 'local_off': '局部表偏移',
 'locals_len': '局部表长度',
 'low': '低值',
 'lp': '低位指针',
 'lx': '低位值',
 'made': '已构造',
 'maj': '主值',
 'mant': '尾数',
 'mapped': '已映射',
 'matched_items': '已匹配条目集',
 'md': '中间值',
 'mean': '平均值',
 'method': '方法',
 'middle': '中间值',
 'min_indent': '最小值缩进',
 'mk': '构造值',
 'mo': '月值',
 'month': '月值',
 'months': '月份集',
 'mp': '映射值',
 'mro_names': '方法序名称集',
 'ms': '毫秒值',
 'my': '我的值',
 'name_end': '名称结束',
 'name_idx': '名称下标',
 'name_len': '名称长度',
 'name_of': '名称的',
 'name_start': '名称起点',
 'named': '具名值',
 'nanos': '纳秒值',
 'ncodes': '代码数',
 'nconsts': '常量数',
 'ndef': '定义数',
 'need': '需要',
 'needed': '已需要',
 'next_case': '下一项值分支值',
 'ninstrs': '指令数',
 'nkw': '关键字数',
 'nkwdefaults': '关键字默认数',
 'no': '无值',
 'none_type': '无值类型',
 'normal': '常规值',
 'normal_defaults': '常规值默认值集',
 'normalized': '已规范',
 'now': '现在值',
 'np': '新指针',
 'npos': '无位置',
 'ns': '命名空间',
 'numeric': '数值值',
 'obj_type': '对象类型',
 'object_type': '对象值类型',
 'octdigits': '八进制数字',
 'offset': '偏移',
 'old': '旧值',
 'one': '一值2',
 'options': '选项集',
 'origin': '原始值',
 'ot': '其他值',
 'outer': '外部值',
 'over': '溢出值',
 'overflow': '溢出值',
 'package': '包',
 'params': '形参集',
 'payload': '负载',
 'pd': '位置深度',
 'ph': '占位符',
 'pi': '位置索引',
 'pid': '进程号',
 'pkg': '包值',
 'pkg_old': '包值旧值',
 'placeholder': '占位符值',
 'plus': '加号值',
 'pname': '父名',
 'pool': '池值',
 'pops': '弹出集',
 'port_val': '端口值',
 'pos_map': '位置映射',
 'positionals': '仅位置实参集',
 'profile_started': '性能已开始',
 'prog': '程序值',
 'prompt': '提示值',
 'property_type': '属性值类型',
 'ps': '位置集合',
 'ps1': '位置一',
 'ps1_body': '位置一主体',
 'pt': '位置二',
 'pushed': '已压入',
 'qualname': '限定名',
 'quoted': '带引号',
 'ra': '剩余值',
 'radix': '进制',
 'range_type': '范围类型',
 'raw_name': '原文名称',
 'rb': '只读值',
 'rd': '读取值',
 're_src': '正则值来源',
 'ready': '就绪值',
 'remain': '剩余',
 'remains': '剩余集',
 'removed': '已移除',
 'rendered': '已渲染',
 'repl_chars': '替换值字符集',
 'report': '报告',
 'req': '请求值',
 'required': '必需值',
 'res_slot': '结果槽位',
 'rest_list': '其余列表',
 'rest_slot': '其余槽位',
 'results': '结果集',
 'root_s': '根值集合值',
 'roots': '根集',
 'rounded': '已舍入',
 'rt': '根类型',
 'run': '运行值',
 'rv': '根值2',
 's0': '序列零',
 's1': '序列一',
 's3': '序列三',
 'sa': '起始值',
 'save': '保存值',
 'sb': '字符串缓冲',
 'sc': '扫描值',
 'scope': '作用域',
 'se': '集合值',
 'seen': '已见',
 'seen_digit': '已见数字',
 'seen_star': '已见星号值',
 'seg': '段',
 'sent': '已发送',
 'set_type': '集合类型',
 'short': '短整值',
 'sign_prefix': '符号值前缀',
 'signed': '有符号',
 'skip_a': '跳过值',
 'skip_b': '跳过值块',
 'skipped': '已跳过',
 'slot_off': '槽位偏移',
 'sorted': '已排序',
 'span': '跨度',
 'spec_text': '说明文本',
 'specs': '说明集',
 'splits': '分割集',
 'sql': 'SQL语句',
 'src_bytes': '来源字节集',
 'srcp': '来源指针',
 'ss': '状态集值',
 'stamp': '时间戳',
 'star': '星号值',
 'star_at': '星号值位置值',
 'star_end': '星号值结束',
 'started_row': '已开始行项',
 'states': '状态集',
 'status': '状态值',
 'stem': '词干',
 'stopped': '已停止',
 'stored': '已存储',
 'str_type': '文本类型',
 'sub': '子串',
 'sub_hook': '子串钩子',
 'subj_slot': '主体值槽位',
 'submits': '提交集',
 'suspended': '已挂起',
 'sys': '系统值',
 't1': '临时一',
 't2': '临时二',
 'ta': '表值',
 'tail_len': '尾部长度',
 'taken': '已取出',
 'tasks': '任务集',
 'tb_entries': '回溯值条目集',
 'th': '表值2',
 'thin': '细值',
 'thrown': '已抛出',
 'timers': '定时器集',
 'title': '标题值',
 'tmpl': '模板',
 'to_else': '到否则值',
 'to_i': '到序号',
 'to_short': '到短整值',
 'toks': '记号集',
 'tol': '容差值',
 'trimmed': '已裁剪',
 'triple': '三重',
 'tup': '元组',
 'twice': '两倍值',
 'type_type': '类型类型',
 'tys': '类型集',
 'uc': '上界值',
 'varnames': '变量名集',
 'vb': '变参值',
 'version': '版本值',
 'victim': '牺牲值',
 'vs': '对比值',
 'wait': '等待值',
 'wd': '宽度值2',
 'wday': '星期几',
 'weeks': '周集',
 'whitespace': '空白集',
 'wide': '宽值',
 'window': '窗口值',
 'wlen': '宽长度',
 'wrapped': '已包裹',
 'wt': '宽类型',
 'xlen': '长度值',
 'year': '年值',
 'yes': '是值',
 'yoe': '年结束',
 'abs_p': '绝对值指针值',
 'actual': '实际值',
 'after_all': '之后值全部',
 'al': '对齐值',
 'ann': '注解集',
 'any_float': '任意值浮点',
 'as_f': '转为函数值',
 'as_float': '转为浮点',
 'ascii': 'ASCII值',
 'ax': '轴值',
 'b0': '块零',
 'b1': '块一',
 'b2': '块二',
 'base_depth': '基础值深度值',
 'base_group': '基础值分组值',
 'base_name': '基础值名称',
 'base_of': '基础值的',
 'base_types': '基础值类型集',
 'bases_tuple': '基类集元组',
 'bat': '批值',
 'bat_body': '批值主体',
 'best_key': '最优值键值',
 'big': '大端值',
 'bit_len': '位值长度',
 'bj': '块序号',
 'both_int': '两者值整数',
 'bt': '基础表',
 'builder': '构造器',
 'bytearray_type': '字节数组值类型',
 'c0': '计数零',
 'c1': '计数一',
 'c2': '计数二',
 'cands': '候选集',
 'check_addr': '检查值地址值',
 'climbed': '已回溯',
 'cm_func': '比较值函数值',
 'coff': 'COFF头',
 'complex_type': '复数值类型',
 'const_of': '常量值的',
 'ct': '常量表',
 'current': '当前值',
 'dec_slots': '十进制值槽位集',
 'decimal_type': '十进制值类型',
 'decimals': '十进制集',
 'diff': '差集值',
 'digest': '摘要值',
 'dis': '丢弃值',
 'dll_flags_at': '动态库值标志集位置值',
 'dt': '数据表',
 'dump': '导出值',
 'empty': '空值集',
 'ends_with_newline': '结束集使用值换行值',
 'eneg': '负指数',
 'enter': '进入值',
 'entered': '已进入',
 'ev': '求值结果',
 'exit_bound': '退出值边界值',
 'explicit_meta': '显式值元信息',
 'fa': '文件甲',
 'fast_done': '快速值完成值',
 'fb': '文件乙',
 'fi': '文件丙',
 'field_line': '字段行值',
 'filter': '过滤值',
 'filter_jumps': '过滤值跳转集',
 'fin_stack_base': '最终值栈值基础值',
 'final_block': '最终值块',
 'finally_handler_idx': '最终值处理下标',
 'first_len': '首值长度',
 'flush_long': '刷新值长值',
 'fr': '帧值',
 'fraction_type': '分数值类型',
 'frozen_set_type': '冻结值集合类型',
 'fslot': '文件槽位',
 'function_type': '函数集类型',
 'gen': '生成值',
 'guard_fail': '守卫值失败值',
 'handled': '已处理',
 'has_dq': '已有值双引号',
 'has_dstar': '已有值双星号',
 'has_except': '已有值捕获值',
 'has_finally': '已有值最终值',
 'has_fstring': '已有值格式化串',
 'has_sq': '已有值单引号',
 'header_limit': '头项限制值',
 'hh': '头二',
 'ids': '标识集',
 'im': '导入值',
 'im_part': '导入值片段',
 'imm_exit': '立即值退出值',
 'imm_print': '立即值打印值',
 'init': '初始值',
 'ins': '插入值',
 'iter_depth': '迭代值深度值',
 'iterator_type': '迭代器值类型',
 'k0': '键零',
 'k1': '键一',
 'k2': '键二',
 'keep_before': '保留值之前值',
 'key_fn': '键值函数',
 'kw_pairs': '关键字对组集',
 'last_end': '末值结束',
 'lazy': '惰性值',
 'less': '较少值',
 'line_len': '行值长度',
 'line_n': '行值数量',
 'little': '小端值',
 'looks_line': '外观值行值',
 'magic': '魔数值',
 'marked': '已标记',
 'memoryview_type': '内存视图值类型',
 'meta_kw': '元信息关键字',
 'mi': '成员索引',
 'module_ast': '模块值语法树',
 'module_globals': '模块值全局表',
 'module_type': '模块值类型',
 'name_pat': '名称模式值',
 'native_entry': '原生值条目',
 'new_it': '新值迭代值',
 'new_items': '新值条目集',
 'new_raw_size': '新值原文大小',
 'new_rva': '新值相对虚拟地址',
 'new_vsize': '新值虚拟大小',
 'newf': '新文件值',
 'object_t': '对象值临时值',
 'opt_eq': '选项值相等值',
 'out_row': '输出值行项',
 'parent_idx': '父值下标',
 'path_only': '路径仅值',
 'pel2': '可执行头值2',
 'pending_body': '待定值主体',
 'pending_fail': '待定值失败值',
 'positional': '位置实参集',
 'prev_alpha': '上一项值字母值',
 'prev_cased': '上一项值大小写值',
 'printable': '可打印',
 'profile_key': '性能键值',
 'raise_addr': '抛出值地址值',
 'real_port': '实际值端口',
 'recorded': '已记录',
 'rep': '重复值',
 'rest_clean': '其余清理值',
 'saved_loops': '已保存值循环集',
 'scripts_written': '脚本集已写入',
 'sec_dict': '秒值字典',
 'seen_cased': '已见大小写值',
 'seen_dot': '已见点值',
 'seen_slash': '已见斜杠值',
 'self_doc': '自身值文档',
 'self_doc_prefix': '自身值文档前缀',
 'sep_opt': '分隔符选项值',
 'space': '空格值',
 'stride0': '跨距零',
 'stub': '桩值',
 'stub_len': '桩值长度',
 'stuck': '卡住值',
 'table_end': '表值结束',
 'tc': '表值二',
 'timeout_ms': '超时值毫秒值',
 'to_finally': '到最终值',
 'to_top': '到栈顶值',
 'ts': '时间戳值',
 'is_class': '是否类值',
 'is_cm': '是否比较值',
 'is_continuation': '是否续行',
 'is_float': '是否浮点',
 'is_from': '是否来自',
 'is_gen': '是否生成值',
 'is_header': '是否头项',
 'is_word': '是否词值',
 'loop_ctx': '循环值上下文值',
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
