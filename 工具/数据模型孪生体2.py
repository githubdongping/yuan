class 元类(type):
    @classmethod
    def __prepare__(cls, 名, 基, **关键字):
        print("准备", 名, len(关键字))
        return {}
    def __new__(cls, 名, 基, 命名空间, **关键字):
        print("新建", 名, 关键字.get("标签", "无"))
        return super().__new__(cls, 名, 基, 命名空间, **关键字)
    def __init__(cls, 名, 基, 命名空间, **关键字):
        print("初始化", 名)
        super().__init__(名, 基, 命名空间)

记录 = []

class 基:
    def __init_subclass__(cls, 标签="无", **关键字):
        记录.append(cls.__name__ + "/" + 标签 + "/" + str(len(关键字)))
        super().__init_subclass__(**关键字)

class 甲(基, 标签="甲的标签", metaclass=元类):
    数 = 1

print("|".join(记录))
print(甲.数, 甲.__name__, type(甲) == 元类)

class 子(甲):
    pass
print("|".join(记录))

class 描述符:
    def __init__(self, 值):
        self.值 = 值
    def __set_name__(self, 属主, 名字):
        self.名 = 名字
        print("设置名称", 属主.__name__, 名字)
    def __get__(self, 对象, 属主=None):
        return self.值 + "@" + self.名

class 用描述符(基, metaclass=元类):
    字段 = 描述符("值")

print(用描述符.字段)
print(用描述符().__class__ == 用描述符)

动态 = type("动态", (基,), {"数": 7})
print(动态.数, 动态.__name__, 动态.__bases__[0].__name__)
