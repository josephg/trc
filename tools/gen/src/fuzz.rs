//! Small programs that are dense in tricky semantics and print everything they compute (`--fuzz`).
//!
//! Values are arbitrary; operands of checked operations are narrowed first, using intervals, so that nothing
//! panics. With `panics`, some operations are left unguarded, and the program ends in a deliberate panic if none
//! of them fires. No borrow lives longer than one statement or one `match`, tracked by `ro` and `fz` counters.

use crate::ast::*;
use crate::rng::Rng;
use crate::world::{lt, Iv, P, Shape, Ty};
use std::fmt::Write;

const INTS: &[P] = &[P::I8, P::I16, P::I32, P::I64, P::Isize, P::U8, P::U16, P::U32, P::U64, P::Usize];

struct Adt {
    name: S,
    is_enum: bool,
    variants: Vec<(S, Shape, Vec<(S, Ty)>)>,
}
#[derive(Clone)]
struct Func {
    name: S,
    /// Type of `self`: `T`, `&T` or `&mut T`.
    recv: Option<Ty>,
    params: Vec<Ty>,
    ret: Ty,
    cost: u64,
}
#[derive(Clone)]
struct Local {
    name: S,
    ty: Ty,
    m: bool,
    ro: u32,
    fz: u32,
}
#[derive(Clone)]
struct Place {
    e: E,
    ty: Ty,
    m: bool,
    root: usize,
}
#[derive(Clone, Copy, PartialEq)]
struct Lp {
    label: S,
    /// Type of `break` values for `loop`.
    val: Option<Ty>,
    is_loop: bool,
}

struct Fz {
    rng: Rng,
    panics: bool,
    adts: Vec<Adt>,
    fns: Vec<Func>,
    locals: Vec<Local>,
    loops: Vec<Lp>,
    ret: Ty,
    next: usize,
    trace: i64,
    mult: u64,
    cost: u64,
    /// In a guard or an operand where nothing may be modified.
    pure: u32,
    consts: Vec<(S, Ty)>,
    statics: Vec<(S, P)>,
}

fn a(s: &str) -> E {
    E::A(leak(s.to_string()))
}
fn paren_neg(v: i128, p: P, suffix: bool) -> E {
    let s = if suffix { p.name() } else { "" };
    if v < 0 { E::U("-", a(&format!("{}{s}", -v)).bx()) } else { a(&format!("{v}{s}")) }
}
fn bin(op: S, x: E, y: E) -> E {
    E::B(op, x.bx(), y.bx())
}
fn cast(x: E, p: P) -> E {
    E::C(x.bx(), p.name())
}
fn blk(stmts: Vec<St>, tail: Option<E>) -> Block {
    Block { stmts, tail: tail.map(E::bx) }
}

impl Fz {
    fn name(&mut self) -> S {
        self.next += 1;
        leak(format!("{}{}", self.rng.pick(&["a", "b", "k", "n", "v", "x", "y", "z", "tmp", "val"]), self.next))
    }
    fn int(&mut self) -> P {
        self.rng.pick(INTS)
    }
    fn ty_name(&self, t: Ty) -> String {
        match t {
            Ty::P(p) => p.name().into(),
            Ty::Unit => "()".into(),
            Ty::Adt(i) => self.adts[i as usize].name.into(),
            Ty::Str => "&str".into(),
            Ty::Ref(t) => format!("&{}", self.ty_name(*t)),
            Ty::Mut(t) => format!("&mut {}", self.ty_name(*t)),
            Ty::Slice(t) => format!("&[{}]", self.ty_name(*t)),
            Ty::SliceMut(t) => format!("&mut [{}]", self.ty_name(*t)),
            Ty::Arr(t, n) => format!("[{}; {n}]", self.ty_name(*t)),
            Ty::Tup(v) => format!("({})", v.iter().map(|&t| self.ty_name(t) + ",").collect::<String>()),
            Ty::Ptr(t) => format!("*const {}", self.ty_name(*t)),
        }
    }
    /// A type that can be stored, copied and shown.
    fn data_ty(&mut self, d: i32) -> Ty {
        match self.rng.below(20) {
            0..=8 => Ty::P(self.int()),
            9 | 10 => Ty::P(P::Bool),
            11 => Ty::P(P::Char),
            12..=15 if !self.adts.is_empty() => Ty::Adt(self.rng.below(self.adts.len()) as u32),
            16 | 17 if d > 0 => {
                let n = self.rng.range(1, 4);
                Ty::Tup(Box::leak((0..n).map(|_| self.data_ty(d - 1)).collect::<Vec<_>>().into_boxed_slice()))
            }
            18 if d > 0 => Ty::Arr(lt(self.data_ty(d - 1)), self.rng.pick(&[1, 2, 3, 4, 5, 8, 17])),
            _ => Ty::P(self.int()),
        }
    }
    fn param_ty(&mut self) -> Ty {
        let t = self.data_ty(1);
        match self.rng.below(12) {
            0 => Ty::Ref(lt(t)),
            1 | 2 => Ty::Mut(lt(t)),
            3 => Ty::Slice(lt(t)),
            4 => Ty::SliceMut(lt(t)),
            5 => Ty::Str,
            _ => t,
        }
    }

    // ---- places ----

    fn walk(&mut self, e: E, ty: Ty, m: bool, root: usize, d: i32, out: &mut Vec<Place>) {
        match ty {
            Ty::Ref(t) | Ty::Mut(t) => {
                let m = matches!(ty, Ty::Mut(_));
                out.push(Place { e: E::U("*", e.clone().bx()), ty: *t, m, root });
                if matches!(t, Ty::P(_)) {
                    return;
                }
                let n = out.len();
                self.walk(e, *t, m, root, d, out);
                // The reference itself is not a place of type `t`.
                out.remove(n);
                return;
            }
            _ => out.push(Place { e: e.clone(), ty, m, root }),
        }
        if d == 0 {
            return;
        }
        match ty {
            Ty::Adt(i) if !self.adts[i as usize].is_enum => {
                for (n, t) in self.adts[i as usize].variants[0].2.clone() {
                    self.walk(E::F(e.clone().bx(), n), t, m, root, d - 1, out);
                }
            }
            Ty::Tup(v) => {
                for (i, &t) in v.iter().enumerate() {
                    self.walk(E::F(e.clone().bx(), leak(i.to_string())), t, m, root, d - 1, out);
                }
            }
            Ty::Arr(t, n) => {
                let k = self.rng.below(n as usize);
                let mut i = a(&k.to_string());
                if self.rng.pct(50) {
                    // A dynamic index.
                    let v: Vec<S> = self.locals.iter().filter(|l| l.ty == Ty::P(P::Usize) && l.fz == 0).map(|l| l.name).collect();
                    if !v.is_empty() {
                        i = bin("%", E::A(self.rng.pick(&v)), a(&n.to_string()));
                    }
                }
                self.walk(E::I(e.bx(), i.bx()), *t, m, root, d - 1, out);
            }
            _ => {}
        }
    }
    fn places(&mut self, ok: impl Fn(&Place) -> bool, m: bool) -> Vec<Place> {
        let mut v = vec![];
        for i in 0..self.locals.len() {
            let l = self.locals[i].clone();
            if l.fz > 0 || m && (l.ro > 0 || self.pure > 0) {
                continue;
            }
            self.walk(E::A(l.name), l.ty, l.m, i, 3, &mut v);
        }
        v.retain(|p| ok(p) && (!m || p.m));
        v
    }
    fn place(&mut self, t: Ty, m: bool) -> Option<Place> {
        let v = self.places(|p| p.ty == t, m);
        if v.is_empty() {
            return None;
        }
        // Recent ones are more interesting, but old ones test spilling.
        let i = self.rng.below(v.len());
        Some(v[i].clone())
    }

    // ---- integers ----

