//! Arithmetic that surely overflows and indexing that surely panics, by the numbers that a body itself writes. rustc:
//! `KnownPanicsLint`. Only what is certain counts: code that is not reached for these numbers says nothing. It is an
//! error by default, so it must see no further than rustc's does: see `Kept`.
use super::*;
use crate::fx::denied::found;
use crate::lint::l;
use derust_body::code::{BinOp, By, Code, Const, FnCode, Inst, Op, Operand, Place, Proj, View};

/// An integer type of less than 128 bits.
#[derive(Clone, Copy)]
struct IntType {
    bits: u32,
    is_signed: bool,
}
impl IntType {
    fn fits(self, n: i128) -> bool {
        if self.is_signed {
            (-(1 << (self.bits - 1))..1 << (self.bits - 1)).contains(&n)
        } else {
            (0..1 << self.bits).contains(&n)
        }
    }
    fn cut(self, n: i128) -> i128 {
        let low = n & ((1 << self.bits) - 1);
        if self.is_signed && low >> (self.bits - 1) & 1 != 0 {
            low - (1 << self.bits)
        } else {
            low
        }
    }
}

/// How long the value of a variable is known. rustc: `ConstPropMode`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kept {
    Unwritten,
    /// Written at one place only.
    Always,
    /// To the end of the block that writes it: whatever may panic ends one, as `a + b` does.
    InBlock,
    /// Somebody has a reference to it, if only `println!`.
    Never,
}

struct Follow<'a> {
    g: &'a G,
    code: &'a Code,
    /// By instruction: what it gave.
    results: Vec<Option<i128>>,
    /// By variable: its value now.
    locals: Vec<Option<i128>>,
    kept: Vec<Kept>,
    /// Those that are known until the end of the block.
    in_block: Vec<usize>,
}

