// 本文件由 工具/生成缓存.py 生成，请勿手改。
use crate::ast::{BinOp, CmpOp, UnOp};
use crate::code::{HandlerKind, Op};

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

impl Op {
    pub fn 编码(&self, w: &mut 写器) {
        match self {
            Op::LoadConst(v0) => {
                w.u16(0);
                w.var(*v0 as u64);
            }
            Op::LoadName(v0) => {
                w.u16(1);
                w.var(*v0 as u64);
            }
            Op::StoreName(v0) => {
                w.u16(2);
                w.var(*v0 as u64);
            }
            Op::DeleteName(v0) => {
                w.u16(3);
                w.var(*v0 as u64);
            }
            Op::LoadGlobal(v0) => {
                w.u16(4);
                w.var(*v0 as u64);
            }
            Op::StoreGlobal(v0) => {
                w.u16(5);
                w.var(*v0 as u64);
            }
            Op::DeleteGlobal(v0) => {
                w.u16(6);
                w.var(*v0 as u64);
            }
            Op::LoadFast(v0) => {
                w.u16(7);
                w.var(*v0 as u64);
            }
            Op::StoreFast(v0) => {
                w.u16(8);
                w.var(*v0 as u64);
            }
            Op::DeleteFast(v0) => {
                w.u16(9);
                w.var(*v0 as u64);
            }
            Op::LoadCell(v0) => {
                w.u16(10);
                w.var(*v0 as u64);
            }
            Op::StoreCell(v0) => {
                w.u16(11);
                w.var(*v0 as u64);
            }
            Op::LoadFree(v0) => {
                w.u16(12);
                w.var(*v0 as u64);
            }
            Op::StoreFree(v0) => {
                w.u16(13);
                w.var(*v0 as u64);
            }
            Op::DeleteFree(v0) => {
                w.u16(14);
                w.var(*v0 as u64);
            }
            Op::Pop => {
                w.u16(15);
            }
            Op::Dup => {
                w.u16(16);
            }
            Op::LoadAttr(v0) => {
                w.u16(17);
                w.var(*v0 as u64);
            }
            Op::StoreAttr(v0) => {
                w.u16(18);
                w.var(*v0 as u64);
            }
            Op::DeleteAttr(v0) => {
                w.u16(19);
                w.var(*v0 as u64);
            }
            Op::Call(v0) => {
                w.u16(20);
                w.var(*v0 as u64);
            }
            Op::CallMethod(v0, v1) => {
                w.u16(21);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
            }
            Op::CallMethodKw(v0, v1, v2) => {
                w.u16(22);
                w.var(*v0 as u64);
                w.var(*v1 as u64);
                w.var(*v2 as u64);
            }
            Op::BinaryOp(v0) => {
                w.u16(23);
                w.u8(binop_id(v0));
            }
            Op::UnaryOp(v0) => {
                w.u16(24);
                w.u8(unop_id(v0));
            }
            Op::Compare(v0) => {
                w.u16(25);
                w.u8(cmpop_id(v0));
            }
            Op::BuildList(v0) => {
                w.u16(26);
                w.var(*v0 as u64);
            }
            Op::BuildTuple(v0) => {
                w.u16(27);
                w.var(*v0 as u64);
            }
            Op::BuildSet(v0) => {
                w.u16(28);
                w.var(*v0 as u64);
            }
            Op::BuildDict(v0) => {
                w.u16(29);
                w.var(*v0 as u64);
            }
            Op::BuildString(v0) => {
                w.u16(30);
                w.var(*v0 as u64);
            }
            Op::FormatValue(v0) => {
                w.u16(31);
                w.u8(*v0);
            }
            Op::BuildSlice => {
                w.u16(32);
            }
            Op::GetIter => {
                w.u16(33);
            }
            Op::ForIter(v0) => {
                w.u16(34);
                w.var(*v0 as u64);
            }
            Op::GetAsyncIter => {
                w.u16(35);
            }
            Op::AsyncForIter(v0) => {
                w.u16(36);
                w.var(*v0 as u64);
            }
            Op::Jump(v0) => {
                w.u16(37);
                w.var(*v0 as u64);
            }
            Op::PopJumpIfFalse(v0) => {
                w.u16(38);
                w.var(*v0 as u64);
            }
            Op::PopJumpIfTrue(v0) => {
                w.u16(39);
                w.var(*v0 as u64);
            }
            Op::Return => {
                w.u16(40);
            }
            Op::AwaitValue => {
                w.u16(41);
            }
            Op::Yield => {
                w.u16(42);
            }
            Op::YieldFrom => {
                w.u16(43);
            }
            Op::PushHandler { target, kind, slot } => {
                w.u16(44);
                w.var(*target as u64);
                w.u8(handlerkind_id(kind));
                w.u8(if slot.is_some() { 1 } else { 0 });
                if let Some(x) = slot { w.var(*x as u64); }
            }
            Op::PopHandler => {
                w.u16(45);
            }
            Op::PopException => {
                w.u16(46);
            }
            Op::FinallyEnd { pending_ret, pending_has_ret, pending_jump, next_finally } => {
                w.u16(47);
                w.var(*pending_ret as u64);
                w.var(*pending_has_ret as u64);
                w.var(*pending_jump as u64);
                w.u8(if next_finally.is_some() { 1 } else { 0 });
                if let Some(x) = next_finally { w.var(*x as u64); }
            }
            Op::Raise => {
                w.u16(48);
            }
            Op::RaiseFrom => {
                w.u16(49);
            }
            Op::Import(v0) => {
                w.u16(50);
                w.var(*v0 as u64);
            }
            Op::ImportFrom { module, name, level } => {
                w.u16(51);
                w.var(*module as u64);
                w.var(*name as u64);
                w.var(*level as u64);
            }
            Op::Assert(v0) => {
                w.u16(52);
                w.u8(if v0.is_some() { 1 } else { 0 });
                if let Some(x) = v0 { w.var(*x as u64); }
            }
            Op::AssertFail => {
                w.u16(53);
            }
            Op::CheckExcept { target, bind, fail } => {
                w.u16(54);
                w.var(*target as u64);
                w.u8(if bind.is_some() { 1 } else { 0 });
                if let Some(x) = bind { w.var(*x as u64); }
                w.var(*fail as u64);
            }
            Op::CatchAll { target, bind } => {
                w.u16(55);
                w.var(*target as u64);
                w.u8(if bind.is_some() { 1 } else { 0 });
                if let Some(x) = bind { w.var(*x as u64); }
            }
            Op::CheckStar { target, fail, bind, rest } => {
                w.u16(56);
                w.var(*target as u64);
                w.var(*fail as u64);
                w.var(*bind as u64);
                w.var(*rest as u64);
            }
            Op::StarEnd { rest } => {
                w.u16(57);
                w.var(*rest as u64);
            }
            Op::SetupWith => {
                w.u16(58);
            }
            Op::SetupWithAsync => {
                w.u16(59);
            }
            Op::EndWith { exit_slot } => {
                w.u16(60);
                w.var(*exit_slot as u64);
            }
            Op::EndWithAsync { exit_slot } => {
                w.u16(61);
                w.var(*exit_slot as u64);
            }
            Op::ImportStar { module, level } => {
                w.u16(62);
                w.var(*module as u64);
                w.var(*level as u64);
            }
            Op::MakeFunction { code, ndefaults, nkwdefaults, flags, closure } => {
                w.u16(63);
                w.var(*code as u64);
                w.var(*ndefaults as u64);
                w.var(*nkwdefaults as u64);
                w.var(*flags as u64);
                w.var(closure.len() as u64);
                for x in closure { w.var(*x as u64); }
            }
            Op::CallKw { nargs, nkw, kwnames } => {
                w.u16(64);
                w.var(*nargs as u64);
                w.var(*nkw as u64);
                w.var(*kwnames as u64);
            }
            Op::CallArgs => {
                w.u16(65);
            }
            Op::IterToTuple => {
                w.u16(66);
            }
            Op::TupleToList => {
                w.u16(67);
            }
            Op::TupleToSet => {
                w.u16(68);
            }
            Op::ToDict => {
                w.u16(69);
            }
            Op::DictMerge => {
                w.u16(70);
            }
            Op::ConcatTuples { count } => {
                w.u16(71);
                w.var(*count as u64);
            }
            Op::Swap => {
                w.u16(72);
            }
            Op::Rotate3 => {
                w.u16(73);
            }
            Op::Unpack { count, star } => {
                w.u16(74);
                w.var(*count as u64);
                w.u8(if star.is_some() { 1 } else { 0 });
                if let Some(x) = star { w.var(*x as u64); }
            }
            Op::MakeClass { code, nbases, name, kwnames } => {
                w.u16(75);
                w.var(*code as u64);
                w.var(*nbases as u64);
                w.var(*name as u64);
                w.var(kwnames.len() as u64);
                for x in kwnames { w.var(*x as u64); }
            }
            Op::ListCompPush => {
                w.u16(76);
            }
            Op::GetItem => {
                w.u16(77);
            }
            Op::Len => {
                w.u16(78);
            }
            Op::SetItem => {
                w.u16(79);
            }
            Op::DelItem => {
                w.u16(80);
            }
            Op::SetPendingExc => {
                w.u16(81);
            }
            Op::Reraise => {
                w.u16(82);
            }
            Op::ListAppend(v0) => {
                w.u16(83);
                w.var(*v0 as u64);
            }
            Op::ListExtend(v0) => {
                w.u16(84);
                w.var(*v0 as u64);
            }
            Op::SetAdd(v0) => {
                w.u16(85);
                w.var(*v0 as u64);
            }
            Op::DictSetItem(v0) => {
                w.u16(86);
                w.var(*v0 as u64);
            }
            Op::DictUpdate(v0) => {
                w.u16(87);
                w.var(*v0 as u64);
            }
            Op::ListToTuple => {
                w.u16(88);
            }
        }
    }
}