    fn lit(&mut self, p: P, known: bool) -> (E, Iv) {
        let f = p.full();
        let v = match self.rng.below(12) {
            0 | 1 => 0,
            2 => 1,
            3 => f.1,
            4 => f.0,
            5 => f.1 - self.rng.below(3) as i128,
            6 => 1i128 << self.rng.below(p.bits() as usize - 1),
            7 if p.signed() => -1,
            8 => (self.rng.next() as i128) & (f.1 >> self.rng.below(p.bits() as usize - 1)),
            _ => self.rng.range(0, 100) as i128,
        };
        if v == f.0 && v < 0 || self.rng.pct(4) && v == f.1 {
            return (a(&format!("{}::{}", p.name(), if v < 0 { "MIN" } else { "MAX" })), Iv(v, v));
        }
        let suffix = !known || self.rng.pct(30);
        if v >= 0 && self.rng.pct(20) {
            let s = if suffix { format!("_{}", p.name()) } else { String::new() };
            let t = match self.rng.below(3) {
                0 => format!("{v:#x}{s}"),
                1 => format!("{v:#o}{s}"),
                _ => format!("{v:#b}{s}"),
            };
            return (a(&t), Iv(v, v));
        }
        (paren_neg(v, p, suffix), Iv(v, v))
    }
    /// Makes `x` fit `want` (which contains 0) without changing its type.
    fn narrow(&mut self, p: P, x: (E, Iv), want: Iv) -> (E, Iv) {
        if x.1.within(want) {
            return x;
        }
        let hi = want.1;
        if want.0 >= 0 || self.rng.pct(40) {
            // A mask of ones not above `hi`.
            let bits = 128 - (hi as u128 + 1).leading_zeros() - 1;
            let m = (1i128 << bits) - 1;
            return (bin("&", x.0, a(&format!("{m:#x}"))), Iv(0, m));
        }
        let m = hi.min(-want.0);
        if self.rng.pct(50) && m > 1 {
            let r = if p.signed() { Iv(-(m - 1), m - 1) } else { Iv(0, m - 1) };
            return (bin("%", x.0, a(&m.to_string())), r);
        }
        let mut k = 0;
        while !Iv(x.1 .0 >> k, x.1 .1 >> k).within(want) {
            k += 1;
        }
        (bin(">>", x.0, a(&k.to_string())), Iv(x.1 .0 >> k, x.1 .1 >> k))
    }
    /// Hides a value from the lints that evaluate constants.
    fn opaque(&mut self, p: P, e: E) -> E {
        self.trace += 1;
        E::Call(leak(format!("t_{}", p.name())), vec![a(&self.trace.to_string()), e])
    }

    fn checked(&mut self, p: P, d: i32) -> (E, Iv) {
        let f = p.full();
        let x = self.num(p, d - 1, false);
        let y = self.num(p, d - 1, true);
        let op = self.rng.pick(&["+", "+", "-", "-", "*", "*", "/", "%"]);
        if self.panics && self.rng.pct(12) {
            let (x, y) = (self.opaque(p, x.0), self.opaque(p, y.0));
            return (bin(op, x, y), f);
        }
        match op {
            "+" | "-" => {
                let h = Iv(f.0 / 2, f.1 / 2);
                let mut x = self.narrow(p, x, h);
                let y = self.narrow(p, y, h);
                if op == "-" && f.0 == 0 {
                    // Unsigned: lift the left side above the right one.
                    if x.1 .0 < y.1 .1 {
                        let k = y.1 .1 - x.1 .0;
                        x = (bin("+", x.0, a(&k.to_string())), Iv(x.1 .0 + k, x.1 .1 + k));
                    }
                    return (bin("-", x.0, y.0), Iv(x.1 .0 - y.1 .1, x.1 .1 - y.1 .0));
                }
                let iv = if op == "+" { Iv(x.1 .0 + y.1 .0, x.1 .1 + y.1 .1) } else { Iv(x.1 .0 - y.1 .1, x.1 .1 - y.1 .0) };
                (bin(op, x.0, y.0), iv)
            }
            "*" => {
                let s = self.rng.range(1, p.bits() as i64 / 2 - 1) as u32;
                let hb = p.bits() - p.signed() as u32;
                let lim = |b: u32| Iv(if p.signed() { -(1i128 << b) + 1 } else { 0 }, (1i128 << b) - 1);
                let x = self.narrow(p, x, lim(s));
                let y = self.narrow(p, y, lim(hb - s - 1));
                let v = [x.1 .0 * y.1 .0, x.1 .0 * y.1 .1, x.1 .1 * y.1 .0, x.1 .1 * y.1 .1];
                (bin("*", x.0, y.0), Iv(*v.iter().min().unwrap(), *v.iter().max().unwrap()))
            }
            _ => {
                // A divisor other than 0, and other than -1 unless the dividend is not MIN.
                let y = if y.1 .0 > 0 || y.1 .1 < -1 {
                    y
                } else if p.signed() && self.rng.pct(50) {
                    // `x | 1` is odd: nonzero, but may be -1.
                    let y = (bin("|", y.0, a("1")), Iv(f.0, f.1));
                    let x = self.narrow(p, x, Iv(f.0 / 2, f.1 / 2));
                    let m = x.1 .1.max(-x.1 .0);
                    return (bin(op, x.0, y.0), Iv(-m, m));
                } else {
                    let y = self.narrow(p, y, Iv(0, 100.min(f.1 - 1)));
                    if y.1 .0 > 0 { y } else { (bin("+", y.0, a("1")), Iv(y.1 .0 + 1, y.1 .1 + 1)) }
                };
                let m = x.1 .1.max(-x.1 .0);
                (bin(op, x.0, y.0), if f.0 == 0 { Iv(0, m) } else { Iv(-m, m).within(f).then_some(Iv(-m, m)).unwrap_or(f) })
            }
        }
    }

    fn num(&mut self, p: P, d: i32, known: bool) -> (E, Iv) {
        let f = p.full();
        let t = Ty::P(p);
        if d <= 0 || self.rng.pct(12) {
            if self.rng.pct(75) {
                if let Some(q) = self.place(t, false) {
                    return (q.e, f);
                }
            }
            if self.rng.pct(15) {
                let v: Vec<S> = self.consts.iter().filter(|c| c.1 == t).map(|c| c.0).collect();
                if !v.is_empty() {
                    return (E::A(self.rng.pick(&v)), f);
                }
            }
            return self.lit(p, known);
        }
        self.cost += self.mult;
        match self.rng.below(34) {
            0..=7 => self.checked(p, d),
            8 | 9 => {
                let m = self.rng.pick(&["wrapping_add", "wrapping_sub", "wrapping_mul"]);
                let x = self.num(p, d - 1, false).0;
                let y = self.num(p, d - 1, true).0;
                (E::M(x.bx(), m, vec![y]), f)
            }
            10 | 11 => {
                let x = self.num(p, d - 1, false);
                let y = self.num(p, d - 1, true);
                let op = self.rng.pick(&["&", "|", "^"]);
                let iv = if op == "&" && x.1 .0 >= 0 && y.1 .0 >= 0 { Iv(0, x.1 .1.min(y.1 .1)) } else { f };
                (bin(op, x.0, y.0), iv)
            }
            12..=14 => {
                // The amount has its own type.
                let x = self.num(p, d - 1, false);
                let q = self.int();
                let n = p.bits() as i128;
                let op = self.rng.pick(&["<<", ">>"]);
                let k = if self.panics && self.rng.pct(10) {
                    let k = self.num(q, d - 1, false).0;
                    self.opaque(q, k)
                } else if self.rng.pct(40) {
                    a(&self.rng.below(n as usize).to_string())
                } else {
                    let k = self.num(q, d - 1, false);
                    self.narrow(q, k, Iv(0, n - 1)).0
                };
                let iv = if op == ">>" { Iv(x.1 .0.min(0), x.1 .1.max(0)) } else { f };
                // Constant shifts of constants are evaluated by a lint only if they overflow, which they do not.
                (bin(op, x.0, k), iv)
            }
            15 => {
                let x = self.num(p, d - 1, false).0;
                (E::U("!", x.bx()), f)
            }
            16 if p.signed() => {
                let x = self.num(p, d - 1, false);
                let x = if self.panics && self.rng.pct(20) { (self.opaque(p, x.0), f) } else { self.narrow(p, x, Iv(f.0 + 1, f.1)) };
                (E::U("-", x.0.bx()), Iv(-f.1, f.1))
            }
            16 => (E::M(self.num(p, d - 1, false).0.bx(), "wrapping_neg", vec![]), f),
            17..=21 => {
                let (x, iv) = match self.rng.below(12) {
                    0 => (self.boolean(d - 1), Iv(0, 1)),
                    1 => (self.character(), Iv(0, 0x10ffff)),
                    _ => {
                        let q = self.int();
                        self.num(q, d - 1, false)
                    }
                };
                (cast(x, p), if iv.within(f) { iv } else { f })
            }
            22 | 23 => {
                let x = self.num(p, d - 1, true);
                (self.opaque(p, x.0), f)
            }
            24 => {
                // Assignment inside an operand: the operands before it keep the old value.
                if let Some(q) = self.place(t, true) {
                    let x = self.num(p, d - 1, true).0;
                    let s = St::Ex(E::Asg("=", q.e.clone().bx(), x.bx()), true);
                    return (E::Blk(blk(vec![s], Some(q.e))), f);
                }
                self.num(p, d - 1, known)
            }
            25 => {
                let v = self.places(|q| matches!(q.ty, Ty::Slice(_) | Ty::SliceMut(_) | Ty::Arr(..) | Ty::Str), false);
                if p == P::Usize && !v.is_empty() {
                    let q = v[self.rng.below(v.len())].clone();
                    return (E::M(q.e.bx(), "len", vec![]), Iv(0, 1000));
                }
                let v: Vec<Place> = v.into_iter().filter(|q| matches!(q.ty, Ty::Slice(e) | Ty::SliceMut(e) if *e == t)).collect();
                if v.is_empty() {
                    return self.num(p, d - 1, known);
                }
                let s = v[self.rng.below(v.len())].clone();
                self.locals[s.root].ro += 1;
                let i = self.num(P::Usize, d - 1, true).0;
                self.locals[s.root].ro -= 1;
                let n = E::M(s.e.clone().bx(), "len", vec![]);
                if self.panics && self.rng.pct(30) {
                    return (E::I(s.e.bx(), i.bx()), f);
                }
                let c = bin("==", n.clone(), a("0"));
                let y = E::I(s.e.bx(), bin("%", i, n).bx());
                let z = self.lit(p, false).0;
                (E::If(c.bx(), blk1(z), Some(E::Blk(blk1(y)).bx())), f)
            }
            26 => {
                // Raw pointers.
                let Some(q) = self.place(t, false) else { return self.num(p, d - 1, known) };
                let r = E::C(E::U("&", q.e.bx()).bx(), leak(format!("*const {}", p.name())));
                (E::Unsafe(blk1(E::U("*", r.bx()))), f)
            }
            27 if !self.statics.is_empty() => {
                let v: Vec<S> = self.statics.iter().filter(|s| s.1 == p).map(|s| s.0).collect();
                if v.is_empty() {
                    return self.num(p, d - 1, known);
                }
                (E::Unsafe(blk1(E::A(self.rng.pick(&v)))), f)
            }
            28..=30 => match self.call(t, d) {
                Some(e) => (e, f),
                None => self.num(p, d - 1, known),
            },
            _ => (self.control(t, d, known), f),
        }
    }

