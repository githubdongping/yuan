//! `difflib` 的核心：`SequenceMatcher` 与 `Differ`。
//!
//! 这里跟 `差异比较.rs` 里那套简化的最长公共子序列不是一回事：
//! CPython 的 `difflib` 用的是「最长匹配块」算法（`find_longest_match`），
//! 同步点的挑法、垃圾元素与常见元素的处理、行内标记的画法都有自己的规矩，
//! 只要有一处不一样，输出就跟 CPython 对不上。所以这一份是照着
//! CPython 3.13 的 `difflib.py` 逐句搬过来的。
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// 差异的种类，对应 CPython 的 opcode 标签。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum 差异码 {
    相同,
    删除,
    增加,
    替换,
}

/// `difflib.SequenceMatcher`：在两个序列之间找匹配块。
pub(crate) struct 匹配器<T: Eq + Hash + Clone> {
    /// 甲序列。
    甲: Vec<T>,
    /// 乙序列。
    乙: Vec<T>,
    /// `b2j`：元素 → 它在乙序列里出现的下标表（垃圾与常见元素不在表里）。
    乙索引: HashMap<T, Vec<usize>>,
    /// `bjunk`：被判定为垃圾的元素。
    乙垃圾: HashSet<T>,
    /// `bpopular`：出现太多、被当成垃圾的元素。
    乙常见: HashSet<T>,
    /// 垃圾判定；`None` 表示没有元素算垃圾。
    垃圾判定: Option<fn(&T) -> bool>,
}

/// `difflib._calculate_ratio`：2 * 匹配数 / 总长。
fn 计比值(匹配数: usize, 总长: usize) -> f64 {
    if 总长 > 0 {
        (匹配数 as f64) * 2.0 / (总长 as f64)
    } else {
        1.0
    }
}

impl<T: Eq + Hash + Clone> 匹配器<T> {
    /// 新建匹配器。`垃圾判定` 是 `None` 时没有元素算垃圾。
    pub(crate) fn 新建(甲: Vec<T>, 乙: Vec<T>, 垃圾判定: Option<fn(&T) -> bool>) -> Self {
        let mut 匹配器 = 匹配器 {
            甲,
            乙,
            乙索引: HashMap::new(),
            乙垃圾: HashSet::new(),
            乙常见: HashSet::new(),
            垃圾判定,
        };
        匹配器.建索引();
        匹配器
    }

    /// 换甲序列：乙不动，索引也不用重建。
    pub(crate) fn 设甲(&mut self, 新甲: Vec<T>) {
        self.甲 = 新甲;
    }

    /// 换乙序列：索引要重建。
    pub(crate) fn 设乙(&mut self, 新乙: Vec<T>) {
        self.乙 = 新乙;
        self.建索引();
    }

    /// `SequenceMatcher.__chain_b`：给乙序列建索引，顺带剔掉垃圾与常见元素。
    fn 建索引(&mut self) {
        let mut 乙索引: HashMap<T, Vec<usize>> = HashMap::new();
        for (下标, 项) in self.乙.iter().enumerate() {
            乙索引.entry(项.clone()).or_default().push(下标);
        }
        // 先剔垃圾。
        let mut 乙垃圾: HashSet<T> = HashSet::new();
        if let Some(判定) = self.垃圾判定 {
            for 项 in 乙索引.keys() {
                if 判定(项) {
                    乙垃圾.insert(项.clone());
                }
            }
            for 项 in &乙垃圾 {
                乙索引.remove(项);
            }
        }
        // 再剔常见元素：乙序列很长时，出现得太多的元素当垃圾看。
        let mut 乙常见: HashSet<T> = HashSet::new();
        let 总长 = self.乙.len();
        if 总长 >= 200 {
            let 门槛 = 总长 / 100 + 1;
            for (项, 位置表) in 乙索引.iter() {
                if 位置表.len() > 门槛 {
                    乙常见.insert(项.clone());
                }
            }
            for 项 in &乙常见 {
                乙索引.remove(项);
            }
        }
        self.乙索引 = 乙索引;
        self.乙垃圾 = 乙垃圾;
        self.乙常见 = 乙常见;
    }

