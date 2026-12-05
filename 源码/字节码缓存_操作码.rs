// 本文件由 工具/生成缓存.py 生成，请勿手改。
use crate::语法树::{BinOp, CmpOp, UnOp};
use crate::字节码::{HandlerKind, 操作};

fn binop_id(x: &BinOp) -> u8 {
    match x {
        BinOp::Add => 0,
        BinOp::Sub => 1,
        BinOp::Mul => 2,
        BinOp::MatMul => 3,
        BinOp::Div => 4,
        BinOp::FloorDiv => 5,
        BinOp::Mod => 6,
        BinOp::Pow => 7,
        BinOp::LShift => 8,
        BinOp::RShift => 9,
        BinOp::BitOr => 10,
        BinOp::BitXor => 11,
        BinOp::BitAnd => 12,
    }
}

fn binop_from(id: u8) -> Option<BinOp> {
    Some(match id {
        0 => BinOp::Add,
        1 => BinOp::Sub,
        2 => BinOp::Mul,
        3 => BinOp::MatMul,
        4 => BinOp::Div,
        5 => BinOp::FloorDiv,
        6 => BinOp::Mod,
        7 => BinOp::Pow,
        8 => BinOp::LShift,
        9 => BinOp::RShift,
        10 => BinOp::BitOr,
        11 => BinOp::BitXor,
        12 => BinOp::BitAnd,
        _ => return None,
    })
}

fn unop_id(x: &UnOp) -> u8 {
    match x {
        UnOp::Not => 0,
        UnOp::UAdd => 1,
        UnOp::USub => 2,
        UnOp::Invert => 3,
    }
}

fn unop_from(id: u8) -> Option<UnOp> {
    Some(match id {
        0 => UnOp::Not,
        1 => UnOp::UAdd,
        2 => UnOp::USub,
        3 => UnOp::Invert,
        _ => return None,
    })
}

fn cmpop_id(x: &CmpOp) -> u8 {
    match x {
        CmpOp::Eq => 0,
        CmpOp::NotEq => 1,
        CmpOp::Lt => 2,
        CmpOp::LtE => 3,
        CmpOp::Gt => 4,
        CmpOp::GtE => 5,
        CmpOp::Is => 6,
        CmpOp::IsNot => 7,
        CmpOp::In => 8,
        CmpOp::NotIn => 9,
    }
}

fn cmpop_from(id: u8) -> Option<CmpOp> {
    Some(match id {
        0 => CmpOp::Eq,
        1 => CmpOp::NotEq,
        2 => CmpOp::Lt,
        3 => CmpOp::LtE,
        4 => CmpOp::Gt,
        5 => CmpOp::GtE,
        6 => CmpOp::Is,
        7 => CmpOp::IsNot,
        8 => CmpOp::In,
        9 => CmpOp::NotIn,
        _ => return None,
    })
}

fn handlerkind_id(x: &HandlerKind) -> u8 {
    match x {
        HandlerKind::Except => 0,
        HandlerKind::Finally => 1,
        HandlerKind::With => 2,
        HandlerKind::WithAsync => 3,
    }
}

fn handlerkind_from(id: u8) -> Option<HandlerKind> {
    Some(match id {
        0 => HandlerKind::Except,
        1 => HandlerKind::Finally,
        2 => HandlerKind::With,
        3 => HandlerKind::WithAsync,
        _ => return None,
    })
}

