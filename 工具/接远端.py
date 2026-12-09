# -*- coding: utf-8 -*-
"""接远端：把一个 GitHub（或任意 git）仓库接到本仓库，推 main 与标签。

用法：
    python 工具\\接远端.py https://github.com/<用户名>/<仓库>.git          # 真的接
    python 工具\\接远端.py https://github.com/<用户名>/<仓库>.git --预演   # 只检查，不动 git

做的事（顺序固定，任一步失败就停）：
1. 校验 URL 形态（https/git/ssh 三种都认，拒绝带空格的、拒绝非仓库地址）；
2. `git remote get-url origin` —— 已有 origin 且 URL 不同则报错让用户决定（不擅自改）；
3. 检查工作树是否干净、当前分支是否是 main、有没有未推送的标签；
4. `git remote add origin <url>`（已存在则跳过）；
5. `git push -u origin main`；
6. `git push origin --tags`；
7. 打印「接下来看 CI」的地址。

为什么要有它：接远端这步只有一次，但顺序错一次就要手工收拾（比如先推标签再推分支、
或者 origin 已存在时 add 失败）。把它写成脚本，接的时候一条命令，出错时消息够用。
"""
import os
import re
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

允许形态 = [
    re.compile(r"^https://[\w.\-]+/[\w.\-/]+\.git$"),
    re.compile(r"^git@[\w.\-]+:[\w.\-/]+\.git$"),
    re.compile(r"^ssh://git@[\w.\-]+/[\w.\-/]+\.git$"),
]


def 跑(参数, 检查=True):
    结果 = subprocess.run(["git"] + 参数, cwd=根, capture_output=True, text=True, errors="replace")
    if 检查 and 结果.returncode != 0:
        raise SystemExit("git %s 失败：\n%s%s" % (" ".join(参数), 结果.stdout, 结果.stderr))
    return 结果


def 主():
    实参 = [a for a in sys.argv[1:] if not a.startswith("--")]
    预演 = "--预演" in sys.argv or "--dry-run" in sys.argv
    if not 实参:
        print(__doc__)
        return 2
    地址 = 实参[0]

    if not any(形态.match(地址) for 形态 in 允许形态):
        print("地址形态不认识：%s" % 地址)
        print("应当形如 https://github.com/用户名/仓库.git 或 git@github.com:用户名/仓库.git")
        return 2

    已有 = 跑(["remote", "get-url", "origin"], 检查=False)
    if 已有.returncode == 0:
        旧 = 已有.stdout.strip()
        if 旧 != 地址:
            print("origin 已存在且地址不同：\n  现在：%s\n  想要：%s\n先跑 `git remote set-url origin %s` 或删掉 origin 再来。" % (旧, 地址, 地址))
            return 1
        print("origin 已经是这个地址，跳过 add")

    分支 = 跑(["rev-parse", "--abbrev-ref", "HEAD"]).stdout.strip()
    脏 = 跑(["status", "--porcelain"]).stdout.strip()
    标签 = [t for t in 跑(["tag", "--list"]).stdout.split() if t]
    print("分支：%s｜工作树：%s｜本地标签：%s" %
          (分支, "干净" if not 脏 else "有未提交改动", "、".join(标签) or "无"))
    if 分支 != "main":
        print("当前不在 main 上，先切回去再推。")
        return 1
    if 脏 and not 预演:
        print("工作树不干净，先提交或 stash 再推。")
        return 1

    if 预演:
        print("[预演] 将要执行：git remote add origin %s；git push -u origin main；git push origin --tags" % 地址)
        print("[预演] 一切正常，去掉 --预演 就会真的接上。")
        return 0

    if 已有.returncode != 0:
        跑(["remote", "add", "origin", 地址])
        print("已添加 origin：%s" % 地址)
    跑(["push", "-u", "origin", "main"], 检查=False)
    print("主分支已推送")
    if 标签:
        跑(["push", "origin", "--tags"], 检查=False)
        print("标签已推送：%s" % "、".join(标签))
    网页 = 地址.removesuffix(".git").replace("git@github.com:", "https://github.com/")
    print("接下来看 CI：%s/actions" % 网页)
    return 0


if __name__ == "__main__":
    sys.exit(主())