    /// 这个元素在乙序列里是不是垃圾。
    fn 是垃圾(&self, 项: &T) -> bool {
        self.乙垃圾.contains(项)
    }

    /// `find_longest_match`：在 `甲[alo..ahi]` 与 `乙[blo..bhi]` 里找最长匹配块。
    fn 查找最长匹配(
        &self,
        alo: usize,
        ahi: usize,
        blo: usize,
        bhi: usize,
    ) -> (usize, usize, usize) {
        let mut 最好甲 = alo;
        let mut 最好乙 = blo;
        let mut 最好长 = 0usize;
        // 长度表：以乙的下标为键，记「以该下标结尾的最长无垃圾匹配长度」。
        let mut 长度表: HashMap<usize, usize> = HashMap::new();
        for 甲位 in alo..ahi {
            let mut 新表: HashMap<usize, usize> = HashMap::new();
            if let Some(位置表) = self.乙索引.get(&self.甲[甲位]) {
                for &乙位 in 位置表 {
                    if 乙位 < blo {
                        continue;
                    }
                    if 乙位 >= bhi {
                        break;
                    }
                    let 长 = 长度表.get(&乙位.wrapping_sub(1)).copied().unwrap_or(0) + 1;
                    新表.insert(乙位, 长);
                    if 长 > 最好长 {
                        最好甲 = 甲位 + 1 - 长;
                        最好乙 = 乙位 + 1 - 长;
                        最好长 = 长;
                    }
                }
            }
            长度表 = 新表;
        }
        // 两头再扩非垃圾的相等元素。
        while 最好甲 > alo
            && 最好乙 > blo
            && !self.是垃圾(&self.乙[最好乙 - 1])
            && self.甲[最好甲 - 1] == self.乙[最好乙 - 1]
        {
            最好甲 -= 1;
            最好乙 -= 1;
            最好长 += 1;
        }
        while 最好甲 + 最好长 < ahi
            && 最好乙 + 最好长 < bhi
            && !self.是垃圾(&self.乙[最好乙 + 最好长])
            && self.甲[最好甲 + 最好长] == self.乙[最好乙 + 最好长]
        {
            最好长 += 1;
        }
        // 旁边的垃圾只要也相等，就一并吸进来。
        while 最好甲 > alo
            && 最好乙 > blo
            && self.是垃圾(&self.乙[最好乙 - 1])
            && self.甲[最好甲 - 1] == self.乙[最好乙 - 1]
        {
            最好甲 -= 1;
            最好乙 -= 1;
            最好长 += 1;
        }
        while 最好甲 + 最好长 < ahi
            && 最好乙 + 最好长 < bhi
            && self.是垃圾(&self.乙[最好乙 + 最好长])
            && self.甲[最好甲 + 最好长] == self.乙[最好乙 + 最好长]
        {
            最好长 += 1;
        }
        (最好甲, 最好乙, 最好长)
    }

    /// `get_matching_blocks`：匹配块列表，最后带一个空块哨兵。
    pub(crate) fn 取匹配块(&self) -> Vec<(usize, usize, usize)> {
        let (甲长, 乙长) = (self.甲.len(), self.乙.len());
        let mut 队列: Vec<(usize, usize, usize, usize)> = vec![(0, 甲长, 0, 乙长)];
        let mut 块表: Vec<(usize, usize, usize)> = Vec::new();
        while let Some((alo, ahi, blo, bhi)) = 队列.pop() {
            let (i, j, 长) = self.查找最长匹配(alo, ahi, blo, bhi);
            if 长 > 0 {
                块表.push((i, j, 长));
                if alo < i && blo < j {
                    队列.push((alo, i, blo, j));
                }
                if i + 长 < ahi && j + 长 < bhi {
                    队列.push((i + 长, ahi, j + 长, bhi));
                }
            }
        }
        块表.sort();
        // 相邻的块合并成一块。
        let mut 归并: Vec<(usize, usize, usize)> = Vec::new();
        let mut 当前: Option<(usize, usize, usize)> = None;
        for (i2, j2, 长2) in 块表 {
            match 当前 {
                Some((i1, j1, 长1)) if i1 + 长1 == i2 && j1 + 长1 == j2 => {
                    当前 = Some((i1, j1, 长1 + 长2));
                }
                Some((i1, j1, 长1)) => {
                    if 长1 > 0 {
                        归并.push((i1, j1, 长1));
                    }
                    当前 = Some((i2, j2, 长2));
                }
                None => 当前 = Some((i2, j2, 长2)),
            }
        }
        if let Some((i1, j1, 长1)) = 当前 {
            if 长1 > 0 {
                归并.push((i1, j1, 长1));
            }
        }
        归并.push((甲长, 乙长, 0));
        归并
    }

