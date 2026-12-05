//! 任意精度整数（对应 CPython 的 `Objects/longobject.c`）。
//!
//! 子语言里的 `整数` 逻辑上是**一种类型**，内部有两种表示：
//! `Value::Int(i64)`（能装下就装）与 `Value::Big(Rc<大整数>)`（装不下时）。
//! 这条不变式由 [`大整数::规范化`] 保证：**任何能被 `i64` 表示的
//! 大整数都不允许以 `大整数` 的身份存在**。
//!
//! 表示：符号 + 小端 `u32` 数字数组（base = 2^32），最高位不为 0。
//! 因为是 base 2^32，进位/借位直接靠 `u64` 中间量，乘法的部分积也不会溢出。

use std::cmp::Ordering;
use std::fmt;

/// 任意精度整数。
///
/// `位` 是**小端**顺序的数字（低位在前），且最高位不为 0；
/// 零表示为 `{ 负: false, 位: [] }`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct 大整数 {
    /// 是否为负（零永远是 `false`）。
    pub 负: bool,
    /// 小端数字数组，base = 2^32。
    pub 位: Vec<u32>,
}

impl 大整数 {
    /// 零。
    pub fn 零() -> Self {
        大整数 { 负: false, 位: Vec::new() }
    }

    /// 一。
    pub fn 一() -> Self {
        大整数 { 负: false, 位: vec![1] }
    }

    /// 是否为「大于零」的哨兵（内部用的快速判断）。
    pub fn 是否为零(&self) -> bool {
        self.位.is_empty()
    }

    /// 去符号后的比较。
    fn 比较绝对值(&self, 乙: &大整数) -> Ordering {
        if self.位.len() != 乙.位.len() {
            return self.位.len().cmp(&乙.位.len());
        }
        for i in (0..self.位.len()).rev() {
            match self.位[i].cmp(&乙.位[i]) {
                Ordering::Equal => continue,
                other => return other,
            }
        }
        Ordering::Equal
    }

    /// 去掉高位多余的零。
    fn 修剪(&mut self) {
        while let Some(&0) = self.位.last() {
            self.位.pop();
        }
        if self.位.is_empty() {
            self.负 = false;
        }
    }

    /// 从 `i64` 构造。
    pub fn 从_i64(值: i64) -> Self {
        if 值 == 0 {
            return 大整数::零();
        }
        let 负 = 值 < 0;
        // i64::MIN 取绝对值会溢出，走无符号路径。
        let 绝对 = 值.unsigned_abs();
        let mut 位 = Vec::with_capacity(2);
        位.push((绝对 & 0xFFFF_FFFF) as u32);
        let 高 = 绝对 >> 32;
        if 高 != 0 {
            位.push(高 as u32);
        }
        大整数 { 负, 位 }
    }

    /// 尝试压回 `i64`（超出范围返回 `None`）。
    pub fn 到_i64(&self) -> Option<i64> {
        if self.位.len() > 2 {
            return None;
        }
        let mut 绝对: u64 = 0;
        if let Some(&低) = self.位.first() {
            绝对 |= 低 as u64;
        }
        if let Some(&高) = self.位.get(1) {
            绝对 |= (高 as u64) << 32;
        }
        if self.负 {
            if 绝对 > (i64::MAX as u64) + 1 {
                return None;
            }
            Some((绝对 as i64).wrapping_neg())
        } else {
            if 绝对 > i64::MAX as u64 {
                return None;
            }
            Some(绝对 as i64)
        }
    }

    /// 转成 `f64`（可能有精度损失，与 CPython 一致）。
    pub fn 到_f64(&self) -> f64 {
        let mut 结果 = 0.0f64;
        for &字 in self.位.iter().rev() {
            结果 = 结果 * 4294967296.0 + 字 as f64;
        }
        if self.负 {
            -结果
        } else {
            结果
        }
    }

    /// 取负。
    pub fn 取负(&self) -> 大整数 {
        let mut 结果 = self.clone();
        if !结果.是否为零() {
            结果.负 = !结果.负;
        }
        结果
    }

    /// 取绝对值。
    pub fn 绝对值(&self) -> 大整数 {
        let mut 结果 = self.clone();
        结果.负 = false;
        结果
    }

