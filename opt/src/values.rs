//! Values that are simpler, there once, and only if somebody wants them. [`make`] looks at one value and what it is made of;
//! [`simplify`] writes a whole body anew by it, and leaves out what nobody reads, ways that nobody takes, and parameters that
//! are the same however one comes.
use crate::{division, entity::Table, func::*, graph::Graph, interp};
use std::collections::{HashMap, HashSet};

/// `p`, or something simpler that is the same.
pub fn make(f: &mut Func, p: Pure) -> Value {
    match simpler(f, p) {
        Simpler::Is(v) => v,
        Simpler::To(p) => make(f, p),
        Simpler::No(p) => f.pure(p),
    }
}
enum Simpler {
    Is(Value),
    /// This in its place, which may be simpler still.
    To(Pure),
    No(Pure),
}
fn simpler(f: &mut Func, p: Pure) -> Simpler {
    use Simpler::*;
    let c = |v: Value| f.constant(v);
    // Of numbers alone. Not a NaN: its bits differ between machines.
    let known: Option<Vec<u64>> = p.operands().map(c).collect();
    let is_apart = match p {
        Pure::Const(..)
        | Pure::Select(..)
        | Pure::SlotAddress(..)
        | Pure::SymbolAddress(..)
        | Pure::ThreadAddress(_)
        | Pure::Vector(..) => true,
        Pure::Convert(o, ..) => matches!(o, Convert::Low | Convert::Widen),
        _ => false,
    };
    if let (Some(l), false) = (known, is_apart) {
        let (from, to) = (p.operands().next().map_or(Type::I64, |v| f.type_of(v)), f.result_of(&p));
        let bits = interp::compute(&p, from, &l);
        let is_nan =
            to == Type::F64 && f64::from_bits(bits).is_nan() || to == Type::F32 && f32::from_bits(bits as u32).is_nan();
        if !is_nan {
            return To(Pure::Const(to, bits));
        }
    }
    match p {
        Pure::Binary(o, a, b) => binary(f, o, a, b),
        Pure::Compare(o, a, b) => compare(f, o, a, b),
        Pure::Select(_, a, b) if a == b => Is(a),
        Pure::Select(q, a, b) => match (f.constant(q), f.constant(a), f.constant(b)) {
            (Some(q), ..) => Is(if q != 0 { a } else { b }),
            (_, Some(1), Some(0)) if f.type_of(a) == Type::BOOL && is_truth(f, q) => Is(q),
            _ => No(p),
        },
        Pure::Convert(o, to, a) => convert(f, o, to, a),
        p => No(p),
    }
}
/// Is it surely 0 or 1?
fn is_truth(f: &Func, v: Value) -> bool {
    match f.values[v].def {
        Def::Pure(Pure::Compare(..)) => true,
        Def::Pure(Pure::Const(_, n)) => n < 2,
        Def::Pure(Pure::Binary(Binary::And, a, b)) => is_truth(f, a) || is_truth(f, b),
        Def::Pure(Pure::Binary(Binary::Or | Binary::Xor, a, b)) => is_truth(f, a) && is_truth(f, b),
        Def::Pure(Pure::Select(_, a, b)) => is_truth(f, a) && is_truth(f, b),
        _ => false,
    }
}
fn binary(f: &mut Func, o: Binary, a: Value, b: Value) -> Simpler {
    use {Binary::*, Simpler::*};
    let t = f.type_of(a);
    // A constant comes second, and of two others the older one first.
    if o.commutes()
        && (f.constant(a).is_some() && f.constant(b).is_none()
            || f.constant(a).is_some() == f.constant(b).is_some() && a > b)
    {
        return To(Pure::Binary(o, b, a));
    }
    let same = Pure::Binary(o, a, b);
    if o.is_float() {
        return No(same);
    }
    let zero = Pure::Const(t, 0);
    let Some(n) = f.constant(b) else {
        return match o {
            Sub | Xor if a == b => To(zero),
            And | Or if a == b => Is(a),
            _ => No(same),
        };
    };
    let inner = match f.values[a].def {
        Def::Pure(p) => Some(p),
        _ => None,
    };
    match (o, n) {
        (Add | Sub | Or | Xor, 0) | (Mul, 1) => return Is(a),
        (Shl | ShrUnsigned | ShrSigned | RotateRight, n) if n % t.bits() as u64 == 0 => return Is(a),
        (Mul | And | MulHighUnsigned, 0) => return To(zero),
        (And, n) if n == t.mask() => return Is(a),
        (Or, n) if n == t.mask() => return Is(b),
        (Sub, n) => {
            let less = f.number(t, (n as i64).wrapping_neg());
            return To(Pure::Binary(Add, a, less));
        }
        (Mul, n) if n.is_power_of_two() => {
            let by = f.number(t, n.trailing_zeros() as i64);
            return To(Pure::Binary(Shl, a, by));
        }
        _ => {}
    }
    match inner {
        // Two constants become one.
        Some(Pure::Binary(i, x, y)) if i == o && matches!(o, Add | Mul | And | Or | Xor) && f.constant(y).is_some() => {
            let both = make(f, Pure::Binary(o, y, b));
            To(Pure::Binary(o, x, both))
        }
        Some(Pure::SlotAddress(s, at)) if o == Add => match i32::try_from(at as i64 + n as i64) {
            Ok(at) => To(Pure::SlotAddress(s, at)),
            Err(_) => No(same),
        },
        Some(Pure::SymbolAddress(s, at)) if o == Add => match i32::try_from(at as i64 + n as i64) {
            Ok(at) => To(Pure::SymbolAddress(s, at)),
            Err(_) => No(same),
        },
        _ => No(same),
    }
}
fn compare(f: &mut Func, o: Compare, a: Value, b: Value) -> Simpler {
    use {Compare::*, Simpler::*};
    let truth = |yes: bool| To(Pure::Const(Type::BOOL, yes as u64));
    let same = Pure::Compare(o, a, b);
    if a == b && !o.is_float() {
        return truth(matches!(o, Equal | LessEqualUnsigned | LessEqualSigned));
    }
    if matches!(o, Equal | NotEqual | FloatEqual | FloatNotEqual)
        && (f.constant(a).is_some() && f.constant(b).is_none()
            || f.constant(a).is_some() == f.constant(b).is_some() && a > b)
    {
        return To(Pure::Compare(o, b, a));
    }
    match (o, f.constant(b)) {
        // Nothing is below 0, and all is at least that.
        (LessUnsigned, Some(0)) => truth(false),
        (LessEqualUnsigned, Some(0)) => To(Pure::Compare(Equal, a, b)),
        (LessUnsigned, Some(1)) => {
            let zero = f.number(f.type_of(a), 0);
            To(Pure::Compare(Equal, a, zero))
        }
        (LessUnsigned, _) if f.constant(a) == Some(0) => To(Pure::Compare(NotEqual, b, a)),
        (LessEqualUnsigned, _) if f.constant(a) == Some(0) => truth(true),
        (LessEqualUnsigned, _) if f.constant(a) == Some(1) => {
            let zero = f.number(f.type_of(a), 0);
            To(Pure::Compare(NotEqual, b, zero))
        }
        (NotEqual, Some(0)) if f.type_of(a) == Type::BOOL && is_truth(f, a) => Is(a),
        (Equal, Some(0)) => match f.values[a].def {
            // Not for floats: neither may be true.
            Def::Pure(Pure::Compare(i, x, y)) => match i {
                Equal => To(Pure::Compare(NotEqual, x, y)),
                NotEqual => To(Pure::Compare(Equal, x, y)),
                LessUnsigned => To(Pure::Compare(LessEqualUnsigned, y, x)),
                LessEqualUnsigned => To(Pure::Compare(LessUnsigned, y, x)),
                LessSigned => To(Pure::Compare(LessEqualSigned, y, x)),
                LessEqualSigned => To(Pure::Compare(LessSigned, y, x)),
                FloatEqual => To(Pure::Compare(FloatNotEqual, x, y)),
                FloatNotEqual => To(Pure::Compare(FloatEqual, x, y)),
                FloatLess | FloatLessEqual => No(same),
            },
            _ => No(same),
        },
        _ => No(same),
    }
}
fn convert(f: &mut Func, o: Convert, to: Type, a: Value) -> Simpler {
    use {Convert::*, Simpler::*};
    let same = Pure::Convert(o, to, a);
    let Def::Pure(Pure::Convert(i, middle, x)) = f.values[a].def else {
        return No(same);
    };
    let from = f.type_of(x);
    match (o, i) {
        (Bits, Bits) | (Low, Widen) if from == to => Is(x),
        (Low, Low) | (Widen, Widen) => To(Pure::Convert(o, to, x)),
        (Truncate, Truncate) | (ZeroExtend, ZeroExtend) | (SignExtend, SignExtend) => To(Pure::Convert(o, to, x)),
        // What was added in front goes again.
        (Truncate, ZeroExtend | SignExtend) if from == to => Is(x),
        (Truncate, ZeroExtend | SignExtend) if to.bits() < from.bits() => To(Pure::Convert(Truncate, to, x)),
        (Truncate, ZeroExtend | SignExtend) => To(Pure::Convert(i, to, x)),
        (SignExtend, ZeroExtend) => To(Pure::Convert(ZeroExtend, to, x)),
        (ZeroExtend, Truncate) if from == to => {
            let low = f.number(to, middle.mask() as i64);
            To(Pure::Binary(Binary::And, x, low))
        }
        _ => No(same),
    }
}

