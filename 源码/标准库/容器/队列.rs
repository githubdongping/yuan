use super::*;
pub(crate) fn 首词大写(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 文本错误 = 字符串(&实参, 0)?;
    let 词集: Vec<String> = 文本错误
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = String::new();
                    s.extend(first.to_uppercase());
                    s.push_str(&chars.as_str().to_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect();
    Ok(文本值(词集.join(" ")))
}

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
