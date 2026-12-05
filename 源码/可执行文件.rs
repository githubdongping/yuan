//! 最小 PE32+ 读写器。
//!
//! 只做一件事：在**已有的** exe 末尾追加一个节区，然后改掉入口点。
//!
//! 为什么不重新链接一个 exe？因为我们没有链接器（决策 D2：零外部工具链），
//! 而这个程序集里已经有整个 Rust 运行时（`std`、分配器、格式化、控制台写入）。
//! 把宿主的节区**原样复制**、只加一节自己的代码，是最省事也最稳的做法。
//!
//! 关键前提：新 exe 与宿主**保持同一个 `ImageBase`**。
//! 那样宿主节区里所有绝对地址继续有效，一个重定位都不用做；
//! 我们的代码要调宿主里的函数时，直接写 `ImageBase + 该函数的 RVA` 即可。

pub const IMAGE_SCN_CNT_CODE: u32 = 0x0000_0020;
pub const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x0000_0040;
pub const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
pub const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
pub const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

/// 代码节的特征位：可执行 + 可读。
pub const 代码标志: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;

/// 一个节区在文件里的位置。
#[derive(Debug, Clone)]
pub struct 节区 {
    pub 名称: String,
    pub 虚拟大小: u32,
    pub 虚拟地址: u32,
    pub 原始大小: u32,
    pub 原始偏移: u32,
    pub 特性: u32,
}

/// 解析出来的 PE 头部信息（只保留我们真要用的字段）。
#[derive(Debug, Clone)]
pub struct 可执行文件布局 {
    pub 映像基址: u64,
    pub 节对齐: u32,
    pub 文件对齐: u32,
    pub 映像大小: u32,
    pub 头大小: u32,
    pub 条目: u32,
    pub 节数: u16,
    pub 区段: Vec<节区>,
    /// 节表在文件里的起始偏移（不含节表结束位置）。
    pub 节区表: usize,
    /// `SizeOfOptionalHeader`。
    pub 可选头大小: u16,
}

fn 读16(b: &[u8], 位置: usize) -> Result<u16, String> {
    b.get(位置..位置 + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| format!("PE 头部越界（读 u16 @ {}）", 位置))
}

fn 读32(b: &[u8], 位置: usize) -> Result<u32, String> {
    b.get(位置..位置 + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("PE 头部越界（读 u32 @ {}）", 位置))
}

fn 读64(b: &[u8], 位置: usize) -> Result<u64, String> {
    b.get(位置..位置 + 8)
        .map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
        .ok_or_else(|| format!("PE 头部越界（读 u64 @ {}）", 位置))
}

fn 写32(b: &mut [u8], 位置: usize, v: u32) {
    b[位置..位置 + 4].copy_from_slice(&v.to_le_bytes());
}

fn 向上对齐(v: u32, a: u32) -> u32 {
    if a == 0 {
        return v;
    }
    (v + a - 1) / a * a
}

/// 解析 PE32+ 头部。遇到 32 位或损坏的文件一律报错。
pub fn 解析为(字节: &[u8]) -> Result<可执行文件布局, String> {
    if 字节.len() < 0x40 || &字节[0..2] != b"MZ" {
        return Err("不是 MZ 开头，不是可执行文件".to_string());
    }
    let 可执行头 = 读32(字节, 0x3C)? as usize;
    if 字节.get(可执行头..可执行头 + 4) != Some(b"PE\0\0") {
        return Err("找不到 PE 签名".to_string());
    }
    let coff = 可执行头 + 4;
    let 节数 = 读16(字节, coff + 2)?;
    let 可选头大小 = 读16(字节, coff + 16)?;
    let 选项 = coff + 20;
    let magic = 读16(字节, 选项)?;
    if magic != 0x20b {
        return Err(format!("只支持 PE32+（64 位），这个文件的 magic 是 0x{:x}", magic));
    }
    let 条目 = 读32(字节, 选项 + 16)?;
    let 映像基址 = 读64(字节, 选项 + 24)?;
    let 节对齐 = 读32(字节, 选项 + 32)?;
    let 文件对齐 = 读32(字节, 选项 + 36)?;
    let 映像大小 = 读32(字节, 选项 + 56)?;
    let 头大小 = 读32(字节, 选项 + 60)?;

    let 节区表 = 选项 + 可选头大小 as usize;
    let mut 区段 = Vec::with_capacity(节数 as usize);
    for i in 0..节数 as usize {
        let 位置 = 节区表 + i * 40;
        let raw_name = 字节.get(位置..位置 + 8).ok_or_else(|| "节表越界".to_string())?;
        let 结束 = raw_name.iter().position(|&c| c == 0).unwrap_or(8);
        let 名称 = String::from_utf8_lossy(&raw_name[..结束]).to_string();
        区段.push(节区 {
            名称: 名称,
            虚拟大小: 读32(字节, 位置 + 8)?,
            虚拟地址: 读32(字节, 位置 + 12)?,
            原始大小: 读32(字节, 位置 + 16)?,
            原始偏移: 读32(字节, 位置 + 20)?,
            特性: 读32(字节, 位置 + 36)?,
        });
    }
    Ok(可执行文件布局 {
        映像基址,
        节对齐,
        文件对齐,
        映像大小,
        头大小,
        条目,
        节数,
        区段,
        节区表,
        可选头大小,
    })
}

