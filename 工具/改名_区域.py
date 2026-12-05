import io, os, re, sys

# 用法: python _ren3.py <文件相对路径> <起始标记> <结束标记> '旧名=新名,...'
p = os.path.join(r'D:\8\源语言', sys.argv[1])
start_mark, end_mark = sys.argv[2], sys.argv[3]
pairs = [kv.split('=') for kv in sys.argv[4].split(',') if kv]
s = io.open(p, encoding='utf-8').read()
i = s.find(start_mark)
j = s.find(end_mark, i + 1)
if i < 0 or j < 0:
    print('mark not found'); raise SystemExit(1)
head, body, tail = s[:i], s[i:j], s[j:]
for old, new in pairs:
    body = re.sub(r'(?<![\w\u4e00-\u9fff])' + re.escape(old) + r'(?![\w])', new, body)
io.open(p, 'w', encoding='utf-8', newline='').write(head + body + tail)
print('ok region', sys.argv[1])
