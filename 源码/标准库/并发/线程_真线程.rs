//! 真线程 —— `线程` 包里「真并发」的那一半。
//!
//! `线程` 包的老接口（`起线程`／`等待线程`）是**协作式绿线程**：任务只是排进
//! 队列，等 `等待全部`／`等待线程` 才在主线程里按顺序跑一遍，永远不会同时跑。
//!
//! 这个文件补上另一半：
//!
//! - `起真线程(代码, 名字)`：开一条**真正的操作系统线程**（`std::thread::spawn`），
//!   线程里跑一个**独立的解释器**（新建虚拟机 → 解析 → 编译 → 运行），
//!   它的 `打印` 输出被收集起来，`等待真线程` 收工时交回主线程。
//! - `共享写入`／`共享读取`：跨线程共享的文本数据（`Arc<Mutex<…>>`，真线程安全）。
//! - `新建锁`／`加锁`／`解锁`：真互斥锁（`Arc<(Mutex<bool>, Condvar)>`），
//!   **同一个锁名在主线程和真线程之间是同一把锁**，所以能真的防住竞态。
//!
//! 之所以让真线程跑「代码文本」而不是函数：函数值是用 `Rc` 做的，
//! 跨线程传不过去（`Rc` 不是 `Send`）。要跨线程传函数，就得把整个值模型的
//! `Rc` 换成 `Arc`——那是另一个大工程。这里先把能用的一半做出来：
//! 真并行、真互斥、真 join。

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// 一把**真互斥锁**。
///
/// 用 `Mutex<bool>` 记「有没有被占」，`Condvar` 负责唤醒等锁的人。
/// 之所以不直接用 `Mutex<()>`：那种锁只能靠 `Guard` 析构来放开，
/// 而我们需要「谁占着」能被别的线程显式地解开。
struct 真锁 {
    状态: Mutex<bool>,
    条件: Condvar,
}

impl 真锁 {
    fn 新建() -> Arc<真锁> {
        Arc::new(真锁 {
            状态: Mutex::new(false),
            条件: Condvar::new(),
        })
    }

    /// 试着拿锁；拿不到就返回假（不等待）。
    fn 试着拿(&self) -> bool {
        let mut 占用 = self.状态.lock().unwrap_or_else(|e| e.into_inner());
        if *占用 {
            return false;
        }
        *占用 = true;
        true
    }

    /// 一直等，直到拿到锁。
    fn 死等拿(&self) {
        let mut 占用 = self.状态.lock().unwrap_or_else(|e| e.into_inner());
        while *占用 {
            占用 = self.条件.wait(占用).unwrap_or_else(|e| e.into_inner());
        }
        *占用 = true;
    }

    /// 放开锁，并叫醒一个等着的人。
    fn 放开(&self) {
        let mut 占用 = self.状态.lock().unwrap_or_else(|e| e.into_inner());
        *占用 = false;
        self.条件.notify_one();
    }