    fn boolean(&mut self, d: i32) -> E {
        let t = Ty::P(P::Bool);
        if d <= 0 {
            if self.rng.pct(70) {
                if let Some(q) = self.place(t, false) {
                    return q.e;
                }
            }
            return a(self.rng.pick(&["true", "false"]));
        }
        self.cost += self.mult;
        match self.rng.below(16) {
            0..=6 => {
                let op = self.rng.pick(&["==", "!=", "<", ">", "<=", ">="]);
                let (x, y) = match self.rng.below(10) {
                    0 => (self.character(), self.character()),
                    1 => (self.boolean(d - 1), self.boolean(d - 1)),
                    _ => {
                        let p = self.int();
                        (self.num(p, d - 1, false).0, self.num(p, d - 1, true).0)
                    }
                };
                bin(op, x, y)
            }
            7..=9 => {
                let op = self.rng.pick(&["&&", "||"]);
                let x = self.boolean(d - 1);
                let y = self.boolean(d - 1);
                bin(op, x, y)
            }
            10 => {
                let op = self.rng.pick(&["&", "|", "^"]);
                let x = self.boolean(d - 1);
                let y = self.boolean(d - 1);
                bin(op, x, y)
            }
            11 => E::U("!", self.boolean(d - 1).bx()),
            12 | 13 => {
                let x = self.boolean(d - 1);
                self.trace += 1;
                E::Call("t_bool", vec![a(&self.trace.to_string()), x])
            }
            14 => self.call(t, d).unwrap_or_else(|| self.boolean(0)),
            _ => self.control(t, d, true),
        }
    }
    fn character(&mut self) -> E {
        if self.rng.pct(50) {
            if let Some(q) = self.place(Ty::P(P::Char), false) {
                return q.e;
            }
        }
        if self.rng.pct(25) {
            let x = self.num(P::U8, 1, false).0;
            return E::C(x.bx(), "char");
        }
        a(self.rng.pick(&["'a'", "'\\n'", "'\\''", "'\\\\'", "'\"'", "'z'", "'\\u{10FFFF}'", "'é'", "'\\x41'", "'\\0'", "'~'"]))
    }

    /// Any value of a data type.
    fn val(&mut self, t: Ty, d: i32, known: bool) -> E {
        match t {
            Ty::P(P::Bool) => return self.boolean(d),
            Ty::P(P::Char) => return self.character(),
            Ty::P(p) => return self.num(p, d, known).0,
            Ty::Unit => return E::T(vec![]),
            _ => {}
        }
        self.cost += self.mult;
        let r = self.rng.below(100);
        if r < if d <= 0 { 70 } else { 30 } {
            if let Some(q) = self.place(t, false) {
                return q.e;
            }
        }
        if d > 0 && r < 55 {
            if let Some(e) = self.call(t, d) {
                return e;
            }
        }
        if d > 0 && r < 65 {
            return self.control(t, d, known);
        }
        match t {
            Ty::Adt(i) => {
                let n = self.adts[i as usize].variants.len();
                let v = self.rng.below(n);
                let (vn, shape, fields) = self.adts[i as usize].variants[v].clone();
                let name = self.adts[i as usize].name;
                let path = if self.adts[i as usize].is_enum { leak(format!("{name}::{vn}")) } else { name };
                match shape {
                    Shape::Unit => E::A(path),
                    Shape::Tuple => E::Call(path, fields.iter().map(|f| self.val(f.1, d - 1, true)).collect()),
                    Shape::Named => {
                        let mut fs: Vec<(S, Ty)> = fields;
                        // Any order: evaluation follows the source.
                        for k in (1..fs.len()).rev() {
                            if self.rng.pct(30) {
                                fs.swap(k, self.rng.below(k + 1));
                            }
                        }
                        let base = !self.adts[i as usize].is_enum && self.rng.pct(20);
                        if base {
                            fs.truncate(self.rng.below(fs.len()) + 1);
                        }
                        let v = fs.iter().map(|f| (f.0, self.val(f.1, d - 1, true))).collect();
                        let base = base.then(|| self.val(t, 0, true).bx());
                        E::SL(path, v, base)
                    }
                }
            }
            Ty::Tup(v) => E::T(v.iter().map(|&t| self.val(t, d - 1, known)).collect()),
            Ty::Arr(e, n) => {
                if n > 5 || self.rng.pct(25) {
                    // A repeated operand must be `Copy`; it is evaluated once.
                    let x = self.val(*e, d - 1, known);
                    E::Rep(x.bx(), leak(n.to_string()))
                } else {
                    E::Arr((0..n).map(|_| self.val(*e, d - 1, known)).collect())
                }
            }
            _ => unreachable!("{t:?}"),
        }
    }

    /// `if`, `match`, `loop` or a block as a value.
    fn control(&mut self, t: Ty, d: i32, known: bool) -> E {
        let n0 = self.locals.len();
        match self.rng.below(10) {
            0..=3 => {
                let c = self.boolean(d - 1);
                let x = self.value_block(t, d - 1, known);
                let y = self.value_block(t, d - 1, known);
                E::If(c.bx(), x, Some(E::Blk(y).bx()))
            }
            4..=7 => self.matching(d, &mut |g, d| {
                if g.rng.pct(30) { E::Blk(g.value_block(t, d, known)) } else { g.val(t, d, known) }
            }),
            8 if self.mult < 60 => {
                // `loop` with break values.
                let i = self.name();
                self.next += 1;
                let label = if self.rng.pct(50) { leak(format!("'l{}", self.next)) } else { "" };
                let lim = self.rng.range(1, 5);
                self.locals.push(Local { name: i, ty: Ty::P(P::U8), m: false, ro: 0, fz: 0 });
                self.loops.push(Lp { label, val: Some(t), is_loop: true });
                self.mult *= lim as u64 + 1;
                let n1 = self.locals.len();
                let mut stmts = vec![St::Ex(E::Asg("+=", E::A(i).bx(), a("1").bx()), true)];
                self.stmt(1, &mut stmts);
                let v = self.val(t, d - 1, known);
                let brk = E::Brk(if self.rng.pct(50) { label } else { "" }, Some(v.bx()));
                let c = bin(">=", E::A(i), a(&lim.to_string()));
                stmts.push(St::Ex(E::If(c.bx(), blk(vec![St::Ex(brk, true)], None), None), false));
                self.mult /= lim as u64 + 1;
                self.locals.truncate(n1);
                self.loops.pop();
                self.locals.truncate(n0);
                E::Blk(blk(vec![St::Let(leak(format!("mut {i}")), None, Some(a("0u8")))], Some(E::Loop(label, blk(stmts, None)))))
            }
            _ => E::Blk(self.value_block(t, d, known)),
        }
    }
    fn value_block(&mut self, t: Ty, d: i32, known: bool) -> Block {
        let n0 = self.locals.len();
        let mut v = vec![];
        for _ in 0..self.rng.pick(&[0, 0, 0, 1, 1, 2]) {
            self.stmt(d.min(1), &mut v);
        }
        let e = self.val(t, d, known);
        self.locals.truncate(n0);
        blk(v, Some(e))
    }