    /// `get_opcodes`：把匹配块变成「怎么把甲改成乙」的操作序列。
    pub(crate) fn 取操作码(&self) -> Vec<(差异码, usize, usize, usize, usize)> {
        let mut 甲位 = 0usize;
        let mut 乙位 = 0usize;
        let mut 结果: Vec<(差异码, usize, usize, usize, usize)> = Vec::new();
        for (对齐甲, 对齐乙, 长) in self.取匹配块() {
            let 标签 = if 甲位 < 对齐甲 && 乙位 < 对齐乙 {
                Some(差异码::替换)
            } else if 甲位 < 对齐甲 {
                Some(差异码::删除)
            } else if 乙位 < 对齐乙 {
                Some(差异码::增加)
            } else {
                None
            };
            if let Some(标签) = 标签 {
                结果.push((标签, 甲位, 对齐甲, 乙位, 对齐乙));
            }
            甲位 = 对齐甲 + 长;
            乙位 = 对齐乙 + 长;
            if 长 > 0 {
                结果.push((差异码::相同, 对齐甲, 甲位, 对齐乙, 乙位));
            }
        }
        结果
    }

    /// `ratio()`：2 * 匹配数 / 总长。
    pub(crate) fn 比值(&self) -> f64 {
        let 匹配数: usize = self.取匹配块().iter().map(|(_, _, 长)| *长).sum();
        计比值(匹配数, self.甲.len() + self.乙.len())
    }

    /// `real_quick_ratio()`：只看长度算出来的上界。
    pub(crate) fn 真快速比(&self) -> f64 {
        let (甲长, 乙长) = (self.甲.len(), self.乙.len());
        计比值(甲长.min(乙长), 甲长 + 乙长)
    }

    /// `quick_ratio()`：按「甲里的元素在乙里出现过」粗算的上界。
    pub(crate) fn 快速比(&self) -> f64 {
        let mut 出现表: HashMap<&T, usize> = HashMap::new();
        for 项 in self.乙.iter() {
            *出现表.entry(项).or_insert(0) += 1;
        }
        let mut 匹配数 = 0usize;
        for 项 in self.甲.iter() {
            if 出现表.contains_key(项) {
                匹配数 += 1;
                if 匹配数 == self.乙.len() {
                    break;
                }
            }
        }
        计比值(匹配数, self.甲.len() + self.乙.len())
    }
}

/// `IS_CHARACTER_JUNK`：空格与制表符算字符垃圾。
fn 是字符垃圾(字: &char) -> bool {
    *字 == ' ' || *字 == '\t'
}

/// `_keep_original_ws`：标记是空格而原文是空白的地方，把原来的空白放回去。
fn 保留原空白(原文: &str, 标记: &str) -> String {
    let mut 结果 = String::new();
    for (字, 标) in 原文.chars().zip(标记.chars()) {
        if 标 == ' ' && 字.is_whitespace() {
            结果.push(字);
        } else {
            结果.push(标);
        }
    }
    结果
}

/// `Differ._dump`：同一段用同一个前缀列出来。
fn 列出一段(前缀: &str, 内容: &[String], 起: usize, 止: usize, 输出: &mut Vec<String>) {
    for 项 in &内容[起..止] {
        输出.push(format!("{} {}", 前缀, 项));
    }
}

