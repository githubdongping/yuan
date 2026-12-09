"""看 GitHub Actions 的运行结果：等最新一次跑完，再把每个作业的注解打出来。

用法：
    python 工具/查CI.py                 # 看最新一次运行，等它跑完
    python 工具/查CI.py --运行号 14      # 看指定的运行号
    python 工具/查CI.py --仓库 名字/仓库  --运行号 14

为什么不用网页：Actions 的日志接口要登录才能读（匿名返回 403），
但注解（`::error::`）可以匿名读，所以 CI 失败时把关键信息写成一条注解。
"""

import json
import sys
import time
import urllib.request

仓库 = "githubdongping/yuan"
运行号 = None
参数 = sys.argv[1:]
for i, 项 in enumerate(参数):
    if 项 == "--仓库" and i + 1 < len(参数):
        仓库 = 参数[i + 1]
    elif 项 == "--运行号" and i + 1 < len(参数):
        运行号 = int(参数[i + 1])


def 取(地址):
    请求 = urllib.request.Request(
        地址,
        headers={"User-Agent": "yuanyu-ci", "Accept": "application/vnd.github+json"},
    )
    with urllib.request.urlopen(请求, timeout=40) as 响应:
        return json.loads(响应.read().decode("utf-8"))


if 运行号 is None:
    列表 = 取(f"https://api.github.com/repos/{仓库}/actions/runs?per_page=1")
    运行 = 列表["workflow_runs"][0]
else:
    运行 = 取(f"https://api.github.com/repos/{仓库}/actions/runs/{运行号}")

编号 = 运行["id"]
print(f"运行 #{运行['run_number']} id={编号} 提交={运行['head_sha'][:8]} 状态={运行['status']}")

截止 = time.time() + 900
while 运行["status"] != "completed" and time.time() < 截止:
    time.sleep(20)
    运行 = 取(f"https://api.github.com/repos/{仓库}/actions/runs/{编号}")
    print(f"  …{运行['status']} / {运行.get('conclusion')}")
print(f"结论：{运行.get('conclusion')}")

for 作业 in 取(f"https://api.github.com/repos/{仓库}/actions/runs/{编号}/jobs")["jobs"]:
    标记 = "✅" if 作业["conclusion"] == "success" else ("❌" if 作业["conclusion"] else "…")
    print(f"{标记} {作业['name']}")
    注解 = 取(作业["check_run_url"] + "/annotations")
    for 条 in 注解[:6]:
        行 = (条.get("message") or "").replace("\n", " ⏎ ")
        print(f"   · {条.get('annotation_level')} {行[:900]}")
