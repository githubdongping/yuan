class 动物:
    def __init__(self, 名):
        self.名 = 名
    def 叫(self):
        return "……"
    def 自我介绍(self):
        return self.叫() + "，我是" + self.名

class 狗(动物):
    def 叫(self):
        return "汪汪"
    def 自我介绍(self):
        return super().自我介绍() + "（狗）"

print(狗("大黄").自我介绍())
print(动物("某某").自我介绍())

class 圆:
    def __init__(self, 半径):
        self._半径 = 半径
    def 取直径(self):
        return self._半径 * 2
    def 取面积(self):
        return 3 * self._半径 * self._半径
    直径 = property(取直径)
    面积 = property(取面积)

r = 圆(5)
print(r.直径, r.面积)

class 温度:
    def __init__(self):
        self._摄 = 0
    def 取摄(self):
        return self._摄
    def 设摄(self, 值):
        self._摄 = 值
    摄氏 = property(取摄, 设摄)

t = 温度()
t.摄氏 = 100
print(t.摄氏)

class 工厂:
    次数 = 0
    def __init__(self, 号):
        self.号 = 号
        工厂.次数 = 工厂.次数 + 1
    def 造(cls, 号):
        return cls(号)
    def 相加(a, b):
        return a + b
    造 = classmethod(造)
    相加 = staticmethod(相加)

print(工厂.造(7).号)
print(工厂.相加(3, 4))
a = 工厂.造(1)
b = 工厂.造(2)
print(工厂.次数)

class 点:
    __slots__ = ["横", "纵"]
    def __init__(self, 横, 纵):
        self.横 = 横
        self.纵 = 纵
    def 到原点平方(self):
        return self.横 * self.横 + self.纵 * self.纵

p = 点(3, 4)
print(p.横, p.纵, p.到原点平方())
try:
    p.高 = 1
    print("不该走到这里")
except AttributeError:
    print("slots 拦住了新增字段")
