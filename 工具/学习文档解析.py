# -*- coding: utf-8 -*-
"""学习文档工具：按行解析 ```源语言 代码块与紧跟的 ```输出 块。

两个脚本共用这份解析，避免正则跨代码块误匹配。
"""


def 切块(文本: str):
    """返回 [{"代码": str, "输出": list[str], "代码起": int, "输出起": int, "输出止": int}]。

    行号都是 split("\\n") 后的下标。没有紧跟 ```输出 的代码块不返回。
    """
    行们 = 文本.split("\n")
    结果 = []
    i = 0
    while i < len(行们):
        if 行们[i].strip() != "```源语言":
            i += 1
            continue
        代码起 = i
        j = i + 1
        代码行 = []
        while j < len(行们) and 行们[j].strip() != "```":
            代码行.append(行们[j])
            j += 1
        if j >= len(行们):
            break
        k = j + 1
        while k < len(行们) and 行们[k].strip() == "":
            k += 1
        if k < len(行们) and 行们[k].strip() in ("```输出", "```text"):
            m = k + 1
            输出行 = []
            while m < len(行们) and 行们[m].strip() != "```":
                输出行.append(行们[m])
                m += 1
            if m < len(行们):
                结果.append(
                    {
                        "代码": "\n".join(代码行) + "\n",
                        "输出": 输出行,
                        "代码起": 代码起,
                        "输出起": k,
                        "输出止": m,
                    }
                )
                i = m + 1
                continue
        i = j + 1
    return 结果