/// A place whose base has no constant to add any more.
pub fn place(f: &mut Func, mut p: Place) -> Place {
    while let Def::Pure(Pure::Binary(Binary::Add, base, by)) = f.values[p.base].def {
        let Some(offset) = f.constant(by).and_then(|n| i32::try_from(p.offset as i64 + n as i64).ok()) else {
            break;
        };
        p = Place { base, offset };
    }
    if let Def::Pure(Pure::SlotAddress(s, at)) = f.values[p.base].def {
        if let Some(offset) = p.offset.checked_add(at) {
            p = Place { base: f.pure(Pure::SlotAddress(s, 0)), offset };
        }
    }
    p
}

/// The values of a body in terms of another that is being made from it.
#[derive(Default)]
pub struct Renamed(HashMap<Value, Value>);
impl Renamed {
    pub fn set(&mut self, old: Value, new: Value) {
        self.0.insert(old, new);
    }
    /// `v` of `old` in `new`: what only computes is made there, all else has to be known.
    pub fn of(&mut self, old: &Func, new: &mut Func, v: Value) -> Value {
        if let Some(&n) = self.0.get(&v) {
            return n;
        }
        let Def::Pure(p) = old.values[v].def else {
            panic!("{v:?} is read before it is there")
        };
        let p = p.map(|o| self.of(old, new, o));
        let n = make(new, p);
        self.0.insert(v, n);
        n
    }
    pub fn effect(&mut self, old: &Func, new: &mut Func, e: &Effect) -> Effect {
        let mut e = e.clone();
        for v in e.operands_mut() {
            *v = self.of(old, new, *v);
        }
        match &mut e {
            Effect::Load(_, p) | Effect::Store(p, _) | Effect::Atomic(_, p, _) => *p = place(new, *p),
            Effect::Copy { to, from, .. } => (*to, *from) = (place(new, *to), place(new, *from)),
            Effect::Divide(..) | Effect::Call { .. } | Effect::Hide(_) => {}
        }
        e
    }
    pub fn place(&mut self, old: &Func, new: &mut Func, p: Place) -> Place {
        let base = self.of(old, new, p.base);
        place(new, Place { base, ..p })
    }
    pub fn all(&mut self, old: &Func, new: &mut Func, l: &[Value]) -> Vec<Value> {
        l.iter().map(|v| self.of(old, new, *v)).collect()
    }
}

