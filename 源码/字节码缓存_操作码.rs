// 本文件由 工具/生成缓存.py 生成，请勿手改。
use crate::语法树::{二元运算, 比较运算, 一元运算};
use crate::字节码::{处理器种类, 操作};

fn binop_id(x: &二元运算) -> u8 {
    match x {
        二元运算::加 => 0,
        二元运算::减 => 1,
        二元运算::乘 => 2,
        二元运算::矩阵乘 => 3,
        二元运算::除 => 4,
        二元运算::整除 => 5,
        二元运算::取模 => 6,
        二元运算::幂 => 7,
        二元运算::左移 => 8,
        二元运算::右移 => 9,
        二元运算::按位或 => 10,
        二元运算::按位异或 => 11,
        二元运算::按位与 => 12,
    }
}

fn binop_from(id: u8) -> Option<二元运算> {
    Some(match id {
        0 => 二元运算::加,
        1 => 二元运算::减,
        2 => 二元运算::乘,
        3 => 二元运算::矩阵乘,
        4 => 二元运算::除,
        5 => 二元运算::整除,
        6 => 二元运算::取模,
        7 => 二元运算::幂,
        8 => 二元运算::左移,
        9 => 二元运算::右移,
        10 => 二元运算::按位或,
        11 => 二元运算::按位异或,
        12 => 二元运算::按位与,
        _ => return None,
    })
}

fn unop_id(x: &一元运算) -> u8 {
    match x {
        一元运算::非 => 0,
        一元运算::正 => 1,
        一元运算::负 => 2,
        一元运算::按位取反 => 3,
    }
}

fn unop_from(id: u8) -> Option<一元运算> {
    Some(match id {
        0 => 一元运算::非,
        1 => 一元运算::正,
        2 => 一元运算::负,
        3 => 一元运算::按位取反,
        _ => return None,
    })
}

fn cmpop_id(x: &比较运算) -> u8 {
    match x {
        比较运算::相等 => 0,
        比较运算::不等 => 1,
        比较运算::小于 => 2,
        比较运算::小于等于 => 3,
        比较运算::大于 => 4,
        比较运算::大于等于 => 5,
        比较运算::是 => 6,
        比较运算::不是 => 7,
        比较运算::在 => 8,
        比较运算::不在 => 9,
    }
}

fn cmpop_from(id: u8) -> Option<比较运算> {
    Some(match id {
        0 => 比较运算::相等,
        1 => 比较运算::不等,
        2 => 比较运算::小于,
        3 => 比较运算::小于等于,
        4 => 比较运算::大于,
        5 => 比较运算::大于等于,
        6 => 比较运算::是,
        7 => 比较运算::不是,
        8 => 比较运算::在,
        9 => 比较运算::不在,
        _ => return None,
    })
}

fn handlerkind_id(x: &处理器种类) -> u8 {
    match x {
        处理器种类::Except => 0,
        处理器种类::Finally => 1,
        处理器种类::使用 => 2,
        处理器种类::WithAsync => 3,
    }
}

fn handlerkind_from(id: u8) -> Option<处理器种类> {
    Some(match id {
        0 => 处理器种类::Except,
        1 => 处理器种类::Finally,
        2 => 处理器种类::使用,
        3 => 处理器种类::WithAsync,
        _ => return None,
    })
}

