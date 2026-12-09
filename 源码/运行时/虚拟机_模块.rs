use super::*;

impl 虚拟机 {
    // —— 模块 ——

    /// 导入模块。
    /// 导入模块（`导入 X`）。
    ///
    /// 与 CPython 一致的三条行为：
    /// 1. **先登记再生效**：模块对象在跑它的模块体之前就进了 `模块表`，
    ///    于是循环导入拿到的是「跑到一半的模块」，而不是无限递归。
    /// 2. **导入子模块会先导入父包**，并把子模块挂成父包的属性。
    /// 3. 模块自己的命名空间里放 `__名称__` / `__文件__` / `__包名__`。
    pub fn 导入模块(&mut self, 名称: &str) -> Result<值, 运行时错误> {
        let 名称 = 名称.trim_end_matches('.').to_string();
        if 名称.is_empty() {
            return Err(self.构造运行时错误("ImportError", "导入的模块名是空的"));
        }
        if let Some(v) = self.解释器.模块表.borrow().get(&名称) {
            return Ok(v.clone());
        }

        // 父包先就位（`导入 包.子` 之前，`包` 必须已经执行过）。
        let 父 = 拆分父类(&名称);
        if let Some((包值, _)) = &父 {
            if !包值.is_empty() && !self.解释器.模块表.borrow().contains_key(包值) {
                self.导入模块(包值)?;
            }
        }

        // 查找器链（对应 CPython 的 `sys.meta_path`）：按顺序问「从哪儿来」。
        // 链在 `self` 里，先整体取出来，才能边问边拿 `&mut self`。
        let 来源 = {
            let mut 链 = std::mem::take(&mut self.解释器.查找器链);
            let mut 命中 = None;
            for 找 in 链.iter_mut() {
                if let Some(来源) = 找.查找(self, &名称) {
                    命中 = Some(来源);
                    break;
                }
            }
            self.解释器.查找器链 = 链;
            命中
        };

        let 来源 = match 来源 {
            Some(来源) => 来源,
            None => {
                return Err(self.构造运行时错误(
                    "ModuleNotFoundError",
                    format!(
                        "没有找到模块 “{}”{}（找过：{}）",
                        名称,
                        match crate::语法规范::模块中文提示(&名称) {
                            Some(中文值2) => format!("（中文名是 “{}”）", 中文值2),
                            None => String::new(),
                        },
                        self.解释器.脚本目录
                            .iter()
                            .map(|d| d.display().to_string())
                            .collect::<Vec<_>>()
                            .join("；")
                    ),
                ))
            }
        };

        // 现成模块（插件/内建/自定义查找器提供）：登记进模块表、挂到父包上，直接返回。
        if let 导入器::导入来源::就绪(现成值) = 来源 {
            self.解释器
                .模块表
                .borrow_mut()
                .insert(名称.clone(), 现成值.clone());
            self.解释器.是包.insert(名称.clone(), false);
            if let Some((包值, 子项)) = &父 {
                if let Some(值::模块(p)) = self.解释器.模块表.borrow().get(包值).cloned() {
                    p.borrow()
                        .字典字段
                        .borrow_mut()
                        .insert(子项.clone(), 现成值.clone());
                }
            }
            return Ok(现成值);
        }

        let (path, is_package) = match 来源 {
            导入器::导入来源::文件(路径, 是包) => (路径, 是包),
            导入器::导入来源::就绪(_) => unreachable!("上面已经处理过现成模块"),
        };
        let 来源值 = std::fs::read_to_string(&path).map_err(|e| {
            self.构造运行时错误(
                "ImportError",
                format!("无法读取模块 “{}”（{}）：{}", 名称, path.display(), e),
            )
        })?;
        let 来源值 = 来源值.strip_prefix('\u{feff}').unwrap_or(&来源值).to_string();
        let 已显示 = path.display().to_string();
        let 模块值语法树 = crate::解析器::解析_源码(&来源值, &已显示).map_err(|e| {
            self.构造运行时错误("SyntaxError", format!("模块 “{}” 有语法错误：{}", 名称, e))
        })?;
        let 表 = crate::符号表::构建(&模块值语法树);
        let 代码值 = crate::编译器::编译器对象::新建(表, &已显示)
            .编译源码(&模块值语法树)
            .map_err(|e| {
                self.构造运行时错误("SyntaxError", format!("模块 “{}” 编译失败：{}", 名称, e))
            })?;

        // 先登记空壳，跑完再填内容。
        let 模块 = 模块对象 {
            名称: 名称.clone(),
            字典字段: RefCell::new(crate::快速表::转换(HashMap::new())),
            英文别名: RefCell::new(HashMap::new()),
        };
        let 值 = 值::模块(Rc::new(RefCell::new(模块)));
        self.解释器.模块表.borrow_mut().insert(名称.clone(), 值.clone());
        self.解释器.是包.insert(名称.clone(), is_package);

        // 在**独立的全局命名空间**里执行模块体。
        let 模块值全局表: Rc<RefCell<HashMap<String, 值>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let 包 = match &父 {
            Some((包值, _)) if is_package => 名称.clone(),
            _ => 父.clone().map(|(p, _)| p).unwrap_or_default(),
        };
        {
            let mut g = 模块值全局表.borrow_mut();
            g.insert("__名称__".to_string(), 值::文本(Rc::from(名称.as_str())));
            g.insert("__文件__".to_string(), 值::文本(Rc::from(已显示.as_str())));
            g.insert("__包名__".to_string(), 值::文本(Rc::from(包.as_str())));
        }
        let 已保存值 = std::mem::replace(&mut self.解释器.全局变量表, 模块值全局表.clone());
        self.解释器.导入栈.push(名称.clone());
        let 结果值2 = self.运行代码(代码值);
        self.解释器.导入栈.pop();
        self.解释器.全局变量表 = 已保存值;

        // 无论成败，都把已经跑出来的名字收进模块字典（循环导入能看到部分内容）。
        if let 值::模块(mm) = &值 {
            let map: HashMap<String, 值> = 模块值全局表.borrow().clone();
            *mm.borrow().字典字段.borrow_mut() = crate::快速表::转换(map);
        }
        // 挂成父包的属性。
        if let Some((包值, 子项)) = &父 {
            if let Some(值::模块(p)) = self.解释器.模块表.borrow().get(包值).cloned() {
                p.borrow()
                    .字典字段
                    .borrow_mut()
                    .insert(子项.clone(), 值.clone());
            }
        }
        结果值2?;
        Ok(值)
    }