    // ---- calls ----

    /// The argument and the roots it borrows (exclusively if the flag is set).
    fn arg(&mut self, t: Ty, d: i32) -> (E, Option<(usize, bool)>) {
        match t {
            Ty::Ref(u) => {
                if self.rng.pct(75) {
                    if let Some(q) = self.place(*u, false) {
                        return (E::U("&", q.e.bx()), Some((q.root, false)));
                    }
                }
                let v = self.val(*u, d.min(1), false);
                // A place would be borrowed without being recorded.
                let v = if matches!(v, E::A(_) | E::F(..) | E::I(..) | E::U(..)) { E::Blk(blk1(v)) } else { v };
                (E::U("&", v.bx()), None)
            }
            Ty::Mut(u) => {
                if self.rng.pct(85) {
                    if let Some(q) = self.place(*u, true) {
                        return (E::U("&mut ", q.e.bx()), Some((q.root, true)));
                    }
                }
                // A block makes it a temporary even if the value is a place.
                let v = self.val(*u, d.min(1), false);
                (E::U("&mut ", E::Blk(blk1(v)).bx()), None)
            }
            Ty::Str => {
                if let Some(q) = self.place(Ty::Str, false) {
                    return (q.e, None);
                }
                (a(self.rng.pick(&["\"\"", "\"hello\"", "\"h\\u{e9}\\n\\\"q\\\"\"", "\"tab\\there\"", "\"αβγ\""])), None)
            }
            Ty::Slice(u) | Ty::SliceMut(u) => {
                let m = matches!(t, Ty::SliceMut(_));
                let v = self.places(|q| matches!(q.ty, Ty::Arr(e, _) if *e == *u), m);
                let op = if m { "&mut " } else { "&" };
                if !v.is_empty() {
                    let q = v[self.rng.below(v.len())].clone();
                    let Ty::Arr(_, n) = q.ty else { unreachable!() };
                    return (E::U(op, self.range(q.e, n as usize).bx()), Some((q.root, m)));
                }
                let w = self.places(|q| q.ty == t || m && false, false);
                if let (Some(q), true) = (w.first().cloned(), self.pure == 0) {
                    // Reborrow a parameter, perhaps partly.
                    if self.locals[q.root].ro == 0 {
                        let k = self.rng.below(3);
                        let e = if k == 0 {
                            q.e
                        } else {
                            // The length first: `&mut s[s.len() / 2..]` does not pass the borrow checker.
                            let n = self.name();
                            let len = E::M(q.e.clone().bx(), "len", vec![]);
                            let set = St::Let(n, None, Some(bin("/", len, a("2"))));
                            let cut = E::A(n).bx();
                            let r = if k == 1 { E::R(q.e.bx(), Some(cut), None, false) } else { E::R(q.e.bx(), None, Some(cut), false) };
                            E::Blk(blk(vec![set], Some(E::U(op, r.bx()))))
                        };
                        return (e, Some((q.root, m)));
                    }
                }
                let n = self.rng.range(1, 4) as u32;
                let v = self.val(Ty::Arr(u, n), 1, false);
                (E::U(op, E::Blk(blk1(v)).bx()), None)
            }
            _ => (self.val(t, d, true), None),
        }
    }
    /// `e[..]` in all its forms, for an array of `n` elements.
    fn range(&mut self, e: E, n: usize) -> E {
        let lo = self.rng.below(n + 1);
        let hi = lo + self.rng.below(n - lo + 1);
        let k = |g: &mut Self, v: usize| {
            if g.rng.pct(40) { g.opaque(P::Usize, a(&v.to_string())) } else { a(&v.to_string()) }.bx()
        };
        let mut hi2 = hi;
        if self.panics && self.rng.pct(10) {
            hi2 = n + 1;
        }
        match self.rng.below(6) {
            0 => e,
            1 => E::R(e.bx(), None, None, false),
            2 => {
                let l = k(self, lo);
                E::R(e.bx(), Some(l), None, false)
            }
            3 => {
                let h = if hi2 > n { self.opaque(P::Usize, a(&hi2.to_string())).bx() } else { k(self, hi) };
                E::R(e.bx(), None, Some(h), false)
            }
            4 if hi > lo => {
                let l = k(self, lo);
                let h = k(self, hi - 1);
                E::R(e.bx(), Some(l), Some(h), true)
            }
            _ => {
                let l = k(self, lo);
                let h = k(self, hi);
                E::R(e.bx(), Some(l), Some(h), false)
            }
        }
    }
    fn call(&mut self, t: Ty, d: i32) -> Option<E> {
        let v: Vec<usize> = (0..self.fns.len()).filter(|&i| self.fns[i].ret == t && self.cost + self.mult * self.fns[i].cost < 4000).collect();
        if v.is_empty() {
            return None;
        }
        let i = self.rng.pick(&v);
        Some(self.call_fn(i, d))
    }
    fn call_fn(&mut self, i: usize, d: i32) -> E {
        let f = self.fns[i].clone();
        self.cost += self.mult * f.cost;
        let mut held: Vec<(usize, bool)> = vec![];
        let hold = |g: &mut Self, h: Option<(usize, bool)>, held: &mut Vec<(usize, bool)>| {
            if let Some((r, m)) = h {
                if m { g.locals[r].fz += 1 } else { g.locals[r].ro += 1 }
                held.push((r, m));
            }
        };
        let mut recv = None;
        if let Some(rt) = f.recv {
            let (t, m) = match rt {
                Ty::Mut(t) => (*t, true),
                t => (t.peel(), false),
            };
            let q = if self.rng.pct(85) { self.place(t, m) } else { None };
            recv = Some(match q {
                Some(q) => {
                    // By value, the receiver is copied before the arguments run.
                    if matches!(rt, Ty::Ref(_) | Ty::Mut(_)) {
                        hold(self, Some((q.root, m)), &mut held);
                    }
                    // Auto-ref, or an explicit reference.
                    match (rt, self.rng.below(5)) {
                        (Ty::Ref(_), 0) => E::U("&", q.e.bx()),
                        (Ty::Mut(_), 0) => E::U("&mut ", q.e.bx()),
                        // Auto-deref makes the star optional.
                        _ => match q.e {
                            E::U("*", e) => *e,
                            e => e,
                        },
                    }
                }
                None => E::Blk(blk1(self.val(t, d.min(1), false))),
            });
        }
        let mut args = vec![];
        for &p in &f.params {
            let (e, h) = self.arg(p, (d - 1).min(2));
            hold(self, h, &mut held);
            args.push(e);
        }
        for (r, m) in held {
            if m { self.locals[r].fz -= 1 } else { self.locals[r].ro -= 1 }
        }
        match recv {
            Some(r) => E::M(r.bx(), f.name, args),
            None => E::Call(f.name, args),
        }
    }

    // ---- patterns ----

