#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""生成 源码/cache_op.rs：操作码的二进制编码/解码与若干枚举的编号映射。

用法：python 工具/生成缓存.py
只依赖标准库；读取 源码/code.rs 与 源码/ast.rs，输出 源码/cache_op.rs。
"""

import io
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def 读(rel):
    with io.open(os.path.join(ROOT, rel), encoding="utf-8") as f:
        return f.read()


def 找枚举(文本, 名):
    """返回 (变体名列表, 变体载荷字典)。"""
    m = re.search(r"pub enum %s\s*{" % re.escape(名), 文本)
    if not m:
        raise SystemExit("没找到枚举 %s" % 名)
    i = m.end()
    depth = 1
    j = i
    while j < len(文本) and depth:
        ch = 文本[j]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        j += 1
    body = 文本[i : j - 1]
    # 去掉注释与属性行
    lines = []
    for line in body.splitlines():
        t = line.strip()
        if t.startswith("///") or t.startswith("//") or t.startswith("#["):
            continue
        lines.append(line)
    body = "\n".join(lines)
    # 按顶层逗号切分
    parts = []
    depth = 0
    cur = ""
    for ch in body:
        if ch in "([{<":
            depth += 1
        elif ch in ")]}>":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    variants = []
    for part in parts:
        part = part.strip()
        if not part:
            continue
        m = re.match(r"([A-Za-z_][A-Za-z0-9_]*)\s*(.*)", part, re.S)
        name = m.group(1)
        rest = m.group(2).strip()
        if rest.startswith("{"):
            inner = rest[1 : rest.rfind("}")]
            fields = []
            for f in inner.split(","):
                f = f.strip()
                if not f:
                    continue
                fm = re.match(r"([a-z_][a-z0-9_]*)\s*:\s*(.+)", f, re.S)
                fields.append((fm.group(1), fm.group(2).strip()))
            variants.append((name, ("struct", fields)))
        elif rest.startswith("("):
            inner = rest[1 : rest.rfind(")")]
            types = [t.strip() for t in inner.split(",") if t.strip()]
            variants.append((name, ("tuple", types)))
        else:
            variants.append((name, ("unit", [])))
    return variants


def 读类型(类型):
    t = 类型.strip()
    if t in ("usize", "u32"):
        return ("num", t)
    if t == "u8":
        return ("u8", t)
    if t in ("BinOp", "UnOp", "CmpOp", "HandlerKind", "BoolOp"):
        return ("enum", t)
    m = re.match(r"Option<usize>", t)
    if m:
        return ("opt", t)
    m = re.match(r"Vec<usize>", t)
    if m:
        return ("vec", t)
    raise SystemExit("不认识的载荷类型：%s" % t)


def 枚举函数(名, 变体):
    短 = {"BinOp": "binop", "UnOp": "unop", "CmpOp": "cmpop", "HandlerKind": "handlerkind", "BoolOp": "boolop"}[名]
    行 = []
    行.append("fn %s_id(x: &%s) -> u8 {" % (短, 名))
    行.append("    match x {")
    for idx, (v, _) in enumerate(变体):
        行.append("        %s::%s => %d," % (名, v, idx))
    行.append("    }")
    行.append("}")
    行.append("")
    行.append("fn %s_from(id: u8) -> Option<%s> {" % (短, 名))
    行.append("    Some(match id {")
    for idx, (v, _) in enumerate(变体):
        行.append("        %d => %s::%s," % (idx, 名, v))
    行.append("        _ => return None,")
    行.append("    })")
    行.append("}")
    行.append("")
    return "\n".join(行)


def 编码分支(名, 变体):
    行 = []
    for idx, (v, (形态, 载荷)) in enumerate(变体):
        行.append("            %s::%s%s => {" % (名, v, " { .. }" if 形态 == "struct" else ""))
        # 重新展开绑定
        if 形态 == "unit":
            binds = []
        elif 形态 == "tuple":
            binds = [("v%d" % k, t) for k, t in enumerate(载荷)]
        else:
            binds = 载荷
        if 形态 == "tuple" and 载荷:
            pat = ", ".join("v%d" % k for k in range(len(载荷)))
            行[-1] = "            %s::%s(%s) => {" % (名, v, pat)
        if 形态 == "struct" and 载荷:
            pat = ", ".join(f for f, _ in 载荷)
            行[-1] = "            %s::%s { %s } => {" % (名, v, pat)
        行.append("                w.u16(%d);" % idx)
        for fname, ftype in binds:
            kind, _ = 读类型(ftype)
            if kind == "num":
                行.append("                w.var(*%s as u64);" % fname)
            elif kind == "u8":
                行.append("                w.u8(*%s);" % fname)
            elif kind == "enum":
                短 = {"BinOp": "binop", "UnOp": "unop", "CmpOp": "cmpop", "HandlerKind": "handlerkind", "BoolOp": "boolop"}[ftype]
                行.append("                w.u8(%s_id(%s));" % (短, fname))
            elif kind == "opt":
                行.append("                w.u8(if %s.is_some() { 1 } else { 0 });" % fname)
                行.append("                if let Some(x) = %s { w.var(*x as u64); }" % fname)
            elif kind == "vec":
                行.append("                w.var(%s.len() as u64);" % fname)
                行.append("                for x in %s { w.var(*x as u64); }" % fname)
        行.append("            }")
    return "\n".join(行)


def 解码分支(名, 变体):
    行 = []
    for idx, (v, (形态, 载荷)) in enumerate(变体):
        if 形态 == "unit":
            行.append("        %d => %s::%s," % (idx, 名, v))
            continue
        if 形态 == "tuple":
            载荷 = [("v%d" % k, t) for k, t in enumerate(载荷)]
        reads = []
        for fname, ftype in 载荷:
            kind, _ = 读类型(ftype)
            if kind == "num":
                reads.append("r.var()? as %s" % ("u32" if ftype == "u32" else "usize"))
            elif kind == "u8":
                reads.append("r.u8()?")
            elif kind == "enum":
                短 = {"BinOp": "binop", "UnOp": "unop", "CmpOp": "cmpop", "HandlerKind": "handlerkind", "BoolOp": "boolop"}[ftype]
                reads.append("%s_from(r.u8()?).ok_or_else(|| format!(\"未知 %s 编号\"))?" % (短, ftype))
            elif kind == "opt":
                reads.append("(if r.u8()? == 0 { None } else { Some(r.var()? as usize) })")
            elif kind == "vec":
                reads.append("{ let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v }")
        if 形态 == "tuple":
            行.append("        %d => %s::%s(%s)," % (idx, 名, v, ", ".join(reads)))
        else:
            pairs = ", ".join("%s: %s" % (f, rd) for (f, _), rd in zip(载荷, reads))
            行.append("        %d => %s::%s { %s }," % (idx, 名, v, pairs))
    return "\n".join(行)


def main():
    code = 读("源码/code.rs")
    ast = 读("源码/ast.rs")
    op = 找枚举(code, "Op")
    binop = 找枚举(ast, "BinOp")
    unop = 找枚举(ast, "UnOp")
    cmpop = 找枚举(ast, "CmpOp")
    handler = 找枚举(code, "HandlerKind")

    out = []
    out.append("// 本文件由 工具/生成缓存.py 生成，请勿手改。")
    out.append("use crate::ast::{BinOp, CmpOp, UnOp};")
    out.append("use crate::code::{HandlerKind, Op};")
    out.append("")
    out.append(枚举函数("BinOp", binop))
    out.append(枚举函数("UnOp", unop))
    out.append(枚举函数("CmpOp", cmpop))
    out.append(枚举函数("HandlerKind", handler))
    out.append("impl Op {")
    out.append("    pub fn 编码(&self, w: &mut 写器) {")
    out.append("        match self {")
    out.append(编码分支("Op", op))
    out.append("        }")
    out.append("    }")
    out.append("}")
    out.append("")
    out.append("pub fn op_解码(r: &mut 读器<'_>) -> Result<Op, String> {")
    out.append("    let tag = r.u16()?;")
    out.append("    Ok(match tag {")
    out.append(解码分支("Op", op))
    out.append('        _ => return Err(format!("未知操作码：{}", tag)),')
    out.append("    })")
    out.append("}")
    out.append("")
    text = "\n".join(out)
    path = os.path.join(ROOT, "源码", "cache_op.rs")
    with io.open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print("wrote", path, len(op), "个操作码")


if __name__ == "__main__":
    main()