impl 操作 {
    pub fn 编码(&self, w: &mut 写器) {
        match self {
            操作::装载常量(v0) => {
                w.u16(0);
                w.var(*v0 as u64);
            }
            操作::装载名称(v0) => {
                w.u16(1);
                w.var(*v0 as u64);
            }
            操作::存储名称(v0) => {
                w.u16(2);
                w.var(*v0 as u64);
            }
            操作::删除名称(v0) => {
                w.u16(3);
                w.var(*v0 as u64);
            }
            操作::装载全局(v0) => {
                w.u16(4);
                w.var(*v0 as u64);
            }
            操作::存储全局(v0) => {
                w.u16(5);
                w.var(*v0 as u64);
            }
            操作::删除全局(v0) => {
                w.u16(6);
                w.var(*v0 as u64);
            }
            操作::装载局部(v0) => {
                w.u16(7);
                w.var(*v0 as u64);
            }
            操作::存储局部(v0) => {
                w.u16(8);
                w.var(*v0 as u64);
            }
            操作::删除局部(v0) => {
                w.u16(9);
                w.var(*v0 as u64);
            }
            操作::装载单元(v0) => {
                w.u16(10);
                w.var(*v0 as u64);
            }
            操作::存储单元(v0) => {
                w.u16(11);
                w.var(*v0 as u64);
            }
            操作::装载自由(v0) => {
                w.u16(12);
                w.var(*v0 as u64);
            }
            操作::存储自由(v0) => {
                w.u16(13);
                w.var(*v0 as u64);
            }
            操作::删除自由(v0) => {
                w.u16(14);
                w.var(*v0 as u64);
            }
            操作::弹出值 => {
                w.u16(15);
            }
            操作::复制栈顶 => {
                w.u16(16);
            }
            操作::装载属性(v0) => {
                w.u16(17);
                w.var(*v0 as u64);
            }
            操作::存储属性(v0) => {
                w.u16(18);
                w.var(*v0 as u64);
            }
            操作::删除属性(v0) => {
                w.u16(19);
                w.var(*v0 as u64);
            }
            操作::调用(v0) => {
                w.u16(20);
                w.var(*v0 as u64);
            }
            操作::调用方法(v0, v1) => {
                w.u16(21);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
            }
            操作::调用方法带关键字(v0, v1, v2) => {
                w.u16(22);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
                w.var(*v2 as u64);
            }
            操作::二元运算(v0) => {
                w.u16(23);
                w.u8(binop_id(v0));
            }
            操作::一元运算(v0) => {
                w.u16(24);
                w.u8(unop_id(v0));
            }
            操作::比较(v0) => {
                w.u16(25);
                w.u8(cmpop_id(v0));
            }
            操作::构建列表(v0) => {
                w.u16(26);
                w.var(*v0 as u64);
            }
            操作::构建元组(v0) => {
                w.u16(27);
                w.var(*v0 as u64);
            }
            操作::构建集合(v0) => {
                w.u16(28);
                w.var(*v0 as u64);
            }
            操作::构建字典(v0) => {
                w.u16(29);
                w.var(*v0 as u64);
            }
            操作::构建文本(v0) => {
                w.u16(30);
                w.var(*v0 as u64);
            }
            操作::格式化值(v0) => {
                w.u16(31);
                w.u8(*v0);
            }
            操作::构建切片 => {
                w.u16(32);
            }
            操作::取迭代器 => {
                w.u16(33);
            }
            操作::循环迭代(v0) => {
                w.u16(34);
                w.var(*v0 as u64);
            }
            操作::取异步迭代器 => {
                w.u16(35);
            }
            操作::异步循环迭代(v0) => {
                w.u16(36);
                w.var(*v0 as u64);
            }
            操作::跳转(v0) => {
                w.u16(37);
                w.var(*v0 as u64);
            }
            操作::弹出并假跳转(v0) => {
                w.u16(38);
                w.var(*v0 as u64);
            }
            操作::弹出并真跳转(v0) => {
                w.u16(39);
                w.var(*v0 as u64);
            }
            操作::返回 => {
                w.u16(40);
            }
            操作::等待值 => {
                w.u16(41);
            }
            操作::让出 => {
                w.u16(42);
            }
            操作::让出自 => {
                w.u16(43);
            }
            操作::压入处理器 { 目标, 种类, 槽位 } => {
                w.u16(44);
                w.var(*目标 as u64);
                w.u8(handlerkind_id(种类));
                w.u8(if 槽位.is_some() { 1 } else { 0 });
                if let Some(x) = 槽位 { w.var(*x as u64); }
            }
            操作::弹出处理器 => {
                w.u16(45);
            }
            操作::弹出异常 => {
                w.u16(46);
            }
            操作::最终块结束 { 待返回值, 有待返回值, 待跳转目标, 下一个最终块 } => {
                w.u16(47);
                w.var(*待返回值 as u64);
                w.var(*有待返回值 as u64);
                w.var(*待跳转目标 as u64);
                w.u8(if 下一个最终块.is_some() { 1 } else { 0 });
                if let Some(x) = 下一个最终块 { w.var(*x as u64); }
            }
            操作::抛出 => {
                w.u16(48);
            }
            操作::抛出源于 => {
                w.u16(49);
            }
            操作::导入(v0) => {
                w.u16(50);
                w.var(*v0 as u64);
            }
            操作::从导入 { module, name, level } => {
                w.u16(51);
                w.var(*module as u64);
                w.var(*name as u64);
                w.var(*level as u64);
            }
            操作::断言(v0) => {
                w.u16(52);
                w.u8(if v0.is_some() { 1 } else { 0 });
                if let Some(x) = v0 { w.var(*x as u64); }
            }
            操作::断言失败 => {
                w.u16(53);
            }
            操作::检查异常 { 目标, 绑定, 失败目标 } => {
                w.u16(54);
                w.var(*目标 as u64);
                w.u8(if 绑定.is_some() { 1 } else { 0 });
                if let Some(x) = 绑定 { w.var(*x as u64); }
                w.var(*失败目标 as u64);
            }
            操作::捕获全部 { 目标, 绑定 } => {
                w.u16(55);
                w.var(*目标 as u64);
                w.u8(if 绑定.is_some() { 1 } else { 0 });
                if let Some(x) = 绑定 { w.var(*x as u64); }
            }
            操作::检查星号 { 目标, 失败目标, 绑定, 剩余 } => {
                w.u16(56);
                w.var(*目标 as u64);
                w.var(*失败目标 as u64);
                w.var(*绑定 as u64);
                w.var(*剩余 as u64);
            }
            操作::星号结束 { 剩余 } => {
                w.u16(57);
                w.var(*剩余 as u64);
            }
            操作::建立使用 => {
                w.u16(58);
            }
            操作::建立异步使用 => {
                w.u16(59);
            }
            操作::结束使用 { 退出槽 } => {
                w.u16(60);
                w.var(*退出槽 as u64);
            }
            操作::结束异步使用 { 退出槽 } => {
                w.u16(61);
                w.var(*退出槽 as u64);
            }
            操作::导入星号 { module, level } => {
                w.u16(62);
                w.var(*module as u64);
                w.var(*level as u64);
            }
            操作::创建函数 { 代码, 默认值个数, 仅关键字默认值个数, 标志, 闭包 } => {
                w.u16(63);
                w.var(*代码 as u64);
                w.var(*默认值个数 as u64);
                w.var(*仅关键字默认值个数 as u64);
                w.var(*标志 as u64);
                w.var(闭包.len() as u64);
                for x in 闭包 { w.var(*x as u64); }
            }
            操作::关键字调用 { 参数个数, 关键字个数, 关键字名 } => {
                w.u16(64);
                w.var(*参数个数 as u64);
                w.var(*关键字个数 as u64);
                w.var(*关键字名 as u64);
            }
            操作::解包调用 => {
                w.u16(65);
            }
            操作::迭代器转元组 => {
                w.u16(66);
            }
            操作::元组转列表 => {
                w.u16(67);
            }
            操作::元组转集合 => {
                w.u16(68);
            }
            操作::转字典 => {
                w.u16(69);
            }
            操作::字典合并 => {
                w.u16(70);
            }
            操作::连接元组 { 个数 } => {
                w.u16(71);
                w.var(*个数 as u64);
            }
            操作::交换 => {
                w.u16(72);
            }
            操作::旋转三 => {
                w.u16(73);
            }
            操作::解包 { 个数, 星号位置 } => {
                w.u16(74);
                w.var(*个数 as u64);
                w.u8(if 星号位置.is_some() { 1 } else { 0 });
                if let Some(x) = 星号位置 { w.var(*x as u64); }
            }
            操作::创建类 { 代码, 基类个数, 名称, 关键字名 } => {
                w.u16(75);
                w.var(*代码 as u64);
                w.var(*基类个数 as u64);
                w.var(*名称 as u64);
                w.var(关键字名.len() as u64);
                for x in 关键字名 { w.var(*x as u64); }
            }
            操作::列表推导压入 => {
                w.u16(76);
            }
            操作::取项 => {
                w.u16(77);
            }
            操作::取长度 => {
                w.u16(78);
            }
            操作::设项 => {
                w.u16(79);
            }
            操作::删除项 => {
                w.u16(80);
            }
            操作::设置待处理异常 => {
                w.u16(81);
            }
            操作::重新抛出 => {
                w.u16(82);
            }
            操作::列表添加(v0) => {
                w.u16(83);
                w.var(*v0 as u64);
            }
            操作::列表扩展(v0) => {
                w.u16(84);
                w.var(*v0 as u64);
            }
            操作::集合添加(v0) => {
                w.u16(85);
                w.var(*v0 as u64);
            }
            操作::字典设项(v0) => {
                w.u16(86);
                w.var(*v0 as u64);
            }
            操作::字典更新(v0) => {
                w.u16(87);
                w.var(*v0 as u64);
            }
            操作::列表转元组 => {
                w.u16(88);
            }
        }
    }
}

