//! Arithmetic that surely overflows and indexing that surely panics, by the numbers that a body itself writes. rustc:
//! `KnownPanicsLint`. Only what is certain counts: code that is not reached for these numbers says nothing.
use super::*;
use crate::fx::denied::found;
use crate::lint::l;
use derust_body::code::{BinOp, Borrow, Code, Const, FnCode, Inst, Op, Operand, View};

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

struct Follow<'a> {
    g: &'a G,
    code: &'a Code,
    /// By instruction: what it gave.
    results: Vec<Option<i128>>,
    /// By variable: its value now.
    locals: Vec<Option<i128>>,
    /// How often each is written; one that is lent for changes counts as written often.
    writes: Vec<u32>,
}

impl G {
    pub fn look_at_known_panics(&self, code: &Code, place: &dyn Fn(u32) -> u32) {
        // Without an operation on numbers there is nothing to find.
        let may_panic = |inst: &Inst| {
            inst.op == Op::Bounds || inst.op == Op::Un && inst.flags == Inst::NEGATE || inst.op == Op::Bin && inst.flags <= BinOp::Shr as u8
        };
        if !code.fns.iter().flat_map(|f| &f.insts).any(may_panic) {
            return;
        }
        let mut writes = vec![0u32; code.locals.len()];
        for inst in code.fns.iter().flat_map(|f| &f.insts) {
            let to = match inst.op {
                Op::Store => code.places[inst.a as usize],
                Op::Join => code.places[code.joins[inst.a as usize].place.index()],
                Op::Borrow if Borrow::of_byte(inst.flags) != Some(Borrow::Shared) => {
                    let place = code.places[inst.a as usize];
                    writes[place.local.index()] += 2;
                    continue;
                }
                _ => continue,
            };
            writes[to.local.index()] += if to.len == 0 && inst.op == Op::Store { 1 } else { 2 }
        }
        for capture in code.fns.iter().flat_map(|f| &f.captures) {
            // A closure may change it, whenever that runs.
            if capture.by != derust_body::code::By::Ref {
                writes[code.places[capture.place.index()].local.index()] += 2
            }
        }
        let mut follow = Follow { g: self, code, results: vec![], locals: vec![None; code.locals.len()], writes };
        for f in &code.fns {
            follow.body(f, place)
        }
    }
}
impl Follow<'_> {
    fn body(&mut self, f: &FnCode, place: &dyn Fn(u32) -> u32) {
        self.results = vec![None; f.insts.len()];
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
                // Somebody may come from below.
                for (value, writes) in self.locals.iter_mut().zip(&self.writes) {
                    if *writes > 1 {
                        *value = None
                    }
                }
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
                    self.locals[to.local.index()] = is
                }
                Op::Join => {
                    let to = self.code.places[self.code.joins[inst.a as usize].place.index()];
                    self.locals[to.local.index()] = None
                }
                _ => {
                    let at = || place(f.at[i as usize]);
                    self.results[i as usize] = self.result(inst, &at)
                }
            }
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
                let to = self.int_type(inst.ty)?;
                Some(to.cut(self.value(Operand::of_bits(inst.a))?))
            }
            Op::Un => {
                let (n, ty) = (self.value(Operand::of_bits(inst.a))?, self.int_type(inst.ty)?);
                if inst.flags != Inst::NEGATE {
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
                let ty = self.int_type(inst.ty)?;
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
                let is_array = !ty.is_local() && g.answers().terms.kind(ty) == Kind::Array;
                let ty = is_array.then(|| types::Types::new(g, &[]).of(ty, &mut |ty| ty).ok()).flatten()?;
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
                let is_bool = !ty.is_local() && self.g.answers().terms.kind(*ty) == Kind::Primitive(Primitive::Bool);
                match value {
                    Const::Int(n) if is_bool => Some(n.cast_signed()),
                    Const::Int(n) => self.int_type(*ty).map(|_| n.cast_signed()),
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
        let Kind::Primitive(primitive) = self.g.answers().terms.kind(ty) else { return None };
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