/// `Differ._plain_replace`：没有相近的两行时，短的一段先列。
fn 普通替换(
    甲: &[String],
    alo: usize,
    ahi: usize,
    乙: &[String],
    blo: usize,
    bhi: usize,
    输出: &mut Vec<String>,
) {
    if bhi - blo < ahi - alo {
        列出一段("+", 乙, blo, bhi, 输出);
        列出一段("-", 甲, alo, ahi, 输出);
    } else {
        列出一段("-", 甲, alo, ahi, 输出);
        列出一段("+", 乙, blo, bhi, 输出);
    }
}

/// `Differ._qformat`：一行改动拆成「- 行」「? 标记」「+ 行」「? 标记」。
fn 排版(甲行: &str, 乙行: &str, 甲标: &str, 乙标: &str, 输出: &mut Vec<String>) {
    let 甲标 = 保留原空白(甲行, 甲标);
    let 乙标 = 保留原空白(乙行, 乙标);
    let 甲标 = 甲标.trim_end();
    let 乙标 = 乙标.trim_end();
    输出.push(format!("- {}", 甲行));
    if !甲标.is_empty() {
        输出.push(format!("? {}\n", 甲标));
    }
    输出.push(format!("+ {}", 乙行));
    if !乙标.is_empty() {
        输出.push(format!("? {}\n", 乙标));
    }
}

/// `Differ._fancy_helper`：同步点之外的部分照旧处理。
fn 花式助手(
    甲: &[String],
    alo: usize,
    ahi: usize,
    乙: &[String],
    blo: usize,
    bhi: usize,
    输出: &mut Vec<String>,
) {
    if alo < ahi {
        if blo < bhi {
            花式替换(甲, alo, ahi, 乙, blo, bhi, 输出);
        } else {
            列出一段("-", 甲, alo, ahi, 输出);
        }
    } else if blo < bhi {
        列出一段("+", 乙, blo, bhi, 输出);
    }
}

/// `Differ._fancy_replace`：在一堆改动里挑一对最像的行当同步点，并标出行内差异。
fn 花式替换(
    甲: &[String],
    alo: usize,
    ahi: usize,
    乙: &[String],
    blo: usize,
    bhi: usize,
    输出: &mut Vec<String>,
) {
    let mut 最好比 = 0.74f64;
    let 门槛 = 0.75f64;
    let mut 相同甲: Option<usize> = None;
    let mut 相同乙: Option<usize> = None;
    let mut 最好甲 = 0usize;
    let mut 最好乙 = 0usize;
    let mut 破碎机 = 匹配器::<char>::新建(Vec::new(), Vec::new(), Some(是字符垃圾));
    for 乙位 in blo..bhi {
        let 乙行 = &乙[乙位];
        破碎机.设乙(乙行.chars().collect());
        for 甲位 in alo..ahi {
            let 甲行 = &甲[甲位];
            if 甲行 == 乙行 {
                if 相同甲.is_none() {
                    相同甲 = Some(甲位);
                    相同乙 = Some(乙位);
                }
                continue;
            }
            破碎机.设甲(甲行.chars().collect());
            if 破碎机.真快速比() > 最好比
                && 破碎机.快速比() > 最好比
                && 破碎机.比值() > 最好比
            {
                最好比 = 破碎机.比值();
                最好甲 = 甲位;
                最好乙 = 乙位;
            }
        }
    }
    if 最好比 < 门槛 {
        // 没有一对不太一样的「挺像」的行。
        if 相同甲.is_none() {
            普通替换(甲, alo, ahi, 乙, blo, bhi, 输出);
            return;
        }
        // 有完全一样的行，就拿它当同步点。
        最好甲 = 相同甲.unwrap();
        最好乙 = 相同乙.unwrap();
        // CPython 这里把相似度记成 1.0，但后面没再读过，就不记了。
    } else {
        // 有相近的一对，完全一样的那对就不用管了。
        相同甲 = None;
    }
    // 同步点之前。
    花式助手(甲, alo, 最好甲, 乙, blo, 最好乙, 输出);
    // 同步点本身。
    let 甲行 = &甲[最好甲];
    let 乙行 = &乙[最好乙];
    if 相同甲.is_none() {
        let mut 甲标 = String::new();
        let mut 乙标 = String::new();
        破碎机.设甲(甲行.chars().collect());
        破碎机.设乙(乙行.chars().collect());
        for (标签, 甲起, 甲止, 乙起, 乙止) in 破碎机.取操作码() {
            let 甲长 = 甲止 - 甲起;
            let 乙长 = 乙止 - 乙起;
            match 标签 {
                差异码::替换 => {
                    甲标.push_str(&"^".repeat(甲长));
                    乙标.push_str(&"^".repeat(乙长));
                }
                差异码::删除 => {
                    甲标.push_str(&"-".repeat(甲长));
                }
                差异码::增加 => {
                    乙标.push_str(&"+".repeat(乙长));
                }
                差异码::相同 => {
                    甲标.push_str(&" ".repeat(甲长));
                    乙标.push_str(&" ".repeat(乙长));
                }
            }
        }
        排版(甲行, 乙行, &甲标, &乙标, 输出);
    } else {
        输出.push(format!("  {}", 甲行));
    }
    // 同步点之后。
    花式助手(甲, 最好甲 + 1, ahi, 乙, 最好乙 + 1, bhi, 输出);
}