pub fn op_解码(r: &mut 读器<'_>) -> Result<操作, String> {
    let tag = r.u16()?;
    Ok(match tag {
        0 => 操作::装载常量(r.var()? as usize),
        1 => 操作::装载名称(r.var()? as usize),
        2 => 操作::存储名称(r.var()? as usize),
        3 => 操作::删除名称(r.var()? as usize),
        4 => 操作::装载全局(r.var()? as usize),
        5 => 操作::存储全局(r.var()? as usize),
        6 => 操作::删除全局(r.var()? as usize),
        7 => 操作::装载局部(r.var()? as usize),
        8 => 操作::存储局部(r.var()? as usize),
        9 => 操作::删除局部(r.var()? as usize),
        10 => 操作::装载单元(r.var()? as usize),
        11 => 操作::存储单元(r.var()? as usize),
        12 => 操作::装载自由(r.var()? as usize),
        13 => 操作::存储自由(r.var()? as usize),
        14 => 操作::删除自由(r.var()? as usize),
        15 => 操作::弹出值,
        16 => 操作::复制栈顶,
        17 => 操作::装载属性(r.var()? as usize),
        18 => 操作::存储属性(r.var()? as usize),
        19 => 操作::删除属性(r.var()? as usize),
        20 => 操作::调用(r.var()? as usize),
        21 => 操作::调用方法(r.var()? as usize, r.var()? as usize),
        22 => 操作::调用方法带关键字(r.var()? as usize, r.var()? as usize, r.var()? as usize),
        23 => 操作::二元运算(binop_from(r.u8()?).ok_or_else(|| format!("未知 二元运算 编号"))?),
        24 => 操作::一元运算(unop_from(r.u8()?).ok_or_else(|| format!("未知 一元运算 编号"))?),
        25 => 操作::比较(cmpop_from(r.u8()?).ok_or_else(|| format!("未知 比较运算 编号"))?),
        26 => 操作::构建列表(r.var()? as usize),
        27 => 操作::构建元组(r.var()? as usize),
        28 => 操作::构建集合(r.var()? as usize),
        29 => 操作::构建字典(r.var()? as usize),
        30 => 操作::构建文本(r.var()? as usize),
        31 => 操作::格式化值(r.u8()?),
        32 => 操作::构建切片,
        33 => 操作::取迭代器,
        34 => 操作::循环迭代(r.var()? as usize),
        35 => 操作::取异步迭代器,
        36 => 操作::异步循环迭代(r.var()? as usize),
        37 => 操作::跳转(r.var()? as usize),
        38 => 操作::弹出并假跳转(r.var()? as usize),
        39 => 操作::弹出并真跳转(r.var()? as usize),
        40 => 操作::返回,
        41 => 操作::等待值,
        42 => 操作::让出,
        43 => 操作::让出自,
        44 => 操作::压入处理器 { 目标: r.var()? as usize, 种类: handlerkind_from(r.u8()?).ok_or_else(|| format!("未知 处理器种类 编号"))?, 槽位: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        45 => 操作::弹出处理器,
        46 => 操作::弹出异常,
        47 => 操作::最终块结束 { 待返回值: r.var()? as usize, 有待返回值: r.var()? as usize, 待跳转目标: r.var()? as usize, 下一个最终块: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        48 => 操作::抛出,
        49 => 操作::抛出源于,
        50 => 操作::导入(r.var()? as usize),
        51 => 操作::从导入 { module: r.var()? as usize, name: r.var()? as usize, level: r.var()? as usize },
        52 => 操作::断言((if r.u8()? == 0 { None } else { Some(r.var()? as usize) })),
        53 => 操作::断言失败,
        54 => 操作::检查异常 { 目标: r.var()? as usize, 绑定: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }), 失败目标: r.var()? as usize },
        55 => 操作::捕获全部 { 目标: r.var()? as usize, 绑定: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        56 => 操作::检查星号 { 目标: r.var()? as usize, 失败目标: r.var()? as usize, 绑定: r.var()? as usize, 剩余: r.var()? as usize },
        57 => 操作::星号结束 { 剩余: r.var()? as usize },
        58 => 操作::建立使用,
        59 => 操作::建立异步使用,
        60 => 操作::结束使用 { 退出槽: r.var()? as usize },
        61 => 操作::结束异步使用 { 退出槽: r.var()? as usize },
        62 => 操作::导入星号 { module: r.var()? as usize, level: r.var()? as usize },
        63 => 操作::创建函数 { 代码: r.var()? as usize, 默认值个数: r.var()? as usize, 仅关键字默认值个数: r.var()? as usize, 标志: r.var()? as u32, 闭包: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        64 => 操作::关键字调用 { 参数个数: r.var()? as usize, 关键字个数: r.var()? as usize, 关键字名: r.var()? as usize },
        65 => 操作::解包调用,
        66 => 操作::迭代器转元组,
        67 => 操作::元组转列表,
        68 => 操作::元组转集合,
        69 => 操作::转字典,
        70 => 操作::字典合并,
        71 => 操作::连接元组 { 个数: r.var()? as usize },
        72 => 操作::交换,
        73 => 操作::旋转三,
        74 => 操作::解包 { 个数: r.var()? as usize, 星号位置: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        75 => 操作::创建类 { 代码: r.var()? as usize, 基类个数: r.var()? as usize, 名称: r.var()? as usize, 关键字名: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        76 => 操作::列表推导压入,
        77 => 操作::取项,
        78 => 操作::取长度,
        79 => 操作::设项,
        80 => 操作::删除项,
        81 => 操作::设置待处理异常,
        82 => 操作::重新抛出,
        83 => 操作::列表添加(r.var()? as usize),
        84 => 操作::列表扩展(r.var()? as usize),
        85 => 操作::集合添加(r.var()? as usize),
        86 => 操作::字典设项(r.var()? as usize),
        87 => 操作::字典更新(r.var()? as usize),
        88 => 操作::列表转元组,
        _ => return Err(format!("未知操作码：{}", tag)),
    })
}