    /// 执行一个用源语言写的内建模块，并把结果登记成模块对象。
    ///
    /// 与 [`虚拟机::导入模块`] 的区别：源码已经嵌在可执行文件里（`include_str!`），
    /// 不落磁盘；模块在独立的全局命名空间里执行，执行完把名字收进模块字典。
    pub fn 安装源模块(&mut self, 名称: &str, 来源值: &str) -> Result<(), 运行时错误> {
        let 已显示 = format!("<内置模块 {}>", 名称);
        let 语法树2 = crate::解析器::解析_源码(来源值, &已显示).map_err(|e| {
            self.构造运行时错误("SyntaxError", format!("内置模块 “{}” 有语法错误：{}", 名称, e))
        })?;
        let 表 = crate::符号表::构建(&语法树2);
        let 代码值 = crate::编译器::编译器对象::新建(表, &已显示)
            .编译源码(&语法树2)
            .map_err(|e| {
                self.构造运行时错误(
                    "SyntaxError",
                    format!("内置模块 “{}” 编译失败：{}", 名称, e),
                )
            })?;

        let 模块值全局表: Rc<RefCell<HashMap<String, 值>>> =
            Rc::new(RefCell::new(HashMap::new()));
        {
            let mut g = 模块值全局表.borrow_mut();
            g.insert("__名称__".to_string(), 值::文本(Rc::from(名称)));
            g.insert("__文件__".to_string(), 值::文本(Rc::from(已显示.as_str())));
            g.insert("__包名__".to_string(), 值::文本(Rc::from("")));
        }
        let 已保存值 = std::mem::replace(&mut self.解释器.全局变量表, 模块值全局表.clone());
        let 结果值2 = self.运行代码(代码值);
        self.解释器.全局变量表 = 已保存值;

        let map: HashMap<String, 值> = 模块值全局表.borrow().clone();
        let 模块 = 模块对象 {
            名称: 名称.to_string(),
            字典字段: RefCell::new(crate::快速表::转换(map)),
            英文别名: RefCell::new(HashMap::new()),
        };
        self.解释器.模块表
            .borrow_mut()
            .insert(名称.to_string(), 值::模块(Rc::new(RefCell::new(模块))));
        结果值2.map(|_| ())
    }