impl 操作 {
    pub fn 编码(&self, w: &mut 写器) {
        match self {
            操作::LoadConst(v0) => {
                w.u16(0);
                w.var(*v0 as u64);
            }
            操作::LoadName(v0) => {
                w.u16(1);
                w.var(*v0 as u64);
            }
            操作::StoreName(v0) => {
                w.u16(2);
                w.var(*v0 as u64);
            }
            操作::DeleteName(v0) => {
                w.u16(3);
                w.var(*v0 as u64);
            }
            操作::LoadGlobal(v0) => {
                w.u16(4);
                w.var(*v0 as u64);
            }
            操作::StoreGlobal(v0) => {
                w.u16(5);
                w.var(*v0 as u64);
            }
            操作::DeleteGlobal(v0) => {
                w.u16(6);
                w.var(*v0 as u64);
            }
            操作::LoadFast(v0) => {
                w.u16(7);
                w.var(*v0 as u64);
            }
            操作::StoreFast(v0) => {
                w.u16(8);
                w.var(*v0 as u64);
            }
            操作::DeleteFast(v0) => {
                w.u16(9);
                w.var(*v0 as u64);
            }
            操作::LoadCell(v0) => {
                w.u16(10);
                w.var(*v0 as u64);
            }
            操作::StoreCell(v0) => {
                w.u16(11);
                w.var(*v0 as u64);
            }
            操作::LoadFree(v0) => {
                w.u16(12);
                w.var(*v0 as u64);
            }
            操作::StoreFree(v0) => {
                w.u16(13);
                w.var(*v0 as u64);
            }
            操作::DeleteFree(v0) => {
                w.u16(14);
                w.var(*v0 as u64);
            }
            操作::Pop => {
                w.u16(15);
            }
            操作::Dup => {
                w.u16(16);
            }
            操作::LoadAttr(v0) => {
                w.u16(17);
                w.var(*v0 as u64);
            }
            操作::StoreAttr(v0) => {
                w.u16(18);
                w.var(*v0 as u64);
            }
            操作::DeleteAttr(v0) => {
                w.u16(19);
                w.var(*v0 as u64);
            }
            操作::Call(v0) => {
                w.u16(20);
                w.var(*v0 as u64);
            }
            操作::CallMethod(v0, v1) => {
                w.u16(21);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
            }
            操作::CallMethodKw(v0, v1, v2) => {
                w.u16(22);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
                w.var(*v2 as u64);
            }
            操作::BinaryOp(v0) => {
                w.u16(23);
                w.u8(binop_id(v0));
            }
            操作::UnaryOp(v0) => {
                w.u16(24);
                w.u8(unop_id(v0));
            }
            操作::Compare(v0) => {
                w.u16(25);
                w.u8(cmpop_id(v0));
            }
            操作::BuildList(v0) => {
                w.u16(26);
                w.var(*v0 as u64);
            }
            操作::BuildTuple(v0) => {
                w.u16(27);
                w.var(*v0 as u64);
            }
            操作::BuildSet(v0) => {
                w.u16(28);
                w.var(*v0 as u64);
            }
            操作::BuildDict(v0) => {
                w.u16(29);
                w.var(*v0 as u64);
            }
            操作::BuildString(v0) => {
                w.u16(30);
                w.var(*v0 as u64);
            }
            操作::FormatValue(v0) => {
                w.u16(31);
                w.u8(*v0);
            }
            操作::BuildSlice => {
                w.u16(32);
            }
            操作::GetIter => {
                w.u16(33);
            }
            操作::ForIter(v0) => {
                w.u16(34);
                w.var(*v0 as u64);
            }
            操作::GetAsyncIter => {
                w.u16(35);
            }
            操作::AsyncForIter(v0) => {
                w.u16(36);
                w.var(*v0 as u64);
            }
            操作::Jump(v0) => {
                w.u16(37);
                w.var(*v0 as u64);
            }
            操作::PopJumpIfFalse(v0) => {
                w.u16(38);
                w.var(*v0 as u64);
            }
            操作::PopJumpIfTrue(v0) => {
                w.u16(39);
                w.var(*v0 as u64);
            }
            操作::Return => {
                w.u16(40);
            }
            操作::AwaitValue => {
                w.u16(41);
            }
            操作::Yield => {
                w.u16(42);
            }
            操作::YieldFrom => {
                w.u16(43);
            }
            操作::PushHandler { target, kind, slot } => {
                w.u16(44);
                w.var(*target as u64);
                w.u8(handlerkind_id(kind));
                w.u8(if slot.is_some() { 1 } else { 0 });
                if let Some(x) = slot { w.var(*x as u64); }
            }
            操作::PopHandler => {
                w.u16(45);
            }
            操作::PopException => {
                w.u16(46);
            }
            操作::FinallyEnd { pending_ret, pending_has_ret, pending_jump, next_finally } => {
                w.u16(47);
                w.var(*pending_ret as u64);
                w.var(*pending_has_ret as u64);
                w.var(*pending_jump as u64);
                w.u8(if next_finally.is_some() { 1 } else { 0 });
                if let Some(x) = next_finally { w.var(*x as u64); }
            }
            操作::Raise => {
                w.u16(48);
            }
            操作::RaiseFrom => {
                w.u16(49);
            }
            操作::Import(v0) => {
                w.u16(50);
                w.var(*v0 as u64);
            }
            操作::ImportFrom { module, name, level } => {
                w.u16(51);
                w.var(*module as u64);
                w.var(*name as u64);
                w.var(*level as u64);
            }
            操作::Assert(v0) => {
                w.u16(52);
                w.u8(if v0.is_some() { 1 } else { 0 });
                if let Some(x) = v0 { w.var(*x as u64); }
            }
            操作::AssertFail => {
                w.u16(53);
            }
            操作::CheckExcept { target, bind, fail } => {
                w.u16(54);
                w.var(*target as u64);
                w.u8(if bind.is_some() { 1 } else { 0 });
                if let Some(x) = bind { w.var(*x as u64); }
                w.var(*fail as u64);
            }
            操作::CatchAll { target, bind } => {
                w.u16(55);
                w.var(*target as u64);
                w.u8(if bind.is_some() { 1 } else { 0 });
                if let Some(x) = bind { w.var(*x as u64); }
            }
            操作::CheckStar { target, fail, bind, rest } => {
                w.u16(56);
                w.var(*target as u64);
                w.var(*fail as u64);
                w.var(*bind as u64);
                w.var(*rest as u64);
            }
            操作::StarEnd { rest } => {
                w.u16(57);
                w.var(*rest as u64);
            }
            操作::SetupWith => {
                w.u16(58);
            }
            操作::SetupWithAsync => {
                w.u16(59);
            }
            操作::EndWith { exit_slot } => {
                w.u16(60);
                w.var(*exit_slot as u64);
            }
            操作::EndWithAsync { exit_slot } => {
                w.u16(61);
                w.var(*exit_slot as u64);
            }
            操作::ImportStar { module, level } => {
                w.u16(62);
                w.var(*module as u64);
                w.var(*level as u64);
            }
            操作::MakeFunction { code, ndefaults, nkwdefaults, flags, closure } => {
                w.u16(63);
                w.var(*code as u64);
                w.var(*ndefaults as u64);
                w.var(*nkwdefaults as u64);
                w.var(*flags as u64);
                w.var(closure.len() as u64);
                for x in closure { w.var(*x as u64); }
            }
            操作::CallKw { nargs, nkw, kwnames } => {
                w.u16(64);
                w.var(*nargs as u64);
                w.var(*nkw as u64);
                w.var(*kwnames as u64);
            }
            操作::CallArgs => {
                w.u16(65);
            }
            操作::IterToTuple => {
                w.u16(66);
            }
            操作::TupleToList => {
                w.u16(67);
            }
            操作::TupleToSet => {
                w.u16(68);
            }
            操作::ToDict => {
                w.u16(69);
            }
            操作::DictMerge => {
                w.u16(70);
            }
            操作::ConcatTuples { count } => {
                w.u16(71);
                w.var(*count as u64);
            }
            操作::Swap => {
                w.u16(72);
            }
            操作::Rotate3 => {
                w.u16(73);
            }
            操作::Unpack { count, star } => {
                w.u16(74);
                w.var(*count as u64);
                w.u8(if star.is_some() { 1 } else { 0 });
                if let Some(x) = star { w.var(*x as u64); }
            }
            操作::MakeClass { code, nbases, name, kwnames } => {
                w.u16(75);
                w.var(*code as u64);
                w.var(*nbases as u64);
                w.var(*name as u64);
                w.var(kwnames.len() as u64);
                for x in kwnames { w.var(*x as u64); }
            }
            操作::ListCompPush => {
                w.u16(76);
            }
            操作::GetItem => {
                w.u16(77);
            }
            操作::Len => {
                w.u16(78);
            }
            操作::SetItem => {
                w.u16(79);
            }
            操作::DelItem => {
                w.u16(80);
            }
            操作::SetPendingExc => {
                w.u16(81);
            }
            操作::Reraise => {
                w.u16(82);
            }
            操作::ListAppend(v0) => {
                w.u16(83);
                w.var(*v0 as u64);
            }
            操作::ListExtend(v0) => {
                w.u16(84);
                w.var(*v0 as u64);
            }
            操作::SetAdd(v0) => {
                w.u16(85);
                w.var(*v0 as u64);
            }
            操作::DictSetItem(v0) => {
                w.u16(86);
                w.var(*v0 as u64);
            }
            操作::DictUpdate(v0) => {
                w.u16(87);
                w.var(*v0 as u64);
            }
            操作::ListToTuple => {
                w.u16(88);
            }
        }
    }
}

