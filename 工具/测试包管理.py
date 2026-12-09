# -*- coding: utf-8 -*-
"""源包管理端到端冒烟：用真实可执行文件跑 `安装|列表|冻结|锁定|卸载`，并验证装好的源包能被 `导入`。

用法：
    python 工具/测试包管理.py
退出码：0 全部通过；1 有失败；2 跳过（没有 release 可执行文件）。
"""

import io
import os
import shutil
import subprocess
import sys

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
临时 = os.path.join(根, "工具", ".包测试")


def 找解释器():
    """跑 .y 脚本要用 `源语言`。"""
    for 名 in ("源语言.exe", "源语言"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            return 路
    return None


def 找可执行():
    """优先用独立的 `源包`；没有就退回 `源语言`（走 `源语言 包 …` 子命令）。"""
    for 名 in ("源包.exe", "源包", "源语言.exe", "源语言"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            return 路
    return None


def 找库程序():
    """`源包库`：仓库那一侧（起线上服务、建索引），是独立可执行文件。"""
    for 名 in ("源包库.exe", "源包库"):
        路 = os.path.join(根, "target", "release", 名)
        if os.path.exists(路):
            return 路
    return None


def 是独立源包(exe):
    return os.path.basename(exe).startswith("源包")


def 跑库(库, 参数, cwd, 环境):
    """跑 `源包库 <子命令> …`（不再往 `源包` 里塞 服务/索引）。"""
    r = subprocess.run([库] + list(参数), cwd=cwd, env=环境, capture_output=True, text=True)
    return r.returncode, (r.stdout or "") + (r.stderr or "")


def 写(路径, 文本):
    os.makedirs(os.path.dirname(路径), exist_ok=True)
    io.open(路径, "w", encoding="utf-8", newline="\n").write(文本)


def 跑(exe, 参数, cwd, 环境, 是包命令=True):
    参数 = list(参数)
    if not 是包命令:
        r = subprocess.run([exe] + 参数, cwd=cwd, env=环境, capture_output=True, text=True)
        return r.returncode, (r.stdout or "") + (r.stderr or "")
    if 是独立源包(exe):
        # `源包 安装 …`：去掉子命令名
        if 参数 and 参数[0] == "包":
            参数 = 参数[1:]
    elif not 参数 or 参数[0] != "包":
        # `源语言 包 安装 …`：补上子命令名
        参数 = ["包"] + 参数
    r = subprocess.run([exe] + 参数, cwd=cwd, env=环境, capture_output=True, text=True)
    return r.returncode, (r.stdout or "") + (r.stderr or "")


def 主():
    exe = 找可执行()
    解释器 = 找解释器()
    库 = 找库程序()
    if not exe or not 解释器 or not 库:
        print("[源包] 跳过：找不到 target/release/源包、源包库 或 源语言")
        return 2

    shutil.rmtree(临时, ignore_errors=True)
    os.makedirs(临时, exist_ok=True)
    来源 = os.path.join(临时, "来源", "问候")
    包根 = os.path.join(临时, "包根")
    项目 = os.path.join(临时, "项目")
    os.makedirs(项目, exist_ok=True)

    写(os.path.join(来源, "源包清单.json"),
       '{\n  "名称": "问候",\n  "版本": "1.2.0",\n  "入口": "__init__.y"\n}\n')
    写(os.path.join(来源, "__init__.y"), "值 = 42\n\n定义 加一(x):\n    返回 x + 1\n")
    写(os.path.join(项目, "用包.y"), "导入 问候\n打印(问候.值)\n打印(问候.加一(1))\n")

    环境 = dict(os.environ)
    环境["源包根"] = 包根

    检查 = []

    def 记(名, 条件, 说明=""):
        检查.append((名, 条件, 说明))

    码, 输出 = 跑(exe, ["包", "安装", 来源], 临时, 环境)
    记("安装", 码 == 0 and "问候" in 输出 and "安装根" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("列表", 码 == 0 and "问候 1.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(解释器, ["用包.y"], 项目, 环境, 是包命令=False)
    记("导入已安装包", 码 == 0 and "42" in 输出 and "2" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "冻结"], 项目, 环境)
    锁 = os.path.join(项目, "项目锁.json")
    记("冻结", 码 == 0 and os.path.exists(锁) and "问候" in io.open(锁, encoding="utf-8").read(),
       输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "锁定"], 项目, 环境)
    记("锁定一致", 码 == 0 and "一致" in 输出, 输出.strip()[:120])

    写(锁, '{ "锁版本": 1, "包": { "问候": "9.9.9" } }\n')
    码, 输出 = 跑(exe, ["包", "锁定"], 项目, 环境)
    记("锁定不一致要报错", 码 != 0, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "卸载", "问候"], 临时, 环境)
    记("卸载", 码 == 0 and "问候" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("卸载后列表为空", 码 == 0 and "问候" not in 输出, 输出.strip()[:120])

    码, 输出 = 跑(解释器, ["用包.y"], 项目, 环境, 是包命令=False)
    记("卸载后导入失败", 码 != 0, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "安装", os.path.join(临时, "不存在")], 临时, 环境)
    记("安装不存在的目录要报错", 码 != 0, 输出.strip()[:120])

    # ---- 版本约束 ----
    码, 输出 = 跑(exe, ["包", "安装", 来源, "^1.2"], 临时, 环境)
    记("版本约束满足可安装", 码 == 0 and "已安装 问候 1.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "安装", 来源, "^2.0"], 临时, 环境)
    记("版本约束不满足要报错", 码 != 0 and "不满足" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("约束失败后回滚", 码 == 0 and "问候" not in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "安装", 来源, "~1.2"], 临时, 环境)
    记("波浪约束可安装", 码 == 0 and "已安装" in 输出, 输出.strip()[:120])

    # ---- 发布清单（sha256）----
    发布目录 = os.path.join(临时, "发布")
    码, 输出 = 跑(exe, ["包", "发布", 来源, 发布目录], 临时, 环境)
    记("发布生成压缩包", 码 == 0 and "发布：" in 输出, 输出.strip()[-120:])

    清单路径 = os.path.join(发布目录, "发布.json")
    import json
    清单 = json.load(open(清单路径, encoding="utf-8")) if os.path.exists(清单路径) else {}
    记("发布清单字段齐全", 清单.get("名称") == "问候" and 清单.get("版本") == "1.2.0"
       and 清单.get("字节", 0) > 0 and len(清单.get("sha256", "")) == 64,
       str(清单)[:120])

    包路径 = os.path.join(发布目录, 清单.get("文件", ""))
    import hashlib
    记("清单 sha256 与文件一致",
       os.path.exists(包路径) and hashlib.sha256(open(包路径, "rb").read()).hexdigest() == 清单.get("sha256"),
       str(清单.get("sha256", ""))[:16])

    # ---- .yb（ZIP 存储格式）打包与安装 ----
    包文件 = os.path.join(临时, "问候.yb")
    码, 输出 = 跑(exe, ["包", "打包", 来源, 包文件], 临时, 环境)
    记("打包 .yb", 码 == 0 and os.path.exists(包文件) and "已打包" in 输出, 输出.strip()[:120])

    条目 = []
    合法 = False
    if os.path.exists(包文件):
        数据 = io.open(包文件, "rb").read()
        合法 = 数据[:2] == b"PK"
        try:
            import zipfile
            压缩 = zipfile.ZipFile(包文件)
            条目 = 压缩.namelist()
        except Exception:
            合法 = False
    记("压缩包是合法 ZIP", 合法 and "源包清单.json" in 条目, str(条目)[:120])

    码, 输出 = 跑(exe, ["包", "安装", 包文件], 临时, 环境)
    记("安装 .yb", 码 == 0 and "已安装 问候 1.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("列表含 .yb 安装的源包", 码 == 0 and "问候 1.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(解释器, ["用包.y"], 项目, 环境, 是包命令=False)
    记("导入 .yb 安装的源包", 码 == 0 and "42" in 输出 and "2" in 输出, 输出.strip()[:120])

    # ---- 源包清单权限声明（D4）----
    受限来源 = os.path.join(临时, "来源", "受限")
    写(os.path.join(受限来源, "源包清单.json"),
       '{\n  "名称": "受限",\n  "版本": "0.1.0",\n  "入口": "__init__.y",\n'
       '  "权限": ["文件读", "网络"]\n}\n')
    写(os.path.join(受限来源, "__init__.y"), "值 = 1\n")

    码, 输出 = 跑(exe, ["包", "安装", 受限来源], 临时, 环境)
    记("未授权包的权限被拒", 码 != 0 and "需要权限" in 输出, 输出.strip()[:160])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("被拒后不残留安装目录", "受限" not in 输出, 输出.strip()[:160])

    写(os.path.join(包根, "允许.txt"), "# 允许清单\n文件读\n")
    码, 输出 = 跑(exe, ["包", "安装", 受限来源], 临时, 环境)
    记("部分权限仍被拒", 码 != 0 and "网络" in 输出, 输出.strip()[:160])

    写(os.path.join(包根, "允许.txt"), "文件读\n网络\n")
    码, 输出 = 跑(exe, ["包", "安装", 受限来源], 临时, 环境)
    记("授权后可安装", 码 == 0 and "已安装 受限 0.1.0" in 输出, 输出.strip()[:160])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("列表显示权限", "受限 0.1.0 [权限: 文件读,网络]" in 输出, 输出.strip()[:160])

    码, 输出 = 跑(exe, ["包", "卸载", "受限"], 临时, 环境)
    记("权限包可卸载", 码 == 0 and "已卸载" in 输出, 输出.strip()[:120])

    坏包 = os.path.join(临时, "坏.yb")
    写(坏包, "不是 zip")
    码, 输出 = 跑(exe, ["包", "安装", 坏包], 临时, 环境)
    记("安装坏 .yb 要报错", 码 != 0, 输出.strip()[:120])

    # ---- 示例源包（汉字数字）：打包 → 安装 → 用装好的那份跑自测 ----
    示例源 = os.path.join(根, "示例", "源包", "汉字数字")
    示例包 = os.path.join(临时, "汉字数字-1.0.0.yb")
    码, 输出 = 跑(exe, ["包", "打包", 示例源, 示例包], 临时, 环境)
    记("示例源包能打包", 码 == 0 and os.path.exists(示例包), 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "安装", 示例包], 临时, 环境)
    记("示例源包能安装", 码 == 0 and "已安装 汉字数字 1.0.0" in 输出, 输出.strip()[:120])

    # 在没有源码的目录里跑，确保用的是装好的那一份。
    安装测试 = os.path.join(临时, "安装测试")
    os.makedirs(安装测试, exist_ok=True)
    shutil.copy(os.path.join(根, "示例", "源包", "汉字数字自测.y"),
                os.path.join(安装测试, "自测.y"))
    码, 输出 = 跑(解释器, ["自测.y"], 安装测试, 环境, 是包命令=False)
    记("装好的示例源包能导入并自测通过", 码 == 0 and "自测通过" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("列表含示例源包", 码 == 0 and "汉字数字 1.0.0" in 输出, 输出.strip()[:120])

    # ---- 依赖 + 仓库索引：装一个包时自动装依赖 ----
    仓库 = os.path.join(临时, "仓库")
    os.makedirs(仓库, exist_ok=True)
    环境["源包仓库"] = 仓库

    基础来源 = os.path.join(临时, "来源", "基础工具")
    写(os.path.join(基础来源, "源包清单.json"),
       '{\n  "名称": "基础工具",\n  "版本": "1.0.0",\n  "入口": "__init__.y"\n}\n')
    写(os.path.join(基础来源, "__init__.y"), "值 = 7\n")

    算数来源 = os.path.join(临时, "来源", "算数")
    写(os.path.join(算数来源, "源包清单.json"),
       '{\n  "名称": "算数",\n  "版本": "0.2.0",\n  "入口": "__init__.y",\n'
       '  "依赖": [{ "名称": "基础工具", "版本": "^1.0" }]\n}\n')
    写(os.path.join(算数来源, "__init__.y"), "值 = 8\n")

    码, 输出 = 跑(exe, ["包", "打包", 基础来源, os.path.join(仓库, "基础工具-1.0.0.yb")],
                  临时, 环境)
    记("打包基础工具到仓库", 码 == 0, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "打包", 算数来源, os.path.join(仓库, "算数-0.2.0.yb")],
                  临时, 环境)
    记("打包算数到仓库", 码 == 0, 输出.strip()[:120])

    码, 输出 = 跑库(库, ["索引", 仓库], 临时, 环境)
    索引路径 = os.path.join(仓库, "索引.json")
    记("建索引", 码 == 0 and os.path.exists(索引路径), 输出.strip()[:120])

    import json
    索引 = json.load(open(索引路径, encoding="utf-8")) if os.path.exists(索引路径) else {}
    记("索引含全部包", len(索引.get("包", [])) == 2, str(索引)[:120])

    码, 输出 = 跑(exe, ["包", "搜索", "算"], 临时, 环境)
    记("按名字搜索仓库", 码 == 0 and "算数 0.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "安装", "算数"], 临时, 环境)
    记("按名字安装并自动装依赖", 码 == 0 and "已安装 算数 0.2.0" in 输出, 输出.strip()[:120])

    码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
    记("依赖自动装上", "基础工具 1.0.0" in 输出 and "算数 0.2.0" in 输出, 输出.strip()[:160])
    记("列表显示依赖", "依赖: 基础工具 ^1.0" in 输出, 输出.strip()[:160])

    码, 输出 = 跑(exe, ["包", "依赖"], 临时, 环境)
    记("依赖体检", 码 == 0 and "算数" in 输出 and "基础工具" in 输出, 输出.strip()[:160])

    缺依赖来源 = os.path.join(临时, "来源", "缺依赖")
    写(os.path.join(缺依赖来源, "源包清单.json"),
       '{\n  "名称": "缺依赖",\n  "版本": "0.1.0",\n  "入口": "__init__.y",\n'
       '  "依赖": ["不存在的包"]\n}\n')
    写(os.path.join(缺依赖来源, "__init__.y"), "值 = 1\n")
    缺依赖包 = os.path.join(仓库, "缺依赖-0.1.0.yb")
    码, 输出 = 跑(exe, ["包", "打包", 缺依赖来源, 缺依赖包], 临时, 环境)
    记("打包缺依赖的包", 码 == 0, 输出.strip()[:120])
    码, 输出 = 跑库(库, ["索引", 仓库], 临时, 环境)
    码, 输出 = 跑(exe, ["包", "安装", 缺依赖包], 临时, 环境)
    记("缺依赖要报错", 码 != 0 and "缺少依赖" in 输出, 输出.strip()[:160])

    环甲来源 = os.path.join(临时, "来源", "环甲")
    环乙来源 = os.path.join(临时, "来源", "环乙")
    写(os.path.join(环甲来源, "源包清单.json"),
       '{\n  "名称": "环甲",\n  "版本": "1.0.0",\n  "入口": "__init__.y",\n'
       '  "依赖": ["环乙"]\n}\n')
    写(os.path.join(环甲来源, "__init__.y"), "值 = 1\n")
    写(os.path.join(环乙来源, "源包清单.json"),
       '{\n  "名称": "环乙",\n  "版本": "1.0.0",\n  "入口": "__init__.y",\n'
       '  "依赖": ["环甲"]\n}\n')
    写(os.path.join(环乙来源, "__init__.y"), "值 = 2\n")
    码, 输出 = 跑(exe, ["包", "打包", 环甲来源, os.path.join(仓库, "环甲-1.0.0.yb")],
                  临时, 环境)
    码, 输出 = 跑(exe, ["包", "打包", 环乙来源, os.path.join(仓库, "环乙-1.0.0.yb")],
                  临时, 环境)
    码, 输出 = 跑库(库, ["索引", 仓库], 临时, 环境)
    码, 输出 = 跑(exe, ["包", "安装", os.path.join(仓库, "环甲-1.0.0.yb")], 临时, 环境)
    记("依赖成环要报错", 码 != 0 and "成环" in 输出, 输出.strip()[:160])

    高要求来源 = os.path.join(临时, "来源", "高要求")
    写(os.path.join(高要求来源, "源包清单.json"),
       '{\n  "名称": "高要求",\n  "版本": "0.1.0",\n  "入口": "__init__.y",\n'
       '  "依赖": [{ "名称": "基础工具", "版本": "^2.0" }]\n}\n')
    写(os.path.join(高要求来源, "__init__.y"), "值 = 1\n")
    码, 输出 = 跑(exe, ["包", "打包", 高要求来源, os.path.join(仓库, "高要求-0.1.0.yb")],
                  临时, 环境)
    码, 输出 = 跑库(库, ["索引", 仓库], 临时, 环境)
    码, 输出 = 跑(exe, ["包", "安装", os.path.join(仓库, "高要求-0.1.0.yb")], 临时, 环境)
    记("依赖版本不符要报错", 码 != 0 and "版本不符" in 输出, 输出.strip()[:160])

    # ---- pip 风格命令 + 本机当线上仓库（走 http 索引安装）----
    import socket
    import time

    缓存 = os.path.join(临时, "缓存")
    配置目录 = os.path.join(临时, "配置")
    环境["源包缓存"] = 缓存
    环境["源包配置目录"] = 配置目录

    def 实际参数(参数):
        """独立 `源包` 直接用；`源语言` 要补 `包` 子命令。"""
        if 是独立源包(exe):
            return list(参数)
        return ["包"] + list(参数)

    def 本机IPv4():
        """取本机局域网地址（取不到返回 None）。"""
        try:
            探 = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            探.connect(("8.8.8.8", 80))
            地址 = 探.getsockname()[0]
            探.close()
            return 地址
        except OSError:
            return None

    def 端口已占(端口):
        """端口上已经有人在听（可能是别人的服务，也可能是上次没退干净的）。"""
        try:
            探 = socket.create_connection(("127.0.0.1", 端口), timeout=0.5)
            探.close()
            return True
        except OSError:
            return False

    def 起服务(端口, 绑定="127.0.0.1"):
        """用 `源包库 服务` 起线上仓库；返回 (进程, 是否就绪)。端口被占就返回 (None, False)。"""
        if 端口已占(端口):
            return None, False
        进程 = subprocess.Popen([库, "服务", 仓库, str(端口), 绑定],
                                cwd=临时, env=环境, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL)
        好了 = False
        for _ in range(100):
            try:
                探 = socket.create_connection(("127.0.0.1", 端口), timeout=0.5)
                探.close()
                好了 = True
                break
            except OSError:
                time.sleep(0.1)
        return 进程, 好了

    # 仓库那一侧已经搬走：`源包` 里的 服务/索引 只负责指路
    码, 输出 = 跑(exe, ["包", "服务", 仓库], 临时, 环境)
    记("源包 不再当服务器", 码 != 0 and "源包库" in 输出, 输出.strip()[:160])
    码, 输出 = 跑(exe, ["包", "索引", 仓库], 临时, 环境)
    记("源包 不再建索引", 码 != 0 and "源包库" in 输出, 输出.strip()[:160])

    # 英文短选项一律不认（命令与选项全中文）
    码, 输出 = 跑(exe, ["包", "安装", "算数", "-i", "http://127.0.0.1:1/simple"], 临时, 环境)
    记("英文短选项要报错", 码 != 0 and "不认识的选项" in 输出 and "索引地址" in 输出,
       输出.strip()[:160])

    探测 = socket.socket()
    探测.bind(("127.0.0.1", 0))
    服务端口 = 探测.getsockname()[1]
    探测.close()
    服务进程, 就绪 = 起服务(服务端口)
    记("线上仓库服务能启动", 就绪, "端口 %d" % 服务端口)
    索引地址 = "http://127.0.0.1:%d/simple" % 服务端口
    try:
        # 客户端本地仓库指到空目录，保证下面装的确实是从线上索引拉的
        空仓库 = os.path.join(临时, "空仓库")
        os.makedirs(空仓库, exist_ok=True)
        环境["源包仓库"] = 空仓库
        跑(exe, ["包", "卸载", "算数"], 临时, 环境)
        跑(exe, ["包", "卸载", "基础工具"], 临时, 环境)

        码, 输出 = 跑(exe, ["包", "安装", "算数", "索引地址", 索引地址], 临时, 环境)
        记("中文选项指定索引地址就能装", 码 == 0 and "已安装 算数 0.2.0" in 输出,
           输出.strip()[:160])
        记("回环地址不唠叨明文", "提示：索引地址是明文" not in 输出, 输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "列表"], 临时, 环境)
        记("线上安装把依赖也装上", "基础工具 1.0.0" in 输出 and "算数 0.2.0" in 输出,
           输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "版本", "算数", "索引地址", 索引地址], 临时, 环境)
        记("查索引里的版本", 码 == 0 and "0.2.0" in 输出, 输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "搜索", "算", "索引地址", 索引地址], 临时, 环境)
        记("搜线上索引", 码 == 0 and "算数 0.2.0" in 输出, 输出.strip()[:160])

        下到 = os.path.join(临时, "下载")
        码, 输出 = 跑(exe, ["包", "下载", "算数", "索引地址", 索引地址, "目录", 下到],
                      临时, 环境)
        记("只下载不安装", 码 == 0 and os.path.exists(os.path.join(下到, "算数-0.2.0.yb")),
           输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "缓存"], 临时, 环境)
        记("下载缓存里有包", 码 == 0 and "算数-0.2.0.yb" in 输出, 输出.strip()[:160])

        # 缓存目录建不出来时必须自动回退：缓存只是省一次下载，不该拦路
        阻塞 = os.path.join(临时, "阻塞")
        写(阻塞, "这里是个文件，不是目录\n")
        环境坏 = dict(环境)
        环境坏["源包缓存"] = os.path.join(阻塞, "缓存")
        下到2 = os.path.join(临时, "下载2")
        码, 输出 = 跑(exe, ["包", "下载", "算数", "索引地址", 索引地址, "目录", 下到2],
                      临时, 环境坏)
        记("缓存目录不可写要自动回退",
           码 == 0 and "提示：缓存目录" in 输出
           and os.path.exists(os.path.join(下到2, "算数-0.2.0.yb")), 输出.strip()[:200])

        # 明文 http 对非回环地址只提示一行、不拦路（局域网地址装一次）
        局域网 = 本机IPv4()
        if 局域网 and not 局域网.startswith("127."):
            探2 = socket.socket()
            探2.bind(("127.0.0.1", 0))
            局域网端口 = 探2.getsockname()[1]
            探2.close()
            局域网进程, 局域网就绪 = 起服务(局域网端口, "0.0.0.0")
            try:
                if 局域网就绪:
                    码, 输出 = 跑(exe, ["包", "安装", "算数", "索引地址",
                                      "http://%s:%d/simple" % (局域网, 局域网端口)],
                                 临时, 环境)
                    记("明文 http 只提示不拦路", "提示：索引地址是明文" in 输出,
                       输出.strip()[:200])
                    记("经局域网地址也能装", 码 == 0 and "已安装 算数 0.2.0" in 输出,
                       输出.strip()[:160])
                else:
                    print("[跳过] 局域网服务没起来，明文提示用例跳过")
            finally:
                局域网进程.terminate()
                try:
                    局域网进程.wait(timeout=5)
                except Exception:
                    局域网进程.kill()
        else:
            print("[跳过] 没有局域网地址，明文提示用例跳过")

        码, 输出 = 跑(exe, ["包", "详情", "算数"], 临时, 环境)
        记("看已装包详情", 码 == 0 and "算数" in 输出 and "基础工具" in 输出,
           输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "配置", "索引地址", 索引地址], 临时, 环境)
        记("写配置索引地址", 码 == 0 and "已设置" in 输出, 输出.strip()[:160])
        码, 输出 = 跑(exe, ["包", "配置", "信任主机", "127.0.0.1"], 临时, 环境)
        记("写配置信任主机", 码 == 0 and "已设置" in 输出, 输出.strip()[:160])
        码, 输出 = 跑(exe, ["包", "配置"], 临时, 环境)
        记("读配置", 码 == 0 and "索引地址" in 输出, 输出.strip()[:160])

        跑(exe, ["包", "卸载", "算数"], 临时, 环境)
        码, 输出 = 跑(exe, ["包", "安装", "算数"], 临时, 环境)
        记("用配置里的索引地址安装（不带选项）", 码 == 0 and "已安装 算数 0.2.0" in 输出,
           输出.strip()[:160])
        记("信任后不再唠叨明文 http", "明文" not in 输出, 输出.strip()[:160])

        码, 输出 = 跑(exe, ["包", "升级", "算数"], 临时, 环境)
        记("升级用配置里的索引", 码 == 0 and "算数" in 输出, 输出.strip()[:160])

        # 环境变量也能换地址（优先级：命令行 > 环境变量 > 配置 > 默认）
        跑(exe, ["包", "卸载", "算数"], 临时, 环境)
        环境变量地址 = dict(环境)
        os.makedirs(os.path.join(临时, "配置空"), exist_ok=True)
        环境变量地址["源包配置目录"] = os.path.join(临时, "配置空")
        环境变量地址["源包索引"] = 索引地址
        码, 输出 = 跑(exe, ["包", "安装", "算数"], 临时, 环境变量地址)
        记("环境变量 源包索引 能指定地址", 码 == 0 and "已安装 算数 0.2.0" in 输出,
           输出.strip()[:160])

        # 默认地址：什么也不配，端口 23543 上的服务就是默认目标
        默认端口 = 23543
        默认环境 = dict(环境)
        默认环境.pop("源包索引", None)
        os.makedirs(os.path.join(临时, "配置空2"), exist_ok=True)
        默认环境["源包配置目录"] = os.path.join(临时, "配置空2")
        默认进程, 默认就绪 = 起服务(默认端口)
        try:
            if 默认就绪:
                码, 输出 = 跑(exe, ["包", "配置"], 临时, 默认环境)
                记("默认索引地址露出 23543", 码 == 0 and "23543" in 输出, 输出.strip()[:160])
                跑(exe, ["包", "卸载", "算数"], 临时, 默认环境)
                码, 输出 = 跑(exe, ["包", "安装", "算数"], 临时, 默认环境)
                记("默认地址一句装成（不带任何选项）",
                   码 == 0 and "已安装 算数 0.2.0" in 输出, 输出.strip()[:160])
            else:
                print("[跳过] 端口 %d 被占用，默认地址用例跳过" % 默认端口)
        finally:
            if 默认进程 is not None:
                默认进程.terminate()
                try:
                    默认进程.wait(timeout=5)
                except Exception:
                    默认进程.kill()
    finally:
        服务进程.terminate()
        try:
            服务进程.wait(timeout=5)
        except Exception:
            服务进程.kill()

    失败 = [t for t in 检查 if not t[1]]
    for 名, _, 说明 in 失败:
        print("[失败] %s：%s" % (名, 说明))
    print("源包冒烟：通过 %d / %d" % (len(检查) - len(失败), len(检查)))
    shutil.rmtree(临时, ignore_errors=True)
    return 0 if not 失败 else 1


if __name__ == "__main__":
    sys.exit(主())