/// 取一个节区在文件里的原始字节。
pub fn 节区字节<'a>(字节: &'a [u8], s: &节区) -> &'a [u8] {
    let 起点 = s.原始偏移 as usize;
    let len = s.原始大小 as usize;
    if 起点 >= 字节.len() {
        return &[];
    }
    let 结束 = (起点 + len).min(字节.len());
    &字节[起点..结束]
}

/// 按名字找一个节区。
pub fn 找节区<'a>(字节: &'a [u8], 可执行头: &可执行文件布局, 名称: &str) -> Option<(节区, &'a [u8])> {
    可执行头.区段
        .iter()
        .find(|s| s.名称 == 名称)
        .map(|s| (s.clone(), 节区字节(字节, s)))
}

/// 在末尾追加一个节区，返回 `(新文件内容, 新节区的 RVA)`。
///
/// 前提：节表后面还有空闲的头部空间放第 `N+1` 个节表项。
/// 链接器一般都会把 `SizeOfHeaders` 对齐到 `FileAlignment`，留出几百字节，
/// 这里显式检查，不够就报错而不是写出一个损坏的文件。
pub fn 追加节区(
    字节: &[u8],
    可执行头: &mut 可执行文件布局,
    名称: &str,
    数据: &[u8],
    特性: u32,
) -> Result<(Vec<u8>, u32), String> {
    if 名称.len() > 8 {
        return Err(format!("节名 `{}` 超过 8 字节", 名称));
    }
    let table_end = 可执行头.节区表 + (可执行头.节数 as usize) * 40;
    let header_limit = 可执行头.头大小 as usize;
    if table_end + 40 > header_limit {
        return Err(format!(
            "头部空间不够放新节表项（需要 {} 字节，SizeOfHeaders = {}）",
            table_end + 40 - header_limit,
            header_limit
        ));
    }

    // 新节区放在所有现有节区之后。
    let last_end = 可执行头
        .区段
        .iter()
        .map(|s| s.虚拟地址 + 向上对齐(s.虚拟大小.max(s.原始大小), 可执行头.节对齐))
        .max()
        .unwrap_or(0);
    let new_rva = 向上对齐(last_end.max(可执行头.映像大小), 可执行头.节对齐);
    let new_vsize = 向上对齐(数据.len() as u32, 可执行头.节对齐);
    let new_raw_size = 向上对齐(数据.len() as u32, 可执行头.文件对齐);

    // 节区数据按 FileAlignment 追加到文件末尾。
    let 原始偏移 = 向上对齐(字节.len() as u32, 可执行头.文件对齐);
    let mut 输出 = vec![0u8; 原始偏移 as usize];
    输出[..字节.len()].copy_from_slice(字节);
    输出.extend_from_slice(数据);
    输出.resize(原始偏移 as usize + new_raw_size as usize, 0);

    // 写节表项。
    let 位置 = table_end;
    let mut 名称值 = [0u8; 8];
    名称值[..名称.len()].copy_from_slice(名称.as_bytes());
    输出[位置..位置 + 8].copy_from_slice(&名称值);
    写32(&mut 输出, 位置 + 8, 数据.len() as u32);
    写32(&mut 输出, 位置 + 12, new_rva);
    写32(&mut 输出, 位置 + 16, new_raw_size);
    写32(&mut 输出, 位置 + 20, 原始偏移);
    写32(&mut 输出, 位置 + 24, 0); // 无重定位
    写32(&mut 输出, 位置 + 28, 0);
    写32(&mut 输出, 位置 + 32, 0);
    写32(&mut 输出, 位置 + 36, 特性);

    // 节数 +1。
    let coff = 读32(字节, 0x3C)? as usize + 4;
    let n = 可执行头.节数 + 1;
    输出[coff + 2..coff + 4].copy_from_slice(&n.to_le_bytes());

    // 更新 SizeOfImage。
    let 选项 = coff + 20;
    写32(&mut 输出, 选项 + 56, new_rva + new_vsize);

    可执行头.节数 = n;
    可执行头.映像大小 = new_rva + new_vsize;
    可执行头.区段.push(节区 {
        名称: 名称.to_string(),
        虚拟大小: 数据.len() as u32,
        虚拟地址: new_rva,
        原始大小: new_raw_size,
        原始偏移,
        特性,
    });
    Ok((输出, new_rva))
}

