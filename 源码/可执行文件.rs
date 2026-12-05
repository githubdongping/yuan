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
pub const CODE_FLAGS: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;

/// 一个节区在文件里的位置。
#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub raw_size: u32,
    pub raw_ptr: u32,
    pub characteristics: u32,
}

/// 解析出来的 PE 头部信息（只保留我们真要用的字段）。
#[derive(Debug, Clone)]
pub struct PeLayout {
    pub image_base: u64,
    pub section_alignment: u32,
    pub file_alignment: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub entry: u32,
    pub num_sections: u16,
    pub sections: Vec<Section>,
    /// 节表在文件里的起始偏移（不含节表结束位置）。
    pub section_table: usize,
    /// `SizeOfOptionalHeader`。
    pub size_of_optional_header: u16,
}

fn rd16(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| format!("PE 头部越界（读 u16 @ {}）", at))
}

fn rd32(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("PE 头部越界（读 u32 @ {}）", at))
}

fn rd64(b: &[u8], at: usize) -> Result<u64, String> {
    b.get(at..at + 8)
        .map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
        .ok_or_else(|| format!("PE 头部越界（读 u64 @ {}）", at))
}

fn wr32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn align_up(v: u32, a: u32) -> u32 {
    if a == 0 {
        return v;
    }
    (v + a - 1) / a * a
}

/// 解析 PE32+ 头部。遇到 32 位或损坏的文件一律报错。
pub fn parse(bytes: &[u8]) -> Result<PeLayout, String> {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err("不是 MZ 开头，不是可执行文件".to_string());
    }
    let pe = rd32(bytes, 0x3C)? as usize;
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("找不到 PE 签名".to_string());
    }
    let coff = pe + 4;
    let num_sections = rd16(bytes, coff + 2)?;
    let size_of_optional_header = rd16(bytes, coff + 16)?;
    let opt = coff + 20;
    let magic = rd16(bytes, opt)?;
    if magic != 0x20b {
        return Err(format!("只支持 PE32+（64 位），这个文件的 magic 是 0x{:x}", magic));
    }
    let entry = rd32(bytes, opt + 16)?;
    let image_base = rd64(bytes, opt + 24)?;
    let section_alignment = rd32(bytes, opt + 32)?;
    let file_alignment = rd32(bytes, opt + 36)?;
    let size_of_image = rd32(bytes, opt + 56)?;
    let size_of_headers = rd32(bytes, opt + 60)?;

    let section_table = opt + size_of_optional_header as usize;
    let mut sections = Vec::with_capacity(num_sections as usize);
    for i in 0..num_sections as usize {
        let at = section_table + i * 40;
        let raw_name = bytes.get(at..at + 8).ok_or_else(|| "节表越界".to_string())?;
        let end = raw_name.iter().position(|&c| c == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&raw_name[..end]).to_string();
        sections.push(Section {
            name,
            virtual_size: rd32(bytes, at + 8)?,
            virtual_address: rd32(bytes, at + 12)?,
            raw_size: rd32(bytes, at + 16)?,
            raw_ptr: rd32(bytes, at + 20)?,
            characteristics: rd32(bytes, at + 36)?,
        });
    }
    Ok(PeLayout {
        image_base,
        section_alignment,
        file_alignment,
        size_of_image,
        size_of_headers,
        entry,
        num_sections,
        sections,
        section_table,
        size_of_optional_header,
    })
}

/// 取一个节区在文件里的原始字节。
pub fn section_bytes<'a>(bytes: &'a [u8], s: &Section) -> &'a [u8] {
    let start = s.raw_ptr as usize;
    let len = s.raw_size as usize;
    if start >= bytes.len() {
        return &[];
    }
    let end = (start + len).min(bytes.len());
    &bytes[start..end]
}