    /// A pattern for `t`; bindings become locals. `by`: 0 move, 1 ref, 2 ref mut (default binding modes),
    /// 3 and 4 move with some explicit `ref` and `ref mut`.
    fn pat(&mut self, t: Ty, d: i32, by: u8, refut: bool) -> String {
        let bind = |g: &mut Self, t: Ty, by: u8| {
            let n = g.name();
            // Explicit binding modes are only allowed without an implicit one.
            let (ty, s) = match by {
                3 if g.rng.pct(50) => (Ty::Ref(lt(t)), format!("ref {n}")),
                4 if g.rng.pct(50) => (Ty::Mut(lt(t)), format!("ref mut {n}")),
                0 if g.rng.pct(20) => (t, format!("mut {n}")),
                0 | 3 | 4 => (t, n.to_string()),
                1 => (Ty::Ref(lt(t)), n.to_string()),
                _ => (Ty::Mut(lt(t)), n.to_string()),
            };
            g.locals.push(Local { name: n, ty, m: s.starts_with("mut"), ro: 0, fz: 0 });
            s
        };
        if d <= 0 || self.rng.pct(15) {
            return if self.rng.pct(20) { "_".into() } else { bind(self, t, by) };
        }
        match t {
            Ty::Adt(i) if refut || !self.adts[i as usize].is_enum => {
                let k = self.rng.below(self.adts[i as usize].variants.len());
                self.pat_variant(i, k, d, by, refut)
            }
            Ty::Tup(v) => {
                if v.len() > 1 && self.rng.pct(15) {
                    return format!("({}, ..)", self.pat(v[0], d - 1, by, refut));
                }
                let s: Vec<String> = v.iter().map(|&t| self.pat(t, d - 1, by, refut)).collect();
                if s.len() == 1 { format!("({},)", s[0]) } else { format!("({})", s.join(", ")) }
            }
            Ty::P(p) if refut && self.rng.pct(65) => {
                let s = self.lit_pat(p);
                // `x @ pattern` binds by copy only in move mode.
                if by == 0 && self.rng.pct(25) {
                    let b = bind(self, t, 0);
                    return if s.contains('|') { format!("{b} @ {}", s.split(" | ").next().unwrap()) } else { format!("{b} @ {s}") };
                }
                s
            }
            _ => bind(self, t, by),
        }
    }
    fn pat_variant(&mut self, i: u32, k: usize, d: i32, by: u8, refut: bool) -> String {
        let (vn, shape, fields) = self.adts[i as usize].variants[k].clone();
        let name = self.adts[i as usize].name;
        let path = if self.adts[i as usize].is_enum { format!("{name}::{vn}") } else { name.to_string() };
        match shape {
            Shape::Unit => path,
            Shape::Tuple => {
                let s: Vec<String> = fields.iter().map(|f| self.pat(f.1, d - 1, by, refut)).collect();
                format!("{path}({})", s.join(", "))
            }
            Shape::Named => {
                let mut s = vec![];
                let mut all = true;
                for f in &fields {
                    if self.rng.pct(25) {
                        all = false;
                    } else {
                        s.push(format!("{}: {}", f.0, self.pat(f.1, d - 1, by, refut)));
                    }
                }
                if !all {
                    s.push("..".into());
                }
                format!("{path} {{ {} }}", s.join(", "))
            }
        }
    }
    fn lit_pat(&mut self, p: P) -> String {
        match p {
            P::Bool => self.rng.pick(&["true", "false"]).into(),
            P::Char => self.rng.pick(&["'a'", "'\\n'", "'a'..='z'", "'\\0'..='A' | '~'", "'\\''"]).into(),
            _ => {
                let f = p.full();
                let one = |g: &mut Self| match g.rng.below(8) {
                    0 => f.0,
                    1 => f.1,
                    2 if p.signed() => -1,
                    _ => g.rng.range(0, 40) as i128,
                };
                match self.rng.below(6) {
                    0 | 1 => {
                        let (x, y) = (one(self), one(self));
                        format!("{}..={}", x.min(y), x.max(y))
                    }
                    2 => format!("{} | {}", one(self), one(self)),
                    3 => format!("{0}::MIN..={0}::MAX", p.name()),
                    _ => one(self).to_string(),
                }
            }
        }
    }
    fn matching(&mut self, d: i32, body: &mut dyn FnMut(&mut Self, i32) -> E) -> E {
        // The scrutinee: a place (perhaps by reference) or a value.
        let v = self.places(|q| !matches!(q.ty, Ty::Slice(_) | Ty::SliceMut(_) | Ty::Str | Ty::Arr(..)), false);
        let enums: Vec<Place> = v.iter().filter(|q| matches!(q.ty, Ty::Adt(_) | Ty::Tup(_))).cloned().collect();
        let v = if !enums.is_empty() && self.rng.pct(75) { enums } else { v };
        let mut by = 0;
        // Match on `&place` with patterns `&p`.
        let mut amp = false;
        let mut root = None;
        let (s, t) = if !v.is_empty() && self.rng.pct(80) {
            let q = v[self.rng.below(v.len())].clone();
            match self.rng.below(9) {
                6 => {
                    by = 3;
                    root = Some(q.root);
                    (q.e, q.ty)
                }
                7 if q.m && self.locals[q.root].ro == 0 && self.pure == 0 => {
                    by = 4;
                    root = Some(q.root);
                    (q.e, q.ty)
                }
                8 => {
                    amp = true;
                    (E::U("&", q.e.bx()), q.ty)
                }
                0 | 1 => {
                    by = 1;
                    root = Some(q.root);
                    (E::U("&", q.e.bx()), q.ty)
                }
                2 | 3 if q.m && self.locals[q.root].ro == 0 && self.pure == 0 => {
                    by = 2;
                    root = Some(q.root);
                    (E::U("&mut ", q.e.bx()), q.ty)
                }
                _ => (q.e, q.ty),
            }
        } else {
            let t = self.data_ty(1);
            let t = if matches!(t, Ty::Arr(..)) { Ty::P(P::I32) } else { t };
            (self.val(t, d - 1, false), t)
        };
        if let Some(r) = root {
            if by == 1 || by == 3 { self.locals[r].ro += 1 } else { self.locals[r].fz += 1 }
        }
        let mut arms = vec![];
        let mut covered = false;
        let mut pats: Vec<Option<(u32, usize)>> = vec![None; self.rng.range(1, 4) as usize];
        if let Ty::Adt(i) = t {
            if self.adts[i as usize].is_enum && self.rng.pct(50) {
                // Exhaustive without a wildcard.
                pats = (0..self.adts[i as usize].variants.len()).map(|k| Some((i, k))).collect();
                covered = true;
            }
        }
        for p in pats {
            let n0 = self.locals.len();
            let s = match p {
                Some((i, k)) => self.pat_variant(i, k, 2, by, false),
                None => self.pat(t, 3, by, true),
            };
            let guard = if !covered && self.rng.pct(25) && !s.contains(" | ") {
                self.pure += 1;
                let g = self.boolean(1);
                self.pure -= 1;
                Some(g)
            } else {
                None
            };
            let s = if amp { format!("&({s})") } else { s };
            let e = body(self, d - 1);
            self.locals.truncate(n0);
            arms.push(Arm { pat: leak(s), guard, body: e });
        }
        if !covered {
            let n0 = self.locals.len();
            let s = if self.rng.pct(60) { "_".into() } else { self.pat(t, 0, by, false) };
            let s = if amp { format!("&({s})") } else { s };
            let e = body(self, d - 1);
            self.locals.truncate(n0);
            arms.push(Arm { pat: leak(s), guard: None, body: e });
        }
        if let Some(r) = root {
            if by == 1 || by == 3 { self.locals[r].ro -= 1 } else { self.locals[r].fz -= 1 }
        }
        E::Match(s.bx(), arms)
    }

    // ---- statements ----

    fn show(&mut self, t: Ty, e: E, out: &mut Vec<St>) {
        self.cost += self.mult;
        let ex = |f: S, a: E| St::Ex(E::Call(f, vec![a]), true);
        out.push(match t {
            Ty::P(P::Bool) => ex("show_u", cast(e, P::U64)),
            Ty::P(P::Char) => ex("show_u", cast(e, P::U64)),
            Ty::P(p) if p.signed() => ex("show_i", if p == P::I64 { e } else { cast(e, P::I64) }),
            Ty::P(p) => ex("show_u", if p == P::U64 { e } else { cast(e, P::U64) }),
            Ty::Str => ex("show_s", e),
            Ty::Adt(i) => ex(leak(format!("show_{}", self.adts[i as usize].name.to_lowercase())), match e {
                E::U("*", r) => *r,
                e => E::U("&", e.bx()),
            }),
            Ty::Tup(v) => {
                for (i, &t) in v.iter().enumerate() {
                    let base = match &e {
                        E::U("*", r) => (**r).clone(),
                        e => e.clone(),
                    };
                    self.show(t, E::F(base.bx(), leak(i.to_string())), out);
                }
                return;
            }
            Ty::Arr(t, _) | Ty::Slice(t) | Ty::SliceMut(t) => {
                let i = self.name();
                let base = match e {
                    E::U("*", r) => *r,
                    e => e,
                };
                let mut v = vec![];
                self.show(*t, E::I(base.clone().bx(), E::A(i).bx()), &mut v);
                St::Ex(E::For("", i, a("0").bx(), E::M(base.bx(), "len", vec![]).bx(), false, blk(v, None)), false)
            }
            _ => return,
        });
    }

    fn block(&mut self, n: usize, d: i32) -> Block {
        let n0 = self.locals.len();
        let mut v = vec![];
        for _ in 0..n {
            self.stmt(d, &mut v);
        }
        self.locals.truncate(n0);
        blk(v, None)
    }

