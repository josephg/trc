//! What is done to several numbers side by side in memory, one after the other without a loop, is done to all of them at once. It begins
//! with stores next to each other and goes from there to what is stored. If the same numbers are wanted in another order, they change
//! their places in the register. It stays only if fewer instructions are left.
use crate::map::{HashMap, HashSet};
use crate::{
    func::*,
    graph::Graph,
    known::Memory,
    values::{make, simplify},
    vectorize::{container, plain, Writer},
};

/// No longer blocks: each access to memory is compared with all others.
const ACCESSES: usize = 400;
/// So deep and so many.
const DEEP: usize = 300;
const TUPLES: usize = 3000;

/// The numbers in the lanes of one register, the first in the lowest.
type Tuple = Vec<Value>;

pub fn unite(old: &Func) -> Func {
    let mut f = old.clone();
    let mut is_changed = false;
    for b in Graph::of(old).order {
        if let Some(new) = block(&f, b) {
            f = new;
            is_changed = true;
        }
    }
    if is_changed {
        simplify(&f)
    } else {
        f
    }
}
/// How many instructions there are, about: steps, and what is computed for them.
pub fn size(f: &Func) -> usize {
    size_of(f, Graph::of(f).order.into_iter())
}
/// The same without what only runs before a panic.
pub fn warm_size(f: &Func) -> usize {
    let is_warm = |b: &Block| !matches!(f.blocks[*b].end, End::Trap(_) | End::Unreachable);
    size_of(f, Graph::of(f).order.into_iter().filter(is_warm))
}
fn size_of(f: &Func, blocks: impl Iterator<Item = Block>) -> usize {
    let mut seen = HashSet::default();
    let mut todo: Vec<Value> = vec![];
    let mut n = 0;
    for b in blocks {
        for s in &f.blocks[b].steps {
            n += 1;
            todo.extend(s.effect.operands());
        }
        todo.extend(f.blocks[b].end.operands());
    }
    while let Some(v) = todo.pop() {
        if !seen.insert(v) {
            continue;
        }
        if let Def::Pure(p) = f.values[v].def {
            let before = todo.len();
            todo.extend(p.operands());
            n += (todo.len() > before && !matches!(p, Pure::Convert(Convert::Low | Convert::Widen, ..))) as usize;
        }
    }
    n
}
/// Stores that become one, by the numbers of the steps.
struct Seed {
    steps: Vec<usize>,
    values: Tuple,
}
struct Lane<'a, 'b> {
    old: &'a Func,
    memory: &'a Memory<'a>,
    block: Block,
    w: Writer<'b>,
    /// What loads give, with their steps.
    loads: HashMap<Value, usize>,
    made: HashMap<Tuple, Value>,
    /// Which tuple of `made` a value is in, and where.
    within: HashMap<Value, (Tuple, usize)>,
    /// Steps for vectors, which go right before that old one.
    new: Vec<(usize, Step)>,
    /// Loads that became one: at which step, and which they were.
    united: Vec<(usize, Vec<usize>)>,
}
fn block(old: &Func, b: Block) -> Option<Func> {
    let steps = &old.blocks[b].steps;
    let is_access = |s: &&Step| !matches!(s.effect, Effect::Divide(..));
    if steps.iter().filter(is_access).count() > ACCESSES {
        return None;
    }
    let stores = steps.iter().enumerate().filter_map(|(n, s)| match s.effect {
        Effect::Store(p, v) if is_element(old.type_of(v)) => Some((n, p, v)),
        _ => None,
    });
    let stores: Vec<(usize, Place, Value)> = stores.collect();
    if stores.len() < 2 {
        return None;
    }
    let seeds = seeds(old, &stores);
    if seeds.is_empty() {
        return None;
    }
    let memory = Memory::of(old);
    let mut f = old.clone();
    let loads = steps.iter().enumerate().filter(|(_, s)| matches!(s.effect, Effect::Load(..)));
    let mut l = Lane {
        old,
        memory: &memory,
        block: b,
        w: Writer {
            f: &mut f,
            block: b,
            lanes: 0,
            names: HashMap::default(),
            made: HashMap::default(),
        },
        loads: loads.map(|(n, s)| (s.results[0], n)).collect(),
        made: HashMap::default(),
        within: HashMap::default(),
        new: vec![],
        united: vec![],
    };
    let mut gone: HashSet<usize> = HashSet::default();
    for s in &seeds {
        let v = l.lanes(&s.values, 0)?;
        l.store(s, v)?;
        gone.extend(&s.steps);
    }
    let (new, united) = (l.new, l.united);
    if !is_in_order(old, &memory, b, &seeds, &united) {
        return None;
    }
    let mut left = std::mem::take(&mut f.blocks[b].steps);
    // Those of `step` stand at the end.
    left.truncate(steps.len());
    let mut before: Vec<Vec<Step>> = (0..=steps.len()).map(|_| vec![]).collect();
    new.into_iter().for_each(|(at, s)| before[at].push(s));
    let mut all = vec![];
    for (n, s) in left.into_iter().enumerate() {
        all.append(&mut before[n]);
        if !gone.contains(&n) {
            all.push(s);
        }
    }
    f.blocks[b].steps = all;
    // What it gives still has the old numbers of blocks, and loads that nobody reads any more.
    (size(&simplify(&f)) < size(&simplify(old))).then_some(f)
}
fn is_element(t: Type) -> bool {
    matches!(t, Type::I32 | Type::I64 | Type::F32 | Type::F64)
}
/// Stores side by side, as many as fit into a register; two pairs that are apart are four, too.
fn seeds(f: &Func, stores: &[(usize, Place, Value)]) -> Vec<Seed> {
    let mut l: Vec<&(usize, Place, Value)> = stores.iter().collect();
    l.sort_by_key(|(n, p, _)| (p.base, p.offset, *n));
    let mut runs: Vec<Vec<&(usize, Place, Value)>> = vec![];
    for x in l {
        let t = f.type_of(x.2);
        let follows = |y: &(usize, Place, Value)| {
            let next = y.1.offset as i64 + t.bytes() as i64;
            y.1.base == x.1.base && next == x.1.offset as i64 && f.type_of(y.2) == t
        };
        match runs.last_mut() {
            Some(r) if r.last().is_some_and(|y| follows(y)) => r.push(x),
            _ => runs.push(vec![x]),
        }
    }
    let mut out = vec![];
    let mut pairs: Vec<Vec<&(usize, Place, Value)>> = vec![];
    for r in &runs {
        let mut rest = &r[..];
        while rest.len() >= 4 {
            out.push(rest[..4].to_vec());
            rest = &rest[4..];
        }
        if rest.len() >= 2 && f.type_of(rest[0].2).bytes() == 8 {
            pairs.push(rest[..2].to_vec());
        }
    }
    while pairs.len() >= 2 {
        let (a, b) = (pairs.remove(0), pairs.remove(0));
        if a[0].1.base == b[0].1.base && f.type_of(a[0].2) == f.type_of(b[0].2) {
            out.push([a, b].concat());
        } else {
            out.push(a);
            pairs.insert(0, b);
        }
    }
    out.extend(pairs);
    let seed = |l: Vec<&(usize, Place, Value)>| Seed {
        steps: l.iter().map(|x| x.0).collect(),
        values: l.iter().map(|x| x.2).collect(),
    };
    out.into_iter().map(seed).collect()
}
/// Do any two accesses to the same memory, one of which writes, still come one after the other as before?
fn is_in_order(f: &Func, m: &Memory, b: Block, seeds: &[Seed], united: &[(usize, Vec<usize>)]) -> bool {
    let steps = &f.blocks[b].steps;
    let mut to: Vec<usize> = (0..steps.len()).collect();
    for s in seeds {
        // A pair may stay where it is, but all at the last is simpler to say.
        let last = *s.steps.iter().max().expect("a store at least");
        s.steps.iter().for_each(|n| to[*n] = last);
    }
    // The scalar loads that are left stay in their places, so these have to be right in both.
    let mut also: Vec<(usize, usize)> = (0..steps.len()).map(|n| (n, to[n])).collect();
    united.iter().for_each(|(at, l)| also.extend(l.iter().map(|n| (*n, *at))));
    let reads = |n: usize| match steps[n].effect {
        Effect::Load(t, p) => Some((p, t.bytes())),
        Effect::Copy { from, bytes, .. } => Some((from, bytes)),
        _ => None,
    };
    let is_moved = |x: &(usize, usize)| x.0 != x.1;
    for x in also.iter().filter(|x| is_moved(x)) {
        for y in &also {
            if (x.0 < y.0) == (x.1 < y.1) && (x.1 != y.1) || x.0 == y.0 {
                continue;
            }
            let (wx, wy) = (m.written(&steps[x.0].effect), m.written(&steps[y.0].effect));
            let is_bad = |w: &Option<crate::known::Writes>, other: usize, ow: &Option<crate::known::Writes>| {
                let Some(w) = w else { return false };
                let read = reads(other).is_some_and(|(p, n)| m.touches(w, p, n));
                let written = match ow {
                    Some(crate::known::Writes::At(p, n)) => m.touches(w, *p, *n),
                    Some(crate::known::Writes::Shared) => true,
                    None => false,
                };
                read || written
            };
            if is_bad(&wx, y.0, &wy) || is_bad(&wy, x.0, &wx) {
                return false;
            }
        }
    }
    true
}
impl Lane<'_, '_> {
    /// Puts a step right before the old one with that number.
    fn step(&mut self, at: usize, e: Effect) -> Vec<Value> {
        let results = self.w.f.step(self.block, e);
        let s = self.w.f.blocks[self.block].steps.pop().expect("just made");
        self.new.push((at, s));
        results
    }
    fn bytes(&self, t: &[Value]) -> u32 {
        self.old.type_of(t[0]).bytes()
    }
    /// `v` in the container that memory wants.
    fn as_container(&mut self, v: Value, bytes: u32) -> Option<Value> {
        let to = container(bytes)?;
        Some(if self.w.f.type_of(v) == to {
            v
        } else {
            make(self.w.f, Pure::Convert(Convert::Low, to, v))
        })
    }
    fn store(&mut self, s: &Seed, v: Value) -> Option<()> {
        let at = *s.steps.iter().max()?;
        let place = |l: &Self, n: usize| match l.old.blocks[l.block].steps[n].effect {
            Effect::Store(p, _) => Some(p),
            _ => None,
        };
        let (first, bytes) = (place(self, s.steps[0])?, self.bytes(&s.values));
        let all = bytes * s.steps.len() as u32;
        let half = s.steps.len() / 2;
        let middle = place(self, s.steps[half])?;
        if middle.offset as i64 == first.offset as i64 + (all / 2) as i64 {
            let v = self.as_container(v, all)?;
            self.step(at, Effect::Store(first, v));
        } else {
            let low = self.as_container(v, 16)?;
            let high = VectorOp { reversed: true, long: true, number: Some(1), ..plain(3, 1, 0x39, Type::V128) };
            let high = self.w.one(high, v);
            self.step(at, Effect::Store(first, low));
            self.step(at, Effect::Store(middle, high));
        }
        Some(())
    }
    /// The register with these numbers in its lanes.
    fn lanes(&mut self, t: &Tuple, depth: usize) -> Option<Value> {
        if let Some(&v) = self.made.get(t) {
            return Some(v);
        }
        if depth > DEEP || self.made.len() > TUPLES {
            return None;
        }
        self.w.lanes = t.len() as u32;
        let v = if t.iter().all(|v| *v == t[0]) {
            let v = self.w.everywhere(t[0])?.v;
            // The one instruction gives a whole register.
            return Some(v);
        } else if let Some(v) = self.permuted(t) {
            v
        } else if let Some(v) = self.loaded(t) {
            v
        } else if let Some(v) = self.computed(t, depth) {
            v
        } else {
            self.gathered(t)?
        };
        self.made.insert(t.clone(), v);
        for (n, x) in t.iter().enumerate() {
            self.within.entry(*x).or_insert_with(|| (t.clone(), n));
        }
        Some(v)
    }
    /// The places that the numbers of `t` have in another tuple, if that has just the same ones.
    fn order_in(&self, t: &[Value]) -> Option<(Tuple, Vec<usize>)> {
        let (other, _) = self.within.get(&t[0])?;
        if other.len() != t.len() {
            return None;
        }
        let order: Option<Vec<usize>> = t.iter().map(|v| other.iter().position(|x| x == v)).collect();
        let order = order?;
        let is_all = (0..t.len()).all(|n| order.contains(&n));
        is_all.then(|| (other.clone(), order))
    }
    fn change_places(&mut self, v: Value, order: &[usize], bytes: u32) -> Option<Value> {
        if order.iter().enumerate().all(|(n, o)| n == *o) {
            return Some(v);
        }
        let number = |bits: usize| order.iter().enumerate().fold(0, |n, (k, o)| n | o << (bits * k)) as u8;
        let o = match (order.len(), bytes) {
            (4, 8) => VectorOp { number: Some(number(2)), wide: true, ..plain(3, 1, 0x00, Type::V256) },
            (4, 4) => VectorOp { number: Some(number(2)), ..plain(1, 1, 0x70, Type::V128) },
            (2, 8) => VectorOp { number: Some(0x4e), ..plain(1, 1, 0x70, Type::V128) },
            _ => return None,
        };
        Some(self.w.one(o, v))
    }
    fn permuted(&mut self, t: &Tuple) -> Option<Value> {
        let (other, order) = self.order_in(t)?;
        let v = *self.made.get(&other)?;
        let bytes = self.bytes(t);
        self.change_places(v, &order, bytes)
    }
    fn load(&self, v: Value) -> Option<(usize, Place)> {
        let n = *self.loads.get(&v)?;
        match self.old.blocks[self.block].steps[n].effect {
            Effect::Load(_, p) => Some((n, p)),
            _ => None,
        }
    }
    /// Numbers that lie side by side in memory, or half of them.
    fn loaded(&mut self, t: &Tuple) -> Option<Value> {
        let bytes = self.bytes(t);
        let l: Option<Vec<(usize, Place)>> = t.iter().map(|v| self.load(*v)).collect();
        let l = l?;
        let follows = |a: &(usize, Place), b: &(usize, Place)| {
            a.1.base == b.1.base && a.1.offset as i64 + bytes as i64 == b.1.offset as i64
        };
        if l.windows(2).all(|w| follows(&w[0], &w[1])) {
            return self.load_all(&l, bytes);
        }
        let mut sorted: Vec<usize> = (0..t.len()).collect();
        sorted.sort_by_key(|n| (l[*n].1.base, l[*n].1.offset));
        if sorted.windows(2).any(|w| w[0] > w[1]) && sorted.windows(2).all(|w| follows(&l[w[0]], &l[w[1]])) {
            // In another order.
            let straight: Tuple = sorted.iter().map(|n| t[*n]).collect();
            self.lanes(&straight, DEEP)?;
            return self.permuted(t);
        }
        if t.len() == 4 && bytes == 8 && follows(&l[0], &l[1]) && follows(&l[2], &l[3]) {
            let low = self.load_all(&l[..2], bytes)?;
            let high = self.load_all(&l[2..], bytes)?;
            return Some(self.joined(low, high));
        }
        None
    }
    fn joined(&mut self, low: Value, high: Value) -> Value {
        let low = make(self.w.f, Pure::Convert(Convert::Widen, Type::V256, low));
        let o = VectorOp { number: Some(1), ..plain(3, 1, 0x38, Type::V256) };
        self.w.f.pure(Pure::Vector(o, [Some(low), Some(high), None]))
    }
    fn load_all(&mut self, l: &[(usize, Place)], bytes: u32) -> Option<Value> {
        let at = l.iter().map(|x| x.0).min()?;
        let last = l.iter().map(|x| x.0).max()?;
        // Not if somebody writes there in between.
        for s in &self.old.blocks[self.block].steps[at..last] {
            if let Some(w) = self.memory.written(&s.effect) {
                if l.iter().any(|x| self.memory.touches(&w, x.1, bytes)) {
                    return None;
                }
            }
        }
        let v = self.step(at, Effect::Load(container(bytes * l.len() as u32)?, l[0].1))[0];
        self.united.push((at, l.iter().map(|x| x.0).collect()));
        Some(v)
    }
    /// The same done to each.
    fn computed(&mut self, t: &Tuple, depth: usize) -> Option<Value> {
        let bytes = self.bytes(t);
        let l: Option<Vec<(Binary, Value, Value)>> = t
            .iter()
            .map(|v| match self.old.values[*v].def {
                Def::Pure(Pure::Binary(o, a, b)) => Some((o, a, b)),
                _ => None,
            })
            .collect();
        let l = l?;
        let o = l[0].0;
        if l.iter().any(|x| x.0 != o) {
            return None;
        }
        // Whether an instruction for it exists.
        if o == Binary::MulHighUnsigned || !o.is_float() && matches!(self.old.type_of(t[0]), Type::F32 | Type::F64) {
            return None;
        }
        let a: Tuple = l.iter().map(|x| x.1).collect();
        if matches!(o, Binary::Shl | Binary::ShrUnsigned | Binary::ShrSigned | Binary::RotateRight) {
            let by = self.old.constant(l[0].2)? % (8 * bytes) as u64;
            if (o, bytes) == (Binary::ShrSigned, 8)
                || l.iter().any(|x| self.old.constant(x.2) != self.old.constant(l[0].2))
            {
                return None;
            }
            let (a, order) = self.straight(&a);
            let x = self.lanes(&a, depth + 1)?;
            let v = self.w.shifted(o, bytes, by as u32, x)?;
            return self.change_places(v, &order, bytes);
        }
        let mut b: Tuple = l.iter().map(|x| x.2).collect();
        let mut a = a;
        if o.commutes() && !o.is_float() {
            for n in 1..t.len() {
                let as_is = self.alike(a[0], a[n], n, 3) + self.alike(b[0], b[n], n, 3);
                let changed = self.alike(a[0], b[n], n, 3) + self.alike(b[0], a[n], n, 3);
                if changed > as_is {
                    std::mem::swap(&mut a[n], &mut b[n]);
                }
            }
        }
        let is_narrow = if (o, bytes) == (Binary::Mul, 8) {
            // Only of the low halves is there an instruction.
            let low = |l: &Self, t: &Tuple| t.iter().map(|v| l.low_of(*v)).collect::<Option<Tuple>>();
            (a, b) = (low(self, &a)?, low(self, &b)?);
            true
        } else {
            false
        };
        // If what it is made of is there in another order, it is made in that one.
        let (a, order) = self.straight(&a);
        let b: Tuple = {
            let mut l = b.clone();
            order.iter().enumerate().for_each(|(n, to)| l[*to] = b[n]);
            l
        };
        let x = self.lanes(&a, depth + 1)?;
        let y = self.lanes(&b, depth + 1)?;
        let v = if is_narrow {
            self.w.op(1, 0xf4, x, y)
        } else {
            self.w.both(o, bytes, x, y)?
        };
        if order.iter().enumerate().any(|(n, to)| n != *to) {
            // Others may want it as it is made.
            let mut made = t.clone();
            order.iter().enumerate().for_each(|(n, to)| made[*to] = t[n]);
            for (n, x) in made.iter().enumerate() {
                self.within.entry(*x).or_insert_with(|| (made.clone(), n));
            }
            self.made.insert(made, v);
        }
        self.change_places(v, &order, bytes)
    }
    /// `t` in the order in which it is there already, and where each of its numbers is in that.
    fn straight(&self, t: &Tuple) -> (Tuple, Vec<usize>) {
        match self.order_in(t) {
            Some(x) if !self.made.contains_key(t) => x,
            _ => (t.clone(), (0..t.len()).collect()),
        }
    }
    /// The number whose low half `v` is, with 0 above.
    fn low_of(&self, v: Value) -> Option<Value> {
        let f = self.old;
        match f.values[v].def {
            Def::Pure(Pure::Binary(Binary::And, a, b)) if f.constant(b) == Some(u32::MAX as u64) => Some(a),
            Def::Pure(Pure::Convert(Convert::ZeroExtend, _, a)) => match f.values[a].def {
                Def::Pure(Pure::Convert(Convert::Truncate, _, x)) if f.type_of(a) == Type::I32 => Some(x),
                _ => None,
            },
            _ => None,
        }
    }
    /// How well `v` goes into lane `n` of a register with `first` in its lane 0.
    fn alike(&self, first: Value, v: Value, n: usize, depth: usize) -> usize {
        if let (Some((a, i)), Some((b, j))) = (self.within.get(&first), self.within.get(&v)) {
            if a == b {
                return if i == j { 0 } else { 8 };
            }
        }
        if let (Some(a), Some(b)) = (self.load(first), self.load(v)) {
            let apart = b.1.offset as i64 - a.1.offset as i64;
            let is_next = a.1.base == b.1.base && apart == n as i64 * self.old.type_of(v).bytes() as i64;
            return if is_next { 8 } else { 1 };
        }
        match (&self.old.values[first].def, &self.old.values[v].def) {
            (Def::Pure(Pure::Const(..)), Def::Pure(Pure::Const(..))) => 4 * (first == v) as usize,
            (Def::Pure(Pure::Binary(o, a, b)), Def::Pure(Pure::Binary(p, c, d))) if o == p => {
                2 + if depth == 0 {
                    0
                } else {
                    let as_is = self.alike(*a, *c, n, depth - 1) + self.alike(*b, *d, n, depth - 1);
                    let changed = self.alike(*a, *d, n, depth - 1) + self.alike(*b, *c, n, depth - 1);
                    if o.commutes() {
                        as_is.max(changed)
                    } else {
                        as_is
                    }
                }
            }
            (Def::Pure(Pure::Convert(o, ..)), Def::Pure(Pure::Convert(p, ..))) if o == p => 2,
            _ => 0,
        }
    }
    /// One after the other into a register.
    fn gathered(&mut self, t: &Tuple) -> Option<Value> {
        let bytes = self.bytes(t);
        let mut l = vec![];
        for v in t {
            let v = match self.old.type_of(*v) {
                Type::I64 => make(self.w.f, Pure::Convert(Convert::Bits, Type::F64, *v)),
                Type::I32 => make(self.w.f, Pure::Convert(Convert::Bits, Type::F32, *v)),
                _ => *v,
            };
            l.push(make(self.w.f, Pure::Convert(Convert::Widen, Type::V128, v)));
        }
        // Pairs, until it is one.
        if bytes == 4 {
            l = l.chunks(2).map(|c| self.w.op(1, 0x62, c[0], c[1])).collect();
        }
        l = l.chunks(2).map(|c| self.w.op(1, 0x6c, c[0], c[1])).collect();
        Some(if l.len() == 2 { self.joined(l[0], l[1]) } else { l[0] })
    }
}