/// 按名字找一个节区。
pub fn find_section<'a>(bytes: &'a [u8], pe: &PeLayout, name: &str) -> Option<(Section, &'a [u8])> {
    pe.sections
        .iter()
        .find(|s| s.name == name)
        .map(|s| (s.clone(), section_bytes(bytes, s)))
}

/// 在末尾追加一个节区，返回 `(新文件内容, 新节区的 RVA)`。
///
/// 前提：节表后面还有空闲的头部空间放第 `N+1` 个节表项。
/// 链接器一般都会把 `SizeOfHeaders` 对齐到 `FileAlignment`，留出几百字节，
/// 这里显式检查，不够就报错而不是写出一个损坏的文件。
pub fn append_section(
    bytes: &[u8],
    pe: &mut PeLayout,
    name: &str,
    data: &[u8],
    characteristics: u32,
) -> Result<(Vec<u8>, u32), String> {
    if name.len() > 8 {
        return Err(format!("节名 `{}` 超过 8 字节", name));
    }
    let table_end = pe.section_table + (pe.num_sections as usize) * 40;
    let header_limit = pe.size_of_headers as usize;
    if table_end + 40 > header_limit {
        return Err(format!(
            "头部空间不够放新节表项（需要 {} 字节，SizeOfHeaders = {}）",
            table_end + 40 - header_limit,
            header_limit
        ));
    }

    // 新节区放在所有现有节区之后。
    let last_end = pe
        .sections
        .iter()
        .map(|s| s.virtual_address + align_up(s.virtual_size.max(s.raw_size), pe.section_alignment))
        .max()
        .unwrap_or(0);
    let new_rva = align_up(last_end.max(pe.size_of_image), pe.section_alignment);
    let new_vsize = align_up(data.len() as u32, pe.section_alignment);
    let new_raw_size = align_up(data.len() as u32, pe.file_alignment);

    // 节区数据按 FileAlignment 追加到文件末尾。
    let raw_ptr = align_up(bytes.len() as u32, pe.file_alignment);
    let mut out = vec![0u8; raw_ptr as usize];
    out[..bytes.len()].copy_from_slice(bytes);
    out.extend_from_slice(data);
    out.resize(raw_ptr as usize + new_raw_size as usize, 0);

    // 写节表项。
    let at = table_end;
    let mut nm = [0u8; 8];
    nm[..name.len()].copy_from_slice(name.as_bytes());
    out[at..at + 8].copy_from_slice(&nm);
    wr32(&mut out, at + 8, data.len() as u32);
    wr32(&mut out, at + 12, new_rva);
    wr32(&mut out, at + 16, new_raw_size);
    wr32(&mut out, at + 20, raw_ptr);
    wr32(&mut out, at + 24, 0); // 无重定位
    wr32(&mut out, at + 28, 0);
    wr32(&mut out, at + 32, 0);
    wr32(&mut out, at + 36, characteristics);

    // 节数 +1。
    let coff = rd32(bytes, 0x3C)? as usize + 4;
    let n = pe.num_sections + 1;
    out[coff + 2..coff + 4].copy_from_slice(&n.to_le_bytes());

    // 更新 SizeOfImage。
    let opt = coff + 20;
    wr32(&mut out, opt + 56, new_rva + new_vsize);

    pe.num_sections = n;
    pe.size_of_image = new_rva + new_vsize;
    pe.sections.push(Section {
        name: name.to_string(),
        virtual_size: data.len() as u32,
        virtual_address: new_rva,
        raw_size: new_raw_size,
        raw_ptr,
        characteristics,
    });
    Ok((out, new_rva))
}

/// 改入口点（RVA）。
pub fn set_entry(bytes: &mut [u8], rva: u32) -> Result<(), String> {
    let pe = rd32(bytes, 0x3C)? as usize;
    let opt = pe + 4 + 20;
    if opt + 20 > bytes.len() {
        return Err("可选头越界".to_string());
    }
    wr32(bytes, opt + 16, rva);
    Ok(())
}