    fn stmt(&mut self, d: i32, out: &mut Vec<St>) {
        self.cost += self.mult;
        let depth = d.max(0);
        let kind = self.rng.below(if d > 0 { 34 } else { 17 });
        match kind {
            0..=4 => {
                let t = self.data_ty(1);
                let known = self.rng.pct(40);
                let e = self.val(t, depth + 1, known);
                let ann = known.then(|| leak(self.ty_name(t)));
                let m = self.rng.pct(60);
                // Shadowing.
                let name = if self.rng.pct(8) && self.locals.iter().all(|l| l.fz == 0 && l.ro == 0) && self.loops.is_empty() && self.pure == 0 {
                    self.locals.last().map(|l| l.name).filter(|n| self.locals.iter().filter(|l| l.name == *n).count() == 1)
                } else {
                    None
                };
                let name = match name {
                    // The old local is gone from the generator's view as well.
                    Some(n) => {
                        self.next += 1;
                        let _ = n;
                        self.name()
                    }
                    None => self.name(),
                };
                out.push(St::Let(if m { leak(format!("mut {name}")) } else { name }, ann, Some(e)));
                self.locals.push(Local { name, ty: t, m, ro: 0, fz: 0 });
            }
            5..=9 => {
                let v = self.places(|q| !matches!(q.ty, Ty::Slice(_) | Ty::SliceMut(_) | Ty::Str | Ty::Ref(_) | Ty::Mut(_)), true);
                if v.is_empty() {
                    return self.stmt(d - 1, out);
                }
                let q = v[self.rng.below(v.len())].clone();
                match q.ty {
                    Ty::P(p) if p.is_int() && self.rng.pct(50) => {
                        let (op, e) = match self.rng.below(6) {
                            0 | 1 => (self.rng.pick(&["&=", "|=", "^="]), self.num(p, depth + 1, true).0),
                            2 => {
                                let k = self.int();
                                let e = self.num(k, depth, false);
                                (self.rng.pick(&["<<=", ">>="]), self.narrow(k, e, Iv(0, p.bits() as i128 - 1)).0)
                            }
                            3 => (self.rng.pick(&["/=", "%="]), a(&self.rng.range(2, 100).to_string())),
                            _ => {
                                // Halve first, so that the sum fits.
                                out.push(St::Ex(E::Asg("/=", q.e.clone().bx(), a("4").bx()), true));
                                let e = self.num(p, depth + 1, true);
                                let f = p.full();
                                let e = self.narrow(p, e, Iv(f.0 / 4, f.1 / 4)).0;
                                if p.signed() {
                                    (self.rng.pick(&["+=", "-="]), e)
                                } else {
                                    ("+=", e)
                                }
                            }
                        };
                        // The right side may contain an assignment to the place, which `+=` cannot take.
                        if matches!(op, "+=" | "-=") {
                            let n = self.name();
                            let Some(St::Ex(half, _)) = out.pop() else { unreachable!() };
                            out.push(St::Let(n, Some(p.name()), Some(e)));
                            out.push(St::Ex(half, true));
                            out.push(St::Ex(E::Asg(op, q.e.bx(), E::A(n).bx()), true));
                        } else {
                            out.push(St::Ex(E::Asg(op, q.e.bx(), e.bx()), true));
                        }
                    }
                    t => {
                        let e = self.val(t, depth + 1, true);
                        out.push(St::Ex(E::Asg("=", q.e.bx(), e.bx()), true));
                    }
                }
            }
            10..=12 => {
                let v = self.places(|q| !matches!(q.ty, Ty::Ref(_) | Ty::Mut(_)), false);
                if v.is_empty() || self.mult > 40 {
                    return;
                }
                let q = v[self.rng.below(v.len())].clone();
                self.show(q.ty, q.e, out);
            }
            13 => {
                // Destructuring.
                let t = Ty::Tup(Box::leak(Box::new([self.data_ty(1), self.data_ty(0)])));
                let e = self.val(t, depth + 1, false);
                let p = self.pat(t, 2, 0, false);
                out.push(St::Let(leak(p), None, Some(e)));
            }
            14 if !self.statics.is_empty() => {
                let (s, p) = self.rng.pick(&self.statics);
                let e = self.num(p, depth, true).0;
                let r = E::M(E::A(s).bx(), self.rng.pick(&["wrapping_add", "wrapping_mul", "wrapping_sub"]), vec![e]);
                out.push(St::Ex(E::Unsafe(blk(vec![St::Ex(E::Asg("=", E::A(s).bx(), r.bx()), true)], None)), false));
            }
            15 => {
                // Raw pointer write.
                let p = self.int();
                let Some(q) = self.place(Ty::P(p), true) else { return };
                let n = self.name();
                let e = self.num(p, depth, true).0;
                let val = self.name();
                let ptr = E::C(E::U("&mut ", q.e.bx()).bx(), leak(format!("*mut {}", p.name())));
                out.push(St::Let(val, Some(p.name()), Some(e)));
                out.push(St::Let(n, None, Some(ptr)));
                out.push(St::Ex(E::Unsafe(blk(vec![St::Ex(E::Asg("=", E::U("*", E::A(n).bx()).bx(), E::A(val).bx()), true)], None)), false));
            }
            16 => {
                // Late initialisation, and a literal typed by later use.
                let t = Ty::P(self.int());
                let n = self.name();
                out.push(St::Let(n, None, None));
                let c = self.boolean(depth);
                let (x, y) = (self.val(t, depth, false), self.val(t, depth, true));
                let set = |e: E| blk(vec![St::Ex(E::Asg("=", E::A(n).bx(), e.bx()), true)], None);
                out.push(St::Ex(E::If(c.bx(), set(x), Some(E::Blk(set(y)).bx())), false));
                self.locals.push(Local { name: n, ty: t, m: false, ro: 0, fz: 0 });
            }
            17..=20 => {
                let c = self.boolean(d);
                let n = self.rng.range(1, 3) as usize;
                let t = self.block(n, d - 1);
                let f = self.rng.pct(50).then(|| E::Blk(self.block(2, d - 1)).bx());
                out.push(St::Ex(E::If(c.bx(), t, f), false));
            }
            21..=23 => {
                let n = self.rng.range(1, 2) as usize;
                let e = self.matching(d, &mut |g, d| E::Blk(g.block(n, d)));
                out.push(St::Ex(e, false));
            }
            24..=26 if self.mult < 60 => self.for_loop(d, out),
            27 if self.mult < 60 => {
                let i = self.name();
                self.next += 1;
                let label = if self.rng.pct(40) { leak(format!("'w{}", self.next)) } else { "" };
                let n = self.rng.range(1, 5);
                out.push(St::Let(leak(format!("mut {i}")), None, Some(a(&format!("{n}i8")))));
                let n0 = self.locals.len();
                self.locals.push(Local { name: i, ty: Ty::P(P::I8), m: false, ro: 0, fz: 0 });
                self.loops.push(Lp { label, val: None, is_loop: false });
                self.mult *= n as u64;
                let mut b = self.block(2, d - 1);
                self.mult /= n as u64;
                self.loops.pop();
                self.locals.truncate(n0);
                b.stmts.insert(0, St::Ex(E::Asg("-=", E::A(i).bx(), a("1").bx()), true));
                let c = if self.rng.pct(35) { E::Let("1..=5", E::A(i).bx()) } else { bin(">", E::A(i), a("0")) };
                out.push(St::Ex(E::While(label, c.bx(), b), false));
            }
            28 | 29 if !self.fns.is_empty() => {
                let i = self.rng.below(self.fns.len());
                if self.cost + self.mult * self.fns[i].cost > 4000 {
                    return;
                }
                let t = self.fns[i].ret;
                let e = self.call_fn(i, d);
                if t == Ty::Unit || self.rng.pct(30) {
                    out.push(St::Ex(e, true));
                } else {
                    let n = self.name();
                    out.push(St::Let(n, None, Some(e)));
                    if self.mult < 20 {
                        self.show(t, E::A(n), out);
                    }
                    self.locals.push(Local { name: n, ty: t, m: false, ro: 0, fz: 0 });
                }
            }
            30 if !self.loops.is_empty() => {
                // Leave or continue some enclosing loop.
                let k = self.rng.below(self.loops.len());
                let l = self.loops[k];
                let inner = k + 1 == self.loops.len();
                if !inner && l.label.is_empty() {
                    return;
                }
                let label = if inner && self.rng.pct(60) { "" } else { l.label };
                let c = self.boolean(1);
                let e = if self.rng.pct(50) && !l.is_loop {
                    E::Cont(label)
                } else {
                    let v = l.val.map(|t| self.val(t, 1, false).bx());
                    E::Brk(label, v)
                };
                out.push(St::Ex(E::If(c.bx(), blk(vec![St::Ex(e, true)], None), None), false));
            }
            31 => {
                let c = self.boolean(1);
                let v = if self.ret == Ty::Unit { None } else { Some(self.val(self.ret, 1, true).bx()) };
                out.push(St::Ex(E::If(c.bx(), blk(vec![St::Ex(E::Ret(v), true)], None), None), false));
            }
            32 => {
                // Writes to a slice parameter.
                let v = self.places(|q| matches!(q.ty, Ty::SliceMut(_)), false);
                if v.is_empty() || self.pure > 0 {
                    return;
                }
                let q = v[self.rng.below(v.len())].clone();
                if self.locals[q.root].ro > 0 {
                    return;
                }
                let Ty::SliceMut(t) = q.ty else { unreachable!() };
                let i = self.num(P::Usize, 1, false);
                let i = self.narrow(P::Usize, i, Iv(0, 7)).0;
                let n = self.name();
                out.push(St::Let(n, None, Some(i)));
                let e = self.val(*t, d, true);
                let c = bin("<", E::A(n), E::M(q.e.clone().bx(), "len", vec![]));
                let s = St::Ex(E::Asg("=", E::I(q.e.bx(), E::A(n).bx()).bx(), e.bx()), true);
                out.push(St::Ex(E::If(c.bx(), blk(vec![s], None), None), false));
            }
            _ => {
                // `if let`.
                let t = self.data_ty(1);
                let s = self.val(t, 1, false);
                let n0 = self.locals.len();
                let p = self.pat(t, 3, 0, true);
                let b = self.block(1, d - 1);
                self.locals.truncate(n0);
                let f = self.rng.pct(40).then(|| E::Blk(self.block(1, d - 1)).bx());
                out.push(St::Ex(E::If(E::Let(leak(p), s.bx()).bx(), b, f), false));
            }
        }
    }