    /// 调用 `异常组` 模块里的一个函数（`剥`/`拆开`/`成组`/`重抛`）。
    ///
    /// `捕获*` 的拆分逻辑用源语言写在 `src/异常组.y` 里，启动时执行成
    /// 模块对象；虚拟机按名字取函数调用，避免在 Rust 侧重复实现一遍。
    pub(super) fn 异常组调用(&mut self, 名称: &str, 实参: Vec<值>) -> Result<值, 运行时错误> {
        let 模块 = self.解释器.模块表.borrow().get("异常组").cloned();
        let 函数 = match 模块 {
            Some(值::模块(m)) => m.borrow().字典字段.borrow().get(名称).cloned(),
            _ => None,
        };
        match 函数 {
            Some(f) => self.调用值(&f, 实参, vec![]),
            None => Err(self.构造运行时错误(
                "SystemError",
                format!("异常组模块缺少 “{}”", 名称),
            )),
        }
    }

    /// 把 `level` 个点的相对导入换算成绝对模块名。
    ///
    /// `level` 为 0 是绝对导入，原样返回；大于 0 时从当前模块所在的包开始上溯。
    pub fn 解析导入名(
        &self,
        模块: &str,
        层级值: usize,
    ) -> Result<String, 运行时错误> {
        if 层级值 == 0 {
            return Ok(模块.to_string());
        }
        let mut 基准 = self.当前包().unwrap_or_default();
        let mut 已回溯 = 1;
        while 已回溯 < 层级值 {
            基准 = match 基准.rfind('.') {
                Some(i) => 基准[..i].to_string(),
                None => String::new(),
            };
            已回溯 += 1;
        }
        if 基准.is_empty() {
            return Err(运行时错误::新建(
                "ImportError",
                format!(
                    "相对导入（{} 个点）超出了顶层包：最多只能上溯到顶层",
                    层级值
                ),
            ));
        }
        if 模块.is_empty() {
            Ok(基准)
        } else {
            Ok(format!("{}.{}", 基准, 模块))
        }
    }

    /// 当前模块所属的包名（用于相对导入）。主程序没有包，返回 `None`。
    pub(super) fn 当前包(&self) -> Option<String> {
        let 当前 = self.解释器.导入栈.last()?;
        if self.解释器.是包.get(当前).copied().unwrap_or(false) {
            return Some(当前.clone());
        }
        match 当前.rfind('.') {
            Some(i) => Some(当前[..i].to_string()),
            None => None,
        }
    }