impl G {
    pub fn look_at_known_panics(&self, code: &Code, place: &dyn Fn(u32) -> u32) {
        // Without an operation on numbers there is nothing to find.
        let may_panic = |inst: &Inst| {
            inst.op == Op::Bounds
                || inst.op == Op::Un && inst.flags == <Inst>::NEGATE
                || inst.op == Op::Bin && inst.flags <= BinOp::Shr as u8
        };
        if !code.fns.iter().flat_map(|f| &f.insts).any(may_panic) {
            return;
        }
        let mut kept = vec![Kept::Unwritten; code.locals.len()];
        if let Some(own) = code.fns.first() {
            // The caller has written them.
            kept[..own.params as usize].fill(Kept::Always)
        }
        for inst in code.fns.iter().flat_map(|f| &f.insts) {
            let (place, is_lent) = match inst.op {
                Op::Store => (code.places[inst.a as usize], false),
                Op::Join => (code.places[code.joins[inst.a as usize].place.index()], false),
                Op::Borrow => (code.places[inst.a as usize], true),
                _ => continue,
            };
            if is_behind_pointer(code, place) {
                continue;
            }
            let kept = &mut kept[place.local.index()];
            *kept = match *kept {
                _ if is_lent => Kept::Never,
                Kept::Unwritten if place.len == 0 && inst.op == Op::Store => Kept::Always,
                Kept::Never => Kept::Never,
                _ => Kept::InBlock,
            }
        }
        for capture in code.fns.iter().flat_map(|f| &f.captures) {
            let place = code.places[capture.place.index()];
            if capture.by != By::Move && !is_behind_pointer(code, place) {
                kept[place.local.index()] = Kept::Never
            }
        }
        let locals = vec![None; code.locals.len()];
        let mut follow = Follow { g: self, code, results: vec![], locals, kept, in_block: vec![] };
        for f in &code.fns {
            follow.body(f, place)
        }
    }
}
/// `(*a).b`: this reads `a` and says nothing of its value.
fn is_behind_pointer(code: &Code, place: Place) -> bool {
    place.len > 0 && code.projs[place.from as usize] == Proj::Deref
}
impl Follow<'_> {
    fn body(&mut self, f: &FnCode, place: &dyn Fn(u32) -> u32) {
        // As in rustc, whose coroutines are left out.
        if f.coroutine.is_some() {
            return;
        }
        self.results = vec![None; f.insts.len()];
        // What a closure has captured is not known in it.
        self.locals.fill(None);
        let mut labels: Vec<(u32, u32)> = (0..).zip(&f.labels).map(|(n, label)| (label.at, n)).collect();
        labels.sort();
        let mut reached = vec![false; f.labels.len()];
        let whole = [(0, f.insts.len() as u32)];
        let order = if f.order.is_empty() { &whole[..] } else { &f.order[..] };
        let mut is_live = true;
        for i in order.iter().flat_map(|(from, to)| *from..*to) {
            let first = labels.partition_point(|label| label.0 < i);
            let here = labels[first..].iter().take_while(|label| label.0 == i);
            let mut is_label = false;
            for (_, n) in here {
                is_label = true;
                is_live |= reached[*n as usize];
            }
            if is_label {
                self.end_block()
            }
            if !is_live {
                continue;
            }
            let inst = &f.insts[i as usize];
            let value = |follow: &Self| follow.value(Operand::of_bits(inst.a));
            match inst.op {
                Op::Jump => {
                    reached[inst.a as usize] = true;
                    is_live = false
                }
                Op::Exit => {
                    reached[inst.b as usize] = true;
                    is_live = false
                }
                Op::Unless => match value(self) {
                    Some(0) => {
                        reached[inst.b as usize] = true;
                        is_live = false
                    }
                    Some(_) => {}
                    None => reached[inst.b as usize] = true,
                },
                Op::Switch => {
                    let cases = &self.code.cases[inst.b as usize..][..inst.n.into()];
                    let known = value(self);
                    for (n, label) in cases {
                        if known.is_none_or(|known| known == n.cast_signed()) {
                            reached[label.index()] = true;
                            if known.is_some() {
                                is_live = false
                            }
                        }
                    }
                }
                Op::Return | Op::Unreachable => is_live = false,
                Op::Store => {
                    let to = self.code.places[inst.a as usize];
                    let is = self.value(Operand::of_bits(inst.b)).filter(|_| to.len == 0);
                    self.write(to, is)
                }
                Op::Join => {
                    let to = self.code.places[self.code.joins[inst.a as usize].place.index()];
                    self.write(to, None)
                }
                _ => {
                    let at = || place(f.at[i as usize]);
                    self.results[i as usize] = self.result(inst, &at)
                }
            }
            if self.ends_block(inst) {
                self.end_block()
            }
        }
    }
    fn write(&mut self, to: Place, is: Option<i128>) {
        if is_behind_pointer(self.code, to) {
            return;
        }
        let local = to.local.index();
        self.locals[local] = is.filter(|_| self.kept[local] != Kept::Never);
        if is.is_some() && self.kept[local] == Kept::InBlock {
            self.in_block.push(local)
        }
    }
    fn end_block(&mut self) {
        for local in self.in_block.drain(..) {
            self.locals[local] = None
        }
    }
    /// Does a block of rustc's code end with it? Its checks for overflow count as if they were always on.
    fn ends_block(&self, inst: &Inst) -> bool {
        let is_float = || {
            matches!(
                self.g.terms.kind(inst.ty.term()),
                Kind::Primitive(Primitive::F16 | Primitive::F32 | Primitive::F64 | Primitive::F128)
            )
        };
        match inst.op {
            Op::Bin => {
                use BinOp::*;
                [Add, Sub, Mul, Div, Rem, Shl, Shr].iter().any(|op| inst.flags == *op as u8) && !is_float()
            }
            Op::Un => inst.flags == <Inst>::NEGATE && !is_float(),
            Op::Call | Op::Format | Op::Bounds | Op::Drop | Op::Unless | Op::Switch => true,
            _ => false,
        }
    }
    fn result(&self, inst: &Inst, at: &dyn Fn() -> u32) -> Option<i128> {
        let g = self.g;
        let overflows = || {
            found(g, at(), l::arithmetic_overflow, "this arithmetic operation will overflow");
            None
        };
        let panics = || {
            found(g, at(), l::unconditional_panic, "this operation will panic at runtime");
            None
        };
        match inst.op {
            Op::Use => self.value(Operand::of_bits(inst.a)),
            Op::Cast => {
                let to = self.int_type(inst.ty.term())?;
                Some(to.cut(self.value(Operand::of_bits(inst.a))?))
            }
            Op::Un => {
                let (n, ty) = (self.value(Operand::of_bits(inst.a))?, self.int_type(inst.ty.term())?);
                if inst.flags != <Inst>::NEGATE {
                    return None;
                }
                if ty.fits(-n) { Some(-n) } else { overflows() }
            }
            Op::Bin => {
                let [a, b] = [inst.a, inst.b].map(|op| self.value(Operand::of_bits(op)));
                let is = |op: BinOp| inst.flags == op as u8;
                if inst.flags >= BinOp::Eq as u8 {
                    let (a, b) = (a?, b?);
                    return Some(i128::from(match () {
                        _ if is(BinOp::Eq) => a == b,
                        _ if is(BinOp::Ne) => a != b,
                        _ if is(BinOp::Lt) => a < b,
                        _ if is(BinOp::Le) => a <= b,
                        _ if is(BinOp::Gt) => a > b,
                        _ => a >= b,
                    }));
                }
                let ty = self.int_type(inst.ty.term())?;
                if is(BinOp::Shl) || is(BinOp::Shr) {
                    let by = b?;
                    if !(0..ty.bits.into()).contains(&by) {
                        return overflows();
                    }
                    let a = a?;
                    return Some(ty.cut(if is(BinOp::Shl) { a << by } else { a >> by }));
                }
                if is(BinOp::Div) || is(BinOp::Rem) {
                    let b = b?;
                    if b == 0 {
                        return panics();
                    }
                    let a = a?;
                    if !ty.fits(a / b) {
                        return panics();
                    }
                    return Some(if is(BinOp::Div) { a / b } else { a % b });
                }
                let (a, b) = (a?, b?);
                let n = match () {
                    _ if is(BinOp::Add) => a + b,
                    _ if is(BinOp::Sub) => a - b,
                    _ if is(BinOp::Mul) => a.checked_mul(b)?,
                    _ if is(BinOp::BitAnd) => a & b,
                    _ if is(BinOp::BitOr) => a | b,
                    _ => a ^ b,
                };
                if ty.fits(n) { Some(n) } else { overflows() }
            }
            Op::Bounds => {
                let of = self.code.places[inst.a as usize];
                let at = self.value(Operand::of_bits(inst.b))?;
                if of.len != 0 {
                    return None;
                }
                let ty = self.code.locals[of.local.index()].ty;
                let is_array = g.terms.kind(ty.term()) == Kind::Array;
                let ty = is_array
                    .then(|| crate::door::erased::Eraser::new(g).of(ty.term(), &mut |ty| ty).ok())
                    .flatten()?;
                let Tk::Array(_, len) = g.kind(ty) else { return None };
                if len.ty().is_none() && at >= g.count(len).into() {
                    return panics();
                }
                None
            }
            _ => None,
        }
    }
    fn value(&self, of: Operand) -> Option<i128> {
        match of.view() {
            _ if of == Operand::NOTHING => None,
            View::Value(id) => self.results.get(id.index()).copied().flatten(),
            View::Copy(place) | View::Move(place) => {
                let place = self.code.places[place.index()];
                self.locals[place.local.index()].filter(|_| place.len == 0)
            }
            View::Const(c) => {
                let (ty, value) = &self.code.consts[c.index()];
                let is_bool = self.g.terms.kind(ty.term()) == Kind::Primitive(Primitive::Bool);
                match value {
                    Const::Int(n) if is_bool => Some(n.cast_signed()),
                    Const::Int(n) => self.int_type(ty.term()).map(|_| n.cast_signed()),
                    _ => None,
                }
            }
        }
    }
    fn int_type(&self, ty: Term) -> Option<IntType> {
        use Primitive::*;
        if ty.is_local() {
            return None;
        }
        let Kind::Primitive(primitive) = self.g.terms.kind(ty) else { return None };
        let word = self.g.pw * 8;
        let (bits, is_signed) = match primitive {
            I8 => (8, true),
            I16 => (16, true),
            I32 => (32, true),
            I64 => (64, true),
            Isize => (word, true),
            U8 => (8, false),
            U16 => (16, false),
            U32 => (32, false),
            U64 => (64, false),
            Usize => (word, false),
            _ => return None,
        };
        Some(IntType { bits, is_signed })
    }
}
