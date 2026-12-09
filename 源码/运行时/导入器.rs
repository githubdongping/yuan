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

impl 虚拟机 {
    /// 往查找器链末尾追加一个查找器。
    ///
    /// 查找器按加入顺序被询问；默认链里已有 `目录查找器`，
    /// 因此自定义查找器**不会**抢在文件系统前面（想抢先就自己加在前面）。
    pub fn 加查找器(&mut self, 找: Box<dyn 导入查找器>) {
        self.解释器.查找器链.push(找);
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
                字典字段: RefCell::new(字典),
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
}
