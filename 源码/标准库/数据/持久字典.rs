//! `持久字典` 包：CPython `dbm` 的极简替代 —— 一个「键→文本」的磁盘字典。
//!
//! 文件格式是自己的（`SYDB1` 头 + 记录流），**与 CPython 的 dbm/gdbm 不通用**，
//! 但同一个文件可以被源语言反复打开、追加、整理。
//!
//! 记录格式：`[键长 u32][值长 u32][键字节][值字节]`，值长为 `0xFFFFFFFF` 表示删除。
//! 为了简单，每次写操作都会把整个文件重写一遍（适合几千条以内的小数据）。
//!
//! ```text
//! 导入 持久字典
//! 持久字典.放("配置.db", "名字", "源语言")
//! 打印(持久字典.取("配置.db", "名字"))
//! 打印(持久字典.键表("配置.db"))
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use crate::标准库::模块构建器;
use crate::错误::运行时错误;
use crate::值模块::值;

/// 文件头。
const 头: &[u8] = b"SYDB1\n";

fn 错误(说明: impl Into<String>) -> 运行时错误 {
    运行时错误::新建("ValueError", format!("持久字典：{}", 说明.into()))
}

/// 读一个 u32（小端）。
fn 读u32(数据: &[u8], 起: usize) -> u32 {
    u32::from_le_bytes([数据[起], 数据[起 + 1], 数据[起 + 2], 数据[起 + 3]])
}

/// 把整个库读进内存（文件不存在就是空库）。
fn 读库(路径: &PathBuf) -> Result<BTreeMap<String, String>, 运行时错误> {
    let mut 表 = BTreeMap::new();
    if !路径.exists() {
        return Ok(表);
    }
    let 数据 = fs::read(路径).map_err(|e| {
        运行时错误::新建("OSError", format!("持久字典：读不了 {}：{}", 路径.display(), e))
    })?;
    if 数据.len() < 头.len() || &数据[..头.len()] != 头 {
        return Err(错误(format!(
            "{} 不是持久字典文件（文件头不对）",
            路径.display()
        )));
    }
    let mut 游标 = 头.len();
    while 游标 + 8 <= 数据.len() {
        let 键长 = 读u32(&数据, 游标) as usize;
        let 值长 = 读u32(&数据, 游标 + 4);
        游标 += 8;
        if 游标 + 键长 > 数据.len() {
            return Err(错误("记录被截断了"));
        }
        let 键 = String::from_utf8_lossy(&数据[游标..游标 + 键长]).to_string();
        游标 += 键长;
        if 值长 == u32::MAX {
            表.remove(&键);
            continue;
        }
        let 值长 = 值长 as usize;
        if 游标 + 值长 > 数据.len() {
            return Err(错误("记录被截断了"));
        }
        let 值 = String::from_utf8_lossy(&数据[游标..游标 + 值长]).to_string();
        游标 += 值长;
        表.insert(键, 值);
    }
    Ok(表)
}

/// 把整库写回磁盘（先写临时文件再改名，避免写一半坏掉）。
fn 写库(路径: &PathBuf, 表: &BTreeMap<String, String>) -> Result<(), 运行时错误> {
    let mut 输出 = Vec::new();
    输出.extend_from_slice(头);
    for (键, 值) in 表 {
        let 键字节 = 键.as_bytes();
        let 值字节 = 值.as_bytes();
        输出.extend_from_slice(&(键字节.len() as u32).to_le_bytes());
        输出.extend_from_slice(&(值字节.len() as u32).to_le_bytes());
        输出.extend_from_slice(键字节);
        输出.extend_from_slice(值字节);
    }
    let 临时 = 路径.with_extension("db-tmp");
    fs::write(&临时, &输出).map_err(|e| {
        运行时错误::新建("OSError", format!("持久字典：写不了 {}：{}", 临时.display(), e))
    })?;
    fs::rename(&临时, 路径).map_err(|e| {
        运行时错误::新建("OSError", format!("持久字典：改名到 {} 失败：{}", 路径.display(), e))
    })?;
    Ok(())
}

/// 取路径实参。
fn 取路径(实参: &[值], 位置: usize, 名: &str) -> Result<PathBuf, 运行时错误> {
    match 实参.get(位置) {
        Some(值::文本(t)) => Ok(PathBuf::from(t.as_ref())),
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("持久字典.{} 的第 {} 个参数应当是路径文本", 名, 位置 + 1),
        )),
    }
}

/// 取文本实参。
fn 取文本(实参: &[值], 位置: usize, 名: &str) -> Result<String, 运行时错误> {
    match 实参.get(位置) {
        Some(值::文本(t)) => Ok(t.to_string()),
        _ => Err(运行时错误::新建(
            "TypeError",
            format!("持久字典.{} 的第 {} 个参数应当是文本", 名, 位置 + 1),
        )),
    }
}

