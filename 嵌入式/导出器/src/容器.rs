//! 板载程序容器（SYPK1）：把程序的表打包成一个能直接写进 Flash 的二进制。
//!
//! 规范见 `嵌入式/板载程序格式.md`；C 侧装载器见 `嵌入式/运行时/sy_装载.c`。
//!
//! 布局（小端）：
//!   头 16 字节 = 魔数 "SYPK1" + 格式版本 u16 + 载荷长度 u32 + 载荷 CRC32 u32 + 保留 u8
//!   载荷依次是：名称池、文本区、名表、常量表、元素表、操作码表、操作数表、行号表、
//!                函数表、模块表、模块项表、异常表、星号表、u16 区
//!   每一段结束后补 0 到 4 字节边界，保证里面的数组指针能直接当 C 数组用。

use yuanyu::值;

/// 容器魔数（5 字节）。
pub const 魔数: &[u8; 5] = b"SYPK1";
/// 容器格式版本。格式不兼容时 +1（旧容器会被板子拒绝，而不是跑出错结果）。
pub const 格式版本: u16 = 1;

/// 一个函数（代码对象）的装载信息。
pub struct 函数项 {
    pub 名称: String,
    pub 入口: usize,
    pub 参数数: usize,
    pub 局部数: usize,
    pub 自由数: usize,
    pub 单元数: usize,
    /// 捕获表：被内层捕获的单元下标。None = 没有捕获块（对应 C 的 NULL）。
    pub 捕获表: Option<Vec<u16>>,
    /// 形参落在闭包单元时的单元下标 + 1（0 表示普通局部）。
    pub 参数单元: Vec<u16>,
    /// 形参在局部空间里的槽位（0xFFFF 表示落在闭包单元）。
    pub 参数槽: Vec<u16>,
}

/// 程序的各种表（C 文本与板载容器共用同一份，避免两边跑偏）。
pub struct 汇编 {
    pub 名表: Vec<String>,
    pub 常量: Vec<值>,
    pub 操作码: Vec<u8>,
    pub 操作数: Vec<i32>,
    pub 行号: Vec<i32>,
    pub 函数: Vec<函数项>,
    pub 函数数: usize,
    pub 模块: Vec<(String, Vec<(String, usize)>)>,
    pub 异常表: Vec<i32>,
    pub 星号表: Vec<i32>,
}

