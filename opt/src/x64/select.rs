//! From values to instructions. Each block is done from its end, so when a value is reached it is known whether anybody still wants
//! it in a register: an address, a comparison or a load that went into those who read it is not made at all.
//!
//! A register holds a value of a small type in its low bits; what is above them, nobody may rely on. Only where the convention
//! says so, at calls, they are set.
use super::{Condition::*, *};
use crate::{
    func::{self, *},
    place::{is_free, Item, Placed},
};
use std::collections::HashMap;

pub fn select(f: &Func, p: &Placed) -> Code {
    let mut s = Selector {
        f,
        p,
        code: Code::default(),
        of: Table::filled(f.values.len(), None),
        load_at: Table::filled(f.values.len(), None),
        at: (f.entry(), 0),
        group: vec![],
    };
    let is_long = |v: &ValueData| v.ty == Type::V256 || matches!(v.def, Def::Pure(Pure::Vector(o, _)) if o.long);
    s.code.is_long = f.values.iter().any(|v| is_long(v.1));
    for (b, items) in p.items.iter() {
        for (n, item) in items.iter().enumerate() {
            if let Item::Step(k) = item {
                let step = &f.blocks[b].steps[*k];
                if let (Effect::Load(..), [v]) = (&step.effect, &step.results[..]) {
                    s.load_at[*v] = Some((b, n));
                }
            }
        }
    }
    s.all()
}
/// A block of the result, before the blocks have their order.
struct Piece {
    instructions: Vec<Instruction>,
    loops: u32,
    next: Vec<Goal>,
    is_cold: bool,
}
struct Selector<'a> {
    f: &'a Func,
    p: &'a Placed,
    code: Code,
    /// The register of each value that somebody wants.
    of: Table<Value, Option<Virtual>>,
    /// For what a load gives: its block and its number among the items there.
    load_at: Table<Value, Option<(Block, usize)>>,
    /// Which item is being done.
    at: (Block, usize),
    /// The instructions for it.
    group: Vec<Instruction>,
}
fn width(t: Type) -> Width {
    match t.bytes() {
        1 => Width::B1,
        2 => Width::B2,
        4 => Width::B4,
        _ => Width::B8,
    }
}
fn class(t: Type) -> Class {
    if !t.is_general() {
        Class::Float
    } else {
        Class::General
    }
}
fn is_wide(t: Type) -> bool {
    t.bytes() == 8
}
/// The same comparison with its sides changed.
fn swapped(c: Condition) -> Condition {
    match c {
        Below => Above,
        Above => Below,
        AboveEqual => BelowEqual,
        BelowEqual => AboveEqual,
        Less => Greater,
        Greater => Less,
        LessEqual => GreaterEqual,
        GreaterEqual => LessEqual,
        Equal | NotEqual | Parity | NoParity => c,
    }
}
pub fn opposite(c: Condition) -> Condition {
    match c {
        Below => AboveEqual,
        AboveEqual => Below,
        Equal => NotEqual,
        NotEqual => Equal,
        BelowEqual => Above,
        Above => BelowEqual,
        Parity => NoParity,
        NoParity => Parity,
        Less => GreaterEqual,
        GreaterEqual => Less,
        LessEqual => Greater,
        Greater => LessEqual,
    }
}

