use super::*;

/// 导入查找器（对应 CPython 的 `sys.meta_path` 里的 finder）。
///
/// 查找器只负责「**从哪里来**」，不负责加载：找到后交回 [`导入来源`]，
/// 由虚拟机统一解析、编译、执行。这样插件、内建模块、目录查找器
/// 可以共用同一条加载流水线。
pub trait 导入查找器 {
    /// 找到模块来源就返回 `Some`，找不到返回 `None`。
    fn 查找(&mut self, 虚机: &mut 虚拟机, 名称: &str) -> Option<导入来源>;

    /// 查找器的名字（报错信息里用）。
    fn 名字(&self) -> &str;
}

/// 导入来源。
pub enum 导入来源 {
    /// 从磁盘文件加载：`(路径, 是否是包)`。
    文件(std::path::PathBuf, bool),
    /// 已经是现成的模块值（插件提供、内建模块等）。
    就绪(值),
}

/// 目录查找器：按 `脚本目录` 找 `<名字>.y` 或 `<名字>/__初始化__.y`
/// （兼容旧名 `__init__.y`）。
pub struct 目录查找器;

impl 导入查找器 for 目录查找器 {
    fn 查找(&mut self, 虚机: &mut 虚拟机, 名称: &str) -> Option<导入来源> {
        虚机
            .查找模块文件(名称)
            .map(|(路径, 是包)| 导入来源::文件(路径, 是包))
    }

    fn 名字(&self) -> &str {
        "目录查找器"
    }
}

/// 内建查找器：按名字从标准库的模块表构建（对应 CPython 的 `BuiltinImporter`）。
///
/// 模块在导入时才构建，启动时不再把几十个模块全建一遍。
pub struct 内建查找器;

impl 导入查找器 for 内建查找器 {
    fn 查找(&mut self, 虚机: &mut 虚拟机, 名称: &str) -> Option<导入来源> {
        let 模块 = crate::标准库::按名构建(名称)?;
        // 模块自带的异常类（`队列.空` / `正则.正则错误`）在这里补进模块字典：
        // 异常类住在解释器的登记表里，模块构建器本身拿不到登记表。
        crate::标准库::装上模块异常(虚机, 名称, &模块);
        // 模块自带的类（`日期时间` 里的 `日期`）同样在这里补进模块字典：
        // 类要靠虚机才能造出来，模块构建器本身拿不到虚机。
        crate::标准库::装上模块类型(虚机, 名称, &模块);
        Some(导入来源::就绪(模块))
    }

    fn 名字(&self) -> &str {
        "内建查找器"
    }
}

/// 预置模块查找器：启动时已经加载好的模块（C 扩展、插件）。
///
/// 插件要用同名模块覆盖内建模块，就把它插在链首（CPython 里相当于
/// 把 `sys.modules[name]` 提前填好，或让自定义 finder 抢先）。
pub struct 预置模块查找器 {
    模块集: HashMap<String, 值>,
}

impl 预置模块查找器 {
    /// `模块集` 是 `(名字, 模块值)` 列表。
    pub fn 新建(模块集: Vec<(String, 值)>) -> Self {
        预置模块查找器 {
            模块集: 模块集.into_iter().collect(),
        }
    }
}

impl 导入查找器 for 预置模块查找器 {
    fn 查找(&mut self, _虚机: &mut 虚拟机, 名称: &str) -> Option<导入来源> {
        self.模块集.get(名称).cloned().map(导入来源::就绪)
    }

    fn 名字(&self) -> &str {
        "预置模块查找器"
    }
}

impl 虚拟机 {
    /// 往查找器链末尾追加一个查找器。
    ///
    /// 查找器按加入顺序被询问；默认链里已有 `内建查找器` 和 `目录查找器`，
    /// 因此自定义查找器**不会**抢在它们前面（想抢先就用 [`虚拟机::加前置查找器`]）。
    pub fn 加查找器(&mut self, 找: Box<dyn 导入查找器>) {
        self.解释器.查找器链.push(找);
    }

    /// 往查找器链**最前面**插入一个查找器。
    ///
    /// 插在前面的查找器先于内建模块和磁盘文件被询问，可以用来提供
    /// 同名替换（插件覆盖标准库模块）或原生扩展模块。
    pub fn 加前置查找器(&mut self, 找: Box<dyn 导入查找器>) {
        self.解释器.查找器链.insert(0, 找);
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    /// 演示查找器：把 `演示` 模块变成现成的模块值。
    struct 演示查找器;

    impl 导入查找器 for 演示查找器 {
        fn 查找(&mut self, _虚机: &mut 虚拟机, 名称: &str) -> Option<导入来源> {
            if 名称 != "演示" {
                return None;
            }
            let mut 字典 = HashMap::new();
            字典.insert("答案".to_string(), 值::整数(42));
            let 模块 = 模块对象 {
                名称: "演示".to_string(),
                字典字段: RefCell::new(crate::快速表::转换(字典)),
                英文别名: RefCell::new(HashMap::new()),
            };
            Some(导入来源::就绪(值::模块(Rc::new(RefCell::new(模块)))))
        }

        fn 名字(&self) -> &str {
            "演示查找器"
        }
    }

    #[test]
    fn 自定义查找器能提供模块() {
        let mut 虚机 = 虚拟机::新建().expect("建不出虚拟机");
        虚机.加查找器(Box::new(演示查找器));
        let 模块 = 虚机.导入模块("演示").expect("导入失败");
        match 模块 {
            值::模块(m) => {
                let 命中 = m.borrow().字典字段.borrow().get("答案").cloned();
                assert!(matches!(命中, Some(值::整数(42))));
            }
            _ => panic!("不是模块值"),
        }
    }

    #[test]
    fn 找不到时继续往后找() {
        let mut 虚机 = 虚拟机::新建().expect("建不出虚拟机");
        虚机.加查找器(Box::new(演示查找器));
        assert!(虚机.导入模块("不存在的模块").is_err());
    }

    #[test]
    fn 内建查找器提供标准库模块() {
        let mut 虚机 = 虚拟机::新建().expect("建不出虚拟机");
        let 模块 = 虚机.导入模块("数学").expect("导入数学失败");
        match 模块 {
            值::模块(m) => {
                assert!(m.borrow().字典字段.borrow().contains_key("开方"));
            }
            _ => panic!("不是模块值"),
        }
    }

    #[test]
    fn 前置查找器能覆盖内建模块() {
        let mut 虚机 = 虚拟机::新建().expect("建不出虚拟机");
        let mut 字典 = HashMap::new();
        字典.insert("标记".to_string(), 值::文本(Rc::from("插件版")));
        let 假数学 = 模块对象 {
            名称: "数学".to_string(),
            字典字段: RefCell::new(crate::快速表::转换(字典)),
            英文别名: RefCell::new(HashMap::new()),
        };
        let 模块集 = vec![(
            "数学".to_string(),
            值::模块(Rc::new(RefCell::new(假数学))),
        )];
        虚机.加前置查找器(Box::new(预置模块查找器::新建(模块集)));
        let 模块 = 虚机.导入模块("数学").expect("导入失败");
        match 模块 {
            值::模块(m) => {
                let 字典 = m.borrow();
                let 字典 = 字典.字典字段.borrow();
                assert!(字典.contains_key("标记"), "应命中预置模块");
                assert!(!字典.contains_key("开方"), "不应命中内建数学");
            }
            _ => panic!("不是模块值"),
        }
    }
}
