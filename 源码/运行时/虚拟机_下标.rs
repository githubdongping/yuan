use super::*;

impl 虚拟机 {
    // —— 下标 ——

    /// 把索引值归一成整数：`真`/`假` 当 0/1，自定义对象走 `__索引__` 槽。
    pub fn 归一化下标(&mut self, 下标: &值) -> Result<值, 运行时错误> {
        match 下标 {
            值::整数(_) => Ok(下标.clone()),
            值::布尔(b) => Ok(值::整数(*b as i64)),
            值::实例(i) => {
                let t = i.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__索引__", "__index__") {
                    let r = self.调用值(&f, vec![下标.clone()], vec![])?;
                    return self.归一化下标(&r);
                }
                Ok(下标.clone())
            }
            _ => Ok(下标.clone()),
        }
    }

    pub fn 取项(&mut self, 对象: &值, 下标: &值) -> Result<值, 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            // 惰性范围按下标取值：先算长度、再算偏移，不materialize。
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    let n = if step > 0 {
                        if 结束 <= 当前值 { 0 } else { (结束 - 当前值 + step - 1) / step }
                    } else if 结束 >= 当前值 {
                        0
                    } else {
                        (当前值 - 结束 + (-step) - 1) / (-step)
                    };
                    if matches!(下标, 值::切片(_)) {
                        // 切片：范围本身不materialize，切片时才展开成列表。
                        let mut 项目 = Vec::new();
                        let mut 当前 = 当前值;
                        while (step > 0 && 当前 < 结束) || (step < 0 && 当前 > 结束) {
                            项目.push(值::整数(当前));
                            当前 += step;
                        }
                        drop(借用值);
                        let 列表值 = 值::新建列表(项目);
                        return self.取项(&列表值, 下标);
                    }
                    let 值::整数(i) = 下标 else {
                        return Err(self.构造运行时错误("TypeError", "范围的索引必须是整数"));
                    };
                    let i = if *i < 0 { i + n } else { *i };
                    if i < 0 || i >= n {
                        return Err(self.构造运行时错误(
                            "IndexError",
                            format!("范围索引越界：{}", i),
                        ));
                    }
                    return Ok(值::整数(当前值 + i * step));
                }
                drop(借用值);
                Err(self.构造运行时错误("TypeError", "这个迭代器不支持下标"))
            }
            值::列表(l) => {
                let 项目 = l.borrow();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片(_) => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::新建列表(输出))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::元组(t) => {
                let 项目 = t.as_ref().clone();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("元组索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片(_) => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::元组(Rc::new(输出)))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("元组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::文本(s) => {
                let chars: Vec<char> = s.chars().collect();
                match 下标 {
                    值::整数(i) => {
                        let n = chars.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("文本索引越界：{}", i),
                            ));
                        }
                        Ok(值::文本(Rc::from(chars[i as usize].to_string().as_str())))
                    }
                    值::切片(_) => {
                        let 输出 = self.切片项目(&chars, 下标)?;
                        Ok(值::文本(Rc::from(输出.iter().collect::<String>().as_str())))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("文本的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节串(b) => {
                let 项目: Vec<值> = b.iter().map(|x| 值::整数(*x as i64)).collect();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节串索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片(_) => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::字节串(Rc::new(
                            输出.iter().map(|v| v.取整数().unwrap_or(0) as u8).collect(),
                        )))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节串的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节数组(b) => {
                let 项目: Vec<值> = b
                    .borrow()
                    .iter()
                    .map(|x| 值::整数(*x as i64))
                    .collect();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        Ok(项目[i as usize].clone())
                    }
                    值::切片(_) => {
                        let 输出 = self.切片项目(&项目, 下标)?;
                        Ok(值::字节数组(Rc::new(RefCell::new(
                            输出.iter().map(|v| v.取整数().unwrap_or(0) as u8).collect(),
                        ))))
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::内存视图(m) => {
                match 下标 {
                    值::整数(i) => {
                        if m.形状.len() > 1 {
                            // 多维：返回降一维的子视图（与 CPython 一致）。
                            let n = m.长度() as i64;
                            let i = if *i < 0 { i + n } else { *i };
                            if i < 0 || i >= n {
                                return Err(self.构造运行时错误(
                                    "IndexError",
                                    format!("内存视图索引越界：{}", i),
                                ));
                            }
                            return Ok(值::内存视图(Rc::new(m.子视图(i as usize))));
                        }
                        let n = m.长度() as i64;
                        let i = if *i < 0 { i + n } else { *i };
                        if i < 0 || i >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("内存视图索引越界：{}", i),
                            ));
                        }
                        match m.解码(i as usize) {
                            Some(v) => Ok(v),
                            None => Err(self.构造运行时错误(
                                "ValueError",
                                "无法解码内存视图元素",
                            )),
                        }
                    }
                    值::切片(_) => {
                        if m.形状.len() > 1 && m.步长.first().copied() != Some(m.项大小 as isize) {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "多维内存视图切片暂只支持步长 1",
                            ));
                        }
                        let n = m.长度() as i64;
                        let (起点, 停止值, 状态) = self.切片边界(m.长度(), 下标)?;
                        let s = 起点.max(0).min(n) as usize;
                        let e = 停止值.max(s as i64).min(n) as usize;
                        if 状态 > 0 {
                            Ok(值::内存视图(Rc::new(m.首维切片(
                                s,
                                e as isize,
                                状态 as isize,
                            ))))
                        } else {
                            let 序列值2 = (起点.max(0).min(n) as usize).min(n.saturating_sub(1) as usize);
                            let 第二值: isize = if 停止值 < 0 { -1 } else { 停止值.min(n) as isize };
                            Ok(值::内存视图(Rc::new(m.首维切片(
                                序列值2,
                                第二值,
                                状态 as isize,
                            ))))
                        }
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("内存视图的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                self.检查可哈希(下标)?;
                if let Some(v) = d.borrow().取(下标) {
                    return Ok(v.clone());
                }
                // `__缺失__` 钩子。
                let t = self.解释器.内建类型表.字典类型.clone();
                if let Some(missing) = t.查特殊方法("__缺失__", "__missing__") {
                    let 字典值 = 对象.clone();
                    return self.调用值(&missing, vec![字典值, 下标.clone()], vec![]);
                }
                {
                    let 已显示 = self.表示(下标)?;
                    Err(self.构造运行时错误("KeyError", format!("字典里没有键 {}", 已显示)))
                }
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__获取项__", "__getitem__") {
                    return self.调用值(&f, vec![对象.clone(), 下标.clone()], vec![]);
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标访问", 对象.类型名()),
                ))
            }
            值::类型(_) => {
                // 类对象的下标看元类（`颜色["红"]` 走 `type(颜色).__getitem__`）。
                let 元 = self.类型(对象);
                match 元.查特殊方法("__获取项__", "__getitem__") {
                    Some(f) => {
                        self.调用值(&f, vec![对象.clone(), 下标.clone()], vec![])
                    }
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("「类型」不支持下标访问"),
                    )),
                }
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标访问", 其他.类型名()),
            )),
        }
    }

    pub fn 设项(&mut self, 对象: &值, 下标: &值, 值: 值) -> Result<(), 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            值::列表(l) => {
                let mut 项目 = l.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        项目[i as usize] = 值;
                        Ok(())
                    }
                    值::切片(_) => {
                        let 新值条目集 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
                        if 状态 == 1 {
                            // 普通切片：整段替换，长度可变（与 CPython 一致）。
                            let 起 = 起点.max(0) as usize;
                            let 止 = 停止值.max(0) as usize;
                            let n = 项目.len();
                            let 起 = 起.min(n);
                            let 止 = 止.max(起).min(n);
                            项目.splice(起..止, 新值条目集.into_iter());
                            return Ok(());
                        }
                        // 扩展切片：长度必须与目标位置数一致。
                        let mut 目标集: Vec<i64> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        }
                        if 目标集.len() != 新值条目集.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                format!(
                                    "扩展切片赋值长度不匹配：目标 {} 个，给 {} 个",
                                    目标集.len(),
                                    新值条目集.len()
                                ),
                            ));
                        }
                        for (位置, 新项) in 目标集.into_iter().zip(新值条目集.into_iter()) {
                            let 位置 = if 位置 < 0 {
                                位置 + 项目.len() as i64
                            } else {
                                位置
                            };
                            if 位置 >= 0 && (位置 as usize) < 项目.len() {
                                项目[位置 as usize] = 新项;
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字节数组(b) => {
                let mut bytes = b.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = bytes.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("字节数组索引越界：{}", i),
                            ));
                        }
                        bytes[i as usize] = self.取字节(&值)?;
                        Ok(())
                    }
                    值::切片(_) => {
                        let 新值条目集 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(bytes.len(), 下标)?;
                        let mut 目标集: Vec<usize> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 && i < bytes.len() as i64 {
                                目标集.push(i as usize);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 && i >= 0 {
                                目标集.push(i as usize);
                                i += 状态;
                            }
                        }
                        if 新值条目集.len() != 目标集.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "字节数组的切片赋值必须等长（暂不支持改变长度）",
                            ));
                        }
                        for (位置, item) in 目标集.iter().zip(新值条目集.iter()) {
                            bytes[*位置] = self.取字节(item)?;
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("字节数组的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::内存视图(m) => {
                if !m.可写 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "内存视图来自不可变对象，不能赋值",
                    ));
                }
                match 下标 {
                    值::整数(i) => {
                        let n = m.长度() as i64;
                        let i = if *i < 0 { i + n } else { *i };
                        if i < 0 || i >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("内存视图索引越界：{}", i),
                            ));
                        }
                        if !m.编码(i as usize, &值) {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                "内存视图元素赋值失败（格式不支持）",
                            ));
                        }
                        Ok(())
                    }
                    值::切片(_) => {
                        let 条目 = self.迭代为列表(&值)?;
                        let (起点, 停止值, 状态) = self.切片边界(m.长度(), 下标)?;
                        let mut 位置集: Vec<usize> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 && i < m.长度() as i64 {
                                位置集.push(i as usize);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 && i >= 0 {
                                位置集.push(i as usize);
                                i += 状态;
                            }
                        }
                        if 位置集.len() != 条目.len() {
                            return Err(self.构造运行时错误(
                                "ValueError",
                                "内存视图的切片赋值必须等长",
                            ));
                        }
                        for (位置, 项) in 位置集.iter().zip(条目.iter()) {
                            if !m.编码(*位置, 项) {
                                return Err(self.构造运行时错误(
                                    "TypeError",
                                    "内存视图元素赋值失败（格式不支持）",
                                ));
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("内存视图的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                self.检查可哈希(下标)?;
                d.borrow_mut().插入(下标.clone(), 值);
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__设置项__", "__setitem__") {
                    self.调用值(&f, vec![对象.clone(), 下标.clone(), 值], vec![])?;
                    return Ok(());
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标赋值", 对象.类型名()),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标赋值", 其他.类型名()),
            )),
        }
    }

    pub fn 删项(&mut self, 对象: &值, 下标: &值) -> Result<(), 运行时错误> {
        let 下标 = &self.归一化下标(下标)?;
        match 对象 {
            值::列表(l) => {
                let mut 项目 = l.borrow_mut();
                match 下标 {
                    值::整数(i) => {
                        let n = 项目.len();
                        let i = if *i < 0 { i + n as i64 } else { *i };
                        if i < 0 || i as usize >= n {
                            return Err(self.构造运行时错误(
                                "IndexError",
                                format!("列表索引越界：{}", i),
                            ));
                        }
                        项目.remove(i as usize);
                        Ok(())
                    }
                    值::切片(_) => {
                        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
                        let mut 目标集: Vec<i64> = Vec::new();
                        let mut i = 起点;
                        if 状态 > 0 {
                            while i < 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        } else {
                            while i > 停止值 {
                                目标集.push(i);
                                i += 状态;
                            }
                        }
                        // 从后往前删，避免下标漂移。
                        目标集.sort_unstable();
                        for 位置 in 目标集.into_iter().rev() {
                            if 位置 >= 0 && (位置 as usize) < 项目.len() {
                                项目.remove(位置 as usize);
                            }
                        }
                        Ok(())
                    }
                    其他 => Err(self.构造运行时错误(
                        "TypeError",
                        format!("列表的索引必须是整数，得到的是{}", 其他.类型名()),
                    )),
                }
            }
            值::字典(d) => {
                self.检查可哈希(下标)?;
                if d.borrow_mut().移除(下标).is_none() {
                    let 已显示 = self.表示(下标)?;
                    return Err(self.构造运行时错误("KeyError", format!("字典里没有键 {}", 已显示)));
                }
                Ok(())
            }
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__删除项__", "__delitem__") {
                    self.调用值(&f, vec![对象.clone(), 下标.clone()], vec![])?;
                    return Ok(());
                }
                Err(self.构造运行时错误(
                    "TypeError",
                    format!("{} 不支持下标删除", 对象.类型名()),
                ))
            }
            其他 => Err(self.构造运行时错误(
                "TypeError",
                format!("{} 不支持下标删除", 其他.类型名()),
            )),
        }
    }

    /// 计算切片边界：返回 `(起始, 结束, 步长)`，结束为开区间。
    pub(super) fn 切片边界(&self, len: usize, 下标: &值) -> Result<(i64, i64, i64), 运行时错误> {
        let (下界, 上界, step) = match 下标 {
            值::切片(d) => (&d.下界, &d.上界, &d.步长),
            _ => return Ok((0, len as i64, 1)),
        };
        let n = len as i64;
        let 状态 = match step {
            Some(s) => s.取整数().unwrap_or(1),
            None => 1,
        };
        if 状态 == 0 {
            return Err(self.构造运行时错误("ValueError", "切片的步长不能为 0"));
        }
        if 状态 > 0 {
            let mut 起点 = match 下界 {
                Some(v) => v.取整数().unwrap_or(0),
                None => 0,
            };
            let mut 停止值 = match 上界 {
                Some(v) => v.取整数().unwrap_or(n),
                None => n,
            };
            if 起点 < 0 {
                起点 += n;
                if 起点 < 0 {
                    起点 = 0;
                }
            }
            if 停止值 < 0 {
                停止值 += n;
                if 停止值 < 0 {
                    停止值 = 0;
                }
            }
            Ok((起点.min(n), 停止值.min(n), 状态))
        } else {
            // Python 的规则：负步长时缺省的起点是「末尾」，缺省的终点是「0 之前」（-1）。
            // 这个 -1 是**哨兵**，绝不能被当成显式负索引去加 n —— 否则 `[::-1]` 会算成空列表。
            let mut 起点 = match 下界 {
                Some(v) => v.取整数().unwrap_or(n - 1),
                None => n - 1,
            };
            let 停止值 = match 上界 {
                Some(v) => {
                    let mut s = v.取整数().unwrap_or(-1);
                    if s < 0 {
                        s += n;
                        if s < 0 {
                            s = -1;
                        }
                    }
                    s
                }
                None => -1,
            };
            if 起点 < 0 {
                起点 += n;
                if 起点 < 0 {
                    起点 = -1;
                }
            }
            Ok((起点.min(n - 1), 停止值, 状态))
        }
    }

    /// 按切片取出元素。
    pub(super) fn 切片项目<T: Clone>(&self, 项目: &[T], 下标: &值) -> Result<Vec<T>, 运行时错误> {
        let (起点, 停止值, 状态) = self.切片边界(项目.len(), 下标)?;
        let n = 项目.len() as i64;
        let mut 输出 = Vec::new();
        let mut i = 起点;
        if 状态 > 0 {
            while i < 停止值 && i < n {
                if i >= 0 {
                    输出.push(项目[i as usize].clone());
                }
                i += 状态;
            }
        } else {
            while i > 停止值 && i >= 0 {
                if i < n {
                    输出.push(项目[i as usize].clone());
                }
                i += 状态;
            }
        }
        Ok(输出)
    }

}