impl Selector<'_> {
    fn all(mut self) -> Code {
        let order = self.p.graph.order.clone();
        let mut number = Table::filled(self.f.blocks.len(), usize::MAX);
        for (n, &b) in order.iter().enumerate() {
            number[b] = n;
        }
        // Ways from one block to another that need a place of their own come behind the blocks.
        let mut pieces: Vec<Option<Piece>> = order.iter().map(|_| None).collect();
        for (n, &b) in order.iter().enumerate().rev() {
            let piece = self.block(b, &number, &mut pieces);
            pieces[n] = Some(piece);
        }
        self.layout(pieces.into_iter().map(|p| p.expect("all are done")).collect())
    }
    fn block(&mut self, b: Block, number: &Table<Block, usize>, pieces: &mut Vec<Option<Piece>>) -> Piece {
        let f = self.f;
        let items = &self.p.items[b];
        let mut groups: Vec<Vec<Instruction>> = vec![];
        self.at = (b, items.len());
        let next = self.end(b, number, pieces);
        groups.push(std::mem::take(&mut self.group));
        for (n, item) in items.iter().enumerate().rev() {
            self.at = (b, n);
            match *item {
                Item::Compute(v) => {
                    if let (Some(to), Def::Pure(p)) = (self.of[v], f.values[v].def) {
                        self.compute(to, v, &p);
                    }
                }
                Item::Step(k) => self.step(&f.blocks[b].steps[k]),
            }
            groups.push(std::mem::take(&mut self.group));
        }
        if b == f.entry() {
            self.enter();
            groups.push(std::mem::take(&mut self.group));
        }
        Piece {
            instructions: groups.into_iter().rev().flatten().collect(),
            loops: self.p.depth[b],
            next,
            is_cold: matches!(f.blocks[b].end, End::Trap(_) | End::Unreachable),
        }
    }
    /// The blocks, by their numbers in `Graph::order`, in the order in which they are to lie.
    fn order(&self, blocks: usize) -> Vec<usize> {
        let g = &self.p.graph;
        let number: HashMap<Block, usize> = g.order.iter().enumerate().map(|(n, b)| (*b, n)).collect();
        let mut order: Vec<usize> = (0..blocks).collect();
        let loops = g.loops();
        for l in &loops {
            // All of it from its head on, and what lay between comes behind.
            let head = order.iter().position(|n| *n == number[&l.head]).expect("all are there");
            let rest = order.split_off(head);
            let (inside, outside): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|n| l.inside[g.order[*n]]);
            order.extend(inside);
            order.extend(outside);
        }
        for l in &loops {
            // Whether it goes on is asked at the end, if it was at the beginning: one jump less in each round.
            let ends = |b: Block| &self.f.blocks[b].end;
            let asks_first = matches!(ends(l.head), End::Branch(_, a, b) if l.inside[a.to] != l.inside[b.to]);
            let asks_last = g.before[l.head]
                .iter()
                .any(|b| l.inside[*b] && matches!(ends(*b), End::Branch(..)));
            if asks_first && !asks_last {
                let head = order.iter().position(|n| *n == number[&l.head]).expect("all are there");
                order[head..head + l.len()].rotate_left(1);
            }
        }
        order
    }
    /// Loops stay together as `Graph::order` has them; what only fails goes to the end.
    fn layout(mut self, pieces: Vec<Piece>) -> Code {
        let mut follows: Vec<Vec<usize>> = vec![vec![]; pieces.len()];
        let blocks = self.p.graph.order.len();
        // A way between two blocks lies behind the one that it comes from.
        for (n, follows) in follows.iter_mut().enumerate().take(blocks) {
            let mut todo = vec![n];
            while let Some(x) = todo.pop() {
                let more = pieces[x].next.iter().copied();
                let more: Vec<usize> = more.filter(|x| *x >= blocks && !follows.contains(x)).collect();
                follows.extend(&more);
                todo.extend(more);
            }
        }
        let blocks = self.order(blocks);
        let all = || {
            blocks
                .iter()
                .flat_map(|n| std::iter::once(*n).chain(follows[*n].iter().copied()))
        };
        let order: Vec<usize> = all()
            .filter(|n| !pieces[*n].is_cold)
            .chain(all().filter(|n| pieces[*n].is_cold))
            .collect();
        let mut place = vec![0; pieces.len()];
        for (n, &x) in order.iter().enumerate() {
            place[x] = n;
        }
        let mut pieces: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
        for x in order {
            let p = pieces[x].take().expect("each comes once");
            let from = self.code.instructions.len();
            self.code.instructions.extend(p.instructions.into_iter().map(|i| match i {
                Instruction::Jump(g) => Instruction::Jump(place[g]),
                Instruction::JumpTo { number, goals } => {
                    Instruction::JumpTo { number, goals: goals.into_iter().map(|g| place[g]).collect() }
                }
                Instruction::Branch { when, yes, no } => Instruction::Branch { when, yes: place[yes], no: place[no] },
                i => i,
            }));
            let next = p.next.iter().map(|n| place[*n]).collect();
            self.code
                .blocks
                .push(Span { from, to: self.code.instructions.len(), next, loops: p.loops });
        }
        self.code
    }

    fn fresh(&mut self, class: Class) -> Virtual {
        self.code.classes.push(class)
    }
    fn general(&mut self) -> Virtual {
        self.fresh(Class::General)
    }
    fn float(&mut self) -> Virtual {
        self.fresh(Class::Float)
    }
    fn emit(&mut self, i: Instruction) {
        self.group.push(i);
    }
    /// The register of `v`, for whom it is written there.
    fn home(&mut self, v: Value) -> Virtual {
        if let Some(r) = self.of[v] {
            return r;
        }
        let r = self.fresh(class(self.f.type_of(v)));
        self.of[v] = Some(r);
        r
    }
    fn pure(&self, v: Value) -> Option<Pure> {
        match self.f.values[v].def {
            Def::Pure(p) => Some(p),
            _ => None,
        }
    }
    /// `v` in a register, to be read only.
    fn get(&mut self, v: Value) -> Virtual {
        match self.pure(v).filter(is_free) {
            Some(p) => {
                let to = self.fresh(class(self.f.type_of(v)));
                self.compute(to, v, &p);
                to
            }
            None => self.home(v),
        }
    }
    /// A copy of `v` that may be changed.
    fn copy(&mut self, v: Value) -> Virtual {
        let from = self.get(v);
        let to = self.fresh(class(self.f.type_of(v)));
        self.emit(Instruction::Move { to, from });
        to
    }
    fn symbol(&mut self, s: Symbol) -> Virtual {
        let to = self.general();
        self.emit(Instruction::Address {
            wide: true,
            to,
            at: Memory { base: Base::Symbol(s), index: None, offset: 0 },
        });
        to
    }
    fn number(&mut self, bits: u64) -> Virtual {
        let to = self.general();
        self.emit(Instruction::Constant { to, bits });
        to
    }
    fn alu(&mut self, op: Alu, wide: bool, to: Virtual, by: Source) {
        self.emit(Instruction::Alu { op, wide, to, by });
    }
    /// A constant that fits into an instruction on that many bits, which extends it by its sign.
    fn small(&self, v: Value) -> Option<i32> {
        let t = self.f.type_of(v);
        let bits = self.f.constant(v).filter(|_| t.is_general())?;
        let shift = 64 - t.bits();
        i32::try_from(((bits << shift) as i64) >> shift).ok()
    }
    /// If a load made `v` for this reader alone, and nothing was written in between: where it is.
    fn loaded(&mut self, v: Value) -> Option<Memory> {
        let (b, n) = self.load_at[v]?;
        if self.p.uses[v] != 1 || self.of[v].is_some() || b != self.at.0 || self.at.1 - n > 32 {
            return None;
        }
        let steps = &self.f.blocks[b].steps;
        let Item::Step(k) = self.p.items[b][n] else { return None };
        for i in &self.p.items[b][n + 1..self.at.1] {
            if let Item::Step(k) = i {
                if !matches!(steps[*k].effect, Effect::Load(..) | Effect::Divide(..)) {
                    return None;
                }
            }
        }
        match steps[k].effect {
            Effect::Load(_, p) => Some(self.memory(p)),
            _ => None,
        }
    }
    /// As the second operand of an instruction on 4 or 8 bytes, or of a comparison on all.
    fn source(&mut self, v: Value) -> Source {
        if let Some(n) = self.small(v) {
            return Source::Constant(n);
        }
        match self.loaded(v) {
            Some(m) => Source::Memory(m),
            None => Source::Value(self.get(v)),
        }
    }
    fn memory(&mut self, p: Place) -> Memory {
        self.address(p.base, p.offset)
    }
    /// `v + offset`, as much of it as fits into one operand.
    fn address(&mut self, v: Value, offset: i32) -> Memory {
        match self.pure(v) {
            Some(Pure::SlotAddress(s, n)) if n.checked_add(offset).is_some() => {
                return Memory { base: Base::Slot(s), index: None, offset: n + offset };
            }
            // The linker of derust knows only the address itself, in a `lea`.
            Some(Pure::SymbolAddress(s, n)) if n.checked_add(offset).is_some() => {
                let base = self.symbol(s);
                return Memory { base: Base::Value(base), index: None, offset: n + offset };
            }
            Some(Pure::Binary(Binary::Add, a, b)) => {
                if let Some(sum) = self.small(b).and_then(|n| n.checked_add(offset)) {
                    return self.address(a, sum);
                }
                if let Some((i, scale)) = self.scaled(b) {
                    return self.indexed(a, i, scale, offset);
                }
                if let Some((i, scale)) = self.scaled(a) {
                    return self.indexed(b, i, scale, offset);
                }
                return self.indexed(a, b, 0, offset);
            }
            _ => {}
        }
        Memory { base: Base::Value(self.get(v)), index: None, offset }
    }
    fn indexed(&mut self, base: Value, index: Value, scale: u8, offset: i32) -> Memory {
        let (mut base, mut index, mut offset) = (base, index, offset);
        if let Some(Pure::Binary(Binary::Add, a, b)) = self.pure(index) {
            let more = self.small(b).and_then(|n| n.checked_mul(1 << scale));
            if let Some(sum) = more.and_then(|n| n.checked_add(offset)) {
                (index, offset) = (a, sum);
            }
        }
        if let Some(Pure::Binary(Binary::Add, a, b)) = self.pure(base) {
            if let Some(sum) = self.small(b).and_then(|n| n.checked_add(offset)) {
                (base, offset) = (a, sum);
            }
        }
        if let Some(Pure::SlotAddress(s, n)) = self.pure(base) {
            if let Some(offset) = n.checked_add(offset) {
                return Memory { base: Base::Slot(s), index: Some((self.get(index), scale)), offset };
            }
        }
        Memory { base: Base::Value(self.get(base)), index: Some((self.get(index), scale)), offset }
    }
    /// `v` as something times 2, 4 or 8.
    fn scaled(&self, v: Value) -> Option<(Value, u8)> {
        match self.pure(v)? {
            Pure::Binary(Binary::Shl, a, n) => {
                let n = self.f.constant(n).filter(|n| (1..=3).contains(n))?;
                Some((a, n as u8))
            }
            _ => None,
        }
    }
    /// Is all above the 32 bits of `v` 0, as the instruction that makes it leaves it?
    fn is_clean(&self, v: Value) -> bool {
        use Binary::*;
        match self.f.values[v].def {
            Def::Pure(Pure::Binary(o, ..)) => {
                matches!(o, Add | Sub | Mul | And | Or | Xor | Shl | ShrUnsigned | ShrSigned)
            }
            _ => self.load_at[v].is_some(),
        }
    }
    /// `v` in a register with nothing, or its sign, above its bits up to 64, or to 32 for a sign.
    fn extended(&mut self, v: Value, signed: Option<Width>) -> Virtual {
        let t = self.f.type_of(v);
        if t == Type::I64 || (t == Type::I32 && signed == Some(Width::B4)) {
            return self.get(v);
        }
        let to = self.general();
        self.extend_to(to, v, signed);
        to
    }
    fn extend_to(&mut self, to: Virtual, v: Value, signed: Option<Width>) {
        let t = self.f.type_of(v);
        if let Some(bits) = self.f.constant(v) {
            let shift = 64 - t.bits();
            let bits = match signed {
                None => bits,
                Some(w) => {
                    (((bits << shift) as i64) >> shift) as u64 & if w == Width::B8 { u64::MAX } else { u32::MAX as u64 }
                }
            };
            return self.emit(Instruction::Constant { to, bits });
        }
        if let Some(at) = self.loaded(v) {
            return self.emit(Instruction::Load { to, at, width: width(t), signed });
        }
        // A load leaves nothing above what it has loaded.
        let is_clean = signed.is_none() && (t == Type::I32 && self.is_clean(v) || self.load_at[v].is_some());
        let from = self.get(v);
        self.emit(if is_clean {
            Instruction::Move { to, from }
        } else {
            Instruction::Extend { to, from, width: width(t), signed }
        });
    }

    /// Sets the flags, and says when `v` is not 0.
    fn flags(&mut self, v: Value) -> Condition {
        use func::Compare as C;
        if let Some(Pure::Compare(c, a, b)) = self.pure(v) {
            let when = match c {
                C::Equal => Equal,
                C::NotEqual => NotEqual,
                C::LessUnsigned => Below,
                C::LessEqualUnsigned => BelowEqual,
                C::LessSigned => Less,
                C::LessEqualSigned => LessEqual,
                C::FloatLess | C::FloatLessEqual => {
                    let double = is_wide(self.f.type_of(a));
                    let (left, right) = (self.get(b), self.get(a));
                    self.emit(Instruction::CompareFloat { double, left, right });
                    return if c == C::FloatLess { Above } else { AboveEqual };
                }
                C::FloatEqual | C::FloatNotEqual => return self.not_zero(v),
            };
            return self.integers(when, a, b);
        }
        self.not_zero(v)
    }
    fn not_zero(&mut self, v: Value) -> Condition {
        let left = self.get(v);
        let width = width(self.f.type_of(v));
        self.emit(Instruction::Test { width, left, right: Source::Value(left) });
        NotEqual
    }
    fn integers(&mut self, when: Condition, a: Value, b: Value) -> Condition {
        let width = width(self.f.type_of(a));
        if self.small(a).is_some() && self.small(b).is_none() {
            return self.integers(swapped(when), b, a);
        }
        if self.f.constant(b) == Some(0) {
            // Are any of these bits set?
            if let (Some(Pure::Binary(Binary::And, x, y)), Equal | NotEqual) = (self.pure(a), when) {
                let left = self.get(x);
                let right = match self.small(y) {
                    Some(n) => Source::Constant(n),
                    None => Source::Value(self.get(y)),
                };
                self.emit(Instruction::Test { width, left, right });
                return when;
            }
            let left = self.get(a);
            self.emit(Instruction::Test { width, left, right: Source::Value(left) });
            return when;
        }
        let left = self.get(a);
        let right = self.source(b);
        self.emit(Instruction::Compare { width, left, right });
        when
    }

    fn compute(&mut self, to: Virtual, v: Value, p: &Pure) {
        let t = self.f.type_of(v);
        match *p {
            Pure::Const(t, 0) if !t.is_general() => self.emit(Instruction::Zero { to }),
            Pure::Const(t, bits) if t.is_float() => {
                let from = self.number(bits);
                self.emit(Instruction::ToFloat { wide: is_wide(t), to, from });
            }
            Pure::Const(_, bits) => self.emit(Instruction::Constant { to, bits }),
            Pure::SlotAddress(s, offset) => self.emit(Instruction::Address {
                wide: true,
                to,
                at: Memory { base: Base::Slot(s), index: None, offset },
            }),
            Pure::ThreadAddress(of) => self.emit(Instruction::ThreadAddress { to, of }),
            Pure::SymbolAddress(s, 0) => self.emit(Instruction::Address {
                wide: true,
                to,
                at: Memory { base: Base::Symbol(s), index: None, offset: 0 },
            }),
            Pure::SymbolAddress(s, offset) => {
                let base = Base::Value(self.symbol(s));
                self.emit(Instruction::Address { wide: true, to, at: Memory { base, index: None, offset } })
            }
            Pure::Unary(o, a) => self.unary(to, t, o, a),
            Pure::Binary(o, a, b) => self.binary(to, t, v, o, a, b),
            Pure::Compare(c @ (func::Compare::FloatEqual | func::Compare::FloatNotEqual), a, b) => {
                let double = is_wide(self.f.type_of(a));
                let mask = self.copy(a);
                let by = self.get(b);
                let equal = c == func::Compare::FloatEqual;
                self.emit(Instruction::MaskFloat { equal, double, to: mask, by });
                self.emit(Instruction::FromFloat { wide: false, to, from: mask });
                self.alu(Alu::And, false, to, Source::Constant(1));
            }
            Pure::Compare(..) => {
                let when = self.flags(v);
                self.emit(Instruction::SetIf { to, when });
            }
            Pure::Select(c, a, b) => self.choose(to, t, c, a, b),
            Pure::Convert(o, t, a) => self.convert(to, t, o, a),
            Pure::Vector(op, [a, b, c]) => self.vector(to, op, a, b.expect("each has one at the end"), c),
        }
    }
    fn vector(&mut self, to: Virtual, op: VectorOp, a: Option<Value>, b: Value, c: Option<Value>) {
        let a = a.map(|v| self.get(v));
        let c = c.map(|v| self.get(v));
        let all = if op.long { Type::V256 } else { Type::V128 };
        let from_memory = !op.reversed && op.digit.is_none() && op.reads_all() && self.f.type_of(b) == all;
        let b = match from_memory.then(|| self.loaded(b)).flatten() {
            Some(m) => Source::Memory(m),
            None => Source::Value(self.get(b)),
        };
        if op.keeps {
            self.emit(Instruction::Move { to, from: c.expect("it is changed") });
        }
        self.emit(Instruction::Vector { op, to, a, b, c });
    }
    fn choose(&mut self, to: Virtual, t: Type, c: Value, a: Value, b: Value) {
        // Both first: making a constant may change the flags.
        let (yes, no) = (self.get(a), self.get(b));
        if t.is_float() {
            let wide = is_wide(t);
            let (from, bits) = (self.general(), self.general());
            self.emit(Instruction::FromFloat { wide, to: from, from: yes });
            self.emit(Instruction::FromFloat { wide, to: bits, from: no });
            let when = self.flags(c);
            self.emit(Instruction::MoveIf { to: bits, from, when });
            return self.emit(Instruction::ToFloat { wide, to, from: bits });
        }
        // Whatever `flags` needs may be made behind this, but nothing of it is `to`.
        let when = self.flags(c);
        self.emit(Instruction::Move { to, from: no });
        self.emit(Instruction::MoveIf { to, from: yes, when });
    }
    fn unary(&mut self, to: Virtual, t: Type, o: Unary, a: Value) {
        let wide = is_wide(t);
        match o {
            Unary::FloatNeg | Unary::FloatAbs => {
                let sign = 1u64 << (t.bits() - 1);
                let (op, bits) = if o == Unary::FloatNeg {
                    (FloatAlu::Xor, sign)
                } else {
                    (FloatAlu::And, sign - 1)
                };
                let from = self.number(bits);
                let by = self.float();
                self.emit(Instruction::ToFloat { wide, to: by, from });
                let a = self.get(a);
                self.emit(Instruction::Float { op, double: wide, to, a, b: Source::Value(by) });
            }
            Unary::Floor | Unary::Ceil | Unary::CutOff | Unary::Nearest => {
                let how = match o {
                    Unary::Floor => 9,
                    Unary::Ceil => 10,
                    Unary::CutOff => 11,
                    _ => 8,
                };
                let from = self.get(a);
                self.emit(Instruction::Round { how, double: wide, to, from });
            }
            Unary::Sqrt => {
                let by = self.get(a);
                self.emit(Instruction::Float { op: FloatAlu::Sqrt, double: wide, to, a: by, b: Source::Value(by) });
            }
            Unary::CountOnes => {
                let from = self.extended(a, None);
                self.emit(Instruction::Count { op: Count::Ones, wide, to, from });
            }
            Unary::LeadingZeros => {
                let from = if t == Type::I32 {
                    self.get(a)
                } else {
                    self.extended(a, None)
                };
                self.emit(Instruction::Count { op: Count::Leading, wide, to, from });
                if t.bits() < 32 {
                    self.alu(Alu::Sub, false, to, Source::Constant(32 - t.bits() as i32));
                }
            }
            Unary::TrailingZeros => {
                let mut from = self.get(a);
                if t.bits() < 32 {
                    // Stops there at the latest.
                    let more = self.general();
                    self.emit(Instruction::Move { to: more, from });
                    self.alu(Alu::Or, false, more, Source::Constant(1 << t.bits()));
                    from = more;
                }
                self.emit(Instruction::Count { op: Count::Trailing, wide, to, from });
            }
            Unary::SwapBytes => {
                let from = self.get(a);
                self.emit(Instruction::Move { to, from });
                if t != Type::I8 {
                    self.emit(Instruction::SwapBytes { wide, to });
                }
                if t == Type::I16 {
                    self.emit(Instruction::ShiftBy { op: Shift::RightUnsigned, width: Width::B4, to, by: 16 });
                }
            }
        }
    }
    fn binary(&mut self, to: Virtual, t: Type, v: Value, o: Binary, a: Value, b: Value) {
        let wide = is_wide(t);
        let two = |s: &mut Self, op| {
            // What is loaded goes second, if it may.
            let (a, b) = if o.commutes() && s.load_at[a].is_some() && s.load_at[b].is_none() && s.small(b).is_none() {
                (b, a)
            } else {
                (a, b)
            };
            let from = s.get(a);
            let by = if t.bytes() >= 4 || s.small(b).is_some() {
                s.source(b)
            } else {
                Source::Value(s.get(b))
            };
            s.emit(Instruction::Move { to, from });
            s.alu(op, wide, to, by);
        };
        match o {
            Binary::Add => {
                let is_sum = |v| matches!(self.pure(v), Some(Pure::Binary(Binary::Add, ..)));
                if t == Type::I64 && (self.scaled(a).is_some() || self.scaled(b).is_some() || is_sum(a)) {
                    let at = self.address(v, 0);
                    return self.emit(Instruction::Address { wide: true, to, at });
                }
                two(self, Alu::Add);
            }
            Binary::Sub if self.f.constant(a) == Some(0) => {
                let from = self.get(b);
                self.emit(Instruction::Move { to, from });
                self.emit(Instruction::Negate { wide, to });
            }
            Binary::Sub => two(self, Alu::Sub),
            // What cuts off all above some width.
            Binary::And if t.bytes() >= 4 && matches!(self.f.constant(b), Some(0xff | 0xffff | 0xffff_ffff)) => {
                let from = self.get(a);
                let width = match self.f.constant(b) {
                    Some(0xff) => Width::B1,
                    Some(0xffff) => Width::B2,
                    _ => Width::B4,
                };
                self.emit(Instruction::Extend { to, from, width, signed: None });
            }
            Binary::And => two(self, Alu::And),
            Binary::Or => two(self, Alu::Or),
            Binary::Xor => two(self, Alu::Xor),
            Binary::Mul
                if matches!(self.f.constant(b), Some(3 | 5 | 9)) && t.bytes() >= 4 && self.load_at[a].is_none() =>
            {
                let scale = self.f.constant(b).map_or(0, |n| (n - 1).trailing_zeros() as u8);
                let base = self.get(a);
                let at = Memory { base: Base::Value(base), index: Some((base, scale)), offset: 0 };
                self.emit(Instruction::Address { wide, to, at });
            }
            Binary::Mul => {
                let from = self.get(a);
                let by = if t.bytes() >= 4 || self.small(b).is_some() {
                    self.source(b)
                } else {
                    Source::Value(self.get(b))
                };
                self.emit(Instruction::Move { to, from });
                self.emit(Instruction::Multiply { wide, to, by });
            }
            Binary::Shl | Binary::ShrUnsigned | Binary::ShrSigned | Binary::RotateRight => self.shift(to, t, o, a, b),
            Binary::MulHighUnsigned if t.bytes() >= 4 => {
                let (left, by) = (self.get(a), self.get(b));
                self.emit(Instruction::MultiplyHigh { wide, to, left, by });
            }
            Binary::MulHighUnsigned => {
                let (left, by) = (self.extended(a, None), self.extended(b, None));
                self.emit(Instruction::Move { to, from: left });
                self.emit(Instruction::Multiply { wide: false, to, by: Source::Value(by) });
                self.emit(Instruction::ShiftBy { op: Shift::RightUnsigned, width: Width::B4, to, by: t.bits() as u8 });
            }
            Binary::FloatAdd | Binary::FloatSub | Binary::FloatMul | Binary::FloatDiv => {
                let op = match o {
                    Binary::FloatAdd => FloatAlu::Add,
                    Binary::FloatSub => FloatAlu::Sub,
                    Binary::FloatMul => FloatAlu::Mul,
                    _ => FloatAlu::Div,
                };
                let commutes = matches!(op, FloatAlu::Add | FloatAlu::Mul);
                let is_loaded = |s: &Self, v| s.load_at[v].is_some();
                let (a, b) = if commutes && is_loaded(self, a) && !is_loaded(self, b) {
                    (b, a)
                } else {
                    (a, b)
                };
                let a = self.get(a);
                let b = match self.loaded(b) {
                    Some(m) => Source::Memory(m),
                    None => Source::Value(self.get(b)),
                };
                self.emit(Instruction::Float { op, double: wide, to, a, b });
            }
        }
    }
    fn shift(&mut self, to: Virtual, t: Type, o: Binary, a: Value, b: Value) {
        // To the left, what is above does no harm.
        let (op, width) = match o {
            Binary::Shl => (Shift::Left, if is_wide(t) { Width::B8 } else { Width::B4 }),
            Binary::ShrUnsigned => (Shift::RightUnsigned, width(t)),
            Binary::ShrSigned => (Shift::RightSigned, width(t)),
            _ => (Shift::RotateRight, width(t)),
        };
        if let Some(n) = self.f.constant(b) {
            let from = self.get(a);
            let by = (n & (t.bits() as u64 - 1)) as u8;
            if op == Shift::RotateRight && t.bits() >= 32 {
                return self.emit(Instruction::RotateFrom { wide: is_wide(t), to, from, by });
            }
            self.emit(Instruction::Move { to, from });
            return self.emit(Instruction::ShiftBy { op, width, to, by });
        }
        // The processor takes only as many bits of it as there are.
        let b = match self.pure(b) {
            Some(Pure::Binary(Binary::And, x, mask)) if t.bits() >= 32 => {
                let most = t.bits() as u64 - 1;
                if self.f.constant(mask).is_some_and(|m| m & most == most) {
                    x
                } else {
                    b
                }
            }
            _ => b,
        };
        let mut by = self.get(b);
        if t.bits() >= 32 && op != Shift::RotateRight {
            let from = self.get(a);
            return self.emit(Instruction::ShiftFrom { op, wide: is_wide(t), to, from, by });
        }
        if t.bits() < 32 {
            // The processor takes 5 bits of it.
            let less = self.general();
            self.emit(Instruction::Move { to: less, from: by });
            self.alu(Alu::And, false, less, Source::Constant(t.bits() as i32 - 1));
            by = less;
        }
        let from = self.get(a);
        self.emit(Instruction::Move { to, from });
        self.emit(Instruction::ShiftVariable { op, width, to, by });
    }
    fn convert(&mut self, to: Virtual, t: Type, o: Convert, a: Value) {
        let from_type = self.f.type_of(a);
        match o {
            Convert::Truncate => {
                let from = self.get(a);
                self.emit(Instruction::Move { to, from });
            }
            Convert::Low | Convert::Widen => {
                let from = self.get(a);
                self.emit(Instruction::Move { to, from });
            }
            Convert::ZeroExtend => self.extend_to(to, a, None),
            Convert::SignExtend => self.extend_to(to, a, Some(if t == Type::I64 { Width::B8 } else { Width::B4 })),
            Convert::Bits => {
                let from = self.get(a);
                let wide = is_wide(t);
                self.emit(match (from_type.is_float(), t.is_float()) {
                    (false, true) => Instruction::ToFloat { wide, to, from },
                    (true, false) => Instruction::FromFloat { wide, to, from },
                    _ => Instruction::Move { to, from },
                });
            }
            Convert::FloatToFloat => {
                let from = self.get(a);
                self.emit(match (from_type, t) {
                    (Type::F32, Type::F64) => Instruction::ConvertFloat { to_double: true, to, from },
                    (Type::F64, Type::F32) => Instruction::ConvertFloat { to_double: false, to, from },
                    _ => Instruction::Move { to, from },
                });
            }
            Convert::SignedToFloat => {
                let from = self.extended(a, Some(if is_wide(from_type) { Width::B8 } else { Width::B4 }));
                self.emit(Instruction::ConvertToFloat { double: is_wide(t), wide: is_wide(from_type), to, from });
            }
            Convert::UnsignedToFloat => self.unsigned_to_float(to, t, a),
            Convert::FloatToSigned | Convert::FloatToUnsigned => {
                self.float_to_integer(to, t, o == Convert::FloatToSigned, a)
            }
        }
    }
    fn unsigned_to_float(&mut self, to: Virtual, t: Type, a: Value) {
        let double = is_wide(t);
        let from = self.extended(a, None);
        if self.f.type_of(a) != Type::I64 {
            return self.emit(Instruction::ConvertToFloat { double, wide: true, to, from });
        }
        // Of one that is too large for a signed number, half, with the last bit kept so that it rounds the same, and that twice.
        let (half, last) = (self.general(), self.general());
        self.emit(Instruction::Move { to: half, from });
        self.emit(Instruction::ShiftBy { op: Shift::RightUnsigned, width: Width::B8, to: half, by: 1 });
        self.emit(Instruction::Move { to: last, from });
        self.alu(Alu::And, false, last, Source::Constant(1));
        self.alu(Alu::Or, true, half, Source::Value(last));
        let (large, small) = (self.float(), self.float());
        self.emit(Instruction::ConvertToFloat { double, wide: true, to: large, from: half });
        let b = Source::Value(large);
        let twice = self.float();
        self.emit(Instruction::Float { op: FloatAlu::Add, double, to: twice, a: large, b });
        self.emit(Instruction::ConvertToFloat { double, wide: true, to: small, from });
        let (yes, bits) = (self.general(), self.general());
        self.emit(Instruction::FromFloat { wide: double, to: yes, from: twice });
        self.emit(Instruction::FromFloat { wide: double, to: bits, from: small });
        self.emit(Instruction::Test { width: Width::B8, left: from, right: Source::Value(from) });
        self.emit(Instruction::MoveIf { to: bits, from: yes, when: Less });
        self.emit(Instruction::ToFloat { wide: double, to, from: bits });
    }
    /// The float 2 to the `n`.
    fn power(&mut self, double: bool, n: u64) -> Virtual {
        let from = self.number(if double { (1023 + n) << 52 } else { (127 + n) << 23 });
        let to = self.float();
        self.emit(Instruction::ToFloat { wide: double, to, from });
        to
    }
    fn float_to_integer(&mut self, to: Virtual, t: Type, signed: bool, a: Value) {
        let double = is_wide(self.f.type_of(a));
        let x = self.get(a);
        let zero = self.number(0);
        if !signed && t == Type::I64 {
            // As a signed number, or if it is too large for that, what it has more than 2^63.
            let (limit, end) = (self.power(double, 63), self.power(double, 64));
            let (less, high, sign) = (self.float(), self.general(), self.general());
            self.emit(Instruction::Float { op: FloatAlu::Sub, double, to: less, a: x, b: Source::Value(limit) });
            self.emit(Instruction::ConvertFromFloat { double, wide: true, to: high, from: less });
            self.emit(Instruction::ConvertFromFloat { double, wide: true, to, from: x });
            self.emit(Instruction::Move { to: sign, from: to });
            self.emit(Instruction::ShiftBy { op: Shift::RightSigned, width: Width::B8, to: sign, by: 63 });
            self.alu(Alu::And, true, high, Source::Value(sign));
            self.alu(Alu::Or, true, to, Source::Value(high));
            let (most, nothing) = (self.number(u64::MAX), self.float());
            self.emit(Instruction::ToFloat { wide: double, to: nothing, from: zero });
            self.emit(Instruction::CompareFloat { double, left: x, right: end });
            self.emit(Instruction::MoveIf { to, from: most, when: AboveEqual });
            // Below 0, or no number at all. That one has just become the largest, too.
            self.emit(Instruction::CompareFloat { double, left: x, right: nothing });
            return self.emit(Instruction::MoveIf { to, from: zero, when: Below });
        }
        // Into a signed number that has room for all of the type, and from there into its limits.
        let wide = t == Type::I64 || (t == Type::I32 && !signed);
        let bits = if wide { 64 } else { 32 };
        let limit = self.power(double, bits - 1);
        let most = self.number(u64::MAX >> (65 - bits));
        self.emit(Instruction::ConvertFromFloat { double, wide, to, from: x });
        // What is too small has become the smallest already.
        self.emit(Instruction::CompareFloat { double, left: x, right: limit });
        self.emit(Instruction::MoveIf { to, from: most, when: AboveEqual });
        self.emit(Instruction::CompareFloat { double, left: x, right: x });
        self.emit(Instruction::MoveIf { to, from: zero, when: Parity });
        if signed && t.bits() as u64 == bits {
            return;
        }
        let (least, most) = if signed {
            (-1i64 << (t.bits() - 1), (t.mask() >> 1) as i64)
        } else {
            (0, t.mask() as i64)
        };
        for (n, when) in [(least, Less), (most, Greater)] {
            let from = self.number(if wide { n as u64 } else { n as u32 as u64 });
            let width = if wide { Width::B8 } else { Width::B4 };
            self.emit(Instruction::Compare { width, left: to, right: Source::Value(from) });
            self.emit(Instruction::MoveIf { to, from, when });
        }
    }

    fn step(&mut self, s: &Step) {
        match &s.effect {
            Effect::Load(t, p) => {
                let Some(to) = self.of[s.results[0]] else { return };
                let at = self.memory(*p);
                self.load(to, at, *t);
            }
            Effect::Store(p, v) => {
                let at = self.memory(*p);
                self.store(at, *v);
            }
            Effect::Copy { to, from, bytes } => self.copy_bytes(*to, *from, *bytes),
            Effect::Divide(o, a, b) => {
                let Some(to) = self.of[s.results[0]] else { return };
                let t = self.f.type_of(*a);
                let signed = matches!(o, Division::Signed | Division::RemSigned);
                let rest = matches!(o, Division::RemUnsigned | Division::RemSigned);
                let more = if t.bytes() >= 4 {
                    None
                } else {
                    Some(signed.then_some(Width::B4))
                };
                let mut operand = |v| match more {
                    None => self.get(v),
                    Some(signed) => self.extended(v, signed),
                };
                let (left, by) = (operand(*a), operand(*b));
                self.emit(Instruction::Divide { wide: is_wide(t), signed, to, rest, left, by });
            }
            Effect::Hide(_) => {}
            Effect::Atomic(t, p, o) => self.atomic(*t, *p, o, &s.results),
            Effect::Call { callee, arguments, room, note, .. } => {
                self.call(callee, arguments, *room, &s.results, *note)
            }
        }
    }
    fn atomic(&mut self, t: Type, p: Place, o: &Atomic, results: &[Value]) {
        let to = results.first().and_then(|v| self.of[*v]);
        let to = to.unwrap_or_else(|| self.general());
        let at = self.memory(p);
        let width = width(t);
        match *o {
            Atomic::Load => self.load(to, at, t),
            Atomic::Store(v) | Atomic::Swap(v) | Atomic::Add(v) => {
                let from = self.get(v);
                self.emit(Instruction::Move { to, from });
                self.emit(Instruction::Swap { add: matches!(o, Atomic::Add(_)), width, to, at });
            }
            Atomic::Exchange(old, new) => {
                let (old, new) = (self.get(old), self.get(new));
                self.emit(Instruction::Exchange { width, to, old, new, at });
            }
        }
    }
    fn load(&mut self, to: Virtual, at: Memory, t: Type) {
        self.emit(match t {
            Type::F32 => Instruction::LoadFloat { to, at, real: Real::Single },
            Type::F64 => Instruction::LoadFloat { to, at, real: Real::Double },
            Type::V128 => Instruction::LoadFloat { to, at, real: Real::Whole },
            Type::V256 => Instruction::LoadFloat { to, at, real: Real::Long },
            _ => Instruction::Load { to, at, width: width(t), signed: None },
        });
    }
    fn store(&mut self, at: Memory, v: Value) {
        let t = self.f.type_of(v);
        let bits = self.f.constant(v).filter(|_| !t.is_vector()).and_then(|bits| {
            let shift = 64 - t.bits();
            i32::try_from(((bits << shift) as i64) >> shift).ok()
        });
        if let Some(value) = bits {
            return self.emit(Instruction::StoreConstant { at, value, width: width(t) });
        }
        let from = self.get(v);
        self.emit(match t {
            Type::F32 => Instruction::StoreFloat { at, from, real: Real::Single },
            Type::F64 => Instruction::StoreFloat { at, from, real: Real::Double },
            Type::V128 => Instruction::StoreFloat { at, from, real: Real::Whole },
            Type::V256 => Instruction::StoreFloat { at, from, real: Real::Long },
            _ => Instruction::Store { at, from, width: width(t) },
        });
    }
    fn copy_bytes(&mut self, to: Place, from: Place, bytes: u32) {
        let (to, from) = (self.memory(to), self.memory(from));
        if bytes > 256 || [to.offset, from.offset].iter().any(|o| o.checked_add(bytes as i32).is_none()) {
            let (d, s) = (self.general(), self.general());
            self.emit(Instruction::Address { wide: true, to: d, at: to });
            self.emit(Instruction::Address { wide: true, to: s, at: from });
            let count = self.number(bytes as u64);
            return self.emit(Instruction::CopyMany { to: d, from: s, count });
        }
        let mut done = 0;
        while done < bytes {
            // Up to 32 bytes were most likely just written in smaller pieces: a read across two of them would wait.
            let n = 1 << (bytes - done).min(if bytes > 32 { 16 } else { 8 }).ilog2();
            let at = |m: Memory| Memory { offset: m.offset + done as i32, ..m };
            if n == 16 {
                let x = self.float();
                self.emit(Instruction::LoadFloat { to: x, at: at(from), real: Real::Whole });
                self.emit(Instruction::StoreFloat { at: at(to), from: x, real: Real::Whole });
            } else {
                let x = self.general();
                let width = [Width::B1, Width::B2, Width::B4, Width::B8][(n as u32).ilog2() as usize];
                self.emit(Instruction::Load { to: x, at: at(from), width, signed: None });
                self.emit(Instruction::Store { at: at(to), from: x, width });
            }
            done += n;
        }
    }
    /// `v` as the convention wants it in a general register: 8 and 16 bits with their sign up to 32, and nothing above 32.
    fn passed(&mut self, v: Value) -> Virtual {
        match self.f.type_of(v) {
            Type::I8 | Type::I16 => self.extended(v, Some(Width::B4)),
            Type::I32 => self.extended(v, None),
            Type::I64 => self.get(v),
            t => {
                let from = self.get(v);
                let to = self.general();
                self.emit(Instruction::FromFloat { wide: is_wide(t), to, from });
                to
            }
        }
    }
    /// Results as they come: where each is, and what is to be done behind the instruction that gives them.
    fn received(&mut self, l: &[Value]) -> (Vec<Virtual>, Vec<Instruction>) {
        let mut then = vec![];
        let places = l
            .iter()
            .map(|&v| {
                let t = self.f.type_of(v);
                match self.of[v] {
                    Some(to) if t.is_float() => {
                        let from = self.general();
                        then.push(Instruction::ToFloat { wide: is_wide(t), to, from });
                        from
                    }
                    Some(to) => to,
                    None => self.general(),
                }
            })
            .collect();
        (places, then)
    }
    fn call(
        &mut self,
        callee: &Callee,
        arguments: &[Value],
        room: Option<Value>,
        results: &[Value],
        note: Option<Note>,
    ) {
        let (made, then) = self.received(results);
        let mut given: Vec<Virtual> = arguments.iter().map(|v| self.passed(*v)).collect();
        for (n, from) in given.split_off(given.len().min(ARGUMENTS.len())).into_iter().enumerate() {
            let at = Memory { base: Base::Outgoing(n as u32), index: None, offset: 0 };
            self.emit(Instruction::Store { at, from, width: Width::B8 });
            self.code.outgoing = self.code.outgoing.max(8 * (n as u32 + 1));
        }
        let target = match callee {
            Callee::Symbol(s) => Target::Symbol(*s),
            Callee::Address(v) => Target::Value(self.get(*v)),
        };
        let room = room.map(|v| self.get(v));
        self.emit(Instruction::Call { target, arguments: given, room, results: made, note });
        self.group.extend(then);
    }
    fn enter(&mut self) {
        let mut l = &self.f.blocks[self.f.entry()].parameters[..];
        let mut room = None;
        if self.f.has_room {
            let (last, rest) = l.split_last().expect("the last parameter is the room");
            room = Some(self.home(*last));
            l = rest;
        }
        let (first, rest) = l.split_at(l.len().min(ARGUMENTS.len()));
        let (arguments, then) = self.received(first);
        self.emit(Instruction::Enter { arguments, room });
        self.group.extend(then);
        for (n, &v) in rest.iter().enumerate() {
            if let Some(to) = self.of[v] {
                let at = Memory { base: Base::Incoming(n as u32), index: None, offset: 0 };
                self.load(to, at, self.f.type_of(v));
            }
        }
    }

    fn end(&mut self, b: Block, number: &Table<Block, usize>, pieces: &mut Vec<Option<Piece>>) -> Vec<Goal> {
        let f = self.f;
        match &f.blocks[b].end {
            End::Jump(e) => {
                self.pass(e);
                self.emit(Instruction::Jump(number[e.to]));
                vec![number[e.to]]
            }
            End::Branch(v, yes, no) => {
                let goals = [yes, no].map(|e| self.way(b, e, number, pieces));
                let when = self.flags(*v);
                self.emit(Instruction::Branch { when, yes: goals[0], no: goals[1] });
                goals.to_vec()
            }
            End::Switch(v, l, rest) => {
                // The same way for all numbers that go the same.
                let mut ways: Vec<(&Edge, Goal)> = vec![];
                let mut goal_of = |s: &mut Self, e| match ways.iter().find(|w| w.0 == e) {
                    Some(w) => w.1,
                    None => {
                        let goal = s.way(b, e, number, pieces);
                        ways.push((e, goal));
                        goal
                    }
                };
                let goals: Vec<Goal> = l.iter().map(|e| goal_of(self, e)).collect();
                // That for all others is reached from here, and not by the table: moves of registers on it are other ones.
                let rest = self.way(b, rest, number, pieces);
                let from = self.get(*v);
                let group = std::mem::take(&mut self.group);
                let to = self.general();
                self.emit(Instruction::Move { to, from });
                self.emit(Instruction::JumpTo { number: to, goals: goals.clone() });
                let instructions = std::mem::replace(&mut self.group, group);
                let mut next = goals;
                next.sort();
                next.dedup();
                pieces.push(Some(Piece { instructions, loops: self.p.depth[b], next, is_cold: false }));
                let table = pieces.len() - 1;
                let right = Source::Constant(l.len() as i32);
                self.emit(Instruction::Compare { width: Width::B8, left: from, right });
                self.emit(Instruction::Branch { when: AboveEqual, yes: rest, no: table });
                vec![rest, table]
            }
            End::Return(l) => {
                let results = l.iter().map(|v| self.passed(*v)).collect();
                self.emit(Instruction::Return { results });
                vec![]
            }
            End::Trap(t) => {
                self.emit(Instruction::Trap(*t));
                vec![]
            }
            End::Unreachable => {
                self.emit(Instruction::Unreachable);
                vec![]
            }
        }
    }
    /// Where the way `e` from `b` begins: at its goal, or at a piece of its own, if something is to be done on it.
    fn way(&mut self, b: Block, e: &Edge, number: &Table<Block, usize>, pieces: &mut Vec<Option<Piece>>) -> Goal {
        if e.arguments.is_empty() && self.p.graph.before[e.to].len() == 1 {
            return number[e.to];
        }
        let group = std::mem::take(&mut self.group);
        self.pass(e);
        self.emit(Instruction::Jump(number[e.to]));
        let instructions = std::mem::replace(&mut self.group, group);
        let loops = self.p.depth[b].min(self.p.depth[e.to]);
        pieces.push(Some(Piece { instructions, loops, next: vec![number[e.to]], is_cold: false }));
        pieces.len() - 1
    }
    /// Gives the parameters of a block their values, all at once.
    fn pass(&mut self, e: &Edge) {
        let parameters = &self.f.blocks[e.to].parameters;
        let mut left: Vec<(Virtual, Virtual)> = vec![];
        let mut constants = vec![];
        for (&p, &a) in parameters.iter().zip(&e.arguments) {
            // One that nobody has asked for yet may still be wanted further up, around a loop.
            let to = self.home(p);
            match self.pure(a).filter(is_free) {
                Some(pure) => constants.push((to, a, pure)),
                None => left.push((to, self.home(a))),
            }
        }
        left.retain(|m| m.0 != m.1);
        while !left.is_empty() {
            match left.iter().position(|m| left.iter().all(|o| o.1 != m.0)) {
                Some(n) => {
                    let (to, from) = left.remove(n);
                    self.emit(Instruction::Move { to, from });
                }
                None => {
                    let from = left[0].1;
                    let to = self.fresh(self.code.classes[from]);
                    self.emit(Instruction::Move { to, from });
                    left.iter_mut().filter(|m| m.1 == from).for_each(|m| m.1 = to);
                }
            }
        }
        for (to, v, p) in constants {
            self.compute(to, v, &p);
        }
    }
}
