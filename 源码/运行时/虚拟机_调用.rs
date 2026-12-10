use super::*;

impl 虚拟机 {
    // —— 调用 ——

    /// 调用一个可调用对象。
    pub fn 调用值(
        &mut self,
        被调对象: &值,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        if self.线程.帧列表.len() > self.解释器.最大深度 {
            return Err(self.构造运行时错误(
                "RecursionError",
                "递归层数太多（也许忘了写终止条件）",
            ));
        }
        match 被调对象 {
            值::函数(f) => {
                if f.代码.标志 & crate::字节码::flags::生成器标志 != 0 {
                    self.创建生成器(f, 实参, 关键字实参)
                } else {
                    self.调用函数(f, 实参, 关键字实参)
                }
            }
            值::内建(b) => {
                let 函数 = b.函数值;
                // 关键字参数：调用前先校验名字。
                // 认不出的关键字**明确报错**，不再静默忽略
                // （以前 `打印(1, 结束="")` 会悄悄丢掉 `结束`）。
                // 只管「内建表」里的内建函数（打印/排序/打开这些）；
                // 类型方法与标准库模块函数各自解释关键字，不在这里拦。
                let 是内建表函数 = matches!(
                    self.解释器.内建表.borrow().get(&b.名称),
                    Some(值::内建(x)) if Rc::ptr_eq(x, &b)
                );
                if 是内建表函数 {
                    crate::内建形参::校验(self, &b.名称, &关键字实参)?;
                }
                // 内建函数没有关键字形参，但 `类型.__新建__` 这类内建需要
                // 看到类关键字（转发给 `__初始化子类__`），先暂存起来。
                let 已保存值 = std::mem::replace(&mut self.线程.待定关键字, 关键字实参);
                let r = 函数(self, 实参);
                self.线程.待定关键字 = 已保存值;
                r
            }
            值::扩展函数(f) => {
                let 个数 = 实参.len() as u32;
                let 上限 = if f.最多 == u32::MAX { u32::MAX } else { f.最多 };
                if 个数 < f.最少 || 个数 > 上限 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        format!(
                            "扩展函数 {} 需要 {}..{} 个参数，给了 {} 个",
                            f.中文名, f.最少, f.最多, 个数
                        ),
                    ));
                }
                let mut 句柄集: Vec<*mut std::ffi::c_void> = 实参
                    .iter()
                    .map(|v| crate::窄接口::句柄(v.clone()))
                    .collect();
                let 运行时 = crate::窄接口::运行时表();
                crate::窄接口::设置当前虚拟机(Some(self as *mut 虚拟机));
                let 结果 = (f.调用)(
                    运行时,
                    std::ptr::null_mut(),
                    个数,
                    句柄集.as_mut_ptr(),
                );
                crate::窄接口::设置当前虚拟机(None);
                for 句柄 in 句柄集.iter() {
                    crate::窄接口::释放句柄(*句柄);
                }
                if 结果.is_null() {
                    let (异常名, 消息) = crate::窄接口::取走异常().unwrap_or_else(|| {
                        (
                            "RuntimeError".to_string(),
                            format!("扩展函数 {} 没有返回值", f.中文名),
                        )
                    });
                    return Err(运行时错误::新建(&异常名, 消息));
                }
                let 返回值 = unsafe { crate::窄接口::从句柄(结果) }.ok_or_else(|| {
                    self.构造运行时错误("TypeError", "扩展函数返回了无法识别的句柄")
                })?;
                crate::窄接口::释放句柄(结果);
                Ok(返回值)
            }
            值::绑定方法(m) => {
                let mut 全部 = Vec::with_capacity(实参.len() + 1);
                全部.push(m.自身对象.clone());
                全部.extend(实参);
                self.调用值(&m.函数值, 全部, 关键字实参)
            }
            值::部分(p) => {
                let mut 全部 = Vec::with_capacity(p.实参.len() + 实参.len());
                全部.extend(p.实参.iter().cloned());
                全部.extend(实参);
                self.调用值(&p.函数值, 全部, 关键字实参)
            }
            值::类型(t) => {
                // 元类自己可以定义 `__调用__`，此时调用类对象走元类的
                // `__调用__`，而不是默认的实例化流程。
                let 元信息 = self.类型(被调对象);
                if !Rc::ptr_eq(&元信息, &self.解释器.内建类型表.类型类型) {
                    if let Some(f) = 元信息.查特殊方法("__调用__", "__call__") {
                        let mut 全部 = Vec::with_capacity(实参.len() + 1);
                        全部.push(被调对象.clone());
                        全部.extend(实参);
                        return self.调用值(&f, 全部, 关键字实参);
                    }
                }
                self.实例化(t, 实参, 关键字实参)
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                let f = t.查特殊方法("__调用__", "__call__");
                match f {
                    Some(f) => {
                        let mut 全部 = Vec::with_capacity(实参.len() + 1);
                        全部.push(被调对象.clone());
                        全部.extend(实参);
                        self.调用值(&f, 全部, 关键字实参)
                    }
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("{} 不是可调用对象", 被调对象.类型名()),
                    )),
                }
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不是可调用对象", 其他.类型名()),
            )),
        }
    }

    // —— 调用指令（从执行循环里搬出来，免得主文件过长）——

    fn 弹出1_帧(&mut self) -> 值 {
        self.线程
            .帧列表
            .last_mut()
            .unwrap()
            .栈
            .pop()
            .unwrap_or(值::空)
    }

    fn 弹出多个_帧(&mut self, n: usize) -> Vec<值> {
        let f = self.线程.帧列表.last_mut().unwrap();
        let 位置值 = f.栈.len() - n;
        f.栈.drain(位置值..).collect()
    }

    /// `调用` 指令：弹出 `n` 个实参与被调者，纯位置调用。
    pub(super) fn 执行调用(&mut self, n: usize) -> Result<值, 运行时错误> {
        let 实参 = self.弹出多个_帧(n);
        let 被调者 = self.弹出1_帧();
        self.调用值(&被调者, 实参, vec![])
    }

    /// `关键字调用` 指令。
    pub(super) fn 执行关键字调用(
        &mut self,
        参数个数: usize,
        关键字个数: usize,
        关键字名: usize,
    ) -> Result<值, 运行时错误> {
        let 关键字名集值项 = {
            let f = self.线程.帧列表.last().unwrap();
            f.代码.常量表.get(关键字名).cloned()
        };
        let 名称集: Vec<String> = match 关键字名集值项 {
            Some(值::元组(t)) => t
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect(),
            _ => Vec::new(),
        };
        let 值集 = self.弹出多个_帧(关键字个数);
        let 实参 = self.弹出多个_帧(参数个数);
        let 被调者 = self.弹出1_帧();
        let 关键字实参: Vec<(String, 值)> = 名称集.into_iter().zip(值集).collect();
        self.调用值(&被调者, 实参, 关键字实参)
    }

    /// `解包调用` 指令（`f(*参数, **关键字)`）。
    pub(super) fn 执行解包调用(&mut self) -> Result<值, 运行时错误> {
        let 关键字 = self.弹出1_帧();
        let 元组2 = self.弹出1_帧();
        let 被调者 = self.弹出1_帧();
        let 实参: Vec<值> = match 元组2 {
            值::元组(t) => t.as_ref().clone(),
            其他 => vec![其他],
        };
        let 关键字实参: Vec<(String, 值)> = match &关键字 {
            值::字典(d) => d
                .borrow()
                .项()
                .into_iter()
                .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v)))
                .collect(),
            _ => Vec::new(),
        };
        self.调用值(&被调者, 实参, 关键字实参)
    }

    /// `调用方法` 指令：类成员是普通函数时直调，其余走通用路径。
    pub(super) fn 执行调用方法(
        &mut self,
        name_i: usize,
        n: usize,
    ) -> Result<值, 运行时错误> {
        let 代码 = self.线程.帧列表.last().unwrap().代码.clone();
        let 实参 = self.弹出多个_帧(n);
        let 对象 = self.弹出1_帧();
        let 名称 = 代码.名称表[name_i].as_str();
        match self.可直调的方法(&对象, 名称) {
            Some(f) => {
                let mut 全部 = Vec::with_capacity(实参.len() + 1);
                全部.push(对象);
                全部.extend(实参);
                self.调用函数(&f, 全部, Vec::new())
            }
            None => {
                let m = self.取属性(&对象, 名称)?;
                self.调用值(&m, 实参, vec![])
            }
        }
    }

    /// `调用方法带关键字` 指令。
    pub(super) fn 执行调用方法带关键字(
        &mut self,
        name_i: usize,
        n: usize,
        kwnames_i: usize,
    ) -> Result<值, 运行时错误> {
        let (代码, 关键字名集值项) = {
            let f = self.线程.帧列表.last().unwrap();
            (f.代码.clone(), f.代码.常量表.get(kwnames_i).cloned())
        };
        let 名称集: Vec<String> = match 关键字名集值项 {
            Some(值::元组(t)) => t
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect(),
            _ => Vec::new(),
        };
        let 关键字数 = 名称集.len();
        let 值集 = self.弹出多个_帧(关键字数);
        let 实参 = self.弹出多个_帧(n);
        let 对象 = self.弹出1_帧();
        let 名称 = 代码.名称表[name_i].as_str();
        let m = self.取属性(&对象, 名称)?;
        let 关键字实参: Vec<(String, 值)> = 名称集.into_iter().zip(值集).collect();
        self.调用值(&m, 实参, 关键字实参)
    }

    /// 方法调用的「直调」判定：类成员就是普通函数时，直接拿这个函数调用，
    /// 不必再造一个 `绑定方法` 对象（语义与「取属性得到绑定方法再调用」一致）。
    ///
    /// 下列情况一律返回 `None`、交给通用路径，保证语义不打折：
    /// `超级` 实例（要从「当前类的下一个类型」开始找）、实例字典里有同名项
    /// （实例属性压过类成员）、成员不是普通函数（内建/绑定方法/数据描述符）、
    /// 生成器函数（要走创建生成器）、函数一个参数都没有（绑不上 `自身`）。
    pub(super) fn 可直调的方法(&self, 对象: &值, 名称: &str) -> Option<Rc<函数对象>> {
        let 实例 = match 对象 {
            值::实例(i) => i,
            _ => return None,
        };
        let (t, 有同名实例属性) = {
            let 借用 = 实例.borrow();
            let t = 借用.所属类.clone();
            let 有 = 借用.字典字段.borrow().contains_key(名称);
            (t, 有)
        };
        if 有同名实例属性 || t.名称.borrow().as_str() == "超级" {
            return None;
        }
        match t.在继承链查找(名称)? {
            值::函数(f) => {
                if f.代码.标志 & crate::字节码::flags::生成器标志 != 0 || f.代码.参数个数 < 1 {
                    return None;
                }
                Some(f)
            }
            _ => None,
        }
    }

    /// 调用 Python 函数。
    pub fn 调用函数(
        &mut self,
        f: &Rc<函数对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        let 代码值 = f.代码.clone();
        let mut 帧 = self.取帧(代码值.clone(), f.全局变量表.clone(), f.闭包.clone());
        self.绑定实参(&代码值, &f.默认值, &f.关键字默认值, 实参, 关键字实参, &mut 帧)?;
                let 性能已开始 = if self.线程.性能.is_some() { Some(std::time::Instant::now()) } else { None };
        // 性能剖析未开启时不要构造键（每次调用两次 String 克隆 + format 分配，是热路径开销）。
        let 性能键值 = if 性能已开始.is_some() {
            format!("{}:{}", 代码值.文件名, 代码值.名称)
        } else {
            String::new()
        };
        let 基准 = self.线程.帧列表.len();
        self.线程.帧列表.push(帧);
        // 函数断点：进入该函数时立刻停下（在跑第一行之前）。
        let 命中值函数值 = self
            .线程
            .调试
            .as_ref()
            .map(|状态| 状态.断点函数.iter().any(|n| n == &代码值.名称))
            .unwrap_or(false);
        if 命中值函数值 {
            let 主机 = 代码值.文件名.clone();
            let ln = 代码值.首行号;
            let 名称值 = 代码值.名称.clone();
            self.调试会话(&主机, ln, &名称值, 基准)?;
        }
        let r = self.运行(基准);
        if let (Some(t0), Some(p)) = (性能已开始, self.线程.性能.as_mut()) {
            *p.调用记录.entry(性能键值.clone()).or_insert(0) += 1;
            *p.累计纳秒.entry(性能键值).or_insert(0) += t0.elapsed().as_nanos() as u64;
        }
        match r {
            Ok(v) => Ok(v),
            Err(mut e) => {
                self.线程.帧列表.truncate(基准);
                // 回溯按「每层活动调用一条」收集，这里补上调用者那一帧。
                if let Some(caller) = self.线程.帧列表.last() {
                    let 行号 = caller
                        .代码
                        .指令表
                        .get(caller.程序计数器.saturating_sub(1))
                        .map(|i| i.行)
                        .unwrap_or(caller.代码.首行号);
                    let 条目 = crate::错误::回溯项 {
                        文件: Rc::from(caller.代码.文件名.as_str()),
                        行: 行号,
                        函数值: Rc::from(caller.代码.名称.as_str()),
                    };
                    if e.回溯.last().map(|t| (t.文件.clone(), t.行, t.函数值.clone()))
                        != Some((条目.文件.clone(), 条目.行, 条目.函数值.clone()))
                    {
                        e.回溯.push(条目);
                    }
                }
                Err(e)
            }
        }
    }

    /// 把实参绑定到局部槽。
    pub(super) fn 绑定实参(
        &self,
        代码值: &Rc<代码对象>,
        defaults: &[值],
        关键字默认值: &[(String, 值)],
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
        帧: &mut 帧,
    ) -> Result<(), 运行时错误> {
        // 形参不一定落在局部槽里：被内层函数捕获的形参会被符号表升级成闭包单元，
        // 那时它只出现在 `cellvars` 里，必须写进单元而不是 `局部`。
        enum 槽 {
            局部(usize),
            单元(usize),
        }
        fn 槽位(代码值: &代码对象, 名称: &str) -> Option<槽> {
            if let Some(i) = 代码值.变量名表.iter().position(|n| n == 名称) {
                return Some(槽::局部(i));
            }
            if let Some(i) = 代码值.单元变量表.iter().position(|n| n == 名称) {
                return Some(槽::单元(i));
            }
            None
        }
        fn 放入(帧: &mut 帧, 代码值: &代码对象, 名称: &str, v: 值) -> bool {
            match 槽位(代码值, 名称) {
                Some(槽::局部(i)) => {
                    帧.局部[i] = v;
                    true
                }
                Some(槽::单元(i)) => {
                    // 帧单元数组布局是 `[自由变量..., 闭包单元...]`，形参落单元时要跳过自由变量。
                    *帧.单元[代码值.自由变量表.len() + i].borrow_mut() = v;
                    true
                }
                None => false,
            }
        }

        let 无位置 = 代码值.参数个数;
        // 快路径：纯位置参数、无默认值、无 *args/**kwargs/仅关键字时，
        // 直接把实参写进参数槽（省掉 `已赋值` 的 String 收集与重复查找）。
        if 关键字实参.is_empty()
            && defaults.is_empty()
            && 关键字默认值.is_empty()
            && 代码值.仅关键字参数个数 == 0
            && 代码值.可变参数名.is_none()
            && 代码值.可变关键字参数名.is_none()
            && 实参.len() == 无位置
        {
            let 已缓存 = 代码值.参数槽缓存.borrow().clone();
            let 槽表 = match 已缓存 {
                Some(表) => 表,
                None => {
                    let mut 表: Vec<(bool, u32)> = Vec::with_capacity(代码值.参数名表.len());
                    for 名 in 代码值.参数名表.iter() {
                        let 项 = if let Some(i) = 代码值.变量名表.iter().position(|n| n == 名) {
                            (false, i as u32)
                        } else if let Some(i) = 代码值.单元变量表.iter().position(|n| n == 名) {
                            (true, i as u32)
                        } else {
                            (false, u32::MAX)
                        };
                        表.push(项);
                    }
                    let 表 = std::rc::Rc::new(表);
                    *代码值.参数槽缓存.borrow_mut() = Some(表.clone());
                    表
                }
            };
            let mut 成功 = 槽表.len() >= 实参.len();
            if 成功 {
                for i in 0..实参.len() {
                    let (是单元, 下标) = 槽表[i];
                    if 下标 == u32::MAX {
                        成功 = false;
                        break;
                    }
                    if 是单元 {
                        // 帧单元数组布局是 `[自由变量..., 闭包单元...]`。
                        *帧.单元[代码值.自由变量表.len() + 下标 as usize].borrow_mut() =
                            实参[i].clone();
                    } else {
                        帧.局部[下标 as usize] = 实参[i].clone();
                    }
                }
            }
            if 成功 {
                return Ok(());
            }
        }
        let mut 已赋值: Vec<String> = Vec::new();
        if 实参.len() > 无位置 && 代码值.可变参数名.is_none() {
            return Err(self.构造运行时错误(
                "TypeError",
                format!(
                    "函数 “{}” 需要 {} 个位置参数，但给了 {} 个",
                    代码值.名称,
                    无位置,
                    实参.len()
                ),
            ));
        }
        for i in 0..无位置.min(实参.len()) {
            let 名称 = 代码值.参数名表[i].clone();
            if 放入(帧, 代码值, &名称, 实参[i].clone()) {
                已赋值.push(名称);
            }
        }
        // 多余的位置参数 → `*args`。
        if let Some(va) = 代码值.可变参数名.clone() {
            let 额外值: Vec<值> = if 实参.len() > 无位置 {
                实参[无位置..].to_vec()
            } else {
                Vec::new()
            };
            if 放入(帧, 代码值, &va, 值::元组(Rc::new(额外值))) {
                已赋值.push(va);
            }
        }
        // 关键字参数。
        let mut 额外值关键字实参集: Vec<(String, 值)> = Vec::new();
        for (k, v) in 关键字实参 {
            let mut 命中 = false;
            for (i, an) in 代码值.参数名表.iter().enumerate() {
                if an == &k && i < 无位置 {
                    if 放入(帧, 代码值, an, v.clone()) {
                        已赋值.push(an.clone());
                    }
                    命中 = true;
                    break;
                }
            }
            if 命中 {
                continue;
            }
            if let Some(i) = 代码值.仅关键字参数名表.iter().position(|n| n == &k) {
                let 已知数量 = 代码值.仅关键字参数名表[i].clone();
                if 放入(帧, 代码值, &已知数量, v.clone()) {
                    已赋值.push(已知数量);
                }
                continue;
            }
            if 代码值.可变关键字参数名.is_some() {
                额外值关键字实参集.push((k, v));
                continue;
            }
            return Err(self.构造运行时错误(
                "TypeError",
                format!("函数 “{}” 没有名为 “{}” 的参数", 代码值.名称, k),
            ));
        }
        if let Some(ka) = 代码值.可变关键字参数名.clone() {
            let mut d = 字典::新建();
            for (k, v) in 额外值关键字实参集 {
                d.插入(值::文本(Rc::from(k.as_str())), v);
            }
            if 放入(帧, 代码值, &ka, 值::新建字典(d)) {
                已赋值.push(ka);
            }
        }
        // 仅关键字参数的默认值：先按定义时保存的默认值补齐。
        for (名称, v) in 关键字默认值 {
            if 槽位(代码值, 名称).is_some() && !已赋值.iter().any(|n| n == 名称) {
                if 放入(帧, 代码值, 名称, v.clone()) {
                    已赋值.push(名称.clone());
                }
            }
        }
        for 已知数量 in &代码值.仅关键字参数名表 {
            if 槽位(代码值, 已知数量).is_some() && !已赋值.iter().any(|n| n == 已知数量) {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("函数 “{}” 缺少仅关键字参数 “{}”", 代码值.名称, 已知数量),
                ));
            }
        }
        // 位置参数的默认值（从右往左）。
        let 定义数 = defaults.len();
        if 定义数 > 0 {
            for i in (无位置 - 定义数)..无位置 {
                let 名称 = 代码值.参数名表[i].clone();
                if 槽位(代码值, &名称).is_some() && !已赋值.iter().any(|n| n == &名称) {
                    let v = defaults[i - (无位置 - 定义数)].clone();
                    if 放入(帧, 代码值, &名称, v) {
                        已赋值.push(名称);
                    }
                }
            }
        }
        // 未赋值的参数（仅关键字）→ 用 None。
        for 已知数量 in &代码值.仅关键字参数名表 {
            let 名称 = 已知数量.clone();
            if 槽位(代码值, &名称).is_some() && !已赋值.iter().any(|n| n == &名称) {
                放入(帧, 代码值, &名称, 值::空);
            }
        }
        Ok(())
    }

    /// 实例化一个类。
    pub(super) fn 实例化(
        &mut self,
        t: &Rc<crate::类型对象::类型对象>,
        实参: Vec<值>,
        关键字实参: Vec<(String, 值)>,
    ) -> Result<值, 运行时错误> {
        // `类型(x)` 的单参数形式：返回 `x` 的类型。
        if Rc::ptr_eq(t, &self.解释器.内建类型表.类型类型) && 实参.len() == 1 && 关键字实参.is_empty() {
            return Ok(值::类型(self.类型(&实参[0])));
        }
        // 内建类型的实例化。
        let 名称 = t.名称.borrow().clone();
        // 描述符与 super：它们都是「带几个字段的实例」，不需要新的值变体。
        match 名称.as_str() {
            "属性" => {
                let mut d = HashMap::new();
                d.insert("取".to_string(), 实参.first().cloned().unwrap_or(值::空));
                d.insert("设".to_string(), 实参.get(1).cloned().unwrap_or(值::空));
                d.insert("删".to_string(), 实参.get(2).cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "类方法" | "静态方法" => {
                let mut d = HashMap::new();
                d.insert("函数".to_string(), 实参.first().cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "超级" => {
                let mut d = HashMap::new();
                d.insert("类".to_string(), 实参.first().cloned().unwrap_or(值::空));
                d.insert("对象".to_string(), 实参.get(1).cloned().unwrap_or(值::空));
                return Ok(值::新建实例带字典(t, d));
            }
            "切片" => {
                if 实参.len() > 3 {
                    return Err(self.构造运行时错误("TypeError", "切片() 最多三个参数"));
                }
                let 取 = |i: usize| match 实参.get(i) {
                    Some(值::空) | None => None,
                    Some(其他) => Some(Box::new(其他.clone())),
                };
                return Ok(值::新建切片(取(0), 取(1), 取(2)));
            }
            _ => {}
        }
        // 自定义对象先交给它的转换魔术方法（`__整数__`/`__字符串__` 等），
        // 这样 `整数(数(42))` 才会走 `__整数__` 而不是把对象当成 0。
        if let Some(v @ 值::实例(_)) = 实参.first().cloned() {
            let 类值 = match &v {
                值::实例(i) => i.borrow().所属类.clone(),
                _ => unreachable!(),
            };
            let 槽位值 = match 名称.as_str() {
                "整数" => 类值
                    .查特殊方法("__整数__", "__int__")
                    .or_else(|| 类值.查特殊方法("__索引__", "__index__")),
                "浮点数" => 类值.查特殊方法("__浮点数__", "__float__"),
                "文本" => 类值.查特殊方法("__字符串__", "__str__"),
                "布尔值" => 类值.查特殊方法("__布尔__", "__bool__"),
                _ => None,
            };
            if let Some(f) = 槽位值 {
                return self.调用值(&f, vec![v], vec![]);
            }
        }
        match 名称.as_str() {
            "整数" => {
                let v = 实参.first().cloned().unwrap_or(值::整数(0));
                let 基准 = match 实参.get(1) {
                    Some(值::整数(b)) => Some(*b),
                    Some(值::空) => None,
                    Some(其他) => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            format!("整数() 的进制参数必须是整数，收到「{}」", 其他.类型名()),
                        ))
                    }
                    None => None,
                };
                if let 值::文本(s) = &v {
                    let t = s.trim();
                    if let Some(b) = 基准 {
                        if b != 0 && !(2..=36).contains(&b) {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "整数() 的进制必须在 2 到 36 之间（0 表示自动）",
                            ));
                        }
                        return match 解析_整数文本(t, b as u32) {
                            Some(n) => Ok(n),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                format!("无法把文本“{}”按进制 {} 转换成整数", t, b),
                            )),
                        };
                    }
                    return match 解析_整数文本(t, 0) {
                        Some(n) => Ok(n),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成整数", t),
                        )),
                    };
                }
                if 基准.is_some() {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "整数() 带进制参数时只接受文本",
                    ));
                }
                if let 值::大整数(b) = &v {
                    return Ok(值::大整数(b.clone()));
                }
                return Ok(match v.取数值() {
                    Some(crate::值模块::数值::整数(i)) => 值::整数(i),
                    Some(crate::值模块::数值::浮点(f)) => 值::整数(f as i64),
                    None => 值::整数(0),
                });
            }
            "浮点数" => {
                let v = 实参.first().cloned().unwrap_or(值::浮点(0.0));
                if let 值::文本(_s) = &v {
                    // 统一走 `取浮点`：下划线分组、inf/nan 等都按 CPython 规则解析。
                    return self.取浮点(&v).map(值::浮点);
                }
                if let 值::大整数(b) = &v {
                    return Ok(值::浮点(b.到_f64()));
                }
                if let 值::分数(n, d) = &v {
                    return Ok(值::浮点(*n as f64 / *d as f64));
                }
                return Ok(值::浮点(v.取数值().map(|n| n.取浮点()).unwrap_or(0.0)));
            }
            "复数" => {
                if 实参.len() >= 2 {
                    let (正则值, 导入值) = (实参[0].clone(), 实参[1].clone());
                    let 正则值 = self.取浮点(&正则值)?;
                    let 导入值 = self.取浮点(&导入值)?;
                    return Ok(值::复数(正则值, 导入值));
                }
                let v = 实参.first().cloned().unwrap_or(值::复数(0.0, 0.0));
                if let 值::复数(正则值, 导入值) = v {
                    return Ok(值::复数(正则值, 导入值));
                }
                if let 值::文本(s) = &v {
                    return match 解析_复数文本(s) {
                        Some((正则值, 导入值)) => Ok(值::复数(正则值, 导入值)),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成复数", s),
                        )),
                    };
                }
                return Ok(match 转复数(&v) {
                    Some((正则值, 导入值)) => 值::复数(正则值, 导入值),
                    None => 值::复数(0.0, 0.0),
                });
            }
            "内存视图" => {
                let v = match 实参.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "内存视图() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    值::内存视图(m) => Ok(值::内存视图(m.clone())),
                    值::字节串(b) => {
                        let mut m = crate::值模块::内存视图对象::新建(
                            Rc::new(RefCell::new(b.as_ref().clone())),
                            0,
                            b.len(),
                        );
                        m.可写 = false;
                        Ok(值::内存视图(Rc::new(m)))
                    }
                    值::字节数组(b) => {
                        let len = b.borrow().len();
                        Ok(值::内存视图(Rc::new(
                            crate::值模块::内存视图对象::新建(b.clone(), 0, len),
                        )))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成内存视图", 其他.类型名()),
                    )),
                };
            }
            "十进制" => {
                let v = match 实参.first() {
                    Some(v) => v.clone(),
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "十进制() 需要至少一个参数",
                        ))
                    }
                };
                return match &v {
                    值::十进制(d) => Ok(值::新建十进制(d.系数, d.小数位)),
                    值::整数(i) => Ok(值::新建十进制(*i as i128, 0)),
                    值::布尔(b) => Ok(值::新建十进制(*b as i128, 0)),
                    值::文本(s) => match 十进制解析(s) {
                        Some((n, sc)) => Ok(值::新建十进制(n, sc)),
                        None => Err(self.构造运行时错误(
                            "ValueError",
                            format!("无法把文本“{}”转换成十进制", s),
                        )),
                    },
                    值::浮点(f) => {
                        // 用 f64 的最短往返文本作为十进制值（与 CPython 的二进制展开不同，
                        // 这是刻意的简化）。
                        let 文本错误 = f.to_string();
                        match 十进制解析(&文本错误) {
                            Some((n, sc)) => Ok(值::新建十进制(n, sc)),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                "无法把浮点数转换成十进制",
                            )),
                        }
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成十进制", 其他.类型名()),
                    )),
                };
            }
            "分数" => {
                // 分数(): 0/1；分数(整数|分数|浮点数|文本)；
                // 分数(分子, 分母)。
                if 实参.len() >= 2 {
                    let 数值实参 = match &实参[0] {
                        值::整数(i) => *i,
                        值::布尔(b) => *b as i64,
                        值::分数(n, _) => *n,
                        _ => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "分数的分子必须是整数",
                            ))
                        }
                    };
                    let 分母 = match &实参[1] {
                        值::整数(i) => *i,
                        值::布尔(b) => *b as i64,
                        值::分数(_, d) => *d,
                        _ => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "分数的分母必须是整数",
                            ))
                        }
                    };
                    if 分母 == 0 {
                        return Err(self.构造运行时错误(
                            "ZeroDivisionError",
                            "分数的分母不能为零",
                        ));
                    }
                    return match 约分(数值实参 as i128, 分母 as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.构造运行时错误(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    };
                }
                let v = 实参.first().cloned().unwrap_or(值::整数(0));
                let 对 = match &v {
                    值::整数(i) => Some((*i, 1)),
                    值::布尔(b) => Some((*b as i64, 1)),
                    值::分数(n, d) => Some((*n, *d)),
                    值::浮点(f) => 浮点转分数(*f, 1_000_000),
                    值::文本(s) => match 解析_分数文本(s) {
                        Some(p) => Some(p),
                        None => {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!("无法把文本“{}”转换成分数", s),
                            ))
                        }
                    },
                    _ => None,
                };
                return match 对 {
                    Some((n, d)) => match 约分(n as i128, d as i128) {
                        Some(v) => Ok(v),
                        None => Err(self.构造运行时错误(
                            "OverflowError",
                            "分数超出 64 位整数范围",
                        )),
                    },
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("无法把 {} 转换成分数", v.类型名()),
                    )),
                };
            }
            "布尔值" => {
                let v = 实参.first().cloned().unwrap_or(值::布尔(false));
                return Ok(值::布尔(self.为真(&v)?));
            }
            "文本" => {
                let v = 实参.first().cloned().unwrap_or(值::文本(Rc::from("")));
                return Ok(值::文本(Rc::from(self.转文本(&v)?.as_str())));
            }
            "字节串" => {
                let mut 输出: Vec<u8> = Vec::new();
                match 实参.first().cloned() {
                    None => {}
                    Some(值::字节串(b)) => 输出 = b.as_ref().clone(),
                    Some(值::字节数组(b)) => 输出 = b.borrow().clone(),
                    Some(值::文本(s)) => 输出 = s.as_bytes().to_vec(),
                    Some(其他) => {
                        let 项目 = self.迭代为列表(&其他)?;
                        for 迭代项 in 项目 {
                            输出.push(self.取字节(&迭代项)?);
                        }
                    }
                }
                return Ok(值::字节串(Rc::new(输出)));
            }
            "字节数组" => {
                let mut 输出: Vec<u8> = Vec::new();
                match 实参.first().cloned() {
                    None => {}
                    Some(值::整数(n)) => {
                        if n < 0 {
                            return Err(self.构造运行时错误("ValueError", "negative count"));
                        }
                        if n > 100_000_000 {
                            return Err(self.构造运行时错误("MemoryError", "字节数组过大"));
                        }
                        输出 = vec![0u8; n as usize];
                    }
                    Some(v) => match &v {
                        值::字节数组(b) => 输出 = b.borrow().clone(),
                        值::字节串(b) => 输出 = b.as_ref().clone(),
                        值::文本(s) => 输出 = s.as_bytes().to_vec(),
                        其他 => {
                            let 项目 = self.迭代为列表(其他)?;
                            for 迭代项 in 项目 {
                                输出.push(self.取字节(&迭代项)?);
                            }
                        }
                    },
                }
                return Ok(值::字节数组(Rc::new(RefCell::new(输出))));
            }
            "列表" => {
                let v = 实参.first().cloned().unwrap_or(值::新建列表(Vec::new()));
                let 项目 = match v {
                    值::列表(l) => l.borrow().clone(),
                    其他 => self.迭代为列表(&其他)?,
                };
                return Ok(值::新建列表(项目));
            }
            "元组" => {
                let v = 实参.first().cloned().unwrap_or(值::元组(Rc::new(Vec::new())));
                let 项目 = match v {
                    值::元组(t) => t.as_ref().clone(),
                    其他 => self.迭代为列表(&其他)?,
                };
                return Ok(值::元组(Rc::new(项目)));
            }
            "字典" => {
                let mut d = 字典::新建();
                if let Some(v) = 实参.first() {
                    if let 值::字典(来源值) = v {
                        for (k, 值项) in 来源值.borrow().项() {
                            d.插入(k, 值项);
                        }
                    }
                }
                return Ok(值::新建字典(d));
            }
            "集合" => {
                let mut 集合值: Vec<值> = Vec::new();
                if let Some(v) = 实参.first() {
                    for 迭代项 in self.迭代为列表(v)? {
                        // 集合成员必须可哈希（CPython 语义）。
                        self.检查可哈希(&迭代项)?;
                        if !self.集合包含项(&集合值, &迭代项)? {
                            集合值.push(迭代项);
                        }
                    }
                }
                return Ok(值::新建集合(集合值));
            }
            "冻结集合" => {
                let mut 集合值: Vec<值> = Vec::new();
                if let Some(v) = 实参.first() {
                    for 迭代项 in self.迭代为列表(v)? {
                        // 冻结集合成员必须可哈希（CPython 语义）。
                        self.检查可哈希(&迭代项)?;
                        if !self.集合包含项(&集合值, &迭代项)? {
                            集合值.push(迭代项);
                        }
                    }
                }
                return Ok(值::冻结集合(Rc::new(集合值)));
            }
            _ => {}
        }
        // 异常类型：直接带上消息与参数元组。
        if t.是异常 {
            let 参数集 = 值::元组(Rc::new(实参.clone()));
            let 消息值 = match 实参.len() {
                0 => 值::文本(Rc::from("")),
                1 => 实参[0].clone(),
                _ => {
                    let mut 片段 = Vec::new();
                    for a in &实参 {
                        片段.push(self.表示(a)?);
                    }
                    值::文本(Rc::from(format!("({})", 片段.join(", ")).as_str()))
                }
            };
            let mut 字典 = HashMap::new();
            字典.insert("__消息__".to_string(), 消息值);
            字典.insert("实参".to_string(), 参数集);
            // 异常组：`异常组("消息", [子异常, ...])` 的第二个参数就是子异常列表。
            // CPython 里这是 `ExceptionGroup.__new__` 的语义，这里按形状识别。
            if 实参.len() == 2 && t.名称.borrow().as_str() == "异常组" {
                if let Some(项目) = match &实参[1] {
                    值::列表(l) => Some(l.borrow().clone()),
                    值::元组(ts) => Some(ts.as_ref().clone()),
                    _ => None,
                } {
                    // CPython：`ExceptionGroup("x", [])` 直接报错，要求非空序列。
                    if 项目.is_empty() {
                        return Err(self.构造运行时错误(
                            "ValueError",
                            "second argument (异常项) must be a non-empty sequence",
                        ));
                    }
                    字典.insert("异常".to_string(), 值::新建列表(项目));
                    // CPython 的 `ExceptionGroup.message` 是原始消息文本。
                    if let Some(值::文本(_)) = 字典.get("__消息__") {
                        字典.insert("消息".to_string(), 实参[0].clone());
                    }
                }
            }
            return Ok(值::新建实例(实例 {
                所属类: t.clone(),
                字典字段: RefCell::new(crate::快速表::转换(字典)),
                载荷: RefCell::new(None),
            }));
        }
        // 元类实例化：`类型("名", (基类,), 命名空间)` 或用户元类被调用。
        // 这里既创建类，又跑元类的 `__初始化__`。
        if self.是元类(t) {
            let 新文件值 = t.查特殊方法("__新建__", "__new__");
            let 值 = match 新文件值 {
                // 默认实现（`类型.__新建__`）直接由 VM 建类，才能拿到
                // 类关键字去调用 `__初始化子类__`。
                None => self.创建类值(t, &实参, &关键字实参)?,
                Some(f) if self.是默认类新建(&f) => {
                    self.创建类值(t, &实参, &关键字实参)?
                }
                Some(f) => {
                    let mut 全部 = vec![值::类型(t.clone())];
                    全部.extend(实参.iter().cloned());
                    let v = self.调用值(&f, 全部, 关键字实参.clone())?;
                    if !self.值是否实例(&v, t) {
                        return Ok(v);
                    }
                    v
                }
            };
            if let Some(initf) = t.查特殊方法("__初始化__", "__init__") {
                let mut 全部 = vec![值.clone()];
                全部.extend(实参);
                self.调用值(&initf, 全部, 关键字实参)?;
            }
            return Ok(值);
        }
        // 普通类：`__新建__` 走类自己的 MRO（`对象.__新建__` 提供默认实现），
        // 成功后调用类自己的 `__初始化__`。
        let 值 = match t.查特殊方法("__新建__", "__new__") {
            Some(f) => {
                let mut 全部 = vec![值::类型(t.clone())];
                全部.extend(实参.iter().cloned());
                let v = self.调用值(&f, 全部, 关键字实参.clone())?;
                if !self.值是否实例(&v, t) {
                    return Ok(v);
                }
                v
            }
            None => 值::新建实例(实例 {
                所属类: t.clone(),
                字典字段: RefCell::new(crate::快速表::转换(HashMap::new())),
                载荷: RefCell::new(None),
            }),
        };
        if let Some(initf) = t.查特殊方法("__初始化__", "__init__") {
            let mut 全部 = vec![值.clone()];
            全部.extend(实参);
            self.调用值(&initf, 全部, 关键字实参)?;
        }
        Ok(值)
    }

    /// `t` 是不是元类（`类型` 或它的子类）。
    pub(super) fn 是元类(&self, t: &Rc<crate::类型对象::类型对象>) -> bool {
        if Rc::ptr_eq(t, &self.解释器.内建类型表.类型类型) {
            return true;
        }
        let 类型标记 = &self.解释器.内建类型表.类型类型;
        t.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, 类型标记))
    }

    /// 找到的 `__新建__` 是不是 `类型.__新建__` 这个默认实现。
    pub(super) fn 是默认类新建(&self, v: &值) -> bool {
        let 类型标记 = &self.解释器.内建类型表.类型类型;
        match (v, 类型标记.取成员("__新建__")) {
            (值::内建(a), Some(值::内建(b))) => Rc::ptr_eq(a, &b),
            _ => false,
        }
    }

    /// `v` 是不是类型 `t` 的实例——包含「类对象是元类实例」这一层。
    pub(super) fn 值是否实例(&self, v: &值, t: &Rc<crate::类型对象::类型对象>) -> bool {
        match v {
            值::类型(tt) => {
                let 元信息 = tt
                    .元类
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| self.解释器.内建类型表.类型类型.clone());
                let 命中 = 元信息.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                命中
            }
            其他 => {
                let 其他值 = self.类型(其他);
                let 命中 = 其他值.方法解析顺序.borrow().iter().any(|b| Rc::ptr_eq(b, t));
                命中
            }
        }
    }

    /// 造一个类对象：解析参数、建类型、跑 `__设置名称__` 与 `__初始化子类__`。
    ///
    /// `args` 为 `[名字, 基类元组, 命名空间]`。类关键字（`元类=` 与
    /// `__初始化子类__` 的额外参数）从参数里传进来，`元类` 本身由调用方剔除。
    pub fn 创建类值(
        &mut self,
        元信息: &Rc<crate::类型对象::类型对象>,
        实参: &[值],
        关键字实参: &[(String, 值)],
    ) -> Result<值, 运行时错误> {
        if 实参.len() != 3 {
            return Err(self.构造运行时错误(
                "TypeError",
                format!(
                    "建类需要 3 个参数：名字、基类、命名空间，实际给了 {} 个",
                    实参.len()
                ),
            ));
        }
        let 类名值 = match &实参[0] {
            值::文本(s) => s.to_string(),
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("类名必须是文本，得到的是{}", 其他.类型名()),
                ))
            }
        };
        let mut 基础值类型集 = match &实参[1] {
            值::元组(项目) => {
                let mut 输出 = Vec::new();
                for 迭代项 in 项目.iter() {
                    match 迭代项 {
                        值::类型(t) => 输出.push(t.clone()),
                        其他 => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("基类必须是类型，得到的是{}", 其他.类型名()),
                            ))
                        }
                    }
                }
                输出
            }
            其他 => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("基类必须是元组，得到的是{}", 其他.类型名()),
                ))
            }
        };
        // 没有基类时隐式继承 `对象`，与 CPython 一致（`对象` 自己显式传空）。
        if 基础值类型集.is_empty() {
            基础值类型集.push(self.解释器.内建类型表.对象类型.clone());
        }
        // 命名空间：字典直接取；自定义映射用类体执行时记录下来的有序表。
        let (mut 字典, entries) = match &实参[2] {
            值::字典(d) => {
                let mut map = HashMap::new();
                let mut entries = Vec::new();
                for (k, v) in d.borrow().项() {
                    if let 值::文本(s) = &k {
                        map.insert(s.to_string(), v.clone());
                        entries.push((s.to_string(), v.clone()));
                    }
                }
                (map, entries)
            }
            _ => (HashMap::new(), Vec::new()),
        };
        let entries = self.线程.待定类项.take().unwrap_or(entries);
        // 自定义映射（`__准备__` 返回的实例）没法直接读出键值，用类体执行时
        // 记下的有序表补进类字典。
        for (k, v) in &entries {
            字典.insert(k.clone(), v.clone());
        }
        let 模块 = self
            .解释器
            .全局变量表
            .borrow()
            .get("__名称__")
            .cloned()
            .unwrap_or_else(|| 值::文本(Rc::from("内建")));
        字典.insert("__名称__".to_string(), 值::文本(Rc::from(类名值.as_str())));
        字典.insert("__限定名__".to_string(), 值::文本(Rc::from(类名值.as_str())));
        字典.entry("__模块__".to_string()).or_insert(模块);
        let t = crate::类型对象::新建类型(
            &类名值,
            &基础值类型集,
            字典,
            crate::类型对象::类型种类::对象,
            true,
        )?;
        *t.元类.borrow_mut() = Some(元信息.clone());
        // 1) `__设置名称__`：按类体里名字出现的顺序，对描述符挨个调用。
        for (名称, 值) in &entries {
            let 值类型 = self.类型(值);
            if let Some(setter) = 值类型.查特殊方法("__设置名称__", "__set_name__") {
                self.调用值(
                    &setter,
                    vec![
                        值.clone(),
                        值::类型(t.clone()),
                        值::文本(Rc::from(名称.as_str())),
                    ],
                    vec![],
                )?;
            }
        }
        // 2) `__初始化子类__`：沿 MRO 找最近的一个实现，只调一次。
        let mut 子串钩子 = None;
        for 基准 in t.方法解析顺序.borrow().iter().skip(1) {
            if let Some(f) = 基准.查特殊方法("__初始化子类__", "__init_subclass__") {
                子串钩子 = Some(f);
                break;
            }
        }
        if let Some(f) = 子串钩子 {
            let 全部 = vec![值::类型(t.clone())];
            let 关键字对组集: Vec<(String, 值)> = 关键字实参
                .iter()
                .filter(|(k, _)| k != "元类" && k != "元类")
                .cloned()
                .collect();
            self.调用值(&f, 全部, 关键字对组集)?;
        }
        Ok(值::类型(t))
    }

    /// 执行类体，把名字写进 `ns`（`__准备__` 返回的映射或新字典），
    /// 返回 `(命名空间, 按执行顺序记录的名字表格)`。
    pub(super) fn 执行类体(
        &mut self,
        代码值: &Rc<代码对象>,
        命名空间: 值,
    ) -> Result<(值, Vec<(String, 值)>), 运行时错误> {
        let 全局表 = self
            .线程
            .帧列表
            .last()
            .map(|f| f.全局变量表.clone())
            .unwrap_or_else(|| self.解释器.全局变量表.clone());
        let mut 帧 = self.取帧(代码值.clone(), 全局表, Vec::new());
        帧.类命名空间 = Some(命名空间.clone());
        let 基准 = self.线程.帧列表.len();
        self.线程.帧列表.push(帧);
        let 保留值之前值 = self.线程.保留已完成;
        self.线程.保留已完成 = true;
        let r = self.运行(基准);
        self.线程.保留已完成 = 保留值之前值;
        self.线程.帧列表.truncate(基准);
        r?;
        // `run` 会把结束的帧放进 `已完成`。
        let 已完成 = self.线程.已完成.take();
        let entries = match 已完成 {
            Some(f) => f.类项,
            None => Vec::new(),
        };
        // 命名空间可能被 `__准备__` 换成了别的映射，直接用帧里记的那个。
        Ok((命名空间, entries))
    }

}
