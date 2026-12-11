//! 导入链的端到端结构测试：从目录里 `导入` 真实模块文件，断言用到的名字。
//!
//! 与 `运行_测试` 的分工：那边测「主循环执行指令」，这边测「导入系统把文件找对、命名空间接对」。

#[cfg(test)]
mod 导入_测试 {
    use crate::虚拟机::虚拟机;

    /// 写一个临时模块目录；调用方负责删除。
    fn 临时根() -> std::path::PathBuf {
        // 系统 TEMP 对 Rust 进程有 ACL 限制（写文件报 os error 5），所以放在 target 下。
        let 根 = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("导入测试");
        let _ = std::fs::create_dir_all(&根);
        根
    }

    fn 造目录(文件: &[(&str, &str)], 目录名: &str) -> std::path::PathBuf {
        let 基 = 临时根().join(目录名);
        let _ = std::fs::remove_dir_all(&基);
        std::fs::create_dir_all(&基).expect("建目录");
        for (名, 内容) in 文件 {
            std::fs::write(基.join(名), 内容).expect("写文件");
        }
        基
    }

    /// 在 `根` 作为脚本目录的环境中跑一段源码，返回结果值的渲染文本。
    fn 跑(源码: &str, 根: &std::path::Path) -> Result<String, String> {
        let 模块 = crate::解析器::解析_源码(源码, "测试.y").map_err(|e| format!("{e}"))?;
        let 表 = crate::符号表::构建(&模块);
        let 代码 = crate::编译器::编译器对象::新建(表, "测试.y")
            .编译源码(&模块)
            .map_err(|e| format!("{e}"))?;
        let mut 虚机 = 虚拟机::新建().expect("虚机");
        虚机.解释器.脚本目录.insert(0, 根.to_path_buf());
        match 虚机.运行交互代码(代码) {
            Ok(结果) => 虚机.表示(&结果).map_err(|e| format!("{e}")),
            Err(e) => Err(e.异常类型.as_ref().to_string()),
        }
    }

    #[test]
    fn 导入整包取属性() {
        let 根 = 造目录(
            &[("甲工具包.y", "值 = 41\n定义 加一(甲):\n    返回 甲 + 1\n")],
            "_导入测试_甲",
        );
        let 结果 = 跑("导入 甲工具包\n甲工具包.加一(甲工具包.值)", &根);
        let _ = std::fs::remove_dir_all(&根);
        assert_eq!(结果.unwrap(), "42");
    }

    #[test]
    fn 从模块导入名字() {
        let 根 = 造目录(&[("乙工具包.y", "名字 = 1\n")], "_导入测试_乙");
        let 结果 = 跑("从 乙工具包 导入 名字\n名字 + 1", &根);
        let _ = std::fs::remove_dir_all(&根);
        assert_eq!(结果.unwrap(), "2");
    }

    #[test]
    fn 导入包里的子模块() {
        let 基 = 临时根().join("_导入测试_丙");
        let _ = std::fs::remove_dir_all(&基);
        std::fs::create_dir_all(基.join("包内")).expect("建目录");
        std::fs::write(基.join("包内").join("__初始化__.y"), "").expect("写包初始化");
        std::fs::write(基.join("包内").join("子.y"), "数 = 7\n").expect("写子模块");
        let 结果 = 跑("从 包内 导入 子\n子.数 * 2", &基);
        let _ = std::fs::remove_dir_all(&基);
        assert_eq!(结果.unwrap(), "14");
    }

    #[test]
    fn 模块自己的名字不是主程序() {
        let 根 = 造目录(
            &[("丁工具包.y", "是主 = __名称__ == \"__主程序__\"\n")],
            "_导入测试_丁",
        );
        let 结果 = 跑("导入 丁工具包\n丁工具包.是主", &根);
        let _ = std::fs::remove_dir_all(&根);
        assert_eq!(结果.unwrap(), "假");
    }

    #[test]
    fn 导入不存在的模块报导入错误() {
        let 根 = 造目录(&[], "_导入测试_戊");
        let 结果 = 跑("导入 根本没这个\n", &根);
        let _ = std::fs::remove_dir_all(&根);
        assert_eq!(结果.unwrap_err(), "ModuleNotFoundError");
    }
}
