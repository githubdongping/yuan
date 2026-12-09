# 模糊测试：用随机小程序检查解释器鲁棒性。
#   python 工具\模糊测试.py [用例数]
# 判定：解释器只允许「退出码 0（正常）」或「退出码 1（中文错误信息）」；
# 出现 panic、访问冲突（Windows 上是 -1073741819）、卡死都算失败。
import random, subprocess, io, os, sys, shutil

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(根, "工具"))
from 平台 import 可执行  # noqa: E402

EXE = 可执行(根)
if not os.path.exists(EXE):
    print("缺少 target/release/源语言%s，请先 cargo build --release" % __import__("平台").后缀)
    sys.exit(2)

用例数 = int(sys.argv[1]) if len(sys.argv) > 1 else 300
random.seed(20261207)

值样本 = ['1', '-2', '0', '3.5', '"文本"', '""', '[1, 2]', '[]', '{}', '{1, 2}',
         '(1, 2)', '空值', '真', '范围(3)', '字节串("ab")', '2j', '分数(1, 2)',
         '十进制("1.5")', '冻结集合({1})']
运算 = ['+', '-', '*', '/', '//', '%', '**', '==', '!=', '<', '<=', '>', '>=',
        '&', '|', '^', '<<', '>>', '在', '是']
方法 = ['添加', '弹出', '清空', '索引', '计数', '获取', '键视图', '分割', '替换',
        '转小写', '补零', '编码', '解码', '排序', '反转', '复制', '更新', '设置默认',
        '交集更新', '对称差集更新']

模板 = [
    lambda: f'打印({random.choice(值样本)} {random.choice(运算)} {random.choice(值样本)})',
    lambda: f'打印({random.choice(值样本)}[{random.randrange(-4, 5)}])',
    lambda: f'打印({random.choice(值样本)}[{random.randrange(-3, 3)}:{random.randrange(-3, 3)}])',
    lambda: f'打印({random.choice(值样本)}.{random.choice(方法)}())',
    lambda: f'打印({random.choice(值样本)}.{random.choice(方法)}({random.choice(值样本)}))',
    lambda: '尝试:\n    打印({0} {1} {2})\n捕获 异常:\n    打印("捕获")'.format(
        random.choice(值样本), random.choice(运算), random.choice(值样本)),
    lambda: '循环 x 在 {0}:\n    打印(x)'.format(random.choice(值样本)),
    lambda: '尝试:\n    打印(1 / 0)\n最终:\n    打印("最终")',
    lambda: '函数 = 匿名 a, b=2: a + b\n打印(函数({0}))'.format(random.choice(值样本)),
    lambda: '''类 甲:
    定义 __初始化__(自身, 值):
        自身.值 = 值
    定义 加倍(自身):
        返回 自身.值 * 2
打印(甲({0}).加倍())'''.format(random.choice(值样本)),
    lambda: '打印([x * 2 循环 x 在 {0}])'.format(random.choice(值样本)),
    lambda: '匹配 {0}:\n    为 [a, *其余]:\n        打印(a)\n    为 _:\n        打印("其它")'.format(
        random.choice(值样本)),
    lambda: '''定义 生成():
    让出 1
    让出 2
打印(列表(生成()))''',
    lambda: '打印(求值("{0}"))'.format(random.choice(值样本)),
    lambda: '删除 {0}'.format(random.choice(值样本)),
]

def 跑(工作目录, 代码):
    p = os.path.join(工作目录, "用例.y")
    io.open(p, "w", encoding="utf-8").write(代码 + "\n")
    try:
        r = subprocess.run([EXE, p], capture_output=True, timeout=6)
        return r.returncode, r.stderr.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return "超时", ""

崩溃 = []
工作目录 = os.path.join(根, "_临时_fuzz")
shutil.rmtree(工作目录, ignore_errors=True)
os.makedirs(工作目录, exist_ok=True)
try:
    for 序号 in range(用例数):
        if 序号 % 50 == 0:
            print(f"  …已跑 {序号} 个", flush=True)
        代码 = random.choice(模板)()
        码, 误 = 跑(工作目录, 代码)
        if 码 == "超时":
            崩溃.append((代码, "超时", ""))
        elif not isinstance(码, int) or 码 not in (0, 1):
            崩溃.append((代码, 码, 误.strip().splitlines()[-1] if 误.strip() else ""))
finally:
    shutil.rmtree(工作目录, ignore_errors=True)

print(f"模糊测试：{用例数} 个随机程序，异常 {len(崩溃)} 个")
for 代码, 码, 尾 in 崩溃[:10]:
    print("----")
    print(代码)
    print(f"退出码={码} 末行={尾}")
sys.exit(0 if not 崩溃 else 1)