    fn 是否锁定(&self) -> bool {
        *self.状态.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 一条真线程的登记信息。
///
/// 这里放的全是 `Send` 的东西（`String`、`AtomicBool`、`JoinHandle`），
/// 所以整条记录能安全地跨线程传。
struct 真线程槽 {
    名字: String,
    /// 真线程里 `打印` 出来的内容。
    输出: Mutex<String>,
    /// 真线程里出的错（编译错、运行错都算）。
    错误: Mutex<String>,
    /// 线程跑完了没有。
    结束: AtomicBool,
    /// `join` 用的句柄；`join` 一次就取走。
    句柄: Mutex<Option<std::thread::JoinHandle<()>>>,
}

/// 全局登记处：锁表、共享数据表、真线程表。
///
/// 里面只放 `String`、`Arc<…>` 这些 `Send` 的东西，
/// 所以主线程和真线程访问的是同一份数据。
#[derive(Default)]
struct 登记库 {
    锁表: HashMap<String, Arc<真锁>>,
    数据表: HashMap<String, Arc<Mutex<HashMap<String, String>>>>,
    线程表: HashMap<String, Arc<真线程槽>>,
}

static 登记处: OnceLock<Mutex<登记库>> = OnceLock::new();
static 线程序号: AtomicUsize = AtomicUsize::new(0);
static 锁序号: AtomicUsize = AtomicUsize::new(0);

fn 登记() -> &'static Mutex<登记库> {
    登记处.get_or_init(|| Mutex::new(登记库::default()))
}

/// 按名字取锁；同名就是同一把锁（主线程和真线程共用）。
fn 取锁对象(名字: &str) -> Arc<真锁> {
    let mut 库 = 登记().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(锁) = 库.锁表.get(名字) {
        return 锁.clone();
    }
    let 锁 = 真锁::新建();
    库.锁表.insert(名字.to_string(), 锁.clone());
    锁
}

/// 按名字取共享数据表；同名就是同一份数据。
fn 取数据表(名字: &str) -> Arc<Mutex<HashMap<String, String>>> {
    let mut 库 = 登记().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(表) = 库.数据表.get(名字) {
        return 表.clone();
    }
    let 表 = Arc::new(Mutex::new(HashMap::new()));
    库.数据表.insert(名字.to_string(), 表.clone());
    表
}

/// 造一个句柄字典：`{"种类": …, "编号": …, "名字": …}`。
fn 造句柄(种类: &str, 编号: &str, 名字: &str) -> 值 {
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("种类"), 文本值(种类));
    d.插入(文本值("编号"), 文本值(编号));
    d.插入(文本值("名字"), 文本值(名字));
    值::新建字典(d)
}

/// 从句柄字典里取「编号」。
fn 取编号(实参: &[值], i: usize) -> Result<String, 运行时错误> {
    let v = 取实参(实参, i)?;
    let 值::字典(d) = &v else {
        return Err(文本错误(format!(
            "第 {} 个参数得是句柄字典，却得到 {}",
            i + 1,
            v.类型名()
        )));
    };
    let 编号值 = d.borrow().取(&文本值("编号")).cloned().unwrap_or(值::空);
    match 编号值 {
        值::文本(s) => Ok(s.to_string()),
        _ => Err(文本错误("句柄字典里没有 “编号”")),
    }
}

/// 从列表或元组里取一组文本。
fn 文本列表(实参: &[值], 下标: usize, 名字: &str) -> Result<Vec<String>, 运行时错误> {
    let v = 取实参(实参, 下标)?;
    let 项目集: Vec<值> = match &v {
        值::列表(l) => l.borrow().clone(),
        值::元组(t) => t.as_ref().clone(),
        _ => {
            return Err(文本错误(format!(
                "{}：得是列表或元组，却得到 {}",
                名字,
                v.类型名()
            )))
        }
    };
    let mut 结果 = Vec::with_capacity(项目集.len());
    for 项 in &项目集 {
        match 项 {
            值::文本(s) => 结果.push(s.to_string()),
            其他 => {
                return Err(文本错误(format!(
                    "{}：元素得是文本，却得到 {}",
                    名字,
                    其他.类型名()
                )))
            }
        }
    }
    Ok(结果)
}

/// 在真线程里跑一段代码：解析 → 编译 → 新建解释器 → 运行。
///
/// 错误统一变成文字（真线程之间传的是文字，不传 `值`——
/// `值` 里的 `Rc` 不能跨线程）。
fn 跑一段代码(代码: &str, 文件名: &str) -> Result<(), String> {
    let 模块 = crate::解析器::解析_源码(代码, 文件名).map_err(|e| format!("{}", e))?;
    let 表 = crate::符号表::构建(&模块);
    let 代码值 = crate::编译器::编译器对象::新建(表, 文件名)
        .编译源码(&模块)
        .map_err(|e| format!("{}", e))?;
    let mut 虚机 = crate::虚拟机::虚拟机::新建().map_err(|e| format!("{}", e))?;
    虚机.运行代码(代码值)
        .map(|_| ())
        .map_err(|e| format!("{}", e))
}