    fn for_loop(&mut self, d: i32, out: &mut Vec<St>) {
        let p = self.int();
        let f = p.full();
        let n = self.rng.range(0, 5) as i128;
        // Ranges at the ends of the type, empty and reversed ones.
        let lo = match self.rng.below(6) {
            0 => f.1 - n,
            1 => f.0,
            2 if p.signed() => -2,
            _ => self.rng.range(0, 9) as i128,
        };
        let incl = self.rng.pct(50);
        let hi = if self.rng.pct(8) { lo - 1 } else { lo + n }.clamp(f.0, f.1);
        let bound = |g: &mut Self, v: i128, s: bool| {
            let e = if v == f.0 && v < 0 { a(&format!("{}::MIN", p.name())) } else { paren_neg(v, p, s) };
            if g.rng.pct(25) { g.opaque(p, e) } else { e }
        };
        let x = bound(self, lo, true);
        let y = bound(self, hi, false);
        self.next += 1;
        let label = if self.rng.pct(40) { leak(format!("'f{}", self.next)) } else { "" };
        let i = self.name();
        let n0 = self.locals.len();
        let m = self.rng.pct(15);
        self.locals.push(Local { name: i, ty: Ty::P(p), m, ro: 0, fz: 0 });
        self.loops.push(Lp { label, val: None, is_loop: false });
        self.mult *= n as u64 + 1;
        let k = self.rng.range(1, 3) as usize;
        let b = self.block(k, d - 1);
        self.mult /= n as u64 + 1;
        self.loops.pop();
        self.locals.truncate(n0);
        out.push(St::Ex(E::For(label, if m { leak(format!("mut {i}")) } else { i }, x.bx(), y.bx(), incl, b), false));
    }

    // ---- the program ----

    fn types(&mut self, out: &mut String) {
        for i in 0..self.rng.range(4, 8) as usize {
            let is_enum = i % 2 == 1;
            let name = leak(format!("{}{i}", if is_enum { "E" } else { "S" }));
            let nv = if is_enum { self.rng.range(1, 6) } else { 1 };
            let mut variants = vec![];
            for v in 0..nv {
                let shape = match self.rng.below(10) {
                    0 | 1 if is_enum => Shape::Unit,
                    0 => Shape::Unit,
                    2..=5 => Shape::Tuple,
                    _ => Shape::Named,
                };
                let nf = if shape == Shape::Unit { 0 } else { self.rng.pick(&[1, 1, 2, 2, 3, 3, 4, 6]) };
                let fields: Vec<(S, Ty)> = (0..nf)
                    .map(|k| {
                        let mut t = self.data_ty(1);
                        // Keep sizes within reason: every ADT may contain earlier ones.
                        if self.size(t) > 300 {
                            t = Ty::P(self.int());
                        }
                        (leak(if shape == Shape::Tuple && !is_enum { k.to_string() } else { format!("f{k}") }), t)
                    })
                    .collect();
                variants.push((leak(format!("V{v}")), shape, fields));
            }
            let body = |g: &Self, s: Shape, f: &[(S, Ty)]| match s {
                Shape::Unit => String::new(),
                Shape::Tuple => format!("({})", f.iter().map(|f| g.ty_name(f.1)).collect::<Vec<_>>().join(", ")),
                Shape::Named => format!(" {{ {} }}", f.iter().map(|f| format!("{}: {}", f.0, g.ty_name(f.1))).collect::<Vec<_>>().join(", ")),
            };
            let _ = write!(out, "#[derive(Clone, Copy)]\n{} {name}", if is_enum { "enum" } else { "struct" });
            if is_enum {
                out.push_str(" {\n");
                for v in &variants {
                    let _ = writeln!(out, "    {}{},", v.0, body(self, v.1, &v.2));
                }
                out.push_str("}\n");
            } else {
                let v: &(S, Shape, Vec<(S, Ty)>) = &variants[0];
                let _ = writeln!(out, "{}{}", body(self, v.1, &v.2), if v.1 == Shape::Named { "" } else { ";" });
            }
            self.adts.push(Adt { name, is_enum, variants });
            self.show_fn(i, out);
        }
    }
    fn size(&self, t: Ty) -> usize {
        match t {
            Ty::P(p) => p.bits() as usize / 8,
            Ty::Adt(i) => self.adts[i as usize].variants.iter().map(|v| v.2.iter().map(|f| self.size(f.1)).sum::<usize>()).max().unwrap_or(0) + 8,
            Ty::Arr(t, n) => self.size(*t) * n as usize,
            Ty::Tup(v) => v.iter().map(|&t| self.size(t)).sum(),
            _ => 16,
        }
    }
    fn show_fn(&mut self, i: usize, out: &mut String) {
        let name = self.adts[i].name;
        let vs = self.adts[i].variants.clone();
        let mut arms = vec![];
        for (k, (vn, shape, fields)) in vs.iter().enumerate() {
            let path = if self.adts[i].is_enum { format!("{name}::{vn}") } else { name.to_string() };
            let ns: Vec<String> = (0..fields.len()).map(|k| format!("g{k}")).collect();
            let pat = match shape {
                Shape::Unit => path,
                Shape::Tuple => format!("{path}({})", ns.join(", ")),
                Shape::Named => format!("{path} {{ {} }}", fields.iter().zip(&ns).map(|(f, n)| format!("{}: {n}", f.0)).collect::<Vec<_>>().join(", ")),
            };
            let mut v = vec![St::Ex(E::Call("show_tag", vec![a(&k.to_string())]), true)];
            for (f, n) in fields.iter().zip(&ns) {
                self.show(f.1, E::U("*", a(n).bx()), &mut v);
            }
            arms.push(Arm { pat: leak(pat), guard: None, body: E::Blk(blk(v, None)) });
        }
        let _ = write!(out, "fn show_{}(v: &{name}) {{", name.to_lowercase());
        Printer { out }.block_body(&blk(vec![St::Ex(E::Match(a("v").bx(), arms), false)], None), 4);
        out.push_str("\n}\n");
    }

