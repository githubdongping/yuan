// ———————————————————————————————————————————————————————————
// `反汇编`（dis）模块：把一段源码或一个函数反汇编成文本。
// 由 `源码/stdlib.rs` 末尾 include! 进来，直接用那里的辅助函数。
// ———————————————————————————————————————————————————————————

fn 反汇编源码文本(src: &str) -> Result<Value, RuntimeError> {
    let module = crate::解析器::parse_source(src, "<反汇编>")
        .map_err(|e| RuntimeError::new("SyntaxError", e.to_string()))?;
    let table = crate::符号表::build(&module);
    let code = crate::编译器::Compiler::new(table, "<反汇编>")
        .compile(&module)
        .map_err(|e| RuntimeError::new("SyntaxError", e.to_string()))?;
    Ok(text_value(code.dis()))
}

/// `反汇编(源码文本或函数)`：返回字节码清单。
fn 反汇编模块(vm: &mut Vm, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let arg = want(&args, 0)?;
    match &arg {
        Value::Str(src) => 反汇编源码文本(src),
        Value::Function(f) => {
            let code = f.code.clone();
            Ok(text_value(code.dis()))
        }
        other => {
            let shown = vm.repr_of(other)?;
            Err(text(format!("反汇编 只接受源码文本或函数，得到的是 {}", shown)))
        }
    }
}

fn 建反汇编() -> Value {
    let mut b = ModBuilder::new();
    b.func("反汇编", "disassemble", 反汇编模块);
    b.func("文本", "text", 反汇编模块);
    b.finish("反汇编")
}