/// `起真线程(代码, 名字)` —— 开一条真的操作系统线程。
///
/// `代码` 是**源语言代码文本**（线程里跑一个独立解释器），
/// `名字` 可选（不给就叫 `真线程1`、`真线程2`……）。
/// 返回一个句柄字典，交给 `等待真线程` 收结果。
pub(crate) fn 起真线程(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 代码 = 字符串(&实参, 0)?;
    let 名字 = match 实参.get(1) {
        Some(值::文本(s)) => s.to_string(),
        _ => String::new(),
    };
    let 编号 = format!(
        "真线程-{}",
        线程序号.fetch_add(1, Ordering::SeqCst) + 1
    );
    let 槽 = Arc::new(真线程槽 {
        名字: 名字.clone(),
        输出: Mutex::new(String::new()),
        错误: Mutex::new(String::new()),
        结束: AtomicBool::new(false),
        句柄: Mutex::new(None),
    });
    let 槽2 = 槽.clone();
    let 代码2 = 代码.clone();
    let 文件名 = if 名字.is_empty() {
        format!("<{}>", 编号)
    } else {
        format!("<{} {}>", 编号, 名字)
    };
    let 线程名 = if 名字.is_empty() {
        编号.clone()
    } else {
        名字.clone()
    };
    let 启动 = std::thread::Builder::new().name(线程名).spawn(move || {
        // 输出收集：真线程的 `打印` 不打到屏幕上，收工时交回主线程。
        crate::内建函数::开始收集输出();
        let 结果 = 跑一段代码(&代码2, &文件名);
        let 输出 = crate::内建函数::结束收集输出();
        if let Err(消息) = 结果 {
            *槽2.错误.lock().unwrap_or_else(|e| e.into_inner()) = 消息;
        }
        *槽2.输出.lock().unwrap_or_else(|e| e.into_inner()) = 输出;
        槽2.结束.store(true, Ordering::SeqCst);
    });
    match 启动 {
        Ok(句柄) => {
            *槽.句柄.lock().unwrap_or_else(|e| e.into_inner()) = Some(句柄);
            登记()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .线程表
                .insert(编号.clone(), 槽);
            Ok(造句柄("真线程", &编号, &名字))
        }
        Err(e) => Err(运行时错误::新建(
            "RuntimeError",
            format!("真线程起不来：{}", e),
        )),
    }
}

/// `等待真线程(句柄)` —— 等线程收工（join），返回它打印出来的内容。
pub(crate) fn 等待真线程(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 编号 = 取编号(&实参, 0)?;
    let 槽 = {
        let 库 = 登记().lock().unwrap_or_else(|e| e.into_inner());
        库.线程表.get(&编号).cloned()
    };
    let 槽 = 槽.ok_or_else(|| {
        运行时错误::新建("RuntimeError", format!("没有真线程 “{}”", 编号))
    })?;
    // join 一次就把句柄取走；再等一次就直接给已有结果。
    let 句柄 = 槽.句柄.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(h) = 句柄 {
        let _ = h.join();
    }
    let 错误 = 槽.错误.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !错误.is_empty() {
        return Err(运行时错误::新建(
            "RuntimeError",
            format!("真线程出错：{}", 错误),
        ));
    }
    let 输出 = 槽.输出.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Ok(文本值(输出))
}

/// `是否结束(句柄)` —— 线程跑完了没有。
pub(crate) fn 是否结束(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 编号 = 取编号(&实参, 0)?;
    let 槽 = {
        let 库 = 登记().lock().unwrap_or_else(|e| e.into_inner());
        库.线程表.get(&编号).cloned()
    };
    Ok(值::布尔(
        槽.map(|s| s.结束.load(Ordering::SeqCst)).unwrap_or(false),
    ))
}

/// `并行执行(代码列表)` —— 每段代码开一条真线程，一起跑，最后按顺序收结果。
///
/// 这才是**真并行**：几段代码在几个核心上同时跑。
pub(crate) fn 并行执行(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 代码集 = 文本列表(&实参, 0, "并行执行")?;
    let mut 句柄集 = Vec::with_capacity(代码集.len());
    for (下标, 代码) in 代码集.iter().enumerate() {
        let 句柄 = 起真线程(
            虚机,
            vec![文本值(代码.clone()), 文本值(format!("并行{}", 下标 + 1))],
        )?;
        句柄集.push(句柄);
    }
    let mut 输出集 = Vec::with_capacity(句柄集.len());
    for 句柄 in 句柄集 {
        let 输出 = 等待真线程(虚机, vec![句柄])?;
        输出集.push(输出);
    }
    Ok(列表值(输出集))
}

