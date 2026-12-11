
// ———————————————————————————————————————————————————————————
// 队列（queue 子集）
// ———————————————————————————————————————————————————————————
//
// 用普通列表做底层存储（先进先出），`优先队列` 每次插入都按值排序。
// CPython 的 `queue.Empty` 在这里表现为 `运行时错误("队列为空")`。

pub(crate) fn 建队列() -> 值 {
    let mut b = 模块构建器::新建();
    b.函数("队列", "Queue", 队列_新建)
        .函数("后进先出", "LifoQueue", 队列_后进先出)
        .函数("优先队列", "PriorityQueue", 队列_优先)
        .函数("入队", "put", 队列_入队)
        .函数("出队", "get", 队列_出队)
        .函数("空", "empty", 队列_空)
        .函数("满", "full", 队列_满)
        .函数("大小", "qsize", 队列_大小)
        .函数("清空", "clear", 队列_清空)
        .函数("简单队列", "SimpleQueue", 队列_新建)
        .函数("入队不等待", "put_nowait", 队列_入队)
        .函数("出队不等待", "get_nowait", 队列_出队);
    b.完成("队列")
}

use super::*;

// —— 队列的实现 ————————————————

pub(crate) fn 队列_新建(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    // 与 CPython 的 `queue.Queue(maxsize=0)` 一致：0 表示不限长度。
    let 最大长度 = match 实参.first() {
        None | Some(值::空) => 0i64,
        Some(v) => v
            .取数值()
            .map(|n| n.取整数())
            .ok_or_else(|| 文本错误("队列.队列 的最大长度必须是整数"))?,
    };
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("类型"), 文本值("先进先出"));
    d.插入(文本值("数据"), 值::新建列表(Vec::new()));
    d.插入(文本值("最大长度"), 值::整数(最大长度.max(0)));
    Ok(值::新建字典(d))
}

pub(crate) fn 队列_后进先出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 队列_新建(虚拟机, 实参)?;
    if let 值::字典(d) = &v {
        d.borrow_mut().插入(文本值("类型"), 文本值("后进先出"));
    }
    Ok(v)
}

pub(crate) fn 队列_优先(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 队列_新建(虚拟机, 实参)?;
    if let 值::字典(d) = &v {
        d.borrow_mut().插入(文本值("类型"), 文本值("优先"));
    }
    Ok(v)
}

pub(crate) fn 队列_数据(v: &值) -> Option<Rc<RefCell<Vec<值>>>> {
    let 值::字典(d) = v else { return None };
    match d.borrow().取(&文本值("数据")) {
        Some(值::列表(l)) => Some(l.clone()),
        _ => None,
    }
}

pub(crate) fn 队列_类型(v: &值) -> String {
    let 值::字典(d) = v else { return "先进先出".to_string() };
    match d.borrow().取(&文本值("类型")) {
        Some(值::文本(s)) => s.to_string(),
        _ => "先进先出".to_string(),
    }
}

pub(crate) fn 队列_入队(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.入队 的第一个参数必须是队列对象"))?;
    let v = 取实参(&实参, 1)?;
    // CPython 的 `put_nowait` 在满了时抛 `queue.Full`；这里入队就是非阻塞的。
    let 最大长度 = 队列_最大长度(&对象);
    if 最大长度 > 0 && q.borrow().len() as i64 >= 最大长度 {
        return Err(运行时错误::新建("队列已满", "队列已满"));
    }
    if 队列_类型(&对象) == "优先" {
        // 优先队列：按数值升序插入（相等时保持入队顺序）。
        let mut q = q.borrow_mut();
        let n = v.取数值().map(|n| n.取浮点()).unwrap_or(f64::INFINITY);
        let mut i = 0;
        while i < q.len() {
            let 当前 = q[i].取数值().map(|n| n.取浮点()).unwrap_or(f64::INFINITY);
            if n < 当前 {
                break;
            }
            i += 1;
        }
        q.insert(i, v);
    } else {
        q.borrow_mut().push(v);
    }
    Ok(值::空)
}

pub(crate) fn 队列_出队(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.出队 的第一个参数必须是队列对象"))?;
    let mut q = q.borrow_mut();
    if q.is_empty() {
        return Err(运行时错误::新建("队列为空", "队列为空"));
    }
    if 队列_类型(&对象) == "后进先出" {
        Ok(q.pop().unwrap())
    } else {
        Ok(q.remove(0))
    }
}

pub(crate) fn 队列_空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.空 的第一个参数必须是队列对象"))?;
    let 空值集 = q.borrow().is_empty();
    Ok(值::布尔(空值集))
}

pub(crate) fn 队列_大小(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.大小 的第一个参数必须是队列对象"))?;
    let n = q.borrow().len() as i64;
    Ok(值::整数(n))
}

/// 队列的最大长度（0 表示不限）。
pub(crate) fn 队列_最大长度(v: &值) -> i64 {
    let 值::字典(d) = v else { return 0 };
    match d.borrow().取(&文本值("最大长度")) {
        Some(值::整数(n)) => *n,
        _ => 0,
    }
}

/// 队列是否已满（对应 CPython 的 `queue.full()`）。
pub(crate) fn 队列_满(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.满 的第一个参数必须是队列对象"))?;
    let 最大长度 = 队列_最大长度(&对象);
    let 满了 = 最大长度 > 0 && q.borrow().len() as i64 >= 最大长度;
    Ok(值::布尔(满了))
}

pub(crate) fn 队列_清空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.清空 的第一个参数必须是队列对象"))?;
    q.borrow_mut().clear();
    Ok(值::空)
}















