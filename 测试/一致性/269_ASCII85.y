导入 编码
打印(编码.ASCII85编码("".编码("utf-8")))
打印(编码.ASCII85编码("a".编码("utf-8")))
打印(编码.ASCII85编码("ab".编码("utf-8")))
打印(编码.ASCII85编码("abc".编码("utf-8")))
打印(编码.ASCII85编码("hello world".编码("utf-8")))
甲 = "你好 hello".编码("utf-8")
打印(编码.ASCII85解码(编码.ASCII85编码(甲)) == 甲)
打印(编码.ASCII85解码("z"))
