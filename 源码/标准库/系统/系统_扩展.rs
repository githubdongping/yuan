// -- 系统（扩展：stat / cpu_count / uname）--------------------------------
//
// 这三个是 CPython `sys` + `os.stat` 里最常用的平台查询，单独放一个文件，
// 免得 `系统.rs` 继续变长。全部只用 std，没有平台相关代码。

use super::*;

/// `系统.统计文件(路径)` —— CPython `os.stat(path)`。
///
/// 返回字典：`大小`（字节）、`修改时间`（Unix 秒，浮点）、`访问时间`、
/// `创建时间`、`是目录`、`是文件`、`只读`。
pub(crate) fn 系统_统计文件(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 路径 = 字符串(&实参, 0)?;
    let 元信息 = match std::fs::metadata(&路径) {
        Ok(m) => m,
        Err(e) => {
            let 种类 = match e.kind() {
                std::io::ErrorKind::NotFound => "FileNotFoundError",
                std::io::ErrorKind::PermissionDenied => "PermissionError",
                _ => "OSError",
            };
            return Err(运行时错误::新建(种类, format!("无法读取 {} 的信息：{}", 路径, e)));
        }
    };
    let 转秒 = |时间: std::io::Result<std::time::SystemTime>| -> f64 {
        match 时间 {
            Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
                Ok(差) => 差.as_secs_f64(),
                Err(_) => 0.0,
            },
            Err(_) => 0.0,
        }
    };
    let mut 字典: crate::值模块::字典 = Default::default();
    字典.插入(文本值("大小"), 值::整数(元信息.len() as i64));
    字典.插入(文本值("修改时间"), 值::浮点(转秒(元信息.modified())));
    字典.插入(文本值("访问时间"), 值::浮点(转秒(元信息.accessed())));
    字典.插入(文本值("创建时间"), 值::浮点(转秒(元信息.created())));
    字典.插入(文本值("是目录"), 值::布尔(元信息.is_dir()));
    字典.插入(文本值("是文件"), 值::布尔(元信息.is_file()));
    字典.插入(文本值("只读"), 值::布尔(元信息.permissions().readonly()));
    Ok(值::字典(Rc::new(RefCell::new(字典))))
}

/// `系统.处理器数()` —— CPython `os.cpu_count()`。
pub(crate) fn 系统_处理器数(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    match std::thread::available_parallelism() {
        Ok(n) => Ok(值::整数(n.get() as i64)),
        // 查不出来时 CPython 返回 None，这里返回 0（`空` 也可以，但整数更好算）。
        Err(_) => Ok(值::整数(0)),
    }
}

/// `系统.系统名()` —— CPython `platform.uname()`，返回字典。
pub(crate) fn 系统_系统名(_虚拟机: &mut 虚拟机, _实参: Vec<值>) -> Result<值, 运行时错误> {
    let 节点 = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "未知".to_string());
    let mut 字典: crate::值模块::字典 = Default::default();
    字典.插入(文本值("系统"), 文本值(std::env::consts::OS));
    字典.插入(文本值("节点"), 文本值(节点));
    字典.插入(文本值("发行"), 文本值(""));
    字典.插入(文本值("版本"), 文本值(""));
    字典.插入(文本值("机器"), 文本值(std::env::consts::ARCH));
    Ok(值::字典(Rc::new(RefCell::new(字典))))
}

#[cfg(test)]
mod 测试 {
    use super::*;

    fn 新虚机() -> 虚拟机 {
        crate::虚拟机::虚拟机::新建().expect("虚拟机应当能建出来")
    }

    #[test]
    fn 处理器数大于零() {
        let mut 虚机 = 新虚机();
        let n = 系统_处理器数(&mut 虚机, Vec::new()).unwrap();
        match n {
            值::整数(n) => assert!(n >= 1),
            _ => panic!("处理器数 必须返回整数"),
        }
    }

    #[test]
    fn 系统名有系统字段() {
        let mut 虚机 = 新虚机();
        let 结果 = 系统_系统名(&mut 虚机, Vec::new()).unwrap();
        match 结果 {
            值::字典(d) => {
                let b = d.borrow();
                assert!(b.取(&文本值("系统")).is_some());
                assert!(b.取(&文本值("机器")).is_some());
            }
            _ => panic!("系统名 必须返回字典"),
        }
    }

    #[test]
    fn 统计文件能读到大小() {
        // 注意：系统 Temp 目录对非白名单程序是只读的，测试文件必须落在仓库的构建/临时 里。
        let 目录 = std::path::PathBuf::from("构建/临时");
        let _ = std::fs::create_dir_all(&目录);
        let 路径 = 目录.join(format!("统计测试_{}.txt", std::process::id()));
        std::fs::write(&路径, b"1234567890").unwrap();
        let mut 虚机 = 新虚机();
        let 结果 = 系统_统计文件(&mut 虚机, vec![文本值(路径.display().to_string())]).unwrap();
        match 结果 {
            值::字典(d) => {
                let b = d.borrow();
                match b.取(&文本值("大小")) {
                    Some(值::整数(n)) => assert_eq!(*n, 10),
                    _ => panic!("大小 必须是整数"),
                }
            }
            _ => panic!("统计文件 必须返回字典"),
        }
        let _ = std::fs::remove_file(&路径);
    }

    #[test]
    fn 统计不存在的文件要报错() {
        let mut 虚机 = 新虚机();
        let 结果 = 系统_统计文件(
            &mut 虚机,
            vec![文本值("构建/临时/一定不存在_12345.txt")],
        );
        match 结果 {
            Err(e) => assert_eq!(&*e.异常类型, "FileNotFoundError"),
            Ok(_) => panic!("不存在的文件不该返回结果"),
        }
    }
}
