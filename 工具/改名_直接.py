import io, os, sys

# 用法: python _rep.py <文件相对路径> '旧串=新串,...'（直接字符串替换，不做边界判断）
p = os.path.join(r'D:\8\源语言', sys.argv[1])
pairs = [kv.split('=', 1) for kv in sys.argv[2].split(',') if kv]
s = io.open(p, encoding='utf-8').read()
orig = s
for old, new in pairs:
    s = s.replace(old, new)
if s != orig:
    io.open(p, 'w', encoding='utf-8', newline='').write(s)
    print('ok', sys.argv[1])
else:
    print('no change', sys.argv[1])
