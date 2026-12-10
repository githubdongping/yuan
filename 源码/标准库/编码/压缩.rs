use super::*;

// —— 压缩（gzip：存储块，RFC 1951 类型 00）——

pub(crate) fn 压缩数据(数据: &[u8]) -> Vec<u8> {
    crate::压缩编解码::gzip压缩(数据)
}

pub(crate) fn 解压数据(数据: &[u8]) -> Result<Vec<u8>, 运行时错误> {
    crate::压缩编解码::gzip解压(数据).map_err(|e| 运行时错误::新建("OSError", e))
}

pub(crate) fn 建压缩() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("压缩", "compress", 压缩函数)
        .函数("解压", "decompress", 解压函数)
        .函数("压缩文件", "compress_file", 压缩文件)
        .函数("解压文件", "decompress_file", 解压文件)
        .函数("压缩zlib", "zlib_compress", 压缩zlib函数)
        .函数("解压zlib", "zlib_decompress", 解压zlib函数);
    b.完成("压缩")
}

pub(crate) fn 压缩函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    Ok(值::字节串(Rc::new(压缩数据(&数据))))
}

pub(crate) fn 解压函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    Ok(值::字节串(Rc::new(解压数据(&数据)?)))
}

pub(crate) fn 压缩文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = 字符串(&实参, 0)?;
    let 目标缓冲 = 字符串(&实参, 1)?;
    let 数据 = std::fs::read(&来源).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件 “{}”：{}", 来源, e.kind()))
    })?;
    std::fs::write(&目标缓冲, 压缩数据(&数据)).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", 目标缓冲, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 解压文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 来源 = 字符串(&实参, 0)?;
    let 目标缓冲 = 字符串(&实参, 1)?;
    let 数据 = std::fs::read(&来源).map_err(|e| {
        运行时错误::新建("OSError", format!("无法读取文件 “{}”：{}", 来源, e.kind()))
    })?;
    let 原文 = 解压数据(&数据)?;
    std::fs::write(&目标缓冲, 原文).map_err(|e| {
        运行时错误::新建("OSError", format!("无法写入文件 “{}”：{}", 目标缓冲, e.kind()))
    })?;
    Ok(值::空)
}

pub(crate) fn 压缩zlib函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    Ok(值::字节串(Rc::new(crate::压缩编解码::zlib压缩(&数据))))
}

pub(crate) fn 解压zlib函数(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 数据 = 字节值(&取实参(&实参, 0)?)?;
    let 原文 = crate::压缩编解码::zlib解压(&数据).map_err(|e| 运行时错误::新建("OSError", e))?;
    Ok(值::字节串(Rc::new(原文)))
}