/// What each parameter always is, if it is always the same: another value that is there already.
fn always(f: &Func, g: &Graph) -> HashMap<Value, Value> {
    // At first nothing is known of any; what turns out to be of its own stays so. Until nothing changes.
    let mut is: HashMap<Value, Value> = HashMap::new();
    loop {
        let mut changed = false;
        for &b in &g.order {
            for (n, &p) in f.blocks[b].parameters.iter().enumerate() {
                if b == f.entry() || is.get(&p) == Some(&p) {
                    changed |= is.insert(p, p) != Some(p);
                    continue;
                }
                let passed = g.before[b]
                    .iter()
                    .flat_map(|from| f.blocks[*from].end.edges().filter(|e| e.to == b));
                let mut found = None;
                for v in passed.map(|e| e.arguments[n]) {
                    let v = match f.values[v].def {
                        // Not known yet: it may still be the same.
                        Def::Parameter(_) => match is.get(&v) {
                            Some(&v) => v,
                            None => continue,
                        },
                        _ => v,
                    };
                    found = match found {
                        None => Some(v),
                        Some(x) if x == v => Some(v),
                        Some(_) => Some(p),
                    };
                }
                if let Some(v) = found {
                    changed |= is.insert(p, v) != Some(v);
                }
            }
        }
        if !changed {
            is.retain(|p, v| p != v);
            return is;
        }
    }
}
/// Which values somebody reads in the end.
fn wanted(f: &Func, g: &Graph, known: &HashMap<Value, Value>) -> Table<Value, bool> {
    let mut wanted = Table::filled(f.values.len(), false);
    let mut makers: HashMap<Value, (Block, usize)> = HashMap::new();
    let mut todo: Vec<Value> = vec![];
    for &b in &g.order {
        for (n, s) in f.blocks[b].steps.iter().enumerate() {
            if !s.effect.is_idle() {
                todo.extend(s.effect.operands());
            }
            makers.extend(s.results.iter().map(|r| (*r, (b, n))));
        }
        match &f.blocks[b].end {
            End::Branch(v, ..) => todo.push(*v),
            End::Return(l) => todo.extend(l),
            End::Jump(_) | End::Trap(_) | End::Unreachable => {}
        }
    }
    while let Some(v) = todo.pop() {
        if std::mem::replace(&mut wanted[v], true) {
            continue;
        }
        if let Some(&is) = known.get(&v) {
            todo.push(is);
            continue;
        }
        match f.values[v].def {
            Def::Pure(p) => todo.extend(p.operands()),
            Def::Parameter(b) => {
                let n = f.blocks[b]
                    .parameters
                    .iter()
                    .position(|p| *p == v)
                    .expect("a parameter of its block");
                let edges = g.before[b]
                    .iter()
                    .flat_map(|from| f.blocks[*from].end.edges().filter(|e| e.to == b));
                todo.extend(edges.map(|e| e.arguments[n]));
            }
            Def::Result(_) => {
                let (b, n) = makers[&v];
                todo.extend(f.blocks[b].steps[n].effect.operands());
            }
        }
    }
    wanted
}