    /// 加法。
    pub fn 加(&self, 乙: &大整数) -> 大整数 {
        if self.负 == 乙.负 {
            let mut 结果 = 大整数 { 负: self.负, 位: self.加绝对值(乙) };
            结果.修剪();
            return 结果;
        }
        // 符号不同：大减小。
        match self.比较绝对值(乙) {
            Ordering::Equal => 大整数::零(),
            Ordering::Greater => {
                let mut 结果 = 大整数 { 负: self.负, 位: self.减绝对值(乙) };
                结果.修剪();
                结果
            }
            Ordering::Less => {
                let mut 结果 = 大整数 { 负: 乙.负, 位: 乙.减绝对值(self) };
                结果.修剪();
                结果
            }
        }
    }

    /// 减法。
    pub fn 减(&self, 乙: &大整数) -> 大整数 {
        self.加(&乙.取负())
    }

    /// 假定 `self >= 乙 >= 0`，算 `self - 乙`。
    fn 减绝对值(&self, 乙: &大整数) -> Vec<u32> {
        let mut 结果 = Vec::with_capacity(self.位.len());
        let mut 借位 = 0i64;
        for i in 0..self.位.len() {
            let 甲位 = self.位[i] as i64;
            let 乙位 = if i < 乙.位.len() { 乙.位[i] as i64 } else { 0 };
            let mut 差 = 甲位 - 乙位 - 借位;
            if 差 < 0 {
                差 += 1 << 32;
                借位 = 1;
            } else {
                借位 = 0;
            }
            结果.push(差 as u32);
        }
        结果
    }

    /// 同号加法，返回数字数组。
    fn 加绝对值(&self, 乙: &大整数) -> Vec<u32> {
        let 长 = self.位.len().max(乙.位.len());
        let mut 结果 = Vec::with_capacity(长 + 1);
        let mut 进位 = 0u64;
        for i in 0..长 {
            let 甲位 = *self.位.get(i).unwrap_or(&0) as u64;
            let 乙位 = *乙.位.get(i).unwrap_or(&0) as u64;
            let 和 = 甲位 + 乙位 + 进位;
            结果.push((和 & 0xFFFF_FFFF) as u32);
            进位 = 和 >> 32;
        }
        if 进位 != 0 {
            结果.push(进位 as u32);
        }
        结果
    }

    /// 乘法。
    pub fn 乘(&self, 乙: &大整数) -> 大整数 {
        if self.是否为零() || 乙.是否为零() {
            return 大整数::零();
        }
        let mut 结果 = vec![0u32; self.位.len() + 乙.位.len()];
        for i in 0..self.位.len() {
            let mut 进位 = 0u64;
            let 甲位 = self.位[i] as u64;
            for j in 0..乙.位.len() {
                let 当前 = 结果[i + j] as u64 + 甲位 * 乙.位[j] as u64 + 进位;
                结果[i + j] = (当前 & 0xFFFF_FFFF) as u32;
                进位 = 当前 >> 32;
            }
            let mut k = i + 乙.位.len();
            while 进位 != 0 {
                let 当前 = 结果[k] as u64 + 进位;
                结果[k] = (当前 & 0xFFFF_FFFF) as u32;
                进位 = 当前 >> 32;
                k += 1;
            }
        }
        let mut 结果 = 大整数 { 负: self.负 != 乙.负, 位: 结果 };
        结果.修剪();
        结果
    }

    /// 乘小整数（内部用）。
    #[allow(dead_code)]
    fn 乘小(&self, 乙: u32) -> 大整数 {
        self.乘(&大整数 { 负: false, 位: vec![乙] })
    }

    /// 左移 1 位（内部用）。
    fn 左移一(&self) -> 大整数 {
        let mut 结果 = Vec::with_capacity(self.位.len() + 1);
        let mut 进位 = 0u32;
        for &字 in &self.位 {
            let 新进位 = 字 >> 31;
            结果.push((字 << 1) | 进位);
            进位 = 新进位;
        }
        if 进位 != 0 {
            结果.push(进位);
        }
        let mut 结果 = 大整数 { 负: self.负, 位: 结果 };
        结果.修剪();
        结果
    }

    /// 左移 `n` 位。
    pub fn 左移(&self, n: u32) -> 大整数 {
        if n == 0 || self.是否为零() {
            return self.clone();
        }
        let 整字 = (n / 32) as usize;
        let 余位 = n % 32;
        let mut 结果 = 大整数 { 负: self.负, 位: vec![0u32; 整字] };
        if 余位 == 0 {
            结果.位.extend_from_slice(&self.位);
        } else {
            let mut 进位 = 0u32;
            for &字 in &self.位 {
                let 新 = (字 << 余位) | 进位;
                进位 = 字 >> (32 - 余位);
                结果.位.push(新);
            }
            if 进位 != 0 {
                结果.位.push(进位);
            }
        }
        结果.修剪();
        结果
    }