    /// `从 模块 导入 名字`：先当属性找，找不到再当子模块导入。
    pub fn 导入成员(
        &mut self,
        模块: &str,
        属性: &str,
    ) -> Result<值, 运行时错误> {
        let m = self.导入模块(模块)?;
        if let 值::模块(mm) = &m {
            let 命中 = mm.borrow().字典字段.borrow().get(属性).cloned();
            if let Some(v) = 命中 {
                return Ok(v);
            }
            // 英文别名：默认关（库里不写英文名）；`--兼容英文` 打开后才生效。
            if self.解释器.允许英文别名 {
                let 中文名 = mm.borrow().英文别名.borrow().get(属性).cloned();
                if let Some(中文名) = 中文名 {
                    let 命中2 = mm.borrow().字典字段.borrow().get(&中文名).cloned();
                    if let Some(v) = 命中2 {
                        return Ok(v);
                    }
                }
            }
        }
        // 不是属性，那可能是子模块：`从 包 导入 子`。
        let 完整值 = if 模块.is_empty() {
            属性.to_string()
        } else {
            format!("{}.{}", 模块, 属性)
        };
        match self.导入模块(&完整值) {
            Ok(v) => Ok(v),
            Err(_) => Err(运行时错误::新建(
                "ImportError",
                format!(
                "模块 “{}” 既没有属性 “{}”，也不是它的子模块{}",
                模块,
                属性,
                crate::语法规范::提示后缀(属性)
            ),
            )),
        }
    }

    /// 在 `脚本目录` 里找 `<名字>.y` 或 `<名字>/__初始化__.y`（兼容旧名 `__init__.y`）。
    pub(super) fn 查找模块文件(&self, 名称: &str) -> Option<(std::path::PathBuf, bool)> {
        let 相对值 = 名称.replace('.', "/");
        for 目录 in &self.解释器.脚本目录 {
            let 扁平集 = 目录.join(format!("{}.y", 相对值));
            if 扁平集.is_file() {
                return Some((扁平集, false));
            }
            let 包值 = 目录.join(&相对值).join("__初始化__.y");
            if 包值.is_file() {
                return Some((包值, true));
            }
            let 包值旧值 = 目录.join(&相对值).join("__init__.y");
            if 包值旧值.is_file() {
                return Some((包值旧值, true));
            }
        }
        None
    }

    /// 注册一个模块。
    pub fn 加模块(&mut self, 名称: &str, 字典: HashMap<String, 值>) {
        let m = 模块对象 {
            名称: 名称.to_string(),
            字典字段: RefCell::new(crate::快速表::转换(字典)),
            英文别名: RefCell::new(HashMap::new()),
        };
        self.解释器.模块表
            .borrow_mut()
            .insert(名称.to_string(), 值::模块(Rc::new(RefCell::new(m))));
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    pub(super) fn 造_vm() -> 虚拟机 {
        虚拟机::新建().expect("建不出虚拟机")
    }

    #[test]
    pub(super) fn 相对导入按点数上溯() {
        let mut 虚机 = 造_vm();
        虚机.解释器.导入栈.push("外.内.深".to_string());
        // 深.y 所在包是 外.内
        assert_eq!(虚机.解析导入名("", 1).unwrap(), "外.内");
        assert_eq!(虚机.解析导入名("兄弟", 1).unwrap(), "外.内.兄弟");
        assert_eq!(虚机.解析导入名("", 2).unwrap(), "外");
        assert_eq!(虚机.解析导入名("甲", 2).unwrap(), "外.甲");
        // 再上溯就越过顶层了
        assert!(虚机.解析导入名("", 3).is_err());
    }

    #[test]
    pub(super) fn 包自身的基准是它自己() {
        let mut 虚机 = 造_vm();
        虚机.解释器.导入栈.push("外.内".to_string());
        虚机.解释器.是包.insert("外.内".to_string(), true);
        assert_eq!(虚机.解析导入名("子", 1).unwrap(), "外.内.子");
        assert_eq!(虚机.解析导入名("外.内", 0).unwrap(), "外.内");
    }

    #[test]
    pub(super) fn 主程序没有包() {
        let mut 虚机 = 造_vm();
        虚机.解释器.导入栈.push("主程序".to_string());
        assert!(虚机.解析导入名("工具", 1).is_err());
        assert_eq!(虚机.解析导入名("工具", 0).unwrap(), "工具");
    }

    #[test]
    pub(super) fn 拆分父包() {
        assert_eq!(拆分父类("包.子"), Some(("包".into(), "子".into())));
        assert_eq!(拆分父类("工具"), None);
        assert_eq!(
            拆分父类("外.内.深"),
            Some(("外.内".into(), "深".into()))
        );
    }
}
