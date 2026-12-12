use super::*;

impl 虚拟机 {
    // —— 运算 ——

    /// 任意精度整数的二元运算。
    pub(super) fn 大整数二元(&mut self, 操作: 二元运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => {
                return Err(self.构造运行时错误(
                    "TypeError",
                    format!("不支持的操作：{} 和 {}", a.类型名(), b.类型名()),
                ))
            }
        };
        match 操作 {
            加 => Ok(值::自动整数(x.加(&y))),
            减 => Ok(值::自动整数(x.减(&y))),
            乘 => Ok(值::自动整数(x.乘(&y))),
            除 => {
                if y.是否为零() {
                    return Err(self.构造运行时错误("ZeroDivisionError", "除以零"));
                }
                Ok(值::浮点(x.到_f64() / y.到_f64()))
            }
            整除 => {
                let (q, _) = self.大整数除法取余(&x, &y)?;
                Ok(值::自动整数(q))
            }
            取模 => {
                let (_, r) = self.大整数除法取余(&x, &y)?;
                Ok(值::自动整数(r))
            }
            幂 => self.大整数幂(&值::自动整数(x), &值::自动整数(y)),
            左移 => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.构造运行时错误("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.构造运行时错误("OverflowError", "移位数超出范围"));
                }
                Ok(值::自动整数(x.左移(n as u32)))
            }
            右移 => {
                let n = y
                    .到_i64()
                    .ok_or_else(|| self.构造运行时错误("OverflowError", "移位数太大"))?;
                if !(0..=1_000_000).contains(&n) {
                    return Err(self.构造运行时错误("OverflowError", "移位数超出范围"));
                }
                let (q, _) = self.大整数除法取余(&x, &crate::大整数::大整数::一().左移(n as u32))?;
                Ok(值::自动整数(q))
            }
            按位或 | 按位异或 | 按位与 => Err(self.构造运行时错误(
                "TypeError",
                "大整数的按位运算暂未实现（请先用 整数() 收窄到 64 位）",
            )),
            _ => Err(self.构造运行时错误("TypeError", "不支持的大整数运算")),
        }
    }

    /// 大整数整除与取余，按 Python 语义：商向下取整，余数与被除数同号。
    pub(super) fn 大整数除法取余(
        &mut self,
        x: &crate::大整数::大整数,
        y: &crate::大整数::大整数,
    ) -> Result<(crate::大整数::大整数, crate::大整数::大整数), 运行时错误> {
        if y.是否为零() {
            return Err(self.构造运行时错误("ZeroDivisionError", "整数除零"));
        }
        let (q, r) = x
            .除余(y)
            .ok_or_else(|| self.构造运行时错误("ZeroDivisionError", "整数除零"))?;
        if !r.是否为零() && (r.负 != y.负) {
            Ok((q.减(&crate::大整数::大整数::一()), r.加(y)))
        } else {
            Ok((q, r))
        }
    }

    /// 大整数幂：指数必须是非负且不大，结果位数也设上限。
    pub(super) fn 大整数幂(&mut self, a: &值, b: &值) -> Result<值, 运行时错误> {
        let (x, y) = match (a.大整数值(), b.大整数值()) {
            (Some(x), Some(y)) => (x, y),
            _ => return Err(self.构造运行时错误("TypeError", "乘方的操作数不是整数")),
        };
        if y.负 {
            return Ok(值::浮点(x.到_f64().powf(y.到_f64())));
        }
        let n = match y.到_i64() {
            Some(n) if n >= 0 => n as u32,
            _ => return Err(self.构造运行时错误("OverflowError", "乘方的指数太大")),
        };
        let 位集 = x.位长().saturating_mul(n as usize);
        if 位集 > 8_000_000 {
            return Err(self.构造运行时错误(
                "OverflowError",
                "乘方结果太大（超过 8 兆位），已拒绝计算",
            ));
        }
        Ok(值::自动整数(x.幂(n)))
    }

    pub fn 二元运算(&mut self, 操作: 二元运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 二元运算::*;
        // 任意精度整数：只要有一边是大整数，整体走高精度路径。
        if matches!(a, 值::大整数(_)) || matches!(b, 值::大整数(_)) {
            return self.大整数二元(操作, a, b);
        }
        // 内建类型的快速路径。
        match (操作, a, b) {
            (取模, 值::文本(f), 其他) => {
                return self.百分号格式化(f, 其他);
            }
            (按位或, 值::字典(x), 值::字典(y)) => {
                let mut d = crate::值模块::字典::新建();
                for (k, v) in x.borrow().项() {
                    d.插入(k, v);
                }
                for (k, v) in y.borrow().项() {
                    d.插入(k, v);
                }
                return Ok(值::新建字典(d));
            }
            (加, 值::文本(x), 值::文本(y)) => {
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                return Ok(值::文本(Rc::from(s.as_str())));
            }
            (加, 值::列表(x), 值::列表(y)) => {
                let mut v = x.borrow().clone();
                v.extend(y.borrow().iter().cloned());
                return Ok(值::新建列表(v));
            }
            (加, 值::元组(x), 值::元组(y)) => {
                let mut v = x.as_ref().clone();
                v.extend(y.iter().cloned());
                return Ok(值::元组(Rc::new(v)));
            }
            (加, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_add(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).加(&转大整数(&值::整数(*y)))),
                })
            }
            (减, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_sub(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).减(&转大整数(&值::整数(*y)))),
                })
            }
            (乘, 值::整数(x), 值::整数(y)) => {
                return Ok(match x.checked_mul(*y) {
                    Some(v) => 值::整数(v),
                    None => 值::自动整数(转大整数(&值::整数(*x)).乘(&转大整数(&值::整数(*y)))),
                })
            }
            (左移, 值::整数(x), 值::整数(y)) => {
                if *y < 0 {
                    return Err(self.构造运行时错误("ValueError", "负数移位"));
                }
                if *y >= 127 {
                    return Ok(值::自动整数(转大整数(&值::整数(*x)).左移(*y as u32)));
                }
                let 宽值 = (*x as i128) << (*y as u32);
                return Ok(match i64::try_from(宽值) {
                    Ok(v) => 值::整数(v),
                    Err(_) => 值::自动整数(转大整数(&值::整数(*x)).左移(*y as u32)),
                });
            }
            (右移, 值::整数(x), 值::整数(y)) => {
                if *y < 0 {
                    return Err(self.构造运行时错误("ValueError", "负数移位"));
                }
                // 算术右移等价于「除以 2 的幂并向下取整」，负数也正确。
                if *y >= 63 {
                    return Ok(值::整数(if *x < 0 { -1 } else { 0 }));
                }
                return Ok(值::整数(*x >> (*y as u32)));
            }
            (按位或, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x | *y)),
            (按位异或, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x ^ *y)),
            (按位与, 值::整数(x), 值::整数(y)) => return Ok(值::整数(*x & *y)),
            (乘, 值::文本(x), 值::整数(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                return Ok(值::文本(Rc::from(x.repeat(n).as_str())));
            }
            (乘, 值::列表(x), 值::整数(y)) => {
                let n = if *y < 0 { 0 } else { *y as usize };
                let mut v = Vec::new();
                for _ in 0..n {
                    v.extend(x.borrow().iter().cloned());
                }
                return Ok(值::新建列表(v));
            }
            _ => {}
        }
        // 集合类运算：`集合`/`冻结集合`/字典视图（与 CPython 的 Set 抽象一致）。
        if matches!(操作, 按位或 | 按位与 | 按位异或 | 减) {
            let 起始值 = 集合类元素(a);
            let 字符串缓冲 = 集合类元素(b);
            if let (Some(xs), Some(ys)) = (起始值, 字符串缓冲) {
                let mut 输出: Vec<值> = Vec::new();
                match 操作 {
                    按位或 => {
                        for x in xs.iter().chain(ys.iter()) {
                            if !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    按位与 => {
                        for x in xs.iter() {
                            if ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    减 => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                    }
                    按位异或 => {
                        for x in xs.iter() {
                            if !ys.contains(x) && !输出.contains(x) {
                                输出.push(x.clone());
                            }
                        }
                        for y in ys.iter() {
                            if !xs.contains(y) && !输出.contains(y) {
                                输出.push(y.clone());
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                // CPython 的 Set 抽象：结果类型跟随左操作数（冻结集合 与 集合 混算时）。
                if matches!(a, 值::冻结集合(_)) {
                    return Ok(值::冻结集合(std::rc::Rc::new(输出)));
                }
                return Ok(值::新建集合(输出));
            }
        }
        if matches!(a, 值::十进制(_)) || matches!(b, 值::十进制(_)) {
            let (x, y) = match (转十进制(a), 转十进制(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        format!(
                            "十进制不能与 {} 直接运算",
                            if matches!(a, 值::十进制(_)) {
                                b.类型名()
                            } else {
                                a.类型名()
                            }
                        ),
                    ))
                }
            };
            if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                return self.十进制运算(操作, x, y);
            }
        }
        if matches!(a, 值::分数(_, _)) || matches!(b, 值::分数(_, _)) {
            if matches!(a, 值::浮点(_)) || matches!(b, 值::浮点(_)) {
                let (x, y) = (转浮点(a), 转浮点(b));
                if let (Some(x), Some(y)) = (x, y) {
                    if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                        return self.数值运算(
                            操作,
                            crate::值模块::数值::浮点(x),
                            crate::值模块::数值::浮点(y),
                        );
                    }
                }
            } else if let (Some(x), Some(y)) = (转分数(a), 转分数(b)) {
                if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                    return self.分数运算(操作, x, y);
                }
            }
        }
        // 数值塔。
        if matches!(a, 值::复数(_, _)) || matches!(b, 值::复数(_, _)) {
            if let (Some(x), Some(y)) = (转复数(a), 转复数(b)) {
                if matches!(操作, 加 | 减 | 乘 | 除 | 幂) {
                    return self.复数运算(操作, x, y);
                }
                return Err(self.构造运行时错误(
                    "TypeError",
                    "复数不支持整除、取模和移位",
                ));
            }
        }
        if let (Some(x), Some(y)) = (a.取数值(), b.取数值()) {
            if matches!(操作, 加 | 减 | 乘 | 除 | 整除 | 取模 | 幂) {
                return Ok(self.数值运算(操作, x, y)?);
            }
        }
        // 特殊方法分派。
        let (中文值2, 英文值) = 二元槽位(操作);
        let 表值 = self.类型(a);
        if let Some(f) = 表值.查特殊方法(中文值2, 英文值) {
            let r = self.调用值(&f, vec![a.clone(), b.clone()], vec![])?;
            if !matches!(r, 值::未实现) {
                return Ok(r);
            }
        }
        // 反向分派。
        if let Some((rcn, ren)) = 反射二元槽位(操作) {
            let 回溯值 = self.类型(b);
            if let Some(f) = 回溯值.查特殊方法(rcn, ren) {
                let r = self.调用值(&f, vec![b.clone(), a.clone()], vec![])?;
                if !matches!(r, 值::未实现) {
                    return Ok(r);
                }
            }
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!(
                "不支持的运算：{} {} {}",
                a.类型名(),
                操作.符号(),
                b.类型名()
            ),
        ))
    }

    /// `%` 字符串格式化（CPython 风格）。
    pub(super) fn 百分号格式化(&mut self, fmt: &str, arg: &值) -> Result<值, 运行时错误> {
        let mut 已使用 = 0usize;
        let (项目, named) = match arg {
            值::元组(t) => (t.as_ref().clone(), None),
            值::字典(d) => (Vec::new(), Some(d.clone())),
            其他 => (vec![其他.clone()], None),
        };
        let mut 输出 = String::new();
        let chars: Vec<char> = fmt.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c != '%' {
                输出.push(c);
                i += 1;
                continue;
            }
            i += 1;
            if i < chars.len() && chars[i] == '%' {
                输出.push('%');
                i += 1;
                continue;
            }
            let mut 左侧值 = false;
            let mut 加号值 = false;
            let mut 空格值 = false;
            let mut 零值 = false;
            let mut 井号值 = false;
            while i < chars.len() {
                match chars[i] {
                    '-' => 左侧值 = true,
                    '+' => 加号值 = true,
                    ' ' => 空格值 = true,
                    '0' => 零值 = true,
                    '#' => 井号值 = true,
                    _ => break,
                }
                i += 1;
            }
            let mut 宽度 = 0usize;
            if i < chars.len() && chars[i] == '*' {
                // `%*d`：宽度由下一个位置参数给出（负数表示左对齐）。
                if named.is_some() {
                    return Err(self.构造运行时错误("TypeError", "命名格式不支持 * 宽度"));
                }
                i += 1;
                let w = match 项目.get(已使用) {
                    Some(值::整数(n)) => *n as i64,
                    Some(值::布尔(b)) => {
                        if *b {
                            1
                        } else {
                            0
                        }
                    }
                    Some(_) => {
                        return Err(self.构造运行时错误("TypeError", "%* 的宽度必须是整数"))
                    }
                    None => return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足")),
                };
                已使用 += 1;
                if w < 0 {
                    左侧值 = true;
                    宽度 = (-w) as usize;
                } else {
                    宽度 = w as usize;
                }
            } else {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    宽度 = 宽度 * 10 + chars[i].to_digit(10).unwrap() as usize;
                    i += 1;
                }
            }
            let mut 精度值: Option<usize> = None;
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                if i < chars.len() && chars[i] == '*' {
                    // `%.*f`：精度由下一个位置参数给出。
                    if named.is_some() {
                        return Err(self.构造运行时错误("TypeError", "命名格式不支持 * 精度"));
                    }
                    i += 1;
                    let p = match 项目.get(已使用) {
                        Some(值::整数(n)) => (*n).max(0) as usize,
                        Some(_) => {
                            return Err(self.构造运行时错误("TypeError", "%.* 的精度必须是整数"))
                        }
                        None => {
                            return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足"))
                        }
                    };
                    已使用 += 1;
                    精度值 = Some(p);
                } else {
                    let mut p = 0usize;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        p = p * 10 + chars[i].to_digit(10).unwrap() as usize;
                        i += 1;
                    }
                    精度值 = Some(p);
                }
            }
            let mut 键值: Option<String> = None;
            if i < chars.len() && chars[i] == '(' {
                let mut k = String::new();
                i += 1;
                while i < chars.len() && chars[i] != ')' {
                    k.push(chars[i]);
                    i += 1;
                }
                i += 1;
                键值 = Some(k);
            }
            if i >= chars.len() {
                return Err(self.构造运行时错误("ValueError", "格式字符串在 % 处意外结束"));
            }
            let 转换 = chars[i];
            i += 1;
            let v = if let Some(k) = 键值 {
                match &named {
                    Some(d) => {
                        match d.borrow().取(&值::文本(Rc::from(k.as_str()))) {
                            Some(x) => x.clone(),
                            None => {
                                return Err(self.构造运行时错误(
                                    "KeyError",
                                    format!("格式字符串的键 “{}” 不存在", k),
                                ))
                            }
                        }
                    }
                    None => {
                        return Err(self.构造运行时错误(
                            "TypeError",
                            "命名格式需要字典参数",
                        ))
                    }
                }
            } else if 已使用 < 项目.len() {
                let v = 项目[已使用].clone();
                已使用 += 1;
                v
            } else {
                return Err(self.构造运行时错误("TypeError", "格式字符串的参数不足"));
            };
            let 主体 = self.百分号项(转换, &v, 精度值, 井号值)?;
            输出.push_str(&填充文本(主体, 宽度, 左侧值, 零值, 加号值, 空格值));
        }
        if named.is_none() && 已使用 < 项目.len() {
            return Err(self.构造运行时错误("TypeError", "格式字符串还有多余参数"));
        }
        Ok(值::文本(Rc::from(输出.as_str())))
    }

    pub(super) fn 百分号项(
        &mut self,
        转换: char,
        v: &值,
        精度值: Option<usize>,
        井号值: bool,
    ) -> Result<String, 运行时错误> {
        let 转为浮点 = |v: &值| -> Option<f64> { v.取数值().map(|n| n.取浮点()) };
        let 取整数 = |v: &值| -> Option<i128> {
            match v {
                值::整数(n) => Some(*n as i128),
                值::布尔(b) => Some(if *b { 1 } else { 0 }),
                值::浮点(f) => Some(*f as i128),
                _ => None,
            }
        };
        match 转换 {
            's' => {
                let mut s = self.转文本(v)?;
                if let Some(p) = 精度值 {
                    s = s.chars().take(p).collect();
                }
                Ok(s)
            }
            'r' | 'a' => self.表示(v),
            'd' | 'i' | 'u' => match v {
                值::大整数(b) => Ok(b.到文本()),
                _ => match 取整数(v) {
                    Some(n) => Ok(n.to_string()),
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("%{} 需要整数", 转换),
                    )),
                },
            },
            'x' | 'X' | 'o' => match v {
                值::大整数(_) => Err(self.构造运行时错误(
                    "TypeError",
                    "大整数的进制格式暂不支持",
                )),
                _ => match 取整数(v) {
                    Some(n) => {
                        let 主体 = match 转换 {
                            'x' => format!("{:x}", n),
                            'X' => format!("{:X}", n),
                            _ => format!("{:o}", n),
                        };
                        if 井号值 {
                            Ok(match 转换 {
                                'x' => format!("0x{}", 主体),
                                'X' => format!("0X{}", 主体),
                                _ => format!("0o{}", 主体),
                            })
                        } else {
                            Ok(主体)
                        }
                    }
                    None => Err(self.构造运行时错误(
                        "TypeError",
                        format!("%{} 需要整数", 转换),
                    )),
                },
            },
            'f' | 'F' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6);
                    Ok(format!("{:.*}", p, x))
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'e' | 'E' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6);
                    let s = format!("{:.*e}", p, x);
                    let (尾数, exp) = s.split_once('e').unwrap_or((s.as_str(), "0"));
                    let e: i32 = exp.parse().unwrap_or(0);
                    let mut 输出 = format!(
                        "{}e{}{:02}",
                        尾数,
                        if e < 0 { '-' } else { '+' },
                        e.abs()
                    );
                    if 转换 == 'E' {
                        输出 = 输出.to_uppercase();
                    }
                    Ok(输出)
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'g' | 'G' => match 转为浮点(v) {
                Some(x) => {
                    let p = 精度值.unwrap_or(6).max(1);
                    Ok(格式化通用(x, p, 转换 == 'G'))
                }
                None => Err(self.构造运行时错误("TypeError", format!("%{} 需要数字", 转换))),
            },
            'c' => match v {
                值::文本(s) if s.chars().count() == 1 => Ok(s.to_string()),
                值::整数(n) => match u32::try_from(*n).ok().and_then(char::from_u32) {
                    Some(c) => Ok(c.to_string()),
                    None => Err(self.构造运行时错误("ValueError", "%c 的整数超出范围")),
                },
                _ => Err(self.构造运行时错误("TypeError", "%c 需要整数或单字符文本")),
            },
            其他 => Err(self.构造运行时错误(
                "ValueError",
                format!("不支持的格式字符 “{}”", 其他),
            )),
        }
    }

    pub(super) fn 数值运算(&mut self, 操作: 二元运算, x: crate::值模块::数值, y: crate::值模块::数值) -> Result<值, 运行时错误> {
        use crate::值模块::数值;
        use 二元运算::*;
        let 两者值整数 = x.是整数值() && y.是整数值();
        match 操作 {
            加 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_add(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 + b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() + y.取浮点()))
            }
            减 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_sub(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 - b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() - y.取浮点()))
            }
            乘 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    return Ok(match a.checked_mul(b) {
                        Some(v) => 值::整数(v),
                        None => 值::浮点(a as f64 * b as f64),
                    });
                }
                Ok(值::浮点(x.取浮点() * y.取浮点()))
            }
            除 => {
                if y.取浮点() == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "除以零"));
                }
                Ok(值::浮点(x.取浮点() / y.取浮点()))
            }
            整除 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "整数除以零"));
                    }
                    return Ok(值::整数(整除取余(a, b).0));
                }
                if y.取浮点() == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "整除的除数为零"));
                }
                Ok(值::浮点((x.取浮点() / y.取浮点()).floor()))
            }
            取模 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "整数取模除以零"));
                    }
                    return Ok(值::整数(整除取余(a, b).1));
                }
                // 浮点也一样：Python 的 `%` 结果与除数同号，不是 C 的 `fmod`。
                let (xf, yf) = (x.取浮点(), y.取浮点());
                if yf == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "浮点取模除以零"));
                }
                Ok(值::浮点(xf - (xf / yf).floor() * yf))
            }
            幂 => {
                if 两者值整数 {
                    let (a, b) = (x.取整数(), y.取整数());
                    if b >= 0 {
                        if let Some(v) = a.checked_pow(b as u32) {
                            return Ok(值::整数(v));
                        }
                        // 溢出：走任意精度整数（Python 的整数幂就是精确的）。
                        return self.大整数幂(&值::整数(a), &值::整数(b));
                    }
                }
                Ok(值::浮点(x.取浮点().powf(y.取浮点())))
            }
            _ => {
                let _ = 数值::整数(0);
                Err(self.构造运行时错误("TypeError", "不支持的数值运算"))
            }
        }
    }

    /// 十进制数的四则运算与乘方。
    pub(super) fn 十进制运算(
        &mut self,
        操作: 二元运算,
        x: (i128, u32),
        y: (i128, u32),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 溢出值 = || self.构造运行时错误("OverflowError", "十进制运算结果超出范围");
        let 零值 = |自身值: &mut Self| 自身值.构造运行时错误("ZeroDivisionError", "十进制除以零");
        let 创建 = |v: i128, s: u32| 值::新建十进制(v, s);
        match 操作 {
            加 | 减 => {
                let (x1, y1, s) = match 十进制对齐(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(溢出值()),
                };
                let v = if matches!(操作, 加) {
                    x1.checked_add(y1)
                } else {
                    x1.checked_sub(y1)
                };
                match v {
                    Some(v) => {
                        let (系数, 比例) = 十进制舍入精度(v, s, 28);
                        Ok(创建(系数, 比例))
                    }
                    None => Err(溢出值()),
                }
            }
            乘 => match x.0.checked_mul(y.0) {
                Some(v) => {
                    let (系数, 比例) = 十进制舍入精度(v, x.1 + y.1, 28);
                    Ok(创建(系数, 比例))
                }
                None => Err(溢出值()),
            },
            除 => {
                if y.0 == 0 {
                    return Err(零值(self));
                }
                // CPython Decimal 默认上下文：28 位有效数字、ROUND_HALF_EVEN。
                if let Some((系数, 比例)) = 十进制除法舍入(x.0, x.1, y.0, y.1, 28) {
                    let (系数, 比例) = 十进制舍入精度(系数, 比例, 28);
                    return Ok(创建(系数, 比例));
                }
                // 兜底（结果超出 i128 表示范围时）：尝试让结果为有限小数。
                let mut 数值实参 = x.0;
                let 分母 = y.0;
                let mut 比例值: i64 = x.1 as i64 - y.1 as i64;
                let mut 额外值: u32 = 0;
                loop {
                    if 分母 != 0 && 数值实参 % 分母 == 0 {
                        break;
                    }
                    if 额外值 >= 24 {
                        break;
                    }
                    match 数值实参.checked_mul(10) {
                        Some(n) => 数值实参 = n,
                        None => return Err(溢出值()),
                    }
                    比例值 += 1;
                    额外值 += 1;
                }
                let q = 数值实参 / 分母;
                if 比例值 < 0 {
                    let mut k = (-比例值) as u32;
                    let mut 系数值 = q;
                    while k > 0 {
                        系数值 = match 系数值.checked_mul(10) {
                            Some(c) => c,
                            None => return Err(溢出值()),
                        };
                        k -= 1;
                    }
                    Ok(创建(系数值, 0))
                } else {
                    Ok(创建(q, 比例值 as u32))
                }
            }
            整除 | 取模 => {
                if y.0 == 0 {
                    return Err(零值(self));
                }
                let (x1, y1, s) = match 十进制对齐(x.0, x.1, y.0, y.1) {
                    Some(t) => t,
                    None => return Err(溢出值()),
                };
                // CPython 的 Decimal：// 向零截断、% 与被除数同号（与整数不同）。
                let q = x1 / y1;
                if matches!(操作, 整除) {
                    let mut 系数值 = q;
                    let mut k = s;
                    while k > 0 {
                        系数值 /= 10;
                        k -= 1;
                    }
                    return Ok(创建(系数值, 0));
                }
                // 取模：x - trunc(x/y) * y
                let 余数 = x1 - q * y1;
                Ok(创建(余数, s))
            }
            幂 => {
                if y.1 != 0 {
                    return Err(self.构造运行时错误("TypeError", "十进制的乘方指数必须是整数"));
                }
                if y.0 < 0 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "十进制的负指数乘方暂不支持",
                    ));
                }
                let mut 累加器: i128 = 1;
                let mut 基准 = x.0;
                let mut 比例值 = x.1 as i64;
                let mut k = y.0;
                while k > 0 {
                    if k & 1 == 1 {
                        match 累加器.checked_mul(基准) {
                            Some(v) => 累加器 = v,
                            None => return Err(溢出值()),
                        }
                    }
                    match 基准.checked_mul(基准) {
                        Some(v) => 基准 = v,
                        None => return Err(溢出值()),
                    }
                    比例值 = 比例值.saturating_mul(2);
                    k >>= 1;
                }
                if 比例值 > u32::MAX as i64 {
                    return Err(溢出值());
                }
                Ok(创建(累加器, 比例值 as u32))
            }
            _ => Err(self.构造运行时错误("TypeError", "十进制不支持的运算")),
        }
    }

    /// 分数的四则运算与乘方。
    pub(super) fn 分数运算(
        &mut self,
        操作: 二元运算,
        x: (i64, i64),
        y: (i64, i64),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 溢出值 = || self.构造运行时错误("OverflowError", "分数运算结果超出 64 位整数范围");
        match 操作 {
            加 => {
                let 数值实参 = x.0 as i128 * y.1 as i128 + y.0 as i128 * x.1 as i128;
                let 分母 = x.1 as i128 * y.1 as i128;
                match 约分(数值实参, 分母) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            减 => {
                let 数值实参 = x.0 as i128 * y.1 as i128 - y.0 as i128 * x.1 as i128;
                let 分母 = x.1 as i128 * y.1 as i128;
                match 约分(数值实参, 分母) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            乘 => match 约分(x.0 as i128 * y.0 as i128, x.1 as i128 * y.1 as i128) {
                Some(f) => Ok(f),
                None => Err(溢出值()),
            },
            除 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数除以零"));
                }
                match 约分(x.0 as i128 * y.1 as i128, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            整除 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数整除除数为零"));
                }
                // floor((xn/xd) / (yn/yd))
                let 数值实参 = x.0 as i128 * y.1 as i128;
                let 分母 = x.1 as i128 * y.0 as i128;
                let mut q = 数值实参 / 分母;
                let r = 数值实参 % 分母;
                if r != 0 && (r < 0) != (分母 < 0) {
                    q -= 1;
                }
                match i64::try_from(q) {
                    Ok(v) => Ok(值::整数(v)),
                    Err(_) => Err(溢出值()),
                }
            }
            取模 => {
                if y.0 == 0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "分数取模除数为零"));
                }
                let 数值实参 = x.0 as i128 * y.1 as i128;
                let 分母 = x.1 as i128 * y.0 as i128;
                let mut q = 数值实参 / 分母;
                let r = 数值实参 % 分母;
                if r != 0 && (r < 0) != (分母 < 0) {
                    q -= 1;
                }
                // x - floor(x/y) * y
                let 文件数 = 数值实参 - q * 分母;
                match 约分(文件数, x.1 as i128 * y.0 as i128) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            幂 => {
                if y.1 != 1 {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "分数的乘方指数必须是整数",
                    ));
                }
                let mut n = y.0;
                if n < 0 {
                    if x.0 == 0 {
                        return Err(self.构造运行时错误("ZeroDivisionError", "零的负数次乘方"));
                    }
                    let 逆序值 = (x.1, x.0);
                    if 逆序值.1 < 0 {
                        n = -n;
                        return self.分数运算(幂, (-逆序值.0, -逆序值.1), (n, 1));
                    }
                    return self.分数运算(幂, 逆序值, (-n, 1));
                }
                if n > 64 {
                    return Err(self.构造运行时错误("OverflowError", "分数乘方指数过大"));
                }
                let mut 累加器 = (1i128, 1i128);
                let mut 基准 = (x.0 as i128, x.1 as i128);
                let mut k = n;
                while k > 0 {
                    if k & 1 == 1 {
                        累加器 = (累加器.0 * 基准.0, 累加器.1 * 基准.1);
                    }
                    基准 = (基准.0 * 基准.0, 基准.1 * 基准.1);
                    k >>= 1;
                    if 累加器.0.unsigned_abs() > i64::MAX as u128 || 基准.0.unsigned_abs() > i64::MAX as u128 {
                        return Err(溢出值());
                    }
                }
                match 约分(累加器.0, 累加器.1) {
                    Some(f) => Ok(f),
                    None => Err(溢出值()),
                }
            }
            _ => Err(self.构造运行时错误("TypeError", "分数不支持的运算")),
        }
    }

    /// 复数的四则运算与乘方（`x`、`y` 为 `(实部, 虚部)`）。
    pub(super) fn 复数运算(
        &mut self,
        操作: 二元运算,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<值, 运行时错误> {
        use 二元运算::*;
        let 创建 = |正则值: f64, 导入值: f64| 值::复数(正则值, 导入值);
        match 操作 {
            加 => Ok(创建(x.0 + y.0, x.1 + y.1)),
            减 => Ok(创建(x.0 - y.0, x.1 - y.1)),
            乘 => Ok(创建(
                x.0 * y.0 - x.1 * y.1,
                x.0 * y.1 + x.1 * y.0,
            )),
            除 => {
                let d = y.0 * y.0 + y.1 * y.1;
                if d == 0.0 {
                    return Err(self.构造运行时错误("ZeroDivisionError", "复数除以零"));
                }
                Ok(创建(
                    (x.0 * y.0 + x.1 * y.1) / d,
                    (x.1 * y.0 - x.0 * y.1) / d,
                ))
            }
            幂 => {
                // 整数指数用重复乘法（结果精确），其余用极坐标 `exp(w ln z)`。
                if y.1 == 0.0 && y.0.fract() == 0.0 && y.0.abs() <= 64.0 {
                    let mut n = y.0.abs() as i64;
                    let mut 基准 = x;
                    let mut 累加器 = (1.0f64, 0.0f64);
                    while n > 0 {
                        if n & 1 == 1 {
                            累加器 = (
                                累加器.0 * 基准.0 - 累加器.1 * 基准.1,
                                累加器.0 * 基准.1 + 累加器.1 * 基准.0,
                            );
                        }
                        基准 = (
                            基准.0 * 基准.0 - 基准.1 * 基准.1,
                            2.0 * 基准.0 * 基准.1,
                        );
                        n >>= 1;
                    }
                    if y.0 < 0.0 {
                        let d = 累加器.0 * 累加器.0 + 累加器.1 * 累加器.1;
                        if d == 0.0 {
                            return Err(self.构造运行时错误(
                                "ZeroDivisionError",
                                "复数的负数次乘方：底数为零",
                            ));
                        }
                        累加器 = (累加器.0 / d, -累加器.1 / d);
                    }
                    return Ok(创建(累加器.0, 累加器.1));
                }
                let r = (x.0 * x.0 + x.1 * x.1).sqrt();
                if r == 0.0 {
                    if y.0 > 0.0 {
                        return Ok(创建(0.0, 0.0));
                    }
                    return Err(self.构造运行时错误("ZeroDivisionError", "零的负数次乘方"));
                }
                let 表值2 = x.1.atan2(x.0);
                let a = (y.0 * r.ln() - y.1 * 表值2).exp();
                let b = y.0 * 表值2 + y.1 * r.ln();
                Ok(创建(a * b.cos(), a * b.sin()))
            }
            _ => Err(self.构造运行时错误("TypeError", "复数不支持的运算")),
        }
    }

    pub fn 一元运算(&mut self, 操作: 一元运算, a: &值) -> Result<值, 运行时错误> {
        match 操作 {
            一元运算::非 => Ok(值::布尔(!self.为真(a)?)),
            一元运算::正 => {
                if let 值::十进制(d) = a {
                    return Ok(值::新建十进制(d.系数, d.小数位));
                }
                if let 值::分数(数值实参, 分母) = a {
                    return Ok(值::分数(*数值实参, *分母));
                }
                if let 值::复数(正则值, 导入值) = a {
                    return Ok(值::复数(*正则值, *导入值));
                }
                if let 值::大整数(b) = a {
                    return Ok(值::大整数(b.clone()));
                }
                if let Some(n) = a.取数值() {
                    return Ok(match n {
                        crate::值模块::数值::整数(i) => 值::整数(i),
                        crate::值模块::数值::浮点(f) => 值::浮点(f),
                    });
                }
                self.槽一元(a, "__正数__", "__pos__")
            }
            一元运算::负 => {
                if let 值::十进制(d) = a {
                    return Ok(值::新建十进制(-d.系数, d.小数位));
                }
                if let 值::分数(数值实参, 分母) = a {
                    return Ok(值::分数(-*数值实参, *分母));
                }
                if let 值::复数(正则值, 导入值) = a {
                    return Ok(值::复数(-*正则值, -*导入值));
                }
                if let 值::大整数(b) = a {
                    return Ok(值::自动整数(b.取负()));
                }
                if let Some(n) = a.取数值() {
                    return Ok(match n {
                        crate::值模块::数值::整数(i) => 值::整数(-i),
                        crate::值模块::数值::浮点(f) => 值::浮点(-f),
                    });
                }
                self.槽一元(a, "__负数__", "__neg__")
            }
            一元运算::按位取反 => {
                if let 值::大整数(b) = a {
                    // 大整数的取反：`~x == -x - 1`。
                    let r = b.取负().减(&转大整数(&值::整数(1)));
                    return Ok(值::自动整数(r));
                }
                if let Some(crate::值模块::数值::整数(i)) = a.取数值() {
                    return Ok(值::整数(!i));
                }
                self.槽一元(a, "__取反__", "__invert__")
            }
        }
    }

    pub(super) fn 槽一元(&mut self, a: &值, 中文值2: &str, 英文值: &str) -> Result<值, 运行时错误> {
        let t = self.类型(a);
        if let Some(f) = t.查特殊方法(中文值2, 英文值) {
            return self.调用值(&f, vec![a.clone()], vec![]);
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!("{} 不支持这个一元运算", a.类型名()),
        ))
    }

    /// 自定义对象参与集合去重时的相等判断（走 `__相等__/__等于__` 槽）。
    ///
    /// `值` 的 `PartialEq` 对实例只比较指针，所以集合字面量/`集合(...)` 需要
    /// 逐个用虚拟机比较，才能与 CPython 的「哈希相等 + `__eq__` 相等」行为一致。
    pub(super) fn 集合包含项(&mut self, 已有: &[值], 项: &值) -> Result<bool, 运行时错误> {
        for 旧项 in 已有 {
            if self.比较(比较运算::相等, 旧项, 项)?.为真() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn 比较(&mut self, 操作: 比较运算, a: &值, b: &值) -> Result<值, 运行时错误> {
        use 比较运算::*;
        // 集合 / 冻结集合的子集与超集比较（与 CPython 的 `<=`/`<`/`>=`/`>` 一致）。
        if let (Some(甲), Some(乙)) = (集合快照(a), 集合快照(b)) {
            let 子集 = 甲.iter().all(|x| 集合含(b, x));
            let 超集 = 乙.iter().all(|x| 集合含(a, x));
            let 结果 = match 操作 {
                相等 => Some(子集 && 超集),
                不等 => Some(!(子集 && 超集)),
                小于 => Some(子集 && 甲.len() < 乙.len()),
                小于等于 => Some(子集),
                大于 => Some(超集 && 甲.len() > 乙.len()),
                大于等于 => Some(超集),
                _ => None,
            };
            if let Some(结果值) = 结果 {
                return Ok(值::布尔(结果值));
            }
        }
        match 操作 {
            是 => return Ok(值::布尔(值同一(a, b))),
            不是 => return Ok(值::布尔(!值同一(a, b))),
            在 => return Ok(值::布尔(self.包含(b, a)?)),
            不在 => return Ok(值::布尔(!self.包含(b, a)?)),
            _ => {}
        }
        // 自定义对象的比较走槽。
        if let 值::实例(i) = a {
            let t = i.borrow().所属类.clone();
            let (中文值2, 英文值) = match 操作 {
                相等 => ("__等于__", "__eq__"),
                不等 => ("__不等于__", "__ne__"),
                小于 => ("__小于__", "__lt__"),
                小于等于 => ("__小于等于__", "__le__"),
                大于 => ("__大于__", "__gt__"),
                大于等于 => ("__大于等于__", "__ge__"),
                _ => ("__等于__", "__eq__"),
            };
            if let Some(f) = t.查特殊方法(中文值2, 英文值) {
                let r = self.调用值(&f, vec![a.clone(), b.clone()], vec![])?;
                if !matches!(r, 值::未实现) {
                    return Ok(值::布尔(r.为真()));
                }
            }
        }
        // 反向比较：左操作数没有可用的槽时，试右操作数的槽（与 CPython 一致）。
        // `1 == 枚举成员` 对整数枚举要成立，比较方向得反过来：
        // `a < b` 找 `b.__大于__(a)`，其余同理。
        if let 值::实例(i) = b {
            let t = i.borrow().所属类.clone();
            let (中文值2, 英文值) = match 操作 {
                相等 => ("__等于__", "__eq__"),
                不等 => ("__不等于__", "__ne__"),
                小于 => ("__大于__", "__gt__"),
                小于等于 => ("__大于等于__", "__ge__"),
                大于 => ("__小于__", "__lt__"),
                大于等于 => ("__小于等于__", "__le__"),
                _ => ("__等于__", "__eq__"),
            };
            if let Some(f) = t.查特殊方法(中文值2, 英文值) {
                let r = self.调用值(&f, vec![b.clone(), a.clone()], vec![])?;
                if !matches!(r, 值::未实现) {
                    return Ok(值::布尔(r.为真()));
                }
            }
        }
        if let (值::内存视图(x), 值::内存视图(y)) = (a, b) {
            if matches!(操作, 相等 | 不等) {
                let mut 同 = x.格式 == y.格式 && x.形状 == y.形状;
                if 同 {
                    let n = x.长度();
                    for i in 0..n {
                        if x.解码(i) != y.解码(i) {
                            同 = false;
                            break;
                        }
                    }
                }
                let 结果 = if matches!(操作, 不等) { !同 } else { 同 };
                return Ok(值::布尔(结果));
            }
        }
        let 结果值2 = match 操作 {
            相等 => a == b,
            不等 => a != b,
            小于 => self.有序比较(a, b)?.map(|o| o == std::cmp::Ordering::Less).unwrap_or(false),
            小于等于 => self.有序比较(a, b)?.map(|o| o != std::cmp::Ordering::Greater).unwrap_or(false),
            大于 => self.有序比较(a, b)?.map(|o| o == std::cmp::Ordering::Greater).unwrap_or(false),
            大于等于 => self.有序比较(a, b)?.map(|o| o != std::cmp::Ordering::Less).unwrap_or(false),
            _ => false,
        };
        Ok(值::布尔(结果值2))
    }

    pub(super) fn 有序比较(
        &self,
        a: &值,
        b: &值,
    ) -> Result<Option<std::cmp::Ordering>, 运行时错误> {
        if matches!(a, 值::大整数(_)) || matches!(b, 值::大整数(_)) {
            if let (Some(x), Some(y)) = (a.大整数值(), b.大整数值()) {
                return Ok(Some(x.cmp(&y)));
            }
            return Err(self.构造运行时错误(
                "TypeError",
                format!("无法比较 {} 和 {}", a.类型名(), b.类型名()),
            ));
        }
        if matches!(a, 值::十进制(_)) || matches!(b, 值::十进制(_)) {
            let (x, y) = match (转十进制(a), 转十进制(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "十进制只能与数字比较",
                    ))
                }
            };
            return Ok(十进制比较部分(x.0, x.1, y.0, y.1));
        }
        if matches!(a, 值::分数(_, _)) || matches!(b, 值::分数(_, _)) {
            let (x, y) = match (转分数(a), 转分数(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "分数只能与数字比较",
                    ))
                }
            };
            let 左侧 = x.0 as i128 * y.1 as i128;
            let 右侧 = y.0 as i128 * x.1 as i128;
            return Ok(左侧.partial_cmp(&右侧));
        }
        if matches!(a, 值::复数(_, _)) || matches!(b, 值::复数(_, _)) {
            let (x, y) = match (转复数(a), 转复数(b)) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    return Err(self.构造运行时错误(
                        "TypeError",
                        "复数只能与数字比较",
                    ))
                }
            };
            if x.1 == 0.0 && y.1 == 0.0 {
                return Ok(x.0.partial_cmp(&y.0));
            }
            return Err(self.构造运行时错误(
                "TypeError",
                "复数之间不支持大小比较（只能比较是否相等）",
            ));
        }
        if let (Some(x), Some(y)) = (a.取数值(), b.取数值()) {
            return Ok(x.取浮点().partial_cmp(&y.取浮点()));
        }
        if let (值::文本(x), 值::文本(y)) = (a, b) {
            return Ok(Some(x.as_ref().cmp(y.as_ref())));
        }
        if let (值::列表(x), 值::列表(y)) = (a, b) {
            let (x, y) = (x.borrow(), y.borrow());
            for (u, v) in x.iter().zip(y.iter()) {
                if u != v {
                    return Ok(if 值小于(u, v) {
                        Some(std::cmp::Ordering::Less)
                    } else {
                        Some(std::cmp::Ordering::Greater)
                    });
                }
            }
            return Ok(Some(x.len().cmp(&y.len())));
        }
        // 元组按字典序比较（CPython `(1, 2) < (1, 3)`）。
        if let (值::元组(x), 值::元组(y)) = (a, b) {
            for (u, v) in x.iter().zip(y.iter()) {
                if u != v {
                    match self.有序比较(u, v)? {
                        Some(序) => return Ok(Some(序)),
                        None => {
                            return Err(self.构造运行时错误(
                                "TypeError",
                                format!("无法比较 {} 和 {}", u.类型名(), v.类型名()),
                            ))
                        }
                    }
                }
            }
            return Ok(Some(x.len().cmp(&y.len())));
        }
        Err(self.构造运行时错误(
            "TypeError",
            format!("无法比较 {} 和 {}", a.类型名(), b.类型名()),
        ))
    }

    /// 检查一个值能不能当字典键 / 集合成员（CPython 语义，甲③）。
    ///
    /// CPython 在这种地方抛 `TypeError: unhashable type: 'list'`，
    /// 这里给中文报错「不可哈希的类型：列表」。
    pub(crate) fn 检查可哈希(&self, 被检查: &值) -> Result<(), 运行时错误> {
        if 被检查.是否可哈希() {
            Ok(())
        } else {
            Err(self.构造运行时错误(
                "TypeError",
                format!("不可哈希的类型：{}", 被检查.类型名()),
            ))
        }
    }

    /// `b` 是否包含 `a`。
    pub(super) fn 包含(&mut self, container: &值, item: &值) -> Result<bool, 运行时错误> {
        match container {
            // 惰性范围的成员判断用算术，不materialize。
            值::迭代器(迭代项) => {
                let 借用值 = 迭代项.borrow();
                if let crate::值模块::迭代来源::范围 { 当前值, 结束, step } = 借用值.来源
                {
                    let Some(x) = item.大整数值().and_then(|b| b.到_i64()) else {
                        return Ok(false);
                    };
                    let 内部值 = if step > 0 { x >= 当前值 && x < 结束 } else { x <= 当前值 && x > 结束 };
                    return Ok(内部值 && (x - 当前值) % step == 0);
                }
                drop(借用值);
                Ok(false)
            }
            值::列表(l) => Ok(l.borrow().contains(item)),
            值::元组(t) => Ok(t.contains(item)),
            值::集合(s) => {
                self.检查可哈希(item)?;
                Ok(s.borrow().包含(item))
            }
            值::冻结集合(s) => {
                self.检查可哈希(item)?;
                Ok(s.contains(item))
            }
            值::文本(s) => match item {
                值::文本(sub) => Ok(s.contains(sub.as_ref())),
                _ => Ok(false),
            },
            值::字典(d) => {
                self.检查可哈希(item)?;
                Ok(d.borrow().有键(item))
            }
            值::字典视图(d, kind) => {
                let 项目 = crate::值模块::字典视图项目(d, *kind);
                Ok(项目.iter().any(|x| x == item))
            }
            值::内存视图(m) => match item.取整数() {
                Some(x) => Ok((0..m.元素个数())
                    .filter_map(|i| m.解码(i))
                    .any(|v| v.取整数() == Some(x))),
                None => Ok(false),
            },
            值::实例(实例) => {
                let t = 实例.borrow().所属类.clone();
                if let Some(f) = t.查特殊方法("__包含__", "__contains__") {
                    let r = self.调用值(&f, vec![container.clone(), item.clone()], vec![])?;
                    return Ok(r.为真());
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

}