    /// 位长（去掉符号后的二进制位数）。
    pub fn 位长(&self) -> usize {
        match self.位.last() {
            None => 0,
            Some(&最高) => (self.位.len() - 1) * 32 + (32 - 最高.leading_zeros() as usize),
        }
    }

    /// 带余除法（**向零截断**语义），返回 `(商, 余数)`，余数符号与被除数一致。
    pub fn 除余(&self, 乙: &大整数) -> Option<(大整数, 大整数)> {
        if 乙.是否为零() {
            return None;
        }
        let 甲绝对 = self.绝对值();
        let 乙绝对 = 乙.绝对值();
        if 甲绝对.比较绝对值(&乙绝对) == Ordering::Less {
            return Some((大整数::零(), self.clone()));
        }
        // 二进制长除法：从最高位往下逐位试。
        let mut 商 = 大整数::零();
        let mut 余 = 大整数::零();
        for 位数 in (0..甲绝对.位长()).rev() {
            // 余 = 余 * 2 + 当前位
            余 = 余.左移一();
            let 字 = 甲绝对.位[位数 / 32] as u32;
            let 位值 = (字 >> (位数 % 32)) & 1;
            if 位值 == 1 {
                余 = 余.加(&大整数 { 负: false, 位: vec![1] });
            }
            if 余.比较绝对值(&乙绝对) != Ordering::Less {
                余 = 余.减(&乙绝对);
                商 = 商.左移一().加(&大整数 { 负: false, 位: vec![1] });
            } else {
                商 = 商.左移一();
            }
        }
        商.负 = self.负 != 乙.负 && !商.是否为零();
        余.负 = self.负 && !余.是否为零();
        Some((商, 余))
    }

    /// 幂（指数为非负 `u32`）。
    pub fn 幂(&self, 指数: u32) -> 大整数 {
        let mut 结果 = 大整数::一();
        let mut 底 = self.clone();
        let mut 剩 = 指数;
        while 剩 > 0 {
            if 剩 & 1 == 1 {
                结果 = 结果.乘(&底);
            }
            剩 >>= 1;
            if 剩 > 0 {
                底 = 底.乘(&底);
            }
        }
        结果
    }

    /// 十进制字符串（不带正号）。
    pub fn 到文本(&self) -> String {
        if self.是否为零() {
            return "0".to_string();
        }
        let 十 = 大整数 { 负: false, 位: vec![10] };
        let mut 当前 = self.绝对值();
        let mut 数字 = Vec::new();
        while !当前.是否为零() {
            let (商, 余) = 当前.除余(&十).expect("除数为十");
            数字.push(b'0' + *余.位.first().unwrap_or(&0) as u8);
            当前 = 商;
        }
        if self.负 {
            数字.push(b'-');
        }
        数字.reverse();
        String::from_utf8(数字).expect("ASCII")
    }

    /// 从十进制字符串解析（允许前导 `+`/`-`、允许前导零）。
    pub fn 从文本(文本: &str) -> Option<大整数> {
        let 文本 = 文本.trim();
        if 文本.is_empty() {
            return None;
        }
        let (负, 数字部分) = match 文本.as_bytes()[0] {
            b'-' => (true, &文本[1..]),
            b'+' => (false, &文本[1..]),
            _ => (false, 文本),
        };
        if 数字部分.is_empty() {
            return None;
        }
        let 十 = 大整数 { 负: false, 位: vec![10] };
        let mut 结果 = 大整数::零();
        for 字符 in 数字部分.chars() {
            let 数字 = 字符.to_digit(10)?;
            结果 = 结果.乘(&十).加(&大整数 { 负: false, 位: vec![数字] });
        }
        结果.负 = 负 && !结果.是否为零();
        Some(结果)
    }