pub fn op_解码(r: &mut 读器<'_>) -> Result<操作, String> {
    let tag = r.u16()?;
    Ok(match tag {
        0 => 操作::LoadConst(r.var()? as usize),
        1 => 操作::LoadName(r.var()? as usize),
        2 => 操作::StoreName(r.var()? as usize),
        3 => 操作::DeleteName(r.var()? as usize),
        4 => 操作::LoadGlobal(r.var()? as usize),
        5 => 操作::StoreGlobal(r.var()? as usize),
        6 => 操作::DeleteGlobal(r.var()? as usize),
        7 => 操作::LoadFast(r.var()? as usize),
        8 => 操作::StoreFast(r.var()? as usize),
        9 => 操作::DeleteFast(r.var()? as usize),
        10 => 操作::LoadCell(r.var()? as usize),
        11 => 操作::StoreCell(r.var()? as usize),
        12 => 操作::LoadFree(r.var()? as usize),
        13 => 操作::StoreFree(r.var()? as usize),
        14 => 操作::DeleteFree(r.var()? as usize),
        15 => 操作::Pop,
        16 => 操作::Dup,
        17 => 操作::LoadAttr(r.var()? as usize),
        18 => 操作::StoreAttr(r.var()? as usize),
        19 => 操作::DeleteAttr(r.var()? as usize),
        20 => 操作::Call(r.var()? as usize),
        21 => 操作::CallMethod(r.var()? as usize, r.var()? as usize),
        22 => 操作::CallMethodKw(r.var()? as usize, r.var()? as usize, r.var()? as usize),
        23 => 操作::BinaryOp(binop_from(r.u8()?).ok_or_else(|| format!("未知 BinOp 编号"))?),
        24 => 操作::UnaryOp(unop_from(r.u8()?).ok_or_else(|| format!("未知 UnOp 编号"))?),
        25 => 操作::Compare(cmpop_from(r.u8()?).ok_or_else(|| format!("未知 CmpOp 编号"))?),
        26 => 操作::BuildList(r.var()? as usize),
        27 => 操作::BuildTuple(r.var()? as usize),
        28 => 操作::BuildSet(r.var()? as usize),
        29 => 操作::BuildDict(r.var()? as usize),
        30 => 操作::BuildString(r.var()? as usize),
        31 => 操作::FormatValue(r.u8()?),
        32 => 操作::BuildSlice,
        33 => 操作::GetIter,
        34 => 操作::ForIter(r.var()? as usize),
        35 => 操作::GetAsyncIter,
        36 => 操作::AsyncForIter(r.var()? as usize),
        37 => 操作::Jump(r.var()? as usize),
        38 => 操作::PopJumpIfFalse(r.var()? as usize),
        39 => 操作::PopJumpIfTrue(r.var()? as usize),
        40 => 操作::Return,
        41 => 操作::AwaitValue,
        42 => 操作::Yield,
        43 => 操作::YieldFrom,
        44 => 操作::PushHandler { target: r.var()? as usize, kind: handlerkind_from(r.u8()?).ok_or_else(|| format!("未知 HandlerKind 编号"))?, slot: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        45 => 操作::PopHandler,
        46 => 操作::PopException,
        47 => 操作::FinallyEnd { pending_ret: r.var()? as usize, pending_has_ret: r.var()? as usize, pending_jump: r.var()? as usize, next_finally: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        48 => 操作::Raise,
        49 => 操作::RaiseFrom,
        50 => 操作::Import(r.var()? as usize),
        51 => 操作::ImportFrom { module: r.var()? as usize, name: r.var()? as usize, level: r.var()? as usize },
        52 => 操作::Assert((if r.u8()? == 0 { None } else { Some(r.var()? as usize) })),
        53 => 操作::AssertFail,
        54 => 操作::CheckExcept { target: r.var()? as usize, bind: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }), fail: r.var()? as usize },
        55 => 操作::CatchAll { target: r.var()? as usize, bind: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        56 => 操作::CheckStar { target: r.var()? as usize, fail: r.var()? as usize, bind: r.var()? as usize, rest: r.var()? as usize },
        57 => 操作::StarEnd { rest: r.var()? as usize },
        58 => 操作::SetupWith,
        59 => 操作::SetupWithAsync,
        60 => 操作::EndWith { exit_slot: r.var()? as usize },
        61 => 操作::EndWithAsync { exit_slot: r.var()? as usize },
        62 => 操作::ImportStar { module: r.var()? as usize, level: r.var()? as usize },
        63 => 操作::MakeFunction { code: r.var()? as usize, ndefaults: r.var()? as usize, nkwdefaults: r.var()? as usize, flags: r.var()? as u32, closure: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        64 => 操作::CallKw { nargs: r.var()? as usize, nkw: r.var()? as usize, kwnames: r.var()? as usize },
        65 => 操作::CallArgs,
        66 => 操作::IterToTuple,
        67 => 操作::TupleToList,
        68 => 操作::TupleToSet,
        69 => 操作::ToDict,
        70 => 操作::DictMerge,
        71 => 操作::ConcatTuples { count: r.var()? as usize },
        72 => 操作::Swap,
        73 => 操作::Rotate3,
        74 => 操作::Unpack { count: r.var()? as usize, star: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        75 => 操作::MakeClass { code: r.var()? as usize, nbases: r.var()? as usize, name: r.var()? as usize, kwnames: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        76 => 操作::ListCompPush,
        77 => 操作::GetItem,
        78 => 操作::Len,
        79 => 操作::SetItem,
        80 => 操作::DelItem,
        81 => 操作::SetPendingExc,
        82 => 操作::Reraise,
        83 => 操作::ListAppend(r.var()? as usize),
        84 => 操作::ListExtend(r.var()? as usize),
        85 => 操作::SetAdd(r.var()? as usize),
        86 => 操作::DictSetItem(r.var()? as usize),
        87 => 操作::DictUpdate(r.var()? as usize),
        88 => 操作::ListToTuple,
        _ => return Err(format!("未知操作码：{}", tag)),
    })
}
