# 第 14 章 从 Python 过来：对照速查

这一章是给已经会 Python 的人准备的——把「想写 Python，但要用源语言」时的
每一处对应关系列全，配一张「容易踩的坑」。

## 14.1 关键字对照

| Python | 源语言 | Python | 源语言 |
| --- | --- | --- | --- |
| `def` | `定义` | `if` / `elif` / `else` | `如果` / `或如` / `否则` |
| `class` | `类` | `while` / `for` | `当` / `循环` |
| `return` | `返回` | `break` / `continue` | `跳出` / `继续` |
| `import` / `from` / `as` | `导入` / `从` / `作为` | `try` / `except` / `finally` | `尝试` / `捕获` / `最终` |
| `with` | `使用` | `raise` / `assert` | `抛出` / `断言` |
| `True` / `False` / `None` | `真` / `假` / `空值` | `and` / `or` / `not` | `与` / `或` / `非` |
| `in` / `not in` | `在` / `不在` | `is` / `is not` | `是` / `不是` |
| `lambda` | `匿名` | `yield` | `让出` |
| `pass` | `空语句` | `del` | `删除` |
| `global` / `nonlocal` | `全局` / `非局部` | `match` / `case` | `匹配` / `为` |
| `async` / `await` | `异步` / `等待` | `...`（省略号） | `省略` |

## 14.2 内建函数对照（常用部分）

| Python | 源语言 | 说明 |
| --- | --- | --- |
| `len` | `长度` | |
| `print` | `打印` | 支持 `分隔=` / `结束=` |
| `input` | `输入` | 可带 `提示=` |
| `int` / `float` / `str` / `bool` | `整数` / `浮点数` / `文本` / **`布尔值`** | 注意不是 `布尔` |
| `list` / `dict` / `set` / `tuple` | `列表` / `字典` / `集合` / `元组` | |
| `range` | `范围` | 支持 `起始=` / `停止=` / `步长=` |
| `abs` | `绝对值` | |
| `round` | `舍入` | 支持 `位数=` |
| `sorted` | `排序` | 支持 `键=` / `逆序=` |
| `reversed` | `反转` | 返回迭代器 |
| `enumerate` / `zip` / `map` / `filter` | `枚举` / `压缩` / `映射` / `过滤` | |
| `sum` / `max` / `min` | `求和` / `最大` / `最小` | 后两者支持 `键=` / `默认=` |
| `any` / `all` | `任意` / `全部` | |
| `type` / `isinstance` | `类型` / `是否实例` | |
| `getattr` / `setattr` / `hasattr` | `获取属性` / `设置属性` / `有属性` | |
| `dir` | `目录` | |
| `id` / `hash` | `标识` / `哈希` | |
| `chr` / `ord` | `字符` / `序号` | |
| `hex` / `bin` / `oct` | `十六进制文本` / `二进制文本` / `八进制文本` | |
| `divmod` / `pow` | `商余` / `幂` | |
| `iter` / `next` | `迭代` / `下一个` | |
| `open` | `打开` | |
| `exit` / `quit` | `退出` | |
| `repr` / `format` | `表示` / `格式` | |
| `object` / `property` / `staticmethod` / `classmethod` | `对象` / `属性` / `静态方法` / `类方法` | |
| `slice` | `切片` | |

## 14.3 异常对照（最常用的）

| Python | 源语言 | Python | 源语言 |
| --- | --- | --- | --- |
| `Exception` | `异常` | `TypeError` | `类型错误` |
| `ValueError` | `值错误` | `KeyError` | `键错误` |
| `IndexError` | `索引错误` | `NameError` | `名称错误` |
| `AttributeError` | `属性错误` | `ZeroDivisionError` | `除零错误` |
| `ImportError` / `ModuleNotFoundError` | `导入错误` / `模块未找到` | `FileNotFoundError` | `文件未找到错误` |
| `RuntimeError` | `运行错误` | `NotImplementedError` | `未实现错误` |
| `OSError` / `IOError` | `系统错误` | `AssertionError` | `断言失败` |
| `StopIteration` | `停止迭代` | `KeyboardInterrupt` | `键盘中断` |

> 抛异常时 `抛出 值错误("…")`；捕获时 `捕获 值错误 作为 错` 或 `捕获 (值错误, 类型错误) 作为 错`。

## 14.4 容器方法对照

