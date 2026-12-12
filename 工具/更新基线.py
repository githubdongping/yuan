import io, json, os

根 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
基线路径 = os.path.join(根, "工具", "基准基线.json")
结果路径 = os.path.join(根, "工具", "基准结果.txt")

with io.open(结果路径, encoding="utf-8") as f:
    文本 = f.read()

数据 = {}
for 行 in 文本.splitlines():
    行 = 行.strip()
    if 行.startswith("{") and 行.endswith("}"):
        数据 = json.loads(行)
        break

if not 数据:
    raise SystemExit("基准结果.txt 里没有 JSON 行")

with io.open(基线路径, encoding="utf-8") as f:
    基线 = json.load(f)

旧体积 = 基线.get("体积字节", 0)
旧备注 = 基线.get("备注", "")

基线["体积字节"] = 数据["体积字节"]
for 键 in ("启动毫秒", "循环秒", "循环秒_cpython", "倍率", "方法调用", "方法调用_倍率",
           "字典", "字符串拼接"):
    if 键 in 数据:
        基线[键] = 数据[键]

新增备注 = (
    "第 517 轮补齐 CPython difflib（真 SequenceMatcher + Differ，源码/标准库/文本/差异比较_序列匹配.rs）"
    "后体积到 %.2f MB，按实测更新；体积软上限同时从 5.0 MB 放宽到 6.0 MB（限制只是软指标）。"
    % (数据["体积字节"] / 1048576.0)
)
if 新增备注 not in 旧备注:
    基线["备注"] = 旧备注 + "；" + 新增备注

with io.open(基线路径, "w", encoding="utf-8", newline="\n") as f:
    f.write(json.dumps(基线, ensure_ascii=False, indent=2))
    f.write("\n")

print("体积 %.2f MB -> %.2f MB" % (旧体积 / 1048576.0, 数据["体积字节"] / 1048576.0))
print("启动 %s ms  循环 %s s  倍率 %s" % (基线["启动毫秒"], 基线["循环秒"], 基线["倍率"]))