/// CRC32（IEEE 802.3：多项式 0xEDB88320，初值全 1，收尾取反）。
pub fn crc32(数据: &[u8]) -> u32 {
    let mut 表 = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        表[i] = c;
        i += 1;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in 数据 {
        c = 表[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// 展开后的常量项（容器常量表用它；元组被递归摊平）。
enum 常量项 {
    空,
    布尔(bool),
    整数(i64),
    浮点(f64),
    文本(String),
    元组(Vec<u32>),
}

/// 把一个常量递归展开进常量表，返回它在常量表里的下标。
fn 放入常量(v: &值, 出: &mut Vec<常量项>) -> Result<u32, String> {
    match v {
        值::空 => {
            出.push(常量项::空);
            Ok((出.len() - 1) as u32)
        }
        值::布尔(b) => {
            出.push(常量项::布尔(*b));
            Ok((出.len() - 1) as u32)
        }
        值::整数(n) => {
            出.push(常量项::整数(*n));
            Ok((出.len() - 1) as u32)
        }
        值::浮点(x) => {
            出.push(常量项::浮点(*x));
            Ok((出.len() - 1) as u32)
        }
        值::文本(s) => {
            出.push(常量项::文本(s.to_string()));
            Ok((出.len() - 1) as u32)
        }
        值::元组(元素) => {
            let mut 下标 = Vec::with_capacity(元素.len());
            for e in 元素.iter() {
                下标.push(放入常量(e, 出)?);
            }
            出.push(常量项::元组(下标));
            Ok((出.len() - 1) as u32)
        }
        其他 => Err(format!("板载容器暂不支持该常量：{:?}", 其他)),
    }
}

/// 往名称池追加一个 NUL 结尾的串，返回它的字节偏移。
fn 加名称(池: &mut Vec<u8>, 名: &str) -> u32 {
    let 偏移 = 池.len() as u32;
    池.extend_from_slice(名.as_bytes());
    池.push(0);
    偏移
}

/// 补 0 到 4 字节边界（每段结束后都要补，装载器按同样的规则跳）。
fn 对齐4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

/// 生成 SYPK1 容器字节（头部 + 载荷）。
pub fn 写容器(a: &汇编) -> Result<Vec<u8>, String> {
    // 常量：递归展开元组，得到扁平的常量表。
    let mut 常量: Vec<常量项> = Vec::new();
    for v in &a.常量 {
        放入常量(v, &mut 常量)?;
    }
    // 元素表：每个元组常量占一段连续区间，元素是常量下标。
    let mut 元素表: Vec<u32> = Vec::new();
    let mut 元组范围: Vec<(u32, u32)> = vec![(0, 0); 常量.len()];
    for (i, 项) in 常量.iter().enumerate() {
        if let 常量项::元组(下标) = 项 {
            let 起点 = 元素表.len() as u32;
            元素表.extend(下标.iter().copied());
            元组范围[i] = (起点, 下标.len() as u32);
        }
    }
    // 文本区：常量里的文本，NUL 结尾（装载器直接当 C 字符串用）。
    let mut 文本区: Vec<u8> = Vec::new();
    let mut 文本偏移: Vec<(u32, u32)> = Vec::with_capacity(常量.len());
    for 项 in &常量 {
        let 偏移 = match 项 {
            常量项::文本(s) => {
                let o = 文本区.len() as u32;
                文本区.extend_from_slice(s.as_bytes());
                文本区.push(0);
                (o, s.len() as u32)
            }
            _ => (0, 0),
        };
        文本偏移.push(偏移);
    }
    // 名称池：变量名 + 函数名 + 模块名 + 模块项名。
    let mut 名称池: Vec<u8> = Vec::new();
    let mut 名字偏移: Vec<u32> = Vec::with_capacity(a.名表.len());
    for 名 in &a.名表 {
        名字偏移.push(加名称(&mut 名称池, 名));
    }
    // u16 区：捕获表 / 参数单元 / 参数槽。
    let mut U16区: Vec<u16> = Vec::new();
    let mut 函数表: Vec<[u32; 12]> = Vec::new();
    for f in &a.函数 {
        let 名称 = 加名称(&mut 名称池, &f.名称);
        let 捕获起点 = U16区.len() as u32;
        let 捕获数 = f.捕获表.as_ref().map(|v| v.len()).unwrap_or(0) as u32;
        if let Some(表) = &f.捕获表 {
            U16区.extend(表.iter().copied());
        }
        let 参数单元起点 = U16区.len() as u32;
        let 参数单元数 = f.参数单元.len() as u32;
        U16区.extend(f.参数单元.iter().copied());
        let 参数槽起点 = U16区.len() as u32;
        let 参数槽数 = f.参数槽.len() as u32;
        U16区.extend(f.参数槽.iter().copied());
        函数表.push([
            名称,
            f.入口 as u32,
            f.参数数 as u32,
            f.局部数 as u32,
            f.自由数 as u32,
            f.单元数 as u32,
            捕获数,
            捕获起点,
            参数单元起点,
            参数单元数,
            参数槽起点,
            参数槽数,
        ]);
    }
    // 模块表 + 模块项表。
    let mut 模块项: Vec<(u32, u32)> = Vec::new();
    let mut 模块表: Vec<(u32, u32, u32)> = Vec::new();
    for (名, 元素) in &a.模块 {
        let 起点 = 模块项.len() as u32;
        for (子名, 序号) in 元素 {
            let 子名偏移 = 加名称(&mut 名称池, 子名);
            模块项.push((子名偏移, *序号 as u32));
        }
        let 名偏移 = 加名称(&mut 名称池, 名);
        模块表.push((名偏移, 元素.len() as u32, 起点));
    }

    let mut 载荷: Vec<u8> = Vec::new();
    // 名称池
    载荷.extend_from_slice(&(名称池.len() as u32).to_le_bytes());
    载荷.extend_from_slice(&名称池);
    对齐4(&mut 载荷);
    // 文本区
    载荷.extend_from_slice(&(文本区.len() as u32).to_le_bytes());
    载荷.extend_from_slice(&文本区);
    对齐4(&mut 载荷);
    // 名表
    载荷.extend_from_slice(&(名字偏移.len() as u32).to_le_bytes());
    for o in &名字偏移 {
        载荷.extend_from_slice(&o.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 常量表
    载荷.extend_from_slice(&(常量.len() as u32).to_le_bytes());
    for (i, 项) in 常量.iter().enumerate() {
        match 项 {
            常量项::空 => 载荷.push(0),
            常量项::布尔(b) => {
                载荷.push(1);
                载荷.push(if *b { 1 } else { 0 });
            }
            常量项::整数(n) => {
                载荷.push(2);
                载荷.extend_from_slice(&n.to_le_bytes());
            }
            常量项::浮点(x) => {
                载荷.push(3);
                载荷.extend_from_slice(&x.to_bits().to_le_bytes());
            }
            常量项::文本(_) => {
                载荷.push(4);
                载荷.extend_from_slice(&文本偏移[i].0.to_le_bytes());
                载荷.extend_from_slice(&文本偏移[i].1.to_le_bytes());
            }
            常量项::元组(_) => {
                载荷.push(5);
                载荷.extend_from_slice(&元组范围[i].0.to_le_bytes());
                载荷.extend_from_slice(&元组范围[i].1.to_le_bytes());
            }
        }
    }
    对齐4(&mut 载荷);
    // 元素表
    载荷.extend_from_slice(&(元素表.len() as u32).to_le_bytes());
    for 下标 in &元素表 {
        载荷.extend_from_slice(&下标.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 操作码表
    载荷.extend_from_slice(&(a.操作码.len() as u32).to_le_bytes());
    载荷.extend_from_slice(&a.操作码);
    对齐4(&mut 载荷);
    // 操作数表
    载荷.extend_from_slice(&(a.操作数.len() as u32).to_le_bytes());
    for x in &a.操作数 {
        载荷.extend_from_slice(&x.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 行号表
    载荷.extend_from_slice(&(a.行号.len() as u32).to_le_bytes());
    for x in &a.行号 {
        载荷.extend_from_slice(&x.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 函数表
    载荷.extend_from_slice(&(函数表.len() as u32).to_le_bytes());
    for 项 in &函数表 {
        for x in 项 {
            载荷.extend_from_slice(&x.to_le_bytes());
        }
    }
    对齐4(&mut 载荷);
    // 模块表
    载荷.extend_from_slice(&(模块表.len() as u32).to_le_bytes());
    for (名, 项数, 起点) in &模块表 {
        载荷.extend_from_slice(&名.to_le_bytes());
        载荷.extend_from_slice(&项数.to_le_bytes());
        载荷.extend_from_slice(&起点.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 模块项表
    载荷.extend_from_slice(&(模块项.len() as u32).to_le_bytes());
    for (名, 序号) in &模块项 {
        载荷.extend_from_slice(&名.to_le_bytes());
        载荷.extend_from_slice(&序号.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 异常表
    载荷.extend_from_slice(&(a.异常表.len() as u32 / 4).to_le_bytes());
    for x in &a.异常表 {
        载荷.extend_from_slice(&x.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // 星号表
    载荷.extend_from_slice(&(a.星号表.len() as u32 / 4).to_le_bytes());
    for x in &a.星号表 {
        载荷.extend_from_slice(&x.to_le_bytes());
    }
    对齐4(&mut 载荷);
    // u16 区
    载荷.extend_from_slice(&(U16区.len() as u32).to_le_bytes());
    for x in &U16区 {
        载荷.extend_from_slice(&x.to_le_bytes());
    }
    对齐4(&mut 载荷);

    let mut 头: Vec<u8> = Vec::with_capacity(16 + 载荷.len());
    头.extend_from_slice(魔数);
    头.extend_from_slice(&格式版本.to_le_bytes());
    头.extend_from_slice(&(载荷.len() as u32).to_le_bytes());
    头.extend_from_slice(&crc32(&载荷).to_le_bytes());
    头.push(0);
    头.extend_from_slice(&载荷);
    Ok(头)
}
