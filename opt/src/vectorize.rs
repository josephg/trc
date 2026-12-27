//! Loops of one block that do the same with one element after the other: several at once, in vectors. What is left, at least one round,
//! the old loop does, so nothing changes for whoever comes behind it.
//!
//! Each number of the old loop becomes a register with one lane for each of the rounds that are done together. The widest type
//! in the loop decides how many these are; a narrower one leaves the rest of its register empty.
use crate::map::{HashMap, HashSet};
use crate::{
    func::*,
    graph::Graph,
    known::{Memory, Root},
    values::{make, simplify},
};

/// So many such groups of rounds are done in one, if there are few values.
const GROUPS: u32 = 4;
const FEW: usize = 8;
/// More than these are asked for at most, whether two places have something in common.
const QUESTIONS: usize = 4;

/// Changes all loops for which that works.
pub fn vectorize(old: &Func) -> Func {
    let mut f = old.clone();
    let g = Graph::of(&f);
    let mut changed = false;
    for l in g.loops().iter().filter(|l| l.len() == 1) {
        if let Some(plan) = Plan::of(&f, &g, l.head) {
            changed |= plan.write(&mut f).is_some();
        }
    }
    if changed {
        simplify(&f)
    } else {
        f
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Reduction {
    Add,
    And,
    Or,
    Xor,
    /// The larger of two, or the smaller one.
    Extreme {
        is_largest: bool,
        is_signed: bool,
    },
}
impl Reduction {
    fn of(o: Binary) -> Option<Reduction> {
        Some(match o {
            Binary::Add => Reduction::Add,
            Binary::And => Reduction::And,
            Binary::Or => Reduction::Or,
            Binary::Xor => Reduction::Xor,
            _ => return None,
        })
    }
    /// What puts two parts together, but for `Extreme`.
    fn binary(self) -> Option<Binary> {
        Some(match self {
            Reduction::Add => Binary::Add,
            Reduction::And => Binary::And,
            Reduction::Or => Binary::Or,
            Reduction::Xor => Binary::Xor,
            Reduction::Extreme { .. } => return None,
        })
    }
    /// Is `v` the larger or smaller one of `p` and something else, and of what?
    fn extreme(f: &Func, v: Value, p: Value) -> Option<(Reduction, Value)> {
        let Def::Pure(Pure::Select(q, a, b)) = f.values[v].def else {
            return None;
        };
        let Def::Pure(Pure::Compare(o, c, d)) = f.values[q].def else {
            return None;
        };
        let x = match (a == p, b == p) {
            (true, false) => b,
            (false, true) => a,
            _ => return None,
        };
        if (c, d) != (a, b) && (c, d) != (b, a) {
            return None;
        }
        let is_signed = match o {
            Compare::LessSigned | Compare::LessEqualSigned => true,
            // Of 8 bytes there is no question without signs.
            Compare::LessUnsigned | Compare::LessEqualUnsigned if f.type_of(p) == Type::I32 => false,
            _ => return None,
        };
        // `c < d` picks `a`.
        Some((Reduction::Extreme { is_largest: c == b, is_signed }, x))
    }
}
/// What a parameter of the loop is.
#[derive(Clone, Copy, Debug)]
enum Role {
    /// So much more in each round.
    Steps(i64),
    /// Collects this, only if that is so.
    Collects(Reduction, Value, Option<Value>),
}
struct Plan {
    block: Block,
    from: Block,
    start: Vec<Value>,
    roles: Vec<Role>,
    /// The parameter that says when it ends, what it is compared with, and how many rounds less there are than their distance.
    counter: usize,
    end: Value,
    less: i64,
    /// Lanes.
    lanes: u32,
    groups: u32,
    /// Places written, and others that these may not have anything in common with, with the bytes of one element.
    apart: Vec<((Place, u32), (Place, u32))>,
}
impl Plan {
    fn of(f: &Func, g: &Graph, block: Block) -> Option<Plan> {
        let before: Vec<Block> = g.before[block].iter().copied().filter(|b| *b != block).collect();
        let [from] = before[..] else { return None };
        if g.before[block].len() != 2 {
            return None;
        }
        let data = &f.blocks[block];
        let End::Branch(c, yes, no) = &data.end else {
            return None;
        };
        let (back, goes_on) = if yes.to == block { (yes, true) } else { (no, false) };
        let start = f.blocks[from].end.edges().find(|e| e.to == block)?.arguments.clone();
        let is_own = |v: Value| depends(f, v, block);
        // Variables.
        let mut roles = vec![];
        let mut collected = HashSet::default();
        for (&p, &next) in data.parameters.iter().zip(&back.arguments) {
            let sum = |v: Value| match f.values[v].def {
                Def::Pure(Pure::Binary(o, a, b)) if a == p || b == p => Some((o, if a == p { b } else { a })),
                _ => None,
            };
            let t = f.type_of(p);
            let step = sum(next).filter(|(o, _)| *o == Binary::Add).and_then(|(_, by)| f.constant(by));
            if next == p {
                roles.push(Role::Steps(0));
            } else if let (Some(by), Type::I64) = (step, t) {
                roles.push(Role::Steps(by as i64));
            } else if matches!(t, Type::I32 | Type::I64) {
                let part = |v: Value| {
                    Reduction::extreme(f, v, p).or_else(|| sum(v).and_then(|(o, x)| Some((Reduction::of(o)?, x))))
                };
                let ((o, x), only_if) = match (part(next), f.values[next].def) {
                    (Some(l), _) => (l, None),
                    (None, Def::Pure(Pure::Select(q, a, b))) if b == p => (part(a)?, Some(q)),
                    _ => return None,
                };
                roles.push(Role::Collects(o, x, only_if));
                collected.insert(p);
            } else {
                return None;
            }
        }
        // When does it end?
        let Def::Pure(Pure::Compare(o, x, y)) = f.values[*c].def else {
            return None;
        };
        let position = |v: Value| data.parameters.iter().position(|p| *p == v);
        let next_of = |v: Value| back.arguments.iter().position(|a| *a == v);
        let steps = |n: usize| matches!(roles[n], Role::Steps(s) if s > 0);
        let variable = |v: Value| {
            let next = next_of(v).filter(|n| steps(*n)).map(|n| (n, 0));
            next.or(position(v).filter(|n| steps(*n)).map(|n| (n, 1)))
        };
        let (o, (counter, more), end) = match (variable(x), variable(y)) {
            (Some(v), None) if !is_own(y) => (o, v, y),
            (None, Some(v)) if !is_own(x) && matches!(o, Compare::Equal | Compare::NotEqual) => (o, v, x),
            _ => return None,
        };
        let less = match (o, goes_on) {
            (Compare::NotEqual, true) | (Compare::Equal, false) | (Compare::LessUnsigned, true) => -more,
            _ => return None,
        };
        // One that is asked before it is counted runs one round more.
        let mut plan = Plan {
            block,
            from,
            start,
            roles,
            counter,
            end,
            less,
            lanes: 0,
            groups: 1,
            apart: vec![],
        };
        plan.lanes = plan.look(f, &collected)?;
        Some(plan)
    }
    /// How much more `v` is in each round, if that is always the same.
    fn stride(&self, f: &Func, v: Value) -> Option<i64> {
        if !depends(f, v, self.block) {
            return Some(0);
        }
        match f.values[v].def {
            Def::Parameter(_) => {
                let n = f.blocks[self.block].parameters.iter().position(|p| *p == v)?;
                match self.roles[n] {
                    Role::Steps(s) => Some(s),
                    _ => None,
                }
            }
            Def::Pure(Pure::Binary(o, a, b)) => {
                let (x, n) = (self.stride(f, a)?, f.constant(b));
                match (o, n) {
                    (Binary::Add, _) => x.checked_add(self.stride(f, b)?),
                    (Binary::Sub, _) => x.checked_sub(self.stride(f, b)?),
                    (Binary::Shl, Some(n)) if n < 32 => x.checked_mul(1 << n),
                    (Binary::Mul, Some(n)) => x.checked_mul(n as i64),
                    _ => None,
                }
            }
            _ => None,
        }
        .filter(|_| f.type_of(v) == Type::I64)
    }
    /// Can all of it be done in vectors? Gives the number of lanes.
    fn look(&mut self, f: &Func, collected: &HashSet<Value>) -> Option<u32> {
        let data = &f.blocks[self.block];
        let m = Memory::of(f);
        let (mut loads, mut stores, mut wanted) = (vec![], vec![], vec![]);
        let mut loaded = HashMap::default();
        for s in &data.steps {
            match &s.effect {
                Effect::Load(t, p) if t.is_general() || t.is_float() => {
                    // One that is the same in each round is no element.
                    if self.stride(f, p.base)? != t.bytes() as i64 {
                        return None;
                    }
                    if stores.iter().any(|(q, _): &(Place, u32)| q.base == p.base) {
                        return None;
                    }
                    loads.push((*p, t.bytes()));
                    loaded.insert(s.results[0], *p);
                }
                Effect::Store(p, v) => {
                    let t = f.type_of(*v);
                    if t.is_vector() || self.stride(f, p.base)? != t.bytes() as i64 {
                        return None;
                    }
                    stores.push((*p, t.bytes()));
                    wanted.push(*v);
                }
                _ => return None,
            }
        }
        for r in &self.roles {
            if let Role::Collects(_, x, only_if) = r {
                wanted.push(*x);
                wanted.extend(only_if);
            }
        }
        // Nothing but counting.
        if wanted.is_empty() {
            return None;
        }
        let mut widest = 1;
        let mut seen = HashSet::default();
        let mut count = 0;
        while let Some(v) = wanted.pop() {
            if !seen.insert(v) || !depends(f, v, self.block) {
                continue;
            }
            if collected.contains(&v) {
                return None;
            }
            count += 1;
            let t = f.type_of(v);
            if t.is_vector() {
                return None;
            }
            // A truth is as wide as what was compared.
            if t != Type::BOOL || loaded.contains_key(&v) {
                widest = widest.max(t.bytes());
            }
            match f.values[v].def {
                Def::Result(_) if loaded.contains_key(&v) => {}
                Def::Pure(p) => {
                    if !self.is_simple(f, &p, t) {
                        return None;
                    }
                    wanted.extend(p.operands());
                }
                _ => return None,
            }
        }
        for r in &self.roles {
            if matches!(r, Role::Collects(..)) {
                let k = self.roles.iter().zip(&data.parameters);
                let t = k
                    .filter(|(r, _)| matches!(r, Role::Collects(..)))
                    .map(|(_, p)| f.type_of(*p).bytes())
                    .max();
                widest = widest.max(t.unwrap_or(1));
            }
        }
        // Which places may not have a byte in common?
        for (n, s) in stores.iter().enumerate() {
            for o in loads.iter().chain(&stores[n + 1..]) {
                let is_same = s.0 == o.0 && s.1 == o.1;
                let known_apart = match (m.root_of(s.0, s.1), m.root_of(o.0, o.1)) {
                    (Root::Unknown, r) | (r, Root::Unknown) => m.is_own(r),
                    (a, b) => a != b,
                };
                if s.0 == o.0 && s.1 != o.1 {
                    return None;
                }
                if !is_same && !known_apart {
                    self.apart.push((*s, *o));
                }
            }
        }
        if self.apart.len() > QUESTIONS {
            return None;
        }
        self.groups = if count <= FEW { GROUPS } else { 1 };
        if widest <= 2 {
            self.groups = self.groups.min(2);
        }
        Some(32 / widest)
    }
    /// Is there an instruction that does this in lanes, or are there a few?
    fn is_simple(&self, f: &Func, p: &Pure, t: Type) -> bool {
        use Binary::*;
        let bytes = |v: Value| f.type_of(v).bytes();
        let is_constant = |v: Value| f.constant(v).is_some();
        match *p {
            Pure::Const(..) => true,
            Pure::Binary(o, _, b) => match o {
                Add | Sub | FloatAdd | FloatSub | FloatMul | FloatDiv => true,
                And | Or | Xor => true,
                Mul => matches!(t, Type::I16 | Type::I32 | Type::I64),
                Shl | ShrUnsigned => t.bytes() > 1 && is_constant(b),
                ShrSigned => matches!(t, Type::I16 | Type::I32) && is_constant(b),
                RotateRight => matches!(t, Type::I32 | Type::I64) && is_constant(b),
                MulHighUnsigned => false,
            },
            Pure::Compare(o, a, _) => !o.is_float() && f.type_of(a).is_general() && !is_truth_type(f, a),
            Pure::Select(..) => true,
            Pure::Unary(Unary::Sqrt, _) => true,
            Pure::Unary(..) => false,
            Pure::Convert(Convert::ZeroExtend | Convert::SignExtend, _, x) => bytes(x) < t.bytes(),
            _ => false,
        }
    }

    /// Puts the new loop before the old one.
    fn write(&self, f: &mut Func) -> Option<()> {
        let rounds = (self.lanes * self.groups) as i64;
        let (first, top, last) = (f.block(), f.block(), f.block());
        let data = f.blocks[self.block].clone();
        let old = |s: &Self| Edge { to: s.block, arguments: s.start.clone() };
        // How many rounds there are, less one: the old loop does at least that.
        let step = match self.roles[self.counter] {
            Role::Steps(s) if s.count_ones() == 1 => s,
            _ => return None,
        };
        let from = self.start[self.counter];
        let distance = make(f, Pure::Binary(Binary::Sub, self.end, from));
        let by = f.number(Type::I64, step.trailing_zeros() as i64);
        let count = make(f, Pure::Binary(Binary::ShrUnsigned, distance, by));
        let one = f.number(Type::I64, 1 + self.less);
        let but_one = make(f, Pure::Binary(Binary::Sub, count, one));
        let shift = f.number(Type::I64, rounds.trailing_zeros() as i64);
        let turns = make(f, Pure::Binary(Binary::ShrUnsigned, but_one, shift));
        // Nobody has so many: then the distance was less than nothing.
        let (zero, most) = (f.number(Type::I64, 0), f.number(Type::I64, 1 << 48));
        let first_turn = one_of(f);
        let below = make(f, Pure::Binary(Binary::Sub, turns, first_turn));
        let mut good = make(f, Pure::Compare(Compare::LessUnsigned, below, most));
        for ((a, a_bytes), (b, b_bytes)) in &self.apart {
            let all = make(f, Pure::Binary(Binary::Shl, turns, shift));
            let mut ends = vec![];
            for (p, bytes) in [(a, a_bytes), (b, b_bytes)] {
                let base = self.at_start(f, p.base);
                let offset = f.number(Type::I64, p.offset as i64);
                let start = make(f, Pure::Binary(Binary::Add, base, offset));
                let size = f.number(Type::I64, *bytes as i64);
                let length = make(f, Pure::Binary(Binary::Mul, all, size));
                ends.push((start, make(f, Pure::Binary(Binary::Add, start, length))));
            }
            let before = make(f, Pure::Compare(Compare::LessEqualUnsigned, ends[0].1, ends[1].0));
            let behind = make(f, Pure::Compare(Compare::LessEqualUnsigned, ends[1].1, ends[0].0));
            let apart = make(f, Pure::Binary(Binary::Or, before, behind));
            good = make(f, Pure::Binary(Binary::And, good, apart));
        }
        // The new loop has the same variables, but for those that collect: these have a register for each group.
        let mut start = vec![turns];
        let left = f.parameter(top, Type::I64);
        let mut now: Vec<Vec<Value>> = vec![];
        for ((r, p), s) in self.roles.iter().zip(&data.parameters).zip(&self.start) {
            match r {
                Role::Steps(_) => {
                    now.push(vec![f.parameter(top, Type::I64)]);
                    start.push(*s);
                }
                Role::Collects(o, ..) => {
                    let container = container(f.type_of(*p).bytes() * self.lanes)?;
                    let nothing = match o {
                        Reduction::And => all_ones(f, container),
                        // The first of these is there from the beginning, and may be so more than once.
                        Reduction::Extreme { .. } => self.everywhere(f, *s)?,
                        _ => f.number(container, 0),
                    };
                    now.push((0..self.groups).map(|_| f.parameter(top, container)).collect());
                    start.extend((0..self.groups).map(|_| nothing));
                }
            }
        }
        let mut next = now.clone();
        for k in 0..self.groups {
            // The variables as they are in the first round of this group.
            let mut names = HashMap::default();
            for (n, (r, p)) in self.roles.iter().zip(&data.parameters).enumerate() {
                if let Role::Steps(s) = r {
                    let by = f.number(Type::I64, s.wrapping_mul((k * self.lanes) as i64));
                    names.insert(*p, make(f, Pure::Binary(Binary::Add, now[n][0], by)));
                }
            }
            let mut w = Writer { f, block: self.block, lanes: self.lanes, names, made: HashMap::default() };
            for s in &data.steps {
                match &s.effect {
                    Effect::Load(t, p) => {
                        let (container, base) = (container(t.bytes() * self.lanes)?, w.scalar(p.base));
                        let v = w.f.step(top, Effect::Load(container, Place { base, ..*p }))[0];
                        w.made.insert(s.results[0], Lanes { v, bytes: t.bytes() });
                    }
                    Effect::Store(p, v) => {
                        let (base, bytes) = (w.scalar(p.base), w.f.type_of(*v).bytes());
                        let v = w.lanes_of(*v)?;
                        let v = w.as_numbers(v, bytes)?;
                        w.f.step(top, Effect::Store(Place { base, ..*p }, v));
                    }
                    _ => return None,
                }
            }
            for (n, (r, p)) in self.roles.iter().zip(&data.parameters).enumerate() {
                if let Role::Collects(o, x, only_if) = r {
                    let bytes = w.f.type_of(*p).bytes();
                    let x = w.lanes_of(*x)?;
                    let mut x = w.as_numbers(x, bytes)?;
                    if let Some(q) = only_if {
                        if !w.is_mask(*q) {
                            return None;
                        }
                        let q = w.lanes_of(*q)?;
                        let q = w.resized(q, bytes)?;
                        x = if let Reduction::Extreme { .. } = o {
                            let first = self.everywhere(w.f, self.start[n])?;
                            w.picked(q, x, first)
                        } else if *o == Reduction::And {
                            // All ones where it is not wanted.
                            let t = w.f.type_of(x);
                            let ones = all_ones(w.f, t);
                            let not = w.op(1, 0xef, q, ones);
                            w.op(1, 0xeb, x, not)
                        } else {
                            w.op(1, 0xdb, x, q)
                        };
                    }
                    next[n][k as usize] = w.collect(*o, bytes, next[n][k as usize], x);
                }
            }
        }
        for (n, r) in self.roles.iter().enumerate() {
            if let Role::Steps(s) = r {
                let by = f.number(Type::I64, s.wrapping_mul(rounds));
                next[n][0] = make(f, Pure::Binary(Binary::Add, now[n][0], by));
            }
        }
        let one = one_of(f);
        let less = make(f, Pure::Binary(Binary::Sub, left, one));
        let goes_on = make(f, Pure::Compare(Compare::NotEqual, less, zero));
        let arguments = std::iter::once(less).chain(next.iter().flatten().copied()).collect();
        // Behind it all that was collected becomes one number, with which the old loop goes on.
        let mut rest = vec![];
        for (n, (r, p)) in self.roles.iter().zip(&data.parameters).enumerate() {
            rest.push(match r {
                Role::Steps(_) => next[n][0],
                Role::Collects(o, ..) => {
                    let t = f.type_of(*p);
                    let names = HashMap::default();
                    let mut w = Writer { f, block: self.block, lanes: self.lanes, names, made: HashMap::default() };
                    let all = next[n].clone().into_iter().reduce(|a, b| w.collect(*o, t.bytes(), a, b))?;
                    let sum = w.across(*o, t, all);
                    match o.binary() {
                        Some(o) => make(f, Pure::Binary(o, self.start[n], sum)),
                        None => sum,
                    }
                }
            });
        }
        f.blocks[top].end = End::Branch(goes_on, Edge { to: top, arguments }, Edge { to: last, arguments: vec![] });
        f.blocks[last].end = End::Jump(Edge { to: self.block, arguments: rest });
        f.blocks[first].end = End::Branch(good, Edge { to: top, arguments: start }, old(self));
        let way = f.blocks[self.from].end.edges_mut().find(|e| e.to == self.block)?;
        *way = Edge { to: first, arguments: vec![] };
        Some(())
    }
    /// A number from before the loop in all lanes.
    fn everywhere(&self, f: &mut Func, v: Value) -> Option<Value> {
        let (names, made) = (HashMap::default(), HashMap::default());
        let mut w = Writer { f, block: self.block, lanes: self.lanes, names, made };
        Some(w.everywhere(v)?.v)
    }
    /// `v`, an address, as it is in the first round.
    fn at_start(&self, f: &mut Func, v: Value) -> Value {
        let parameters = f.blocks[self.block].parameters.clone();
        if let Some(n) = parameters.iter().position(|p| *p == v) {
            return self.start[n];
        }
        if !depends(f, v, self.block) {
            return v;
        }
        let Def::Pure(p) = f.values[v].def else { return v };
        let p = p.map(|o| self.at_start(f, o));
        make(f, p)
    }
}
fn one_of(f: &mut Func) -> Value {
    f.number(Type::I64, 1)
}
fn is_truth_type(f: &Func, v: Value) -> bool {
    // A truth that is compared with another one.
    matches!(f.values[v].def, Def::Pure(Pure::Compare(..)))
}
/// Is `v` another one in each round, or may it be?
fn depends(f: &Func, v: Value, block: Block) -> bool {
    match f.values[v].def {
        Def::Parameter(b) | Def::Result(b) => b == block,
        Def::Pure(p) => p.operands().any(|o| depends(f, o, block)),
    }
}
/// What so many bytes are held in.
pub fn container(bytes: u32) -> Option<Type> {
    Some(match bytes {
        4 => Type::F32,
        8 => Type::F64,
        16 => Type::V128,
        32 => Type::V256,
        _ => return None,
    })
}
pub fn plain(map: u8, prefix: u8, op: u8, gives: Type) -> VectorOp {
    VectorOp {
        map,
        prefix,
        op,
        wide: false,
        long: gives == Type::V256,
        number: None,
        digit: None,
        reversed: false,
        keeps: false,
        gives,
    }
}
fn all_ones(f: &mut Func, t: Type) -> Value {
    let t = if t == Type::V256 { t } else { Type::V128 };
    let zero = f.number(t, 0);
    f.pure(Pure::Vector(plain(1, 1, 0x76, t), [Some(zero), Some(zero), None]))
}
/// A value in lanes, each so many bytes wide. A truth is all ones or 0.
#[derive(Clone, Copy)]
pub struct Lanes {
    pub v: Value,
    pub bytes: u32,
}
pub struct Writer<'a> {
    pub f: &'a mut Func,
    /// The old loop.
    pub block: Block,
    pub lanes: u32,
    /// Its variables, as numbers.
    pub names: HashMap<Value, Value>,
    pub made: HashMap<Value, Lanes>,
}
impl Writer<'_> {
    fn scalar(&mut self, v: Value) -> Value {
        if let Some(&n) = self.names.get(&v) {
            return n;
        }
        if !depends(self.f, v, self.block) {
            return v;
        }
        let Def::Pure(p) = self.f.values[v].def else {
            panic!("no address is made of an element")
        };
        let p = p.map(|o| self.scalar(o));
        let n = make(self.f, p);
        self.names.insert(v, n);
        n
    }
    /// An instruction with the prefix 66 on two vectors, as wide as they are.
    pub fn op(&mut self, map: u8, op: u8, a: Value, b: Value) -> Value {
        let long = [a, b].iter().any(|v| self.f.type_of(*v) == Type::V256);
        let t = if long { Type::V256 } else { Type::V128 };
        self.f.pure(Pure::Vector(plain(map, 1, op, t), [Some(a), Some(b), None]))
    }
    pub fn one(&mut self, o: VectorOp, a: Value) -> Value {
        self.f.pure(Pure::Vector(o, [None, Some(a), None]))
    }
    /// Shifts all lanes by a number; `digit` says how.
    fn shift(&mut self, bytes: u32, digit: u8, by: u32, a: Value) -> Value {
        let op = match bytes {
            2 => 0x71,
            4 => 0x72,
            _ => 0x73,
        };
        let t = self.vector_type(a);
        self.one(VectorOp { digit: Some(digit), number: Some(by as u8), ..plain(1, 1, op, t) }, a)
    }
    fn vector_type(&self, v: Value) -> Type {
        if self.f.type_of(v) == Type::V256 {
            Type::V256
        } else {
            Type::V128
        }
    }
    /// The same number in all lanes.
    pub fn everywhere(&mut self, v: Value) -> Option<Lanes> {
        let t = self.f.type_of(v);
        let bytes = t.bytes();
        let to = if bytes * self.lanes == 32 {
            Type::V256
        } else {
            Type::V128
        };
        if self.f.constant(v) == Some(0) {
            return Some(Lanes { v: self.f.number(to, 0), bytes });
        }
        let float = match t {
            Type::F32 | Type::F64 => v,
            Type::I64 => make(self.f, Pure::Convert(Convert::Bits, Type::F64, v)),
            Type::I32 => make(self.f, Pure::Convert(Convert::Bits, Type::F32, v)),
            Type::I8 | Type::I16 => {
                let v = make(self.f, Pure::Convert(Convert::ZeroExtend, Type::I32, v));
                make(self.f, Pure::Convert(Convert::Bits, Type::F32, v))
            }
            _ => return None,
        };
        let first = make(self.f, Pure::Convert(Convert::Widen, Type::V128, float));
        let op = match bytes {
            1 => 0x78,
            2 => 0x79,
            4 => 0x58,
            _ => 0x59,
        };
        Some(Lanes { v: self.one(plain(2, 1, op, to), first), bytes })
    }
    fn lanes_of(&mut self, v: Value) -> Option<Lanes> {
        if let Some(l) = self.made.get(&v) {
            return Some(*l);
        }
        let l = if depends(self.f, v, self.block) {
            let Def::Pure(p) = self.f.values[v].def else {
                return None;
            };
            self.compute(&p, self.f.type_of(v))?
        } else {
            self.everywhere(v)?
        };
        self.made.insert(v, l);
        Some(l)
    }
    /// Is `v` a truth that a question has given, all ones or 0?
    fn is_mask(&self, v: Value) -> bool {
        depends(self.f, v, self.block)
            && match self.f.values[v].def {
                Def::Pure(Pure::Compare(..)) => true,
                Def::Pure(Pure::Binary(Binary::And | Binary::Or | Binary::Xor, a, b)) => {
                    self.f.type_of(v) == Type::BOOL && self.is_mask(a) && self.is_mask(b)
                }
                _ => false,
            }
    }
    /// A mask with lanes of another width, which may not be narrower.
    fn resized(&mut self, l: Lanes, bytes: u32) -> Option<Value> {
        if l.bytes == bytes {
            return Some(l.v);
        }
        self.extended(l, bytes, true)
    }
    fn extended(&mut self, l: Lanes, bytes: u32, signed: bool) -> Option<Value> {
        let op = match (l.bytes, bytes) {
            (1, 2) => 0x20,
            (1, 4) => 0x21,
            (1, 8) => 0x22,
            (2, 4) => 0x23,
            (2, 8) => 0x24,
            (4, 8) => 0x25,
            _ => return None,
        };
        let to = container(bytes * self.lanes)?;
        let to = if to == Type::V256 { to } else { Type::V128 };
        Some(self.one(plain(2, 1, if signed { op } else { op + 0x10 }, to), l.v))
    }
    /// `l` as numbers with that many bytes: a container of the size that memory wants.
    fn as_numbers(&mut self, l: Lanes, bytes: u32) -> Option<Value> {
        if l.bytes != bytes {
            return None;
        }
        let to = container(bytes * self.lanes)?;
        let from = self.f.type_of(l.v);
        Some(match from.bytes().cmp(&to.bytes()) {
            std::cmp::Ordering::Equal => l.v,
            std::cmp::Ordering::Greater => make(self.f, Pure::Convert(Convert::Low, to, l.v)),
            std::cmp::Ordering::Less => make(self.f, Pure::Convert(Convert::Widen, to, l.v)),
        })
    }
    fn not(&mut self, v: Value) -> Value {
        let t = self.f.type_of(v);
        let ones = all_ones(self.f, t);
        self.op(1, 0xef, v, ones)
    }
    /// `o` on each lane of `x` with a number.
    pub fn shifted(&mut self, o: Binary, bytes: u32, by: u32, x: Value) -> Option<Value> {
        Some(match o {
            Binary::Shl => self.shift(bytes, 6, by, x),
            Binary::ShrUnsigned => self.shift(bytes, 2, by, x),
            Binary::ShrSigned => self.shift(bytes, 4, by, x),
            Binary::RotateRight if by == 0 => x,
            // Halves change places.
            Binary::RotateRight if bytes == 8 && by == 32 => {
                let t = self.vector_type(x);
                self.one(VectorOp { number: Some(0xb1), ..plain(1, 1, 0x70, t) }, x)
            }
            Binary::RotateRight => {
                let (low, high) = (self.shift(bytes, 2, by, x), self.shift(bytes, 6, 8 * bytes - by, x));
                self.op(1, 0xeb, low, high)
            }
            _ => return None,
        })
    }
    /// `o` on each lane of `x` and `y`.
    pub fn both(&mut self, o: Binary, bytes: u32, x: Value, y: Value) -> Option<Value> {
        use Binary::*;
        // The one for lanes of 1, 2, 4, 8 bytes.
        let by_width = |l: [u8; 4], bytes: u32| l[bytes.trailing_zeros() as usize];
        let float = |s: &mut Self, op: u8| {
            let (t, prefix) = (s.vector_type(x), (bytes == 8) as u8);
            let long = s.f.type_of(x) == Type::V256 || s.f.type_of(y) == Type::V256;
            let t = if long { Type::V256 } else { t };
            s.f.pure(Pure::Vector(plain(1, prefix, op, t), [Some(x), Some(y), None]))
        };
        Some(match o {
            Add => self.op(1, by_width([0xfc, 0xfd, 0xfe, 0xd4], bytes), x, y),
            Sub => self.op(1, by_width([0xf8, 0xf9, 0xfa, 0xfb], bytes), x, y),
            And => self.op(1, 0xdb, x, y),
            Or => self.op(1, 0xeb, x, y),
            Xor => self.op(1, 0xef, x, y),
            Mul if bytes == 2 => self.op(1, 0xd5, x, y),
            Mul if bytes == 4 => self.op(2, 0x40, x, y),
            Mul if bytes == 8 => {
                // The low halves, and what each low half makes with the other's high one.
                let (xh, yh) = (self.shift(8, 2, 32, x), self.shift(8, 2, 32, y));
                let (a, b) = (self.op(1, 0xf4, xh, y), self.op(1, 0xf4, x, yh));
                let high = self.op(1, 0xd4, a, b);
                let high = self.shift(8, 6, 32, high);
                let low = self.op(1, 0xf4, x, y);
                self.op(1, 0xd4, low, high)
            }
            FloatAdd => float(self, 0x58),
            FloatSub => float(self, 0x5c),
            FloatMul => float(self, 0x59),
            FloatDiv => float(self, 0x5e),
            _ => return None,
        })
    }
    fn compute(&mut self, p: &Pure, t: Type) -> Option<Lanes> {
        use Binary::*;
        let bytes = t.bytes();
        // The one for lanes of 1, 2, 4, 8 bytes.
        let by_width = |l: [u8; 4], bytes: u32| l[bytes.trailing_zeros() as usize];
        let v = match *p {
            Pure::Binary(o, a, b) => {
                if t == Type::BOOL && (self.is_mask(a) != self.is_mask(b)) {
                    return None;
                }
                let x = self.lanes_of(a)?;
                if matches!(o, Shl | ShrUnsigned | ShrSigned | RotateRight) {
                    let by = (self.f.constant(b)? % t.bits() as u64) as u32;
                    let v = self.shifted(o, bytes, by, x.v)?;
                    return Some(Lanes { v, bytes });
                }
                let y = self.lanes_of(b)?;
                if x.bytes != y.bytes {
                    // Two truths about things of different widths.
                    let most = x.bytes.max(y.bytes);
                    let (x, y) = (self.resized(x, most)?, self.resized(y, most)?);
                    let op = match o {
                        And => 0xdb,
                        Or => 0xeb,
                        Xor => 0xef,
                        _ => return None,
                    };
                    return Some(Lanes { v: self.op(1, op, x, y), bytes: most });
                }
                let v = self.both(o, bytes, x.v, y.v)?;
                return Some(Lanes { v, bytes: if t == Type::BOOL { x.bytes } else { bytes } });
            }
            Pure::Compare(o, a, b) => {
                use Compare::*;
                let (x, y) = (self.lanes_of(a)?, self.lanes_of(b)?);
                let bytes = self.f.type_of(a).bytes();
                if x.bytes != bytes || y.bytes != bytes || self.is_mask(a) || self.is_mask(b) {
                    return None;
                }
                let equal = |s: &mut Self, x, y| match bytes {
                    8 => s.op(2, 0x29, x, y),
                    _ => s.op(1, by_width([0x74, 0x75, 0x76, 0], bytes), x, y),
                };
                let greater = |s: &mut Self, x, y| match bytes {
                    8 => s.op(2, 0x37, x, y),
                    _ => s.op(1, by_width([0x64, 0x65, 0x66, 0], bytes), x, y),
                };
                // `x <= y` without signs: the smaller of the two is `x`.
                let at_most = |s: &mut Self, x, y| match bytes {
                    8 => {
                        let sign = s.f.number(Type::I64, i64::MIN);
                        let sign = s.everywhere(sign).expect("a number").v;
                        let (x, y) = (s.op(1, 0xef, x, sign), s.op(1, 0xef, y, sign));
                        let more = s.op(2, 0x37, x, y);
                        s.not(more)
                    }
                    _ => {
                        let less = match bytes {
                            1 => s.op(1, 0xda, x, y),
                            2 => s.op(2, 0x3a, x, y),
                            _ => s.op(2, 0x3b, x, y),
                        };
                        equal(s, less, x)
                    }
                };
                let v = match o {
                    Equal => equal(self, x.v, y.v),
                    NotEqual => {
                        let v = equal(self, x.v, y.v);
                        self.not(v)
                    }
                    LessSigned => greater(self, y.v, x.v),
                    LessEqualSigned => {
                        let v = greater(self, x.v, y.v);
                        self.not(v)
                    }
                    LessEqualUnsigned => at_most(self, x.v, y.v),
                    LessUnsigned => {
                        let v = at_most(self, y.v, x.v);
                        self.not(v)
                    }
                    _ => return None,
                };
                return Some(Lanes { v, bytes });
            }
            Pure::Select(q, a, b) => {
                if !self.is_mask(q) || self.is_mask(a) || self.is_mask(b) {
                    return None;
                }
                let (q, x, y) = (self.lanes_of(q)?, self.lanes_of(a)?, self.lanes_of(b)?);
                let q = self.resized(q, bytes)?;
                let long = [q, x.v, y.v].iter().any(|v| self.f.type_of(*v) == Type::V256);
                let o = plain(3, 1, 0x4c, if long { Type::V256 } else { Type::V128 });
                self.f.pure(Pure::Vector(o, [Some(y.v), Some(x.v), Some(q)]))
            }
            Pure::Unary(Unary::Sqrt, a) => {
                let x = self.lanes_of(a)?;
                let t = self.vector_type(x.v);
                self.one(plain(1, (bytes == 8) as u8, 0x51, t), x.v)
            }
            Pure::Convert(o @ (Convert::ZeroExtend | Convert::SignExtend), _, a) => {
                let x = self.lanes_of(a)?;
                if self.is_mask(a) {
                    // One for each that is so.
                    let mask = self.resized(x, bytes)?;
                    let one = self.f.number(t, 1);
                    let one = self.everywhere(one)?;
                    self.op(1, 0xdb, mask, one.v)
                } else {
                    self.extended(x, bytes, o == Convert::SignExtend)?
                }
            }
            _ => return None,
        };
        Some(Lanes { v, bytes })
    }
    /// The lanes of `x` where `q` is all ones, else those of `y`.
    fn picked(&mut self, q: Value, x: Value, y: Value) -> Value {
        let long = [q, x, y].iter().any(|v| self.f.type_of(*v) == Type::V256);
        let o = plain(3, 1, 0x4c, if long { Type::V256 } else { Type::V128 });
        self.f.pure(Pure::Vector(o, [Some(y), Some(x), Some(q)]))
    }
    fn collect(&mut self, o: Reduction, bytes: u32, a: Value, b: Value) -> Value {
        match (o, bytes) {
            (Reduction::Extreme { is_largest, is_signed }, 4) => {
                let op = match (is_largest, is_signed) {
                    (true, true) => 0x3d,
                    (true, false) => 0x3f,
                    (false, true) => 0x39,
                    (false, false) => 0x3b,
                };
                self.op(2, op, a, b)
            }
            (Reduction::Extreme { is_largest, .. }, _) => {
                let is_more = self.op(2, 0x37, a, b);
                let (x, y) = if is_largest { (a, b) } else { (b, a) };
                self.picked(is_more, x, y)
            }
            (Reduction::Add, 4) => self.op(1, 0xfe, a, b),
            (Reduction::Add, _) => self.op(1, 0xd4, a, b),
            (Reduction::And, _) => self.op(1, 0xdb, a, b),
            (Reduction::Or, _) => self.op(1, 0xeb, a, b),
            (Reduction::Xor, _) => self.op(1, 0xef, a, b),
        }
    }
    /// All lanes together, as a number of type `t`.
    fn across(&mut self, o: Reduction, t: Type, mut v: Value) -> Value {
        if self.f.type_of(v) == Type::V256 {
            let high = VectorOp { reversed: true, long: true, number: Some(1), ..plain(3, 1, 0x39, Type::V128) };
            let high = self.one(high, v);
            let low = make(self.f, Pure::Convert(Convert::Low, Type::V128, v));
            v = self.collect(o, t.bytes(), low, high);
        }
        for number in [0x4e, 0xb1].into_iter().take(if t.bytes() == 8 { 1 } else { 2 }) {
            let other = self.one(VectorOp { number: Some(number), ..plain(1, 1, 0x70, Type::V128) }, v);
            v = self.collect(o, t.bytes(), v, other);
        }
        let float = if t == Type::I64 { Type::F64 } else { Type::F32 };
        let v = make(self.f, Pure::Convert(Convert::Low, float, v));
        make(self.f, Pure::Convert(Convert::Bits, t, v))
    }
}