    /// 按 `基数`（2~36）解析。
    pub fn 从文本基数(文本: &str, 基数: u32) -> Option<大整数> {
        if !(2..=36).contains(&基数) {
            return None;
        }
        let 文本 = 文本.trim();
        if 文本.is_empty() {
            return None;
        }
        let (负, 数字部分) = match 文本.as_bytes()[0] {
            b'-' => (true, &文本[1..]),
            b'+' => (false, &文本[1..]),
            _ => (false, 文本),
        };
        if 数字部分.is_empty() {
            return None;
        }
        let 基数大 = 大整数 { 负: false, 位: vec![基数] };
        let mut 结果 = 大整数::零();
        for 字符 in 数字部分.chars() {
            if 字符 == '_' {
                continue;
            }
            let 数字 = 字符.to_digit(36)?;
            if 数字 >= 基数 {
                return None;
            }
            结果 = 结果.乘(&基数大).加(&大整数 { 负: false, 位: vec![数字] });
        }
        结果.负 = 负 && !结果.是否为零();
        Some(结果)
    }
}

impl fmt::Display for 大整数 {
    fn fmt(&self, 格式: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(格式, "{}", self.到文本())
    }
}

impl PartialOrd for 大整数 {
    fn partial_cmp(&self, 乙: &Self) -> Option<Ordering> {
        Some(self.cmp(乙))
    }
}

impl Ord for 大整数 {
    fn cmp(&self, 乙: &Self) -> Ordering {
        if self.负 != 乙.负 {
            return if self.负 { Ordering::Less } else { Ordering::Greater };
        }
        let 绝对值比较 = self.比较绝对值(乙);
        if self.负 {
            绝对值比较.reverse()
        } else {
            绝对值比较
        }
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 大(n: i64) -> 大整数 {
        大整数::从_i64(n)
    }

    #[test]
    fn 构造与压回() {
        assert_eq!(大(0).到_i64(), Some(0));
        assert_eq!(大(-1).到_i64(), Some(-1));
        assert_eq!(大(i64::MAX).到_i64(), Some(i64::MAX));
        assert_eq!(大(i64::MIN).到_i64(), Some(i64::MIN));
        // 2^70 装不下
        let 甲 = 大(1).左移(70);
        assert_eq!(甲.到_i64(), None);
        assert_eq!(甲.位长(), 71);
    }

    #[test]
    fn 加减乘() {
        assert_eq!(大(2).加(&大(3)).到_i64(), Some(5));
        assert_eq!(大(2).减(&大(3)).到_i64(), Some(-1));
        assert_eq!(大(-2).减(&大(-3)).到_i64(), Some(1));
        assert_eq!(大(10).乘(&大(-3)).到_i64(), Some(-30));
        assert_eq!(大(0).乘(&大(999)).到_i64(), Some(0));
    }

    #[test]
    fn 大数阶乘() {
        let mut 结果 = 大整数::一();
        for i in 1..=25 {
            结果 = 结果.乘(&大(i));
        }
        assert_eq!(
            结果.到文本(),
            "15511210043330985984000000"
        );
    }

    #[test]
    fn 二的百次方() {
        let 结果 = 大(2).幂(100);
        assert_eq!(
            结果.到文本(),
            "1267650600228229401496703205376"
        );
    }

    #[test]
    fn 除余() {
        let (商, 余) = 大(100).除余(&大(7)).unwrap();
        assert_eq!(商.到_i64(), Some(14));
        assert_eq!(余.到_i64(), Some(2));
        // 负数：向零截断
        let (商, 余) = 大(-100).除余(&大(7)).unwrap();
        assert_eq!(商.到_i64(), Some(-14));
        assert_eq!(余.到_i64(), Some(-2));
        // 大数除小数
        let 被除 = 大(2).幂(100);
        let (商, 余) = 被除.除余(&大(97)).unwrap();
        assert_eq!(商.乘(&大(97)).加(&余), 被除);
        assert!(余.到_i64().unwrap() < 97);
        // 除以零
        assert!(大(5).除余(&大(0)).is_none());
    }

    #[test]
    fn 文本互转() {
        let 甲 = 大整数::从文本("-123456789012345678901234567890").unwrap();
        assert_eq!(甲.到文本(), "-123456789012345678901234567890");
        assert_eq!(大整数::从文本("0").unwrap().到文本(), "0");
        assert_eq!(大整数::从文本("-0").unwrap().到文本(), "0");
        assert!(大整数::从文本("abc").is_none());
        assert_eq!(
            大整数::从文本基数("ff", 16).unwrap().到_i64(),
            Some(255)
        );
    }

    #[test]
    fn 比较() {
        assert!(大(1) < 大(2));
        assert!(大(-2) < 大(-1));
        assert!(大(2).幂(100) > 大(2).幂(99));
        assert_eq!(大(5).cmp(&大(5)), Ordering::Equal);
    }
}