/// `持久字典.放(路径, 键, 值)` → 空。
pub(crate) fn 持久_放(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "放")?;
    let 键 = 取文本(&实参, 1, "放")?;
    let 值文本 = 取文本(&实参, 2, "放")?;
    let mut 表 = 读库(&路径)?;
    表.insert(键, 值文本);
    写库(&路径, &表)?;
    Ok(值::空)
}

/// `持久字典.取(路径, 键[, 缺省])` → 文本或缺省。
pub(crate) fn 持久_取(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "取")?;
    let 键 = 取文本(&实参, 1, "取")?;
    let 表 = 读库(&路径)?;
    match 表.get(&键) {
        Some(v) => Ok(值::文本(Rc::from(v.as_str()))),
        None => match 实参.get(2) {
            Some(v) => Ok(v.clone()),
            None => Err(运行时错误::新建(
                "KeyError",
                format!("持久字典里没有键 “{}”", 键),
            )),
        },
    }
}

/// `持久字典.删(路径, 键)` → 布尔（原先有没有）。
pub(crate) fn 持久_删(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "删")?;
    let 键 = 取文本(&实参, 1, "删")?;
    let mut 表 = 读库(&路径)?;
    let 有 = 表.remove(&键).is_some();
    if 有 {
        写库(&路径, &表)?;
    }
    Ok(值::布尔(有))
}

/// `持久字典.有(路径, 键)` → 布尔。
pub(crate) fn 持久_有(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "有")?;
    let 键 = 取文本(&实参, 1, "有")?;
    let 表 = 读库(&路径)?;
    Ok(值::布尔(表.contains_key(&键)))
}

/// `持久字典.键表(路径)` → 排序好的键列表。
pub(crate) fn 持久_键表(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "键表")?;
    let 表 = 读库(&路径)?;
    let 列表: Vec<值> = 表
        .keys()
        .map(|k| 值::文本(Rc::from(k.as_str())))
        .collect();
    Ok(值::新建列表(列表))
}

/// `持久字典.项表(路径)` → `[(键, 值), …]`。
pub(crate) fn 持久_项表(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "项表")?;
    let 表 = 读库(&路径)?;
    let 列表: Vec<值> = 表
        .iter()
        .map(|(k, v)| {
            值::元组(Rc::new(vec![
                值::文本(Rc::from(k.as_str())),
                值::文本(Rc::from(v.as_str())),
            ]))
        })
        .collect();
    Ok(值::新建列表(列表))
}

/// `持久字典.清空(路径)` → 空。
pub(crate) fn 持久_清空(_虚机: &mut crate::虚拟机::虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 取路径(&实参, 0, "清空")?;
    let 空表 = BTreeMap::new();
    写库(&路径, &空表)?;
    Ok(值::空)
}

/// 建 `持久字典` 模块。
pub(crate) fn 建持久字典() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("放", "set", 持久_放)
        .函数("取", "get", 持久_取)
        .函数("删", "delete", 持久_删)
        .函数("有", "contains", 持久_有)
        .函数("键表", "keys", 持久_键表)
        .函数("项表", "items", 持久_项表)
        .函数("清空", "clear", 持久_清空);
    b.完成("持久字典")
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 临时(名: &str) -> PathBuf {
        // 系统临时目录对测试进程不一定可写，统一放在仓库的 target 下。
        let 基 = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
        let _ = std::fs::create_dir_all(&基);
        基.join(format!("持久字典测试_{}_{}", std::process::id(), 名))
    }

    #[test]
    fn 写读往返() {
        let 路径 = 临时("a.db");
        let mut 表 = BTreeMap::new();
        表.insert("甲".to_string(), "1".to_string());
        表.insert("乙".to_string(), "二".to_string());
        写库(&路径, &表).unwrap();
        let 回 = 读库(&路径).unwrap();
        assert_eq!(回.len(), 2);
        assert_eq!(回.get("甲").map(|s| s.as_str()), Some("1"));
        assert_eq!(回.get("乙").map(|s| s.as_str()), Some("二"));
        let _ = fs::remove_file(&路径);
    }

    #[test]
    fn 不存在的文件是空库() {
        let 路径 = 临时("不存在.db");
        let 表 = 读库(&路径).unwrap();
        assert!(表.is_empty());
    }

    #[test]
    fn 坏文件报错() {
        let 路径 = 临时("坏.db");
        fs::write(&路径, b"NOTDB").unwrap();
        assert!(读库(&路径).is_err());
        let _ = fs::remove_file(&路径);
    }
}