/// `difflib.Differ.compare`：给出可读的逐行差异。
pub(crate) fn 逐行比较(甲: &[String], 乙: &[String]) -> Vec<String> {
    let mut 输出: Vec<String> = Vec::new();
    let 匹配 = 匹配器::<String>::新建(甲.to_vec(), 乙.to_vec(), None);
    for (标签, alo, ahi, blo, bhi) in 匹配.取操作码() {
        match 标签 {
            差异码::替换 => 花式替换(甲, alo, ahi, 乙, blo, bhi, &mut 输出),
            差异码::删除 => 列出一段("-", 甲, alo, ahi, &mut 输出),
            差异码::增加 => 列出一段("+", 乙, blo, bhi, &mut 输出),
            差异码::相同 => 列出一段(" ", 甲, alo, ahi, &mut 输出),
        }
    }
    输出
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 行(内容: &[&str]) -> Vec<String> {
        内容.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn 找最长匹配块() {
        let 匹配 = 匹配器::<char>::新建(
            "abxcd".chars().collect(),
            "abcd".chars().collect(),
            None,
        );
        assert_eq!(
            匹配.取匹配块(),
            vec![(0, 0, 2), (3, 2, 2), (5, 4, 0)]
        );
    }

    #[test]
    fn 操作码跟对照一致() {
        let 匹配 = 匹配器::<char>::新建(
            "qabxcd".chars().collect(),
            "abycdf".chars().collect(),
            None,
        );
        assert_eq!(
            匹配.取操作码(),
            vec![
                (差异码::删除, 0, 1, 0, 0),
                (差异码::相同, 1, 3, 0, 2),
                (差异码::替换, 3, 4, 2, 3),
                (差异码::相同, 4, 6, 3, 5),
                (差异码::增加, 6, 6, 5, 6),
            ]
        );
    }

    #[test]
    fn 比值按匹配块算() {
        let 匹配 = 匹配器::<char>::新建(
            "abcd".chars().collect(),
            "bcde".chars().collect(),
            None,
        );
        assert!((匹配.比值() - 0.75).abs() < 1e-9);
    }

    #[test]
    fn 逐行差异标出行内改动() {
        let 甲 = 行(&["one\n", "two\n", "three\n"]);
        let 乙 = 行(&["ore\n", "tree\n", "emu\n"]);
        assert_eq!(
            逐行比较(&甲, &乙),
            vec![
                "- one\n".to_string(),
                "?  ^\n".to_string(),
                "+ ore\n".to_string(),
                "?  ^\n".to_string(),
                "- two\n".to_string(),
                "- three\n".to_string(),
                "?  -\n".to_string(),
                "+ tree\n".to_string(),
                "+ emu\n".to_string(),
            ]
        );
    }

    #[test]
    fn 一样的行原样列出() {
        let 甲 = 行(&["甲\n", "乙\n"]);
        let 乙 = 行(&["甲\n", "乙\n"]);
        assert_eq!(
            逐行比较(&甲, &乙),
            vec!["  甲\n".to_string(), "  乙\n".to_string()]
        );
    }
}