pub fn op_解码(r: &mut 读器<'_>) -> Result<Op, String> {
    let tag = r.u16()?;
    Ok(match tag {
        0 => Op::LoadConst(r.var()? as usize),
        1 => Op::LoadName(r.var()? as usize),
        2 => Op::StoreName(r.var()? as usize),
        3 => Op::DeleteName(r.var()? as usize),
        4 => Op::LoadGlobal(r.var()? as usize),
        5 => Op::StoreGlobal(r.var()? as usize),
        6 => Op::DeleteGlobal(r.var()? as usize),
        7 => Op::LoadFast(r.var()? as usize),
        8 => Op::StoreFast(r.var()? as usize),
        9 => Op::DeleteFast(r.var()? as usize),
        10 => Op::LoadCell(r.var()? as usize),
        11 => Op::StoreCell(r.var()? as usize),
        12 => Op::LoadFree(r.var()? as usize),
        13 => Op::StoreFree(r.var()? as usize),
        14 => Op::DeleteFree(r.var()? as usize),
        15 => Op::Pop,
        16 => Op::Dup,
        17 => Op::LoadAttr(r.var()? as usize),
        18 => Op::StoreAttr(r.var()? as usize),
        19 => Op::DeleteAttr(r.var()? as usize),
        20 => Op::Call(r.var()? as usize),
        21 => Op::CallMethod(r.var()? as usize, r.var()? as usize),
        22 => Op::CallMethodKw(r.var()? as usize, r.var()? as usize, r.var()? as usize),
        23 => Op::BinaryOp(binop_from(r.u8()?).ok_or_else(|| format!("未知 BinOp 编号"))?),
        24 => Op::UnaryOp(unop_from(r.u8()?).ok_or_else(|| format!("未知 UnOp 编号"))?),
        25 => Op::Compare(cmpop_from(r.u8()?).ok_or_else(|| format!("未知 CmpOp 编号"))?),
        26 => Op::BuildList(r.var()? as usize),
        27 => Op::BuildTuple(r.var()? as usize),
        28 => Op::BuildSet(r.var()? as usize),
        29 => Op::BuildDict(r.var()? as usize),
        30 => Op::BuildString(r.var()? as usize),
        31 => Op::FormatValue(r.u8()?),
        32 => Op::BuildSlice,
        33 => Op::GetIter,
        34 => Op::ForIter(r.var()? as usize),
        35 => Op::GetAsyncIter,
        36 => Op::AsyncForIter(r.var()? as usize),
        37 => Op::Jump(r.var()? as usize),
        38 => Op::PopJumpIfFalse(r.var()? as usize),
        39 => Op::PopJumpIfTrue(r.var()? as usize),
        40 => Op::Return,
        41 => Op::AwaitValue,
        42 => Op::Yield,
        43 => Op::YieldFrom,
        44 => Op::PushHandler { target: r.var()? as usize, kind: handlerkind_from(r.u8()?).ok_or_else(|| format!("未知 HandlerKind 编号"))?, slot: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        45 => Op::PopHandler,
        46 => Op::PopException,
        47 => Op::FinallyEnd { pending_ret: r.var()? as usize, pending_has_ret: r.var()? as usize, pending_jump: r.var()? as usize, next_finally: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        48 => Op::Raise,
        49 => Op::RaiseFrom,
        50 => Op::Import(r.var()? as usize),
        51 => Op::ImportFrom { module: r.var()? as usize, name: r.var()? as usize, level: r.var()? as usize },
        52 => Op::Assert((if r.u8()? == 0 { None } else { Some(r.var()? as usize) })),
        53 => Op::AssertFail,
        54 => Op::CheckExcept { target: r.var()? as usize, bind: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }), fail: r.var()? as usize },
        55 => Op::CatchAll { target: r.var()? as usize, bind: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        56 => Op::CheckStar { target: r.var()? as usize, fail: r.var()? as usize, bind: r.var()? as usize, rest: r.var()? as usize },
        57 => Op::StarEnd { rest: r.var()? as usize },
        58 => Op::SetupWith,
        59 => Op::SetupWithAsync,
        60 => Op::EndWith { exit_slot: r.var()? as usize },
        61 => Op::EndWithAsync { exit_slot: r.var()? as usize },
        62 => Op::ImportStar { module: r.var()? as usize, level: r.var()? as usize },
        63 => Op::MakeFunction { code: r.var()? as usize, ndefaults: r.var()? as usize, nkwdefaults: r.var()? as usize, flags: r.var()? as u32, closure: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        64 => Op::CallKw { nargs: r.var()? as usize, nkw: r.var()? as usize, kwnames: r.var()? as usize },
        65 => Op::CallArgs,
        66 => Op::IterToTuple,
        67 => Op::TupleToList,
        68 => Op::TupleToSet,
        69 => Op::ToDict,
        70 => Op::DictMerge,
        71 => Op::ConcatTuples { count: r.var()? as usize },
        72 => Op::Swap,
        73 => Op::Rotate3,
        74 => Op::Unpack { count: r.var()? as usize, star: (if r.u8()? == 0 { None } else { Some(r.var()? as usize) }) },
        75 => Op::MakeClass { code: r.var()? as usize, nbases: r.var()? as usize, name: r.var()? as usize, kwnames: { let n = r.var()?; let mut v = Vec::new(); for _ in 0..n { v.push(r.var()? as usize); } v } },
        76 => Op::ListCompPush,
        77 => Op::GetItem,
        78 => Op::Len,
        79 => Op::SetItem,
        80 => Op::DelItem,
        81 => Op::SetPendingExc,
        82 => Op::Reraise,
        83 => Op::ListAppend(r.var()? as usize),
        84 => Op::ListExtend(r.var()? as usize),
        85 => Op::SetAdd(r.var()? as usize),
        86 => Op::DictSetItem(r.var()? as usize),
        87 => Op::DictUpdate(r.var()? as usize),
        88 => Op::ListToTuple,
        _ => return Err(format!("未知操作码：{}", tag)),
    })
}