| Python | 源语言 |
| --- | --- |
| `list.append` / `extend` / `insert` | `添加` / `扩展` / `插入` |
| `list.remove` / `pop` / `index` / `count` | `移除` / `弹出` / `索引` / `计数` |
| `list.sort` / `reverse` / `copy` / `clear` | `排序` / `反转` / `复制` / `清空` |
| `dict.get` / `update` / `pop` / `setdefault` | `获取` / `更新` / `弹出` / `设置默认` |
| `dict.keys` / `values` / `items` | `键视图()` / `值视图()` / **`项视图()`** |
| `set.add` / `discard` / `union` / `intersection` | `添加` / `丢弃` / `并集` / `交集` |
| `set.difference` / `symmetric_difference` | `差集` / `对称差集` |
| `set.issubset` / `issuperset` / `isdisjoint` | `是子集` / `是超集` / `是否无交集` |
| `str.strip` / `split` / `join` / `replace` | `去除空白` / `分割` / `拼接` / `替换` |
| `str.upper` / `lower` / `title` / `startswith` | `大写` / `小写` / `标题化` / `开始于` |
| `str.encode` / `bytes.decode` | `编码` / `解码` |

## 14.5 模块名对照（部分）

| Python | 源语言 | Python | 源语言 |
| --- | --- | --- | --- |
| `math` | `数学`（`开方` 不是 `平方根`） | `random` | `随机` |
| `json` | `数据交换` | `re` | `正则` |
| `os` / `os.path` | `系统` / `路径` | `sys` | `系统` |
| `collections` | `集合工具` | `itertools` | `迭代工具` |
| `datetime` / `time` | `日期` / `时间` | `statistics` | `统计` |
| `functools` | `函数工具` | `dataclasses` | `数据类` |
| `pathlib` | `路径库` | `shutil` | `文件工具` |
| `hashlib` | `哈希` | `base64` / `base64.b85` | `base64` / `base85` |
| `zlib` / `gzip` | `压缩编解码` | `difflib` | `差异比较` |
| `urllib` | `网络请求` | `unittest` | `单元测试` |

完整的模块清单见 `文档/标准库覆盖情况.md`，逐项名称见 `文档/库参考.md`。

## 14.6 五个最容易踩的坑

**坑 1：`not` 不是 `不是`**

`不是` 是 `is not`，逻辑取反用 `非`：

```源语言
甲 = 5
如果 非 甲 == 3:
    打印("甲 不是 3（逻辑取反用「非」）")
如果 甲 不是 空值:
    打印("「不是」是 is not")
```

```输出
甲 不是 3（逻辑取反用「非」）
「不是」是 is not
```

**坑 2：没有 `bool`，是 `布尔值`**

`布尔(真)` 会报「名字没有定义」，应该写 `布尔值(真)`。

**坑 3：字典取键值对是 `项视图()`**

`字典.项()` 会报 `属性错误: 字典 没有属性 “项”`，正确写法 `for k, v in 字典.项视图()`。

**坑 4：`路径.存在` 不存在**

判断文件是否存在用 `文件工具.存在(...)`（`shutil` 那套）；
`路径` 模块只有 `拼接 / 目录名 / 基名 / 主名 / 扩展名 / 绝对路径 / 是绝对 / 规范化`。

**坑 5：`@dataclass` 写法不同**

```源语言
从 数据类 导入 数据类

点 = 数据类("点", ["x", "y"])     # 不是 @数据类 装饰器
打印(点(3, 4))
```

```输出
点(x=3, y=4)
```

## 14.7 用翻译器批量改名

项目自带一个**机械改名**翻译器，能把 Python 源码里的关键字、内建函数、
模块名、方法名、异常名换成源语言写法（字符串、注释、用户自己的变量名不动）：

```
python 工具\翻译成源语言.py 你的脚本.py -o 脚本.y
```

它做的是「逐记号改名」，不保证复杂语法（装饰器、f-string 里的表达式等）
一次到位，但能把 90% 的样板代码转过来，剩下的手改即可。翻译器自己的
35 项断言由 `python 工具\测试翻译.py` 覆盖。

## 14.8 一页纸总结

| 主题 | 记法 |
| --- | --- |
| 缩进 | 与 Python 一样，用 4 个空格 |
| 语句结尾 | 不需要分号 |
| 注释 | `#` 单行，`"""…"""` 文档字符串 |
| 字符串 | 支持 f 字符串、`r""`、三引号、`%` 与 `.格式化()` |
| 布尔 | 真 / 假（不是 True / False） |
| 空值 | 空值（不是 None） |
| 类型名 | 整数 / 浮点数 / 文本 / 布尔值 / 列表 / 字典 / 集合 / 元组 |
| 逻辑 | 与 / 或 / 非（不是 and/or/not） |
| 身份 | 是 / 不是 |
| 成员 | 在 / 不在 |