/// 改入口点（RVA）。
pub fn 设入口(字节: &mut [u8], 相对虚拟地址: u32) -> Result<(), String> {
    let 可执行头 = 读32(字节, 0x3C)? as usize;
    let 选项 = 可执行头 + 4 + 20;
    if 选项 + 20 > 字节.len() {
        return Err("可选头越界".to_string());
    }
    写32(字节, 选项 + 16, 相对虚拟地址);
    Ok(())
}

/// 关掉「动态基址」：清 `DYNAMICBASE`（0x40）与 `HIGH_ENTROPY_VA`（0x20）。
///
/// 这一步是**必须的**。我们新增的节区里写的是绝对地址（`mov r10, imm64`），
/// 又不带重定位信息；如果加载器按 ASLR 把映像搬到别处，这些地址全都会错。
/// 清掉这两个位就等于告诉加载器「老老实实按 ImageBase 放」。
pub fn 强制固定基址(字节: &mut [u8]) -> Result<(), String> {
    let 可执行头 = 读32(字节, 0x3C)? as usize;
    let 选项 = 可执行头 + 4 + 20;
    let dll_flags_at = 选项 + 70;
    let v = 读16(字节, dll_flags_at)?;
    let cleared = v & !(0x0040u16 | 0x0020u16);
    字节[dll_flags_at..dll_flags_at + 2].copy_from_slice(&cleared.to_le_bytes());
    Ok(())
}

/// 把 VA 换成 RVA（我们保持 ImageBase 不变，所以就是减一下）。
pub fn 虚拟地址转相对地址(可执行头: &可执行文件布局, 可变参数: u64) -> Option<u32> {
    if 可变参数 < 可执行头.映像基址 {
        return None;
    }
    let 相对虚拟地址 = 可变参数 - 可执行头.映像基址;
    if 相对虚拟地址 > u32::MAX as u64 {
        return None;
    }
    Some(相对虚拟地址 as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析自己的可执行文件() {
        let 可执行文件 = std::env::current_exe().expect("取不到自身路径");
        let 字节 = std::fs::read(可执行文件).expect("读不到自身");
        let 可执行头 = 解析为(&字节).expect("解析失败");
        assert!(可执行头.映像基址 >= 0x1000_0000, "ImageBase 看着不对：{:#x}", 可执行头.映像基址);
        assert!(可执行头.节数 >= 3, "节区数太少：{}", 可执行头.节数);
        assert!(可执行头.区段.iter().any(|s| s.名称 == ".text"), "没有 .text 节");
        assert_eq!(可执行头.节对齐 & (可执行头.节对齐 - 1), 0, "节对齐不是 2 的幂");
    }

    #[test]
    fn 符号表节可解析() {
        // 注意：`cargo test --lib` 跑的是**库的**测试可执行文件，
        // 而 `.zhsym` 是 `main.rs`（bin）里的静态量，测试体里天然没有。
        // 所以这里「有就校验、没有就跳过」，不要断言它一定存在。
        let 可执行文件 = std::env::current_exe().expect("取不到自身路径");
        let 字节 = std::fs::read(可执行文件).expect("读不到自身");
        let 可执行头 = 解析为(&字节).expect("解析失败");
        match 找节区(&字节, &可执行头, ".zhsym") {
            None => {}
            Some((s, 数据)) => {
                assert_eq!(数据.len() % 40, 0, ".zhsym 长度不是 40 的倍数");
                assert!(s.特性 & IMAGE_SCN_MEM_READ != 0);
                let 原文 = &数据[0..32];
                let 结束 = 原文.iter().position(|&c| c == 0).unwrap_or(32);
                let 名称 = String::from_utf8_lossy(&原文[..结束]).to_string();
                assert!(名称.starts_with("源语言_"), "第一个符号名不对：{:?}", 名称);
            }
        }
    }

    #[test]
    fn 追加节区后能读回() {
        let 可执行文件 = std::env::current_exe().expect("取不到自身路径");
        let 字节 = std::fs::read(可执行文件).expect("读不到自身");
        let mut 可执行头值 = 解析为(&字节).expect("解析失败");
        let 之前值 = 可执行头值.节数;
        let 数据 = vec![0x90u8; 37];
        let (输出, 相对虚拟地址) = 追加节区(&字节, &mut 可执行头值, ".zhcode", &数据, 代码标志).expect("追加失败");
        assert_eq!(可执行头值.节数, 之前值 + 1);
        assert!(相对虚拟地址 >= 0x1000, "RVA 看着不对：{:#x}", 相对虚拟地址);
        let pel2 = 解析为(&输出).expect("追加后解析失败");
        let (s, got) = 找节区(&输出, &pel2, ".zhcode").expect("找不到新节区");
        assert_eq!(s.虚拟地址, 相对虚拟地址);
        assert_eq!(&got[..37], &数据[..]);
        assert!(pel2.映像大小 >= 相对虚拟地址 + 37);
    }
}
