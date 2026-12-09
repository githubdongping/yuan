"""把一段日志压成**一条** `::error::` 注解。

GitHub 对同一作业里的注解数量有限制（多打几条，后面的会被丢掉），
所以在 CI 里不要用 `while read; do echo "::error::…"; done` 逐行打，
改成「读文件 → 折行 → 压成一条」。换行会被换成 `⏎`，方便在一行里看全。

用法：
    python 工具/CI注记.py <日志文件> <前缀> [字节数]

退出码永远是 0——它只负责把信息带出去，失败判定由工作流自己用 exit 1 做。
"""

import io
import sys


def 收():
    if len(sys.argv) < 3:
        print("用法：python 工具/CI注记.py <日志文件> <前缀> [字节数]")
        return
    路径 = sys.argv[1]
    前缀 = sys.argv[2]
    上限 = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
    try:
        文本 = io.open(路径, encoding="utf-8", errors="replace").read()
    except OSError as e:
        print("::error::%s 读不到日志 %s：%s" % (前缀, 路径, e))
        return
    文本 = 文本.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not 文本:
        print("::error::%s（日志为空：%s）" % (前缀, 路径))
        return
    if len(文本) > 上限:
        文本 = 文本[:上限] + "…"
    文本 = 文本.replace("\n", " ⏎ ")
    print("::error::%s %s" % (前缀, 文本))


if __name__ == "__main__":
    收()