/// 关掉「动态基址」：清 `DYNAMICBASE`（0x40）与 `HIGH_ENTROPY_VA`（0x20）。
///
/// 这一步是**必须的**。我们新增的节区里写的是绝对地址（`mov r10, imm64`），
/// 又不带重定位信息；如果加载器按 ASLR 把映像搬到别处，这些地址全都会错。
/// 清掉这两个位就等于告诉加载器「老老实实按 ImageBase 放」。
pub fn force_fixed_base(bytes: &mut [u8]) -> Result<(), String> {
    let pe = rd32(bytes, 0x3C)? as usize;
    let opt = pe + 4 + 20;
    let dll_flags_at = opt + 70;
    let v = rd16(bytes, dll_flags_at)?;
    let cleared = v & !(0x0040u16 | 0x0020u16);
    bytes[dll_flags_at..dll_flags_at + 2].copy_from_slice(&cleared.to_le_bytes());
    Ok(())
}

/// 把 VA 换成 RVA（我们保持 ImageBase 不变，所以就是减一下）。
pub fn va_to_rva(pe: &PeLayout, va: u64) -> Option<u32> {
    if va < pe.image_base {
        return None;
    }
    let rva = va - pe.image_base;
    if rva > u32::MAX as u64 {
        return None;
    }
    Some(rva as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析自己的可执行文件() {
        let exe = std::env::current_exe().expect("取不到自身路径");
        let bytes = std::fs::read(exe).expect("读不到自身");
        let pe = parse(&bytes).expect("解析失败");
        assert!(pe.image_base >= 0x1000_0000, "ImageBase 看着不对：{:#x}", pe.image_base);
        assert!(pe.num_sections >= 3, "节区数太少：{}", pe.num_sections);
        assert!(pe.sections.iter().any(|s| s.name == ".text"), "没有 .text 节");
        assert_eq!(pe.section_alignment & (pe.section_alignment - 1), 0, "节对齐不是 2 的幂");
    }

    #[test]
    fn 符号表节可解析() {
        // 注意：`cargo test --lib` 跑的是**库的**测试可执行文件，
        // 而 `.zhsym` 是 `main.rs`（bin）里的静态量，测试体里天然没有。
        // 所以这里「有就校验、没有就跳过」，不要断言它一定存在。
        let exe = std::env::current_exe().expect("取不到自身路径");
        let bytes = std::fs::read(exe).expect("读不到自身");
        let pe = parse(&bytes).expect("解析失败");
        match find_section(&bytes, &pe, ".zhsym") {
            None => {}
            Some((s, data)) => {
                assert_eq!(data.len() % 40, 0, ".zhsym 长度不是 40 的倍数");
                assert!(s.characteristics & IMAGE_SCN_MEM_READ != 0);
                let raw = &data[0..32];
                let end = raw.iter().position(|&c| c == 0).unwrap_or(32);
                let name = String::from_utf8_lossy(&raw[..end]).to_string();
                assert!(name.starts_with("源语言_"), "第一个符号名不对：{:?}", name);
            }
        }
    }

    #[test]
    fn 追加节区后能读回() {
        let exe = std::env::current_exe().expect("取不到自身路径");
        let bytes = std::fs::read(exe).expect("读不到自身");
        let mut pel = parse(&bytes).expect("解析失败");
        let before = pel.num_sections;
        let data = vec![0x90u8; 37];
        let (out, rva) = append_section(&bytes, &mut pel, ".zhcode", &data, CODE_FLAGS).expect("追加失败");
        assert_eq!(pel.num_sections, before + 1);
        assert!(rva >= 0x1000, "RVA 看着不对：{:#x}", rva);
        let pel2 = parse(&out).expect("追加后解析失败");
        let (s, got) = find_section(&out, &pel2, ".zhcode").expect("找不到新节区");
        assert_eq!(s.virtual_address, rva);
        assert_eq!(&got[..37], &data[..]);
        assert!(pel2.size_of_image >= rva + 37);
    }
}