/// The same body, simpler.
pub fn simplify(old: &Func) -> Func {
    simplify_with(old, &HashMap::new(), &HashSet::new())
}
/// `known`: what results of steps are, values that are there before them.
/// `idle`: steps that can go.
pub fn simplify_with(old: &Func, known: &HashMap<Value, Value>, idle: &HashSet<(Block, usize)>) -> Func {
    let g = Graph::of(old);
    let (always, wanted) = (always(old, &g), wanted(old, &g, known));
    let mut new = Func::default();
    new.slots = old.slots.clone();
    new.has_room = old.has_room;
    new.own = old.own;
    let mut names = Renamed::default();
    let is_kept = |p: &Value| wanted[*p] && !always.contains_key(p);
    // A block that only one jump leads to goes on where that is; so it gets none of its own.
    let joins = |b: Block| match g.before[b][..] {
        [from] if b != old.entry() => matches!(old.blocks[from].end, End::Jump(_)).then_some(from),
        _ => None,
    };
    let mut place_of: HashMap<Block, Block> = HashMap::new();
    for &b in &g.order {
        let to = match joins(b) {
            Some(from) => place_of[&from],
            None => new.block(),
        };
        place_of.insert(b, to);
        if joins(b).is_none() {
            // The entry keeps all: whoever calls passes them.
            for &p in old.blocks[b].parameters.iter().filter(|p| b == old.entry() || is_kept(p)) {
                let n = new.parameter(to, old.type_of(p));
                names.set(p, n);
            }
        }
    }
    for &b in &g.order {
        let at = place_of[&b];
        for &p in &old.blocks[b].parameters {
            if let (Some(&v), true) = (always.get(&p), wanted[p]) {
                let n = names.of(old, &mut new, v);
                names.set(p, n);
            }
        }
        for (n, s) in old.blocks[b].steps.iter().enumerate() {
            if s.effect.is_idle() && !s.results.iter().any(|r| wanted[*r]) || idle.contains(&(b, n)) {
                continue;
            }
            if let [r] = s.results[..] {
                if let Some(&v) = known.get(&r) {
                    let n = names.of(old, &mut new, v);
                    names.set(r, n);
                    continue;
                }
            }
            let e = names.effect(old, &mut new, &s.effect);
            if let Effect::Divide(o, a, b) = e {
                if let Some(v) = division::by_constant(&mut new, o, a, b) {
                    names.set(s.results[0], v);
                    continue;
                }
            }
            for (&r, n) in s.results.iter().zip(new.step(at, e)) {
                names.set(r, n);
            }
        }
        let edge = |new: &mut Func, names: &mut Renamed, e: &Edge| {
            let kept: Vec<Value> = old.blocks[e.to]
                .parameters
                .iter()
                .zip(&e.arguments)
                .filter(|(p, _)| is_kept(p))
                .map(|x| *x.1)
                .collect();
            Edge { to: place_of[&e.to], arguments: names.all(old, new, &kept) }
        };
        let end = match &old.blocks[b].end {
            End::Jump(e) if joins(e.to).is_some() => {
                // What is passed there is what its parameters are, and it writes the end.
                for (&p, &v) in old.blocks[e.to].parameters.iter().zip(&e.arguments).filter(|(p, _)| is_kept(p)) {
                    let n = names.of(old, &mut new, v);
                    names.set(p, n);
                }
                continue;
            }
            End::Jump(e) => End::Jump(edge(&mut new, &mut names, e)),
            End::Branch(v, yes, no) => {
                let v = names.of(old, &mut new, *v);
                let (yes, no) = (edge(&mut new, &mut names, yes), edge(&mut new, &mut names, no));
                match new.constant(v) {
                    Some(0) => End::Jump(no),
                    Some(_) => End::Jump(yes),
                    None if yes == no => End::Jump(yes),
                    None => End::Branch(v, yes, no),
                }
            }
            End::Return(l) => End::Return(names.all(old, &mut new, l)),
            End::Trap(t) => End::Trap(*t),
            End::Unreachable => End::Unreachable,
        };
        new.blocks[at].end = end;
    }
    new
}
