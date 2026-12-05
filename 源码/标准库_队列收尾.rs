fn 队列_新建(_虚拟机: &mut 虚拟机, _args: Vec<值>) -> Result<值, 运行时错误> {
    let mut d = crate::值模块::字典::新建();
    d.插入(文本值("类型"), 文本值("先进先出"));
    d.插入(文本值("数据"), 值::新建列表(Vec::new()));
    Ok(值::新建字典(d))
}

fn 队列_后进先出(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 队列_新建(虚拟机, 实参)?;
    if let 值::字典(d) = &v {
        d.borrow_mut().插入(文本值("类型"), 文本值("后进先出"));
    }
    Ok(v)
}

fn 队列_优先(虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let v = 队列_新建(虚拟机, 实参)?;
    if let 值::字典(d) = &v {
        d.borrow_mut().插入(文本值("类型"), 文本值("优先"));
    }
    Ok(v)
}

fn 队列_数据(v: &值) -> Option<Rc<RefCell<Vec<值>>>> {
    let 值::字典(d) = v else { return None };
    match d.borrow().取(&文本值("数据")) {
        Some(值::列表(l)) => Some(l.clone()),
        _ => None,
    }
}

fn 队列_类型(v: &值) -> String {
    let 值::字典(d) = v else { return "先进先出".to_string() };
    match d.borrow().取(&文本值("类型")) {
        Some(值::文本(s)) => s.to_string(),
        _ => "先进先出".to_string(),
    }
}

fn 队列_入队(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.入队 的第一个参数必须是队列对象"))?;
    let v = 取实参(&实参, 1)?;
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

fn 队列_出队(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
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

fn 队列_空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.空 的第一个参数必须是队列对象"))?;
    let 空值集 = q.borrow().is_empty();
    Ok(值::布尔(空值集))
}

fn 队列_大小(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.大小 的第一个参数必须是队列对象"))?;
    let n = q.borrow().len() as i64;
    Ok(值::整数(n))
}

fn 队列_清空(_虚拟机: &mut 虚拟机, 实参: Vec<值>) -> Result<值, 运行时错误> {
    let 对象 = 取实参(&实参, 0)?;
    let q = 队列_数据(&对象).ok_or_else(|| 文本错误("队列.清空 的第一个参数必须是队列对象"))?;
    q.borrow_mut().clear();
    Ok(值::空)
}

include!("标准库补充.rs");
include!("输入输出模块.rs");
include!("标识密钥模块.rs");

include!("正则引擎.rs");

include!("扩展模块.rs");

include!("网络调度选择器.rs");
include!("反汇编模块.rs");
include!("虚拟环境.rs");
include!("网络服务模块.rs");
include!("性能分析模块.rs");
include!("标记模块.rs");