    fn function(&mut self, k: usize, lines: usize, out: &mut String) {
        self.locals.clear();
        self.loops.clear();
        self.cost = 5;
        self.mult = 1;
        let n = self.rng.pick(&[0, 1, 2, 2, 3, 3, 4, 5, 9, 12, 15]);
        let mut of = None;
        let mut recv = None;
        if self.rng.pct(35) {
            let t = Ty::Adt(self.rng.below(self.adts.len()) as u32);
            of = Some(t);
            recv = Some(match self.rng.below(3) {
                0 => t,
                1 => Ty::Ref(lt(t)),
                _ => Ty::Mut(lt(t)),
            });
        }
        let name = leak(format!("{}{k}", if recv.is_some() { "m" } else { "f" }));
        let params: Vec<Ty> = (0..n).map(|_| self.param_ty()).collect();
        let ret = if self.rng.pct(12) { Ty::Unit } else { self.data_ty(1) };
        let mut ps = vec![];
        if let Some(r) = recv {
            let m = r == of.unwrap() && self.rng.pct(50);
            ps.push(match r {
                Ty::Ref(_) => "&self".to_string(),
                Ty::Mut(_) => "&mut self".into(),
                _ if m => "mut self".into(),
                _ => "self".into(),
            });
            self.locals.push(Local { name: "self", ty: r, m, ro: 0, fz: 0 });
        }
        for &t in &params {
            let n = self.name();
            let m = !matches!(t, Ty::Ref(_) | Ty::Mut(_) | Ty::Slice(_) | Ty::SliceMut(_) | Ty::Str) && self.rng.pct(40);
            ps.push(format!("{}{n}: {}", if m { "mut " } else { "" }, self.ty_name(t)));
            self.locals.push(Local { name: n, ty: t, m, ro: 0, fz: 0 });
        }
        self.ret = ret;
        let mut v = vec![];
        let mut text = String::new();
        // Some fns keep many values alive to the end.
        let pressure = self.rng.pct(20);
        let mut keep = vec![];
        if pressure {
            for _ in 0..self.rng.range(12, 40) {
                let p = self.int();
                let e = self.num(p, 1, false).0;
                let n = self.name();
                v.push(St::Let(n, Some(p.name()), Some(e)));
                self.locals.push(Local { name: n, ty: Ty::P(p), m: false, ro: 0, fz: 0 });
                keep.push((n, p));
            }
        }
        loop {
            self.stmt(3, &mut v);
            text.clear();
            Printer { out: &mut text }.block_body(&blk(v.clone(), None), 4);
            if text.lines().count() >= lines || self.cost > 2500 {
                break;
            }
        }
        if !keep.is_empty() {
            let mut e = a("0u64");
            for (n, p) in keep {
                e = E::M(bin("^", e, if p == P::U64 { E::A(n) } else { cast(E::A(n), P::U64) }).bx(), "wrapping_mul", vec![a("31")]);
            }
            let n = self.name();
            v.push(St::Let(n, None, Some(e)));
            v.push(St::Ex(E::Call("show_u", vec![E::A(n)]), true));
        }
        let tail = (ret != Ty::Unit).then(|| self.val(ret, 3, true));
        let r = if ret == Ty::Unit { String::new() } else { format!(" -> {}", self.ty_name(ret)) };
        let sig = format!("fn {name}({}){r} {{", ps.join(", "));
        let ind = if of.is_some() { 4 } else { 0 };
        if let Some(t) = of {
            let _ = write!(out, "impl {} {{\n    ", self.ty_name(t));
        }
        out.push_str(&sig);
        Printer { out }.block_body(&blk(v, tail), ind + 4);
        let _ = write!(out, "\n{:1$}}}\n", "", ind);
        if of.is_some() {
            out.push_str("}\n");
        }
        let cost = self.cost;
        self.fns.push(Func { name, recv, params, ret, cost });
    }

    fn main(&mut self, out: &mut String) {
        self.locals.clear();
        self.ret = Ty::Unit;
        self.mult = 1;
        out.push_str("fn main() {");
        for i in 0..self.fns.len() {
            for _ in 0..2 {
                // The budget of `call` is per call here.
                self.cost = 0;
                self.locals.clear();
                let mut v = vec![];
                for _ in 0..3 {
                    self.stmt(0, &mut v);
                }
                let t = self.fns[i].ret;
                let e = self.call_fn(i, 2);
                if t == Ty::Unit {
                    v.push(St::Ex(e, true));
                } else {
                    v.push(St::Let("r", None, Some(e)));
                    self.show(t, a("r"), &mut v);
                }
                // What `&mut` arguments did.
                for l in self.locals.clone() {
                    self.show(l.ty, E::A(l.name), &mut v);
                }
                v.push(St::Ex(E::Call("line", vec![]), true));
                Printer { out }.stmt(&St::Ex(E::Blk(blk(v, None)), false), 4);
            }
        }
        for (s, p) in self.statics.clone() {
            let mut v = vec![];
            let n = self.name();
            v.push(St::Let(n, Some(p.name()), Some(E::Unsafe(blk1(E::A(s))))));
            self.show(Ty::P(p), E::A(n), &mut v);
            for s in &v {
                Printer { out }.stmt(s, 4);
            }
        }
        if self.panics {
            let p = self.int();
            let n = p.name();
            let small = self.rng.range(1, 9);
            let s = match self.rng.below(12) {
                0 => format!("t_{n}(1, {n}::MAX) + t_{n}(2, {small})"),
                1 => format!("t_{n}(1, {n}::MIN) - t_{n}(2, {small})"),
                2 => format!("t_{n}(1, {n}::MAX) * t_{n}(2, 2)"),
                3 => format!("t_{n}(1, {small}) / t_{n}(2, 0)"),
                4 => format!("t_{n}(1, {small}) % t_{n}(2, 0)"),
                5 => format!("t_{n}(1, {small}) << t_u32(2, {n}::MAX.wrapping_mul(0) as u32 + {})", p.bits()),
                6 => format!("t_{n}(1, {small}) >> t_i32(2, -1)"),
                7 => "t_i16(1, i16::MIN) / t_i16(2, -1)".into(),
                8 => "-t_i8(1, i8::MIN)".into(),
                9 => format!("[1u16, 2, 3][t_usize(1, 3)] as {n}"),
                10 => "(&[1u8, 2, 3][t_usize(1, 2)..t_usize(2, 1)]).len()".into(),
                _ => "(&[1u8, 2, 3][..=t_usize(1, 3)]).len()".into(),
            };
            let _ = write!(out, "\n    line();\n    let last = t_i32(0, 5) as i64 + {{ let w = {s}; w as i64 }};\n    show_i(last);");
        }
        out.push_str("\n    line();\n}\n");
    }
}

const SUPPORT: &str = r#"extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn line() {
    put(b'\n');
}
fn show_u(n: u64) {
    digits(n);
    put(b' ');
}
fn show_i(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn show_s(s: &str) {
    let b = s.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
    put(b' ');
}
fn show_tag(n: u64) {
    put(b'#');
    show_u(n);
}
fn trace(k: i32) {
    put(b'@');
    show_i(k as i64);
}
fn t_bool(k: i32, v: bool) -> bool {
    trace(k);
    v
}
"#;

pub fn fuzz(seed: u64, lines: usize, panics: bool) -> String {
    let mut g = Fz {
        rng: Rng::stream(seed, 77 + panics as u64), panics, adts: vec![], fns: vec![], locals: vec![], loops: vec![], ret: Ty::Unit,
        next: 0, trace: 0, mult: 1, cost: 0, pure: 0, consts: vec![], statics: vec![],
    };
    let mut out = format!("// Generated by minigen: --fuzz --seed {seed} --lines {lines}{}\n", if panics { " --panics" } else { "" });
    out.push_str(SUPPORT);
    for p in INTS {
        let n = p.name();
        let _ = write!(out, "fn t_{n}(k: i32, v: {n}) -> {n} {{\n    trace(k);\n    v\n}}\n");
    }
    for i in 0..g.rng.range(2, 6) {
        let p = g.int();
        let name = leak(format!("C{i}"));
        let (e, _) = g.lit(p, true);
        let _ = write!(out, "const {name}: {} = ", p.name());
        Printer { out: &mut out }.expr(&e, 0, 1);
        out.push_str(";\n");
        g.consts.push((name, Ty::P(p)));
    }
    for i in 0..g.rng.range(1, 3) {
        let p = g.int();
        let name = leak(format!("G{i}"));
        let _ = writeln!(out, "static mut {name}: {} = {};", p.name(), g.rng.range(0, 100));
        g.statics.push((name, p));
    }
    g.types(&mut out);
    let mut k = 0;
    // `main` takes about a fifth of the lines.
    while out.lines().count() < lines * 4 / 5 || k < 2 {
        let n = g.rng.range(3, 30) as usize;
        g.function(k, n, &mut out);
        k += 1;
    }
    g.main(&mut out);
    out
}

/// Several programs in one, as modules `p0`, `p1`, …
pub fn fuzz_batch(seeds: &[u64], lines: usize, panics: bool) -> String {
    let mut out = String::new();
    for (i, &s) in seeds.iter().enumerate() {
        // Fuzz programs contain no paths from the crate root, so they work anywhere.
        let _ = writeln!(out, "mod p{i} {{\n{}}}", fuzz(s, lines, panics).replace("\nfn main() {", "\npub fn main() {"));
    }
    out.push_str("fn main() {\n");
    for i in 0..seeds.len() {
        let _ = writeln!(out, "    p{i}::main();");
    }
    out + "}\n"
}
