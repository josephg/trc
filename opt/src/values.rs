//! Values that are simpler, there once, and only if somebody wants them. [`make`] looks at one value and what it is made of;
//! [`simplify`] writes a whole body anew by it, and leaves out what nobody reads, ways that nobody takes, and parameters that
//! are the same however one comes.
use crate::map::{HashMap, HashSet};
use crate::{division, entity::Table, func::*, graph::Graph, interp};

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
            // Truths, perhaps made wider: `q && a`, `q || b`.
            (_, _, Some(0)) if is_truth(f, q) && is_truth(f, a) => {
                let (a, t) = (narrow(f, a), f.type_of(b));
                let both = make(f, Pure::Binary(Binary::And, q, a));
                Is(widened(f, both, t))
            }
            (_, Some(1), _) if is_truth(f, q) && is_truth(f, b) => {
                let (b, t) = (narrow(f, b), f.type_of(a));
                let one = make(f, Pure::Binary(Binary::Or, q, b));
                Is(widened(f, one, t))
            }
            _ => No(p),
        },
        Pure::Convert(o, to, a) => convert(f, o, to, a),
        p => No(p),
    }
}
/// A truth as it was before it was made wider.
fn narrow(f: &mut Func, v: Value) -> Value {
    match f.values[v].def {
        _ if f.type_of(v) == Type::BOOL => v,
        Def::Pure(Pure::Convert(Convert::ZeroExtend, _, x)) if f.type_of(x) == Type::BOOL => x,
        _ => make(f, Pure::Convert(Convert::Truncate, Type::BOOL, v)),
    }
}
fn widened(f: &mut Func, v: Value, t: Type) -> Value {
    if t == Type::BOOL {
        v
    } else {
        make(f, Pure::Convert(Convert::ZeroExtend, t, v))
    }
}
/// `x` as `x >= low && x <= high`, if that is what the truths `a` and `b` say together.
fn within(f: &Func, a: Value, b: Value) -> Option<(Value, u64, u64)> {
    let of = |v: Value| match f.values[v].def {
        Def::Pure(Pure::Compare(o, x, y)) => match (o, f.constant(x), f.constant(y)) {
            (Compare::LessEqualUnsigned, Some(n), None) => Some((y, n, f.type_of(y).mask())),
            (Compare::LessUnsigned, Some(n), None) => Some((y, n.checked_add(1)?, f.type_of(y).mask())),
            (Compare::LessEqualUnsigned, None, Some(n)) => Some((x, 0, n)),
            (Compare::LessUnsigned, None, Some(n)) => Some((x, 0, n.checked_sub(1)?)),
            _ => None,
        },
        _ => None,
    };
    let ((x, a, b), (y, c, d)) = (of(a)?, of(b)?);
    (x == y && a.max(c) <= b.min(d)).then_some((x, a.max(c), b.min(d)))
}
/// `x` and `d - 1`, if `v` is the rest of a signed division of `x` by `d`, a power of two, as `division` writes it.
fn low_bits(f: &Func, v: Value) -> Option<(Value, u64)> {
    let of = |v: Value| match f.values[v].def {
        Def::Pure(Pure::Binary(o, a, b)) => Some((o, a, b)),
        _ => None,
    };
    let (Binary::Sub, x, whole) = of(v)? else { return None };
    let (Binary::Shl, q, n) = of(whole)? else { return None };
    let (Binary::ShrSigned, sum, m) = of(q)? else {
        return None;
    };
    let (Binary::Add, a, b) = of(sum)? else { return None };
    let more = if a == x { b } else { a };
    let (Binary::ShrUnsigned, sign, by) = of(more)? else {
        return None;
    };
    let bits = f.type_of(x).bits() as u64;
    // The sign bit alone may come at once from `x`.
    let is_sign = sign == x && f.constant(by) == Some(bits - 1) && f.constant(n) == Some(1)
        || matches!(of(sign), Some((Binary::ShrSigned, y, all)) if y == x && f.constant(all) == Some(bits - 1));
    let (n, by) = (f.constant(n).filter(|x| Some(*x) == f.constant(m))?, f.constant(by)?);
    ((a == x || b == x) && is_sign && by == bits - n).then_some((x, (1 << n) - 1))
}
/// Is it surely 0 or 1?
fn is_truth(f: &Func, v: Value) -> bool {
    match f.values[v].def {
        Def::Pure(Pure::Compare(..)) => true,
        Def::Pure(Pure::Const(_, n)) => n < 2,
        Def::Pure(Pure::Convert(Convert::ZeroExtend, _, x)) => is_truth(f, x),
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
        if o == And && t == Type::BOOL {
            if let Some((x, low, high)) = within(f, a, b) {
                let t = f.type_of(x);
                let (less, most) = (f.number(t, low as i64), f.number(t, (high - low) as i64));
                let from = make(f, Pure::Binary(Sub, x, less));
                return To(Pure::Compare(Compare::LessEqualUnsigned, from, most));
            }
        }
        if o == Sub && a != b {
            if let Some(p) = difference(f, a, b) {
                return p;
            }
        }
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
        // Away and back: the bits that were lost are 0.
        Some(Pure::Binary(i, x, y))
            if matches!((o, i), (ShrUnsigned, Shl) | (Shl, ShrUnsigned)) && f.constant(y) == Some(n) =>
        {
            let bits = if o == Shl {
                t.mask() << n & t.mask()
            } else {
                t.mask() >> n
            };
            let bits = f.number(t, bits as i64);
            To(Pure::Binary(And, x, bits))
        }
        // The constant comes last, so that `a[i]` and `a[i + 1]` have the same beginning.
        Some(Pure::Binary(Add, x, y)) if matches!(o, Shl | Mul) && f.constant(y).is_some() => {
            let (all, more) = (make(f, Pure::Binary(o, x, b)), make(f, Pure::Binary(o, y, b)));
            To(Pure::Binary(Add, all, more))
        }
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
/// `v` as something with a constant added.
fn with_constant(f: &Func, v: Value) -> (Value, u64) {
    match f.values[v].def {
        Def::Pure(Pure::Binary(Binary::Add, x, n)) => f.constant(n).map_or((v, 0), |n| (x, n)),
        _ => (v, 0),
    }
}
/// `a - b`, if both have something in common.
fn difference(f: &mut Func, a: Value, b: Value) -> Option<Simpler> {
    let t = f.type_of(a);
    let number = |n: u64| Simpler::To(Pure::Const(t, n & t.mask()));
    if let (Def::Pure(p), Def::Pure(q)) = (f.values[a].def, f.values[b].def) {
        let apart = |x: i32, y: i32| number((x as i64 - y as i64) as u64);
        match (p, q) {
            (Pure::SlotAddress(s, x), Pure::SlotAddress(z, y)) if s == z => return Some(apart(x, y)),
            (Pure::SymbolAddress(s, x), Pure::SymbolAddress(z, y)) if s == z => return Some(apart(x, y)),
            _ => {}
        }
    }
    let sum = |v: Value| match f.values[v].def {
        Def::Pure(Pure::Binary(Binary::Add, x, y)) => Some((x, y)),
        _ => None,
    };
    match sum(a) {
        Some((x, y)) if x == b => return Some(Simpler::Is(y)),
        Some((x, y)) if y == b => return Some(Simpler::Is(x)),
        _ => {}
    }
    let ((x, m), (y, n)) = (with_constant(f, a), with_constant(f, b));
    if x == y {
        return Some(number(m.wrapping_sub(n)));
    }
    if n == 0 {
        return None;
    }
    // One addition in place of two.
    let less = make(f, Pure::Binary(Binary::Sub, x, y));
    let by = f.number(t, m.wrapping_sub(n) as i64);
    Some(Simpler::To(Pure::Binary(Binary::Add, less, by)))
}
/// What `v` is the sum of.
fn sum(f: &Func, v: Value) -> Option<[Value; 2]> {
    match f.values[v].def {
        Def::Pure(Pure::Binary(Binary::Add, x, y)) => Some([x, y]),
        _ => None,
    }
}
/// `a == b` as another two that are the same just then: without what is added to both.
fn without_common(f: &mut Func, a: Value, b: Value) -> Option<(Value, Value)> {
    let (one, other) = (sum(f, a), sum(f, b));
    match (one, other) {
        (Some([x, y]), Some([z, w])) => {
            if x == z {
                return Some((y, w));
            } else if x == w {
                return Some((y, z));
            } else if y == z {
                return Some((x, w));
            } else if y == w {
                return Some((x, z));
            }
        }
        _ => {}
    }
    let zero = f.number(f.type_of(a), 0);
    let rest = |l: Option<[Value; 2]>, v: Value| {
        let [x, y] = l?;
        (x == v).then_some(y).or((y == v).then_some(x))
    };
    rest(one, b).or(rest(other, a)).map(|v| (v, zero))
}
/// What says the opposite: for `<` and `<=` with the two sides changed. Not for `<` of floats: neither may be true.
fn negated(o: Compare) -> Option<Compare> {
    use Compare::*;
    Some(match o {
        Equal => NotEqual,
        NotEqual => Equal,
        LessUnsigned => LessEqualUnsigned,
        LessEqualUnsigned => LessUnsigned,
        LessSigned => LessEqualSigned,
        LessEqualSigned => LessSigned,
        FloatEqual => FloatNotEqual,
        FloatNotEqual => FloatEqual,
        FloatLess | FloatLessEqual => return None,
    })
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
    if matches!(o, Equal | NotEqual) && f.constant(b).is_none() {
        if let Some((x, y)) = without_common(f, a, b) {
            return To(Pure::Compare(o, x, y));
        }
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
        (NotEqual | Equal, Some(0)) if f.type_of(a) != Type::BOOL && is_truth(f, a) => {
            let (a, zero) = (narrow(f, a), f.number(Type::BOOL, 0));
            To(Pure::Compare(o, a, zero))
        }
        (NotEqual | Equal, Some(0)) if low_bits(f, a).is_some() => {
            let (x, mask) = low_bits(f, a).expect("just asked");
            let mask = f.number(f.type_of(x), mask as i64);
            let low = make(f, Pure::Binary(Binary::And, x, mask));
            To(Pure::Compare(o, low, b))
        }
        // Of a difference: are the two the same? And with something added: is it that much less?
        (NotEqual | Equal, Some(n)) => match f.values[a].def {
            Def::Pure(Pure::Binary(Binary::Sub, x, y)) if n == 0 => To(Pure::Compare(o, x, y)),
            Def::Pure(Pure::Binary(Binary::Xor, x, y)) if n == 0 => To(Pure::Compare(o, x, y)),
            Def::Pure(Pure::Binary(Binary::Add, x, y)) if f.constant(y).is_some() => {
                let less = make(f, Pure::Binary(Binary::Sub, b, y));
                To(Pure::Compare(o, x, less))
            }
            Def::Pure(Pure::Convert(Convert::ZeroExtend, _, x)) => {
                let t = f.type_of(x);
                if n > t.mask() {
                    truth(o == NotEqual)
                } else {
                    let n = f.number(t, n as i64);
                    To(Pure::Compare(o, x, n))
                }
            }
            Def::Pure(Pure::Compare(i, x, y)) if o == Equal && n == 0 => match negated(i) {
                Some(i) if matches!(i, Equal | NotEqual | FloatEqual | FloatNotEqual) => To(Pure::Compare(i, x, y)),
                Some(i) => To(Pure::Compare(i, y, x)),
                None => No(same),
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

/// What is at `p`, if that never changes.
fn constant_at(f: &Func, p: Place, t: Type) -> Option<u64> {
    let Def::Pure(Pure::SymbolAddress(s, at)) = f.values[p.base].def else {
        return None;
    };
    f.data.get(&s)?.number(at as i64 + p.offset as i64, t)
}
/// A place whose base has no constant to add any more.
pub fn place(f: &mut Func, mut p: Place) -> Place {
    while let Def::Pure(Pure::Binary(Binary::Add, base, by)) = f.values[p.base].def {
        let Some(offset) = f.constant(by).and_then(|n| i32::try_from(p.offset as i64 + n as i64).ok()) else {
            break;
        };
        p = Place { base, offset };
    }
    // Also in one of the things that it is the sum of.
    if let Def::Pure(Pure::Binary(Binary::Add, a, b)) = f.values[p.base].def {
        let ((x, m), (y, n)) = (with_constant(f, a), with_constant(f, b));
        let more = (p.offset as i64).wrapping_add(m as i64);
        if let (true, Ok(offset)) = (x != a || y != b, i32::try_from(more.wrapping_add(n as i64))) {
            let base = make(f, Pure::Binary(Binary::Add, x, y));
            return place(f, Place { base, offset });
        }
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
pub struct Renamed {
    is: HashMap<Value, Value>,
    /// Slots that are to be aligned to more than the frame is: by hand.
    aligned: HashMap<Slot, u32>,
}
impl Renamed {
    pub fn set(&mut self, old: Value, new: Value) {
        self.is.insert(old, new);
    }
    /// `v` of `old` in `new`: what only computes is made there, all else has to be known.
    pub fn of(&mut self, old: &Func, new: &mut Func, v: Value) -> Value {
        if let Some(&n) = self.is.get(&v) {
            return n;
        }
        let Def::Pure(p) = old.values[v].def else {
            panic!("{v:?} is read before it is there")
        };
        let p = p.map(|o| self.of(old, new, o));
        let n = match p {
            Pure::SlotAddress(s, at) if self.aligned.contains_key(&s) => {
                let align = self.aligned[&s] as i64;
                let (more, mask) = (new.number(Type::PTR, align - 16), new.number(Type::PTR, -align));
                let start = new.pure(Pure::SlotAddress(s, 0));
                let last = new.pure(Pure::Binary(Binary::Add, start, more));
                let first = new.pure(Pure::Binary(Binary::And, last, mask));
                let at = new.number(Type::PTR, at as i64);
                make(new, Pure::Binary(Binary::Add, first, at))
            }
            p => make(new, p),
        };
        self.is.insert(v, n);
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
    let mut is: HashMap<Value, Value> = HashMap::default();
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
            break;
        }
    }
    // While that was going on, one may have been taken for its own because another was not what it is now. Of those that are left,
    // some have only one other value on all their ways.
    let of = |v: Value, is: &HashMap<Value, Value>| {
        let mut v = v;
        while let Some(&x) = is.get(&v).filter(|x| **x != v) {
            v = x;
        }
        v
    };
    // Some may name each other in a circle: then nothing is known of the one where it closes.
    for &p in &g
        .order
        .iter()
        .flat_map(|b| &f.blocks[*b].parameters)
        .copied()
        .collect::<Vec<_>>()
    {
        let mut seen = HashSet::from_iter([p]);
        let mut v = p;
        while let Some(&x) = is.get(&v).filter(|x| **x != v) {
            if !seen.insert(x) {
                is.insert(v, v);
                break;
            }
            v = x;
        }
    }
    let mut changed = true;
    while std::mem::take(&mut changed) {
        for &b in g.order.iter().filter(|b| **b != f.entry()) {
            for (n, &p) in f.blocks[b].parameters.iter().enumerate() {
                if is.get(&p) != Some(&p) {
                    continue;
                }
                let edges = g.before[b]
                    .iter()
                    .flat_map(|from| f.blocks[*from].end.edges().filter(|e| e.to == b));
                let mut others = edges.map(|e| of(e.arguments[n], &is)).filter(|v| *v != p);
                if let Some(first) = others.next() {
                    if others.all(|v| v == first) {
                        is.insert(p, first);
                        changed = true;
                    }
                }
            }
        }
    }
    let all: Vec<Value> = is.keys().copied().collect();
    all.into_iter().filter(|p| of(*p, &is) != *p).map(|p| (p, of(p, &is))).collect()
}
/// Which values somebody reads in the end.
fn wanted(f: &Func, g: &Graph, known: &HashMap<Value, Value>) -> Table<Value, bool> {
    let mut wanted = Table::filled(f.values.len(), false);
    let mut makers: HashMap<Value, (Block, usize)> = HashMap::default();
    let mut todo: Vec<Value> = vec![];
    for &b in &g.order {
        for (n, s) in f.blocks[b].steps.iter().enumerate() {
            if !s.effect.is_idle() {
                todo.extend(s.effect.operands());
            }
            makers.extend(s.results.iter().map(|r| (*r, (b, n))));
        }
        match &f.blocks[b].end {
            End::Branch(v, ..) | End::Switch(v, ..) => todo.push(*v),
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
    simplify_with(old, &HashMap::default(), &HashSet::default())
}
/// Gives each place in the frame that wants to be aligned to more than 16 room for that, if somebody else gets its address; nobody
/// else can tell.
pub fn align(old: &Func) -> Func {
    let shared = crate::known::shared(old, &Graph::of(old));
    let mut f = old.clone();
    let mut aligned = HashMap::default();
    for s in f.slots.keys().collect::<Vec<_>>() {
        let slot = &mut f.slots[s];
        if slot.align > 16 {
            if shared[s] && slot.bytes > 0 {
                aligned.insert(s, slot.align);
                slot.bytes += slot.align - 16;
            }
            slot.align = 16;
        }
    }
    if aligned.is_empty() {
        return f;
    }
    rewrite(&f, &HashMap::default(), &HashSet::default(), Renamed { aligned, ..Renamed::default() })
}
/// `known`: what results of steps are, values that are there before them.
/// `idle`: steps that can go.
pub fn simplify_with(old: &Func, known: &HashMap<Value, Value>, idle: &HashSet<(Block, usize)>) -> Func {
    rewrite(old, known, idle, Renamed::default())
}
/// So many empty blocks in a row are passed over.
const PASSED: usize = 8;
fn rewrite(old: &Func, known: &HashMap<Value, Value>, idle: &HashSet<(Block, usize)>, mut names: Renamed) -> Func {
    let g = Graph::of(old);
    let (always, wanted) = (always(old, &g), wanted(old, &g, known));
    let mut new = Func::default();
    new.slots = old.slots.clone();
    new.has_room = old.has_room;
    new.promises = old.promises.clone();
    new.own = old.own;
    new.data = old.data.clone();
    let is_kept = |p: &Value| wanted[*p] && !always.contains_key(p);
    // A block that only one jump leads to goes on where that is; so it gets none of its own.
    let joins = |b: Block| match g.before[b][..] {
        [from] if b != old.entry() => matches!(old.blocks[from].end, End::Jump(_)).then_some(from),
        _ => None,
    };
    let mut place_of: HashMap<Block, Block> = HashMap::default();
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
            if let Effect::Load(t, p) = e {
                if let Some(n) = constant_at(&new, p, t) {
                    let v = new.pure(Pure::Const(t, n));
                    names.set(s.results[0], v);
                    continue;
                }
            }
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
        // A block that does nothing but go back to where its loop begins is passed over, so that a loop of one block is one. What it
        // passes was there before it. Others stay: `choice` wants both arms of a question.
        let over = |e: &Edge| {
            let mut e = e.clone();
            for _ in 0..PASSED {
                let data = &old.blocks[e.to];
                match &data.end {
                    End::Jump(next)
                        if data.steps.is_empty()
                            && data.parameters.is_empty()
                            && next.to != e.to
                            && g.before[e.to].len() == 1
                            && g.dominates(next.to, b)
                            && joins(next.to).is_none() =>
                    {
                        e = next.clone()
                    }
                    _ => break,
                }
            }
            e
        };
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
            End::Jump(e) => End::Jump(edge(&mut new, &mut names, &over(e))),
            End::Branch(v, yes, no) => {
                let v = names.of(old, &mut new, *v);
                let (far_yes, far_no) = (over(yes), over(no));
                // Two ways to one block that pass different things nobody could tell apart.
                let is_clear = far_yes.to != far_no.to || far_yes == far_no;
                let (yes, no) = if is_clear { (&far_yes, &far_no) } else { (yes, no) };
                let (yes, no) = (edge(&mut new, &mut names, yes), edge(&mut new, &mut names, no));
                match new.constant(v) {
                    Some(0) => End::Jump(no),
                    Some(_) => End::Jump(yes),
                    None if yes == no => End::Jump(yes),
                    None => End::Branch(v, yes, no),
                }
            }
            End::Switch(v, l, rest) => {
                let v = names.of(old, &mut new, *v);
                let l: Vec<Edge> = l.iter().map(|e| edge(&mut new, &mut names, e)).collect();
                End::Switch(v, l, edge(&mut new, &mut names, rest))
            }
            End::Return(l) => End::Return(names.all(old, &mut new, l)),
            End::Trap(t) => End::Trap(*t),
            End::Unreachable => End::Unreachable,
        };
        new.blocks[at].end = end;
    }
    new
}