/// `共享写入(共享名, 键, 文本)` —— 往跨线程共享的数据里写一项。
pub(crate) fn 共享写入(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 共享名 = 字符串(&实参, 0)?;
    let 键 = 字符串(&实参, 1)?;
    let 内容 = 字符串(&实参, 2)?;
    let 表 = 取数据表(&共享名);
    表.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(键, 内容);
    Ok(值::空)
}

/// `共享读取(共享名, 键)` —— 读跨线程共享的数据；没有就返回空文本。
pub(crate) fn 共享读取(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 共享名 = 字符串(&实参, 0)?;
    let 键 = 字符串(&实参, 1)?;
    let 表 = 取数据表(&共享名);
    let 内容 = 表
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&键)
        .cloned()
        .unwrap_or_default();
    Ok(文本值(内容))
}

/// `新建锁(名字)` —— 拿一把锁；同名就是同一把锁（主线程和真线程共用）。
pub(crate) fn 新建锁(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名字 = match 实参.get(0) {
        Some(值::文本(s)) => s.to_string(),
        _ => format!("锁-{}", 锁序号.fetch_add(1, Ordering::SeqCst) + 1),
    };
    取锁对象(&名字);
    Ok(造句柄("锁", &名字, &名字))
}

/// `加锁(锁句柄)` —— 上锁；锁被别人占着就等。
pub(crate) fn 加锁(虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名字 = 取编号(&实参, 0)?;
    let 锁 = 取锁对象(&名字);
    if 锁.试着拿() {
        return Ok(值::空);
    }
    loop {
        // 锁被占着：先让排队里的绿线程跑一跑（协作式让出），
        // 还是拿不到就死等（真线程占着时就是等它放开）。
        if !super::线程::跑一个待运行任务(虚机)? {
            锁.死等拿();
            return Ok(值::空);
        }
        if 锁.试着拿() {
            return Ok(值::空);
        }
    }
}

/// `解锁(锁句柄)` —— 放开锁。
pub(crate) fn 解锁(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名字 = 取编号(&实参, 0)?;
    let 锁 = 取锁对象(&名字);
    锁.放开();
    Ok(值::空)
}

/// `锁是否锁定(锁句柄)` —— 这把锁现在有人占着没有。
pub(crate) fn 锁是否锁定(_虚机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 名字 = 取编号(&实参, 0)?;
    let 锁 = 取锁对象(&名字);
    Ok(值::布尔(锁.是否锁定()))
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 锁的状态跟着加减走() {
        let 锁 = 真锁::新建();
        assert!(!锁.是否锁定());
        assert!(锁.试着拿());
        assert!(锁.是否锁定());
        // 别人占着，就拿不到。
        assert!(!锁.试着拿());
        锁.放开();
        assert!(!锁.是否锁定());
    }

    #[test]
    fn 锁的互斥没丢更新() {
        let 锁 = 真锁::新建();
        let 计数 = Arc::new(Mutex::new(0usize));
        let 计数器 = 计数.clone();
        let 锁2 = 锁.clone();
        let 工人 = std::thread::spawn(move || {
            for _ in 0..1000 {
                锁2.死等拿();
                let mut n = 计数器.lock().unwrap_or_else(|e| e.into_inner());
                *n += 1;
                锁2.放开();
            }
        });
        for _ in 0..1000 {
            锁.死等拿();
            let mut n = 计数.lock().unwrap_or_else(|e| e.into_inner());
            *n += 1;
            锁.放开();
        }
        工人.join().unwrap();
        assert_eq!(*计数.lock().unwrap_or_else(|e| e.into_inner()), 2000);
    }

    #[test]
    fn 同名的锁是同一把() {
        let 甲 = 取锁对象("同一把");
        let 乙 = 取锁对象("同一把");
        assert!(Arc::ptr_eq(&甲, &乙));
        assert!(!Arc::ptr_eq(&甲, &取锁对象("另一把")));
    }
}
