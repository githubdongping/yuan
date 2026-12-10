# 与 Python 的差距（自动生成）

本文件由 `工具/对拍账本.py` 机械生成，请勿手改。

「缺口」= CPython 有这个能力，源语言还没有对应的**中文**API。
拼写不是问题：源语言只认中文名，缺口说的是**能力有没有**。

## 总览

| 类别 | 源语言 | CPython | 覆盖率 |
| --- | --- | --- | --- |
| 内建函数 | 68 | 80 | 85.0% |
| 异常类 | 69 | 71 | 91.5% |
| 方法·文本 | 49 | 47 | 100.0% |
| 方法·字节串 | 42 | 42 | 100.0% |
| 方法·字节数组 | 51 | 50 | 100.0% |
| 方法·列表 | 11 | 11 | 100.0% |
| 方法·字典 | 11 | 11 | 100.0% |
| 方法·集合 | 17 | 17 | 100.0% |
| 方法·冻结集合 | 8 | 8 | 100.0% |
| 方法·元组 | 2 | 2 | 100.0% |
| 方法·整数 | 15 | 11 | 100.0% |
| 方法·浮点数 | 10 | 7 | 100.0% |
| 方法·复数 | 3 | 3 | 100.0% |
| 方法·内存视图 | 8 | 18 | 44.4% |

## 内建函数缺口

`Ellipsis`、`NotImplemented`、`aiter`、`anext`、`breakpoint`、`compile`、`copyright`、`credits`、`help`、`iter`、`license`、`quit`

## 覆盖方式（全是中文名）

| CPython | 源语言 |
| --- | --- |
| `bool` | `（类型名）` |
| `bytearray` | `（类型名）` |
| `bytes` | `（类型名）` |
| `classmethod` | `类方法` |
| `complex` | `（类型名）` |
| `decimal` | `（类型名）` |
| `dict` | `（类型名）` |
| `float` | `（类型名）` |
| `fractions` | `（类型名）` |
| `frame` | `（类型名）` |
| `frozenset` | `（类型名）` |
| `function` | `（类型名）` |
| `int` | `（类型名）` |
| `list` | `（类型名）` |
| `memoryview` | `（类型名）` |
| `module` | `（类型名）` |
| `object` | `（类型名）` |
| `property` | `属性` |
| `set` | `（类型名）` |
| `slice` | `（类型名）` |
| `staticmethod` | `静态方法` |
| `str` | `（类型名）` |
| `traceback` | `（类型名）` |
| `tuple` | `（类型名）` |
| `type` | `（类型名）` |
| `True` | `真` |
| `False` | `假` |
| `None` | `空值` |

内建函数的缺口里，除上面列出的以外，CPython 那些英文名在源语言里都有中文对应：
名字解析先查中文表，查不到再在 `--兼容英文` 下查英文别名。


## 异常类缺口

`BufferError`、`EncodingWarning`、`EnvironmentError`、`IOError`、`PythonFinalizationError`、`WindowsError`

## 内建类型方法缺口


### 文本（`str`）

（无）

### 字节串（`bytes`）

（无）

### 字节数组（`bytearray`）

（无）

### 列表（`list`）

（无）

### 字典（`dict`）

（无）

### 集合（`set`）

（无）

### 冻结集合（`frozenset`）

（无）

### 元组（`tuple`）

（无）

### 整数（`int`）

（无）

### 浮点数（`float`）

（无）

### 复数（`complex`）

（无）

### 内存视图（`memoryview`）

`c_contiguous`、`contiguous`、`f_contiguous`、`ndim`、`obj`、`readonly`、`release`、`strides`、`suboffsets`、`toreadonly`
