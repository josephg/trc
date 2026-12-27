//! `f16` and `f128`: everything is computed by the routines of the real compiler_builtins, which lib/intrins.rs has
//! names for, or by way of `f32`. An `f16` is moved like a `u16`, an `f128` like a `u128`: what comes behind the IR
//! knows neither. Here are the calls, and what is done with constants of these types.
use super::*;
use crate::ir::fcast;

pub const fn is_soft(t: Ty) -> bool {
    t.wrapping_sub(t::F16) <= 1
}
/// Digits of the mantissa with the one that is not stored, and bits of the exponent.
pub const HALF: (u32, u32) = (11, 5);
pub const QUAD: (u32, u32) = (113, 15);

/// The float nearest to `m * 2^e`, and a bit more than that if `more`; `m` has at least two digits more than the
/// format, or is all of the number.
pub fn round(m: u128, e: i32, more: bool, (p, x): (u32, u32)) -> u128 {
    if m == 0 {
        return 0;
    }
    let bias = (1 << (x - 1)) - 1;
    // What the last digit counts: for small ones it is always the same.
    let last = (e + 127 - m.leading_zeros() as i32 - (p as i32 - 1)).max(2 - bias - p as i32);
    let n = last - e;
    let (mut r, up) = if n <= 0 {
        (m << -n, false)
    } else if n > 128 {
        (0, false)
    } else {
        let (r, rest) = if n == 128 { (0, m) } else { (m >> n, m << (128 - n)) };
        (r, rest > 1 << 127 || rest == 1 << 127 && (more || r & 1 != 0))
    };
    r += up as u128;
    // One more digit carries into the exponent.
    let ex = (last + bias + p as i32 - 1) as u128;
    let r = if r >> (p - 1) == 0 {
        r
    } else {
        r + ((ex - 1) << (p - 1))
    };
    r.min(((1 << x) - 1) << (p - 1))
}
/// Digits `1.5e-3`, without a sign, as the nearest float.
pub fn parse(s: &str, f: (u32, u32)) -> u128 {
    let (a, e) = s.split_once(['e', 'E']).unwrap_or((s, "0"));
    let e: i64 = {
        let v = e
            .trim_start_matches(['+', '-'])
            .bytes()
            .fold(0i64, |v, c| (v * 10 + (c - b'0') as i64).min(1 << 40));
        if e.starts_with('-') {
            -v
        } else {
            v
        }
    };
    let (mut n, mut e, mut point) = (vec![0u32], e, false);
    let mul = |n: &mut Vec<u32>, by: u32, plus: u32| {
        let mut c = plus as u64;
        for x in n.iter_mut() {
            c += *x as u64 * by as u64;
            *x = c as u32;
            c >>= 32;
        }
        if c != 0 {
            n.push(c as u32);
        }
    };
    for c in a.bytes() {
        if c == b'.' {
            point = true;
        } else {
            mul(&mut n, 10, (c - b'0') as u32);
            e -= point as i64;
        }
    }
    let bits = |n: &[u32]| {
        n.len() as i64 * 32
            - n.iter().rev().take_while(|x| **x == 0).count() as i64 * 32
            - n.iter().rev().find(|x| **x != 0).map_or(0, |x| x.leading_zeros()) as i64
    };
    let size = bits(&n);
    if size == 0 {
        return 0;
    }
    // Out of reach whatever the digits are.
    if e + size / 3 > 6000 {
        return ((1 << f.1) - 1) << (f.0 - 1);
    }
    if e + size / 3 < -6000 {
        return 0;
    }
    let mut d = vec![1u32];
    let l = if e < 0 { &mut d } else { &mut n };
    for _ in 0..e.unsigned_abs() {
        mul(l, 10, 0);
    }
    // `n / d` with `p + 3` digits or so, one after the other.
    let shift = |n: &mut Vec<u32>, by: i64| {
        let z = n.len();
        for _ in 0..by % 32 {
            let mut c = 0;
            for x in n.iter_mut() {
                (*x, c) = (*x << 1 | c, *x >> 31);
            }
            if c != 0 {
                n.push(c);
            }
        }
        debug_assert!(n.len() <= z + 1);
        n.splice(0..0, vec![0; (by / 32) as usize]);
    };
    let k = f.0 as i64 + 3 - bits(&n) + bits(&d);
    shift(if k >= 0 { &mut n } else { &mut d }, k.abs());
    let digits = f.0 as i64 + 4;
    shift(&mut d, digits);
    let z = n.len().max(d.len());
    n.resize(z, 0);
    d.resize(z, 0);
    let mut q = 0u128;
    for _ in 0..digits {
        let mut c = 0;
        for x in d.iter_mut().rev() {
            (*x, c) = (*x >> 1 | c << 31, *x & 1);
        }
        let less = n.iter().rev().cmp(d.iter().rev()).is_lt();
        q = q << 1 | !less as u128;
        if !less {
            let mut c = false;
            for (x, y) in n.iter_mut().zip(&d) {
                let (v, a) = x.overflowing_sub(*y);
                let (v, b) = v.overflowing_sub(c as u32);
                *x = v;
                c = a | b;
            }
        }
    }
    round(q, -k as i32, n.iter().any(|x| *x != 0), f)
}
/// An `f64` as the bits of an `f16`.
pub fn half_of(v: f64) -> i64 {
    convert(v.to_bits() as u128, (53, 11), HALF) as i64
}
pub fn half(v: i64) -> f64 {
    let (m, e) = ((v & 1023) as f64, v >> 10 & 31);
    let r = if e == 31 {
        if m == 0.0 {
            f64::INFINITY
        } else {
            f64::NAN
        }
    } else if e == 0 {
        m / (1 << 24) as f64
    } else {
        (m + 1024.0) * 2f64.powi(e as i32 - 25)
    };
    if v >> 15 & 1 != 0 {
        -r
    } else {
        r
    }
}
/// The digits of a float that is a number, as many bits as fit, and what the last one counts.
fn digits(v: u128, (p, x): (u32, u32)) -> (u128, i32) {
    let e = (v >> (p - 1) & ((1 << x) - 1)) as i32;
    let m = v & ((1 << (p - 1)) - 1);
    let (m, e) = (if e == 0 { m } else { m | 1 << (p - 1) }, e.max(1) - ((1 << (x - 1)) - 1) - (p as i32 - 1));
    let n = m.leading_zeros() & 127;
    (m << n, e - n as i32)
}
fn odd(v: u128, (p, x): (u32, u32)) -> (bool, bool) {
    let v = v << (128 - p - x) << 1;
    let top = ((1u128 << x) - 1) << (128 - x);
    (v > top, v == top)
}
fn nan((p, x): (u32, u32)) -> u128 {
    ((2 << x) - 1) << (p - 2)
}
/// `v` in another format.
pub fn convert(v: u128, f: (u32, u32), to: (u32, u32)) -> u128 {
    let (n, inf) = odd(v, f);
    if n {
        return nan(to);
    }
    (if inf {
        ((1 << to.1) - 1) << (to.0 - 1)
    } else {
        let (m, e) = digits(v, f);
        round(m, e, false, to)
    }) | (v >> (f.0 + f.1 - 1) & 1) << (to.0 + to.1 - 1)
}
/// `a o b` of two `f128` in a constant, when nothing has code of the routines yet; `%` is left to them.
pub fn quad(o: u8, a: u128, b: u128) -> Option<u128> {
    const S: u128 = 1 << 127;
    const INF: u128 = 0x7fff << 112;
    let b = if o == op::SUB { b ^ S } else { b };
    let ((na, ia), (nb, ib), s) = (odd(a, QUAD), odd(b, QUAD), (a ^ b) & S);
    let no = Some(nan(QUAD));
    if na || nb {
        return no;
    }
    let ((ma, ea), (mb, eb)) = (digits(a, QUAD), digits(b, QUAD));
    Some(match o {
        op::ADD | op::SUB => {
            if ia || ib {
                return if ia && ib && s != 0 {
                    no
                } else {
                    Some(if ia { a } else { b })
                };
            }
            if ma == 0 || mb == 0 {
                return Some(if ma == 0 && mb == 0 {
                    a & b
                } else if ma == 0 {
                    b
                } else {
                    a
                });
            }
            // The larger one first, both with room for a carry.
            let ((x, ex, sx), (y, ey)) = if a << 1 >= b << 1 {
                ((ma >> 1, ea + 1, a & S), (mb >> 1, eb + 1))
            } else {
                ((mb >> 1, eb + 1, b & S), (ma >> 1, ea + 1))
            };
            let d = (ex - ey) as u32;
            let (y, rest) = if d > 127 {
                (0, true)
            } else {
                (y >> d, y & ((1 << d) - 1) != 0)
            };
            let m = if s == 0 { x + y } else { x - y - rest as u128 };
            if m == 0 && !rest {
                return Some(0);
            }
            round(m, ex, rest, QUAD) | sx
        }
        op::MUL => {
            if ia || ib {
                return if ma == 0 && !ia || mb == 0 && !ib {
                    no
                } else {
                    Some(INF | s)
                };
            }
            if ma == 0 || mb == 0 {
                return Some(s);
            }
            let (h, l) = (|v: u128| v >> 64, |v: u128| v as u64 as u128);
            let (p, q, r) = (l(ma) * l(mb), l(ma) * h(mb), h(ma) * l(mb));
            let mid = h(p) + l(q) + l(r);
            round(h(ma) * h(mb) + h(q) + h(r) + h(mid), ea + eb + 128, (l(p) | l(mid)) != 0, QUAD) | s
        }
        op::DIV => {
            if ia || ib {
                return if ia && ib {
                    no
                } else {
                    Some(if ia { INF | s } else { s })
                };
            }
            if mb == 0 {
                return if ma == 0 { no } else { Some(INF | s) };
            }
            if ma == 0 {
                return Some(s);
            }
            // Digit by digit; both begin with a 1.
            let (mut r, mb, mut q) = (ma >> 1, mb >> 1, 0u128);
            for _ in 0..120 {
                q <<= 1;
                if r >= mb {
                    r -= mb;
                    q |= 1;
                }
                r <<= 1;
            }
            round(q, ea - eb - 119, r != 0, QUAD) | s
        }
        _ => return None,
    })
}
/// What the routine `name` of compiler_builtins makes of constants, where no other code is needed.
pub fn native(name: &str, l: &[u128]) -> Option<u128> {
    const F32: (u32, u32) = (24, 8);
    const F64: (u32, u32) = (53, 11);
    let int = |v: u128| round(v, 0, false, QUAD);
    Some(match name {
        "__extendhfsf2" => convert(l[0], HALF, F32),
        "__truncsfhf2" => convert(l[0], F32, HALF),
        "__truncdfhf2" => convert(l[0], F64, HALF),
        "__extendhftf2" => convert(l[0], HALF, QUAD),
        "__extendsftf2" => convert(l[0], F32, QUAD),
        "__extenddftf2" => convert(l[0], F64, QUAD),
        "__trunctfhf2" => convert(l[0], QUAD, HALF),
        "__trunctfsf2" => convert(l[0], QUAD, F32),
        "__trunctfdf2" => convert(l[0], QUAD, F64),
        "__multf3" => quad(op::MUL, l[0], l[1])?,
        "__divtf3" => quad(op::DIV, l[0], l[1])?,
        "__addtf3" => quad(op::ADD, l[0], l[1])?,
        "__subtf3" => quad(op::SUB, l[0], l[1])?,
        "__floatuntitf" => int(l[0]),
        "__floattitf" => {
            let v = l[0] as i128;
            int(v.unsigned_abs()) | ((v < 0) as u128) << 127
        }
        "__eqtf2" | "__netf2" => quads(op::NE, l[0], l[1]) as u128,
        // Less than 0 or not, or more.
        "__lttf2" => (quads(op::LT, l[0], l[1]) as u128).wrapping_neg(),
        "__gttf2" => quads(op::GT, l[0], l[1]) as u128,
        "__letf2" => !quads(op::LE, l[0], l[1]) as u128,
        "__getf2" => (!quads(op::GE, l[0], l[1]) as u128).wrapping_neg(),
        _ => return None,
    })
}
/// A comparison of two `f128`.
pub fn quads(o: u8, a: u128, b: u128) -> bool {
    let nan = |v: u128| v << 1 > 0x7fff << 113;
    if nan(a) || nan(b) {
        return o == op::NE;
    }
    let at = |v: u128| {
        let m = (v << 1 >> 1) as i128;
        if v >> 127 != 0 {
            -m
        } else {
            m
        }
    };
    let c = at(a).cmp(&at(b));
    match o {
        op::EQ => c.is_eq(),
        op::NE => c.is_ne(),
        op::LT => c.is_lt(),
        op::GT => c.is_gt(),
        op::LE => c.is_le(),
        _ => c.is_ge(),
    }
}

impl Fx<'_> {
    /// A literal of which `f32: From<_>` is asked is an `f32`, as it was before `f16` could be meant, too.
    #[cold]
    pub(super) fn single(&mut self) {
        for i in 0..self.pending.len() {
            let o = self.pending[i];
            if o.tr & crate::glob::BIND != 0 {
                continue;
            }
            let x = &self.g.traits[o.tr as usize];
            if x.np != 1 && x.np != 2 || !self.g.in_core(x.module) || !matches!(self.g.name(x.name), "From" | "Into") {
                continue;
            }
            let (a, b) = self.pair(o.args);
            let (to, from) = if self.g.name(x.name) == "From" { (a, b) } else { (b, a) };
            if self.sh(to) == t::F32 && matches!(self.lk_any(self.sh(from)), Lt::FloatVar) {
                self.unify(from, t::F32);
            }
        }
    }
    /// The name `f16` or `f128` before here as a type.
    #[cold]
    pub(super) fn odd_float(&self, m: u32, sym: u32) -> Def {
        let r = self.g.first(m, sym, 0);
        if r == crate::glob::prim(sym) {
            let p = if self.g.tok(self.p).payload() == sym {
                self.p
            } else {
                self.p - 1
            };
            self.g.needs(
                p,
                if sym == s::F16 {
                    crate::mac::FF16
                } else {
                    crate::mac::FF128
                },
            );
        }
        r
    }
    /// A call of `core::intrinsics_::name`.
    #[cold]
    fn soft(&mut self, name: &str, args: &[E], ret: Ty) -> E {
        let Some(f) = self.g.core_fn_at("intrinsics_", name) else {
            self.err("computing with `f16` and `f128` does not go without the core of Rust")
        };
        let base = self.args.len();
        let l: Vec<E> = args
            .iter()
            .map(|a| if self.wide(a.ty()) { self.wmem(*a) } else { *a })
            .collect();
        for a in l {
            if let M(p, o) | L(p, o) = a.v() {
                let p = self.addr(p, o);
                self.push_mem(p, a.ty());
            } else {
                self.push_arg(a);
            }
        }
        self.call_end(f as usize, base, ND, 0, ret)
    }
    fn half_up(&mut self, a: Ref) -> Ref {
        match self.b.cval(a) {
            Some(v) => self.imm(fcast(v, KF16, KF32)),
            _ => {
                let e = self.soft("h2s", &[E::new(t::F16, S(a))], t::F32);
                self.s(e)
            }
        }
    }
    fn half_down(&mut self, a: Ref) -> Ref {
        match self.b.cval(a) {
            Some(v) => self.imm(fcast(v, KF32, KF16)),
            _ => {
                let e = self.soft("s2h", &[E::new(t::F32, S(a))], t::F16);
                self.s(e)
            }
        }
    }
    /// `a o b` for two `f16`.
    #[cold]
    pub(super) fn half_op(&mut self, o: u8, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            return self.imm(fold(o, x, y, KF16).unwrap());
        }
        let x = self.half_up(a);
        let y = if a == b { x } else { self.half_up(b) };
        let r = self.bin(o, t::F32, x, y);
        if o >= op::EQ {
            r
        } else {
            self.half_down(r)
        }
    }
    /// One of `un`: by way of `f32`, which is exact enough also for the root.
    #[cold]
    pub(super) fn half_un(&mut self, w: u32, a: Ref) -> Ref {
        if w == un::ABS {
            let m = self.imm(0x7fff);
            return self.bin(op::AND, t::U16, a, m);
        }
        let x = self.half_up(a);
        let r = self.funary(w as u8, t::F32, x);
        self.half_down(r)
    }
    #[cold]
    pub(super) fn half_neg(&mut self, a: Ref) -> Ref {
        let m = self.imm(0x8000);
        self.bin(op::XOR, t::U16, a, m)
    }
    #[cold]
    pub(super) fn quad_op(&mut self, o: u8, l: E, r: E) -> E {
        let (a, b) = (self.halves(l), self.halves(r));
        if let (Some(x), Some(y)) = (self.wval(a), self.wval(b)) {
            if let Some(v) = quad(o, x, y) {
                return self.wlit(t::F128, v);
            }
        }
        let l = [a, b].map(|x| E::new(t::F128, F(x.0, x.1)));
        self.soft(
            match o {
                op::MUL => "qmul",
                op::DIV => "qdiv",
                op::REM => "qrem",
                op::ADD => "qadd",
                _ => "qsub",
            },
            &l,
            t::F128,
        )
    }
    #[cold]
    pub(super) fn quad_cmp(&mut self, o: u8, a: (Ref, Ref), b: (Ref, Ref)) -> Ref {
        if let (Some(x), Some(y)) = (self.wval(a), self.wval(b)) {
            return self.imm(quads(o, x, y) as i64);
        }
        let l = [a, b].map(|x| E::new(t::F128, F(x.0, x.1)));
        let e = self.soft(
            match o {
                op::EQ => "qeq",
                op::NE => "qne",
                op::LT => "qlt",
                op::GT => "qgt",
                op::LE => "qle",
                _ => "qge",
            },
            &l,
            t::BOOL,
        );
        self.s(e)
    }
    /// A cast from or to one of them.
    #[cold]
    pub(super) fn soft_cast(&mut self, e: E, from: Ty, to: Ty) -> E {
        let from = if from & LOCAL != 0 && matches!(self.lk_any(from), Lt::FloatVar) {
            self.must(if from_lit(self, e) { to } else { t::F64 }, from);
            self.sh(from)
        } else {
            from
        };
        if from == to {
            return e;
        }
        if self.is_var(from) && !matches!(self.lk_any(from), Lt::IntVar) {
            self.err("type annotations needed");
        }
        let int = is_int(from) || from & LOCAL != 0;
        if !(int || is_float(from)) || !(is_int(to) || is_float(to)) {
            return self.bad_cast(from, to);
        }
        let one = |s: &mut Self, n: &str, e: E, t: Ty| s.soft(n, &[e], t);
        match (from, to) {
            (t::F16, t::F128) => one(self, "h2q", e, to),
            (t::F16, _) => {
                let a = self.s(e);
                let a = self.half_up(a);
                self.cast(E::new(t::F32, S(a)), to)
            }
            (t::F128, t::F16) => one(self, "q2h", e, to),
            (t::F128, t::F32) => one(self, "q2s", e, to),
            (t::F128, t::F64) => one(self, "q2d", e, to),
            (t::F128, _) => {
                let n = format!("q2{}", self.g.tyname(to));
                one(self, &n, e, to)
            }
            (t::F64, t::F16) => {
                let a = self.s(e);
                if let Some(v) = self.b.cval(a) {
                    return E::new(to, S(self.imm(fcast(v, KF64, KF16))));
                }
                one(self, "d2h", e, to)
            }
            (_, t::F16) => {
                let e = self.cast(e, t::F32);
                let a = self.s(e);
                E::new(to, S(self.half_down(a)))
            }
            (t::F32, _) => one(self, "s2q", e, to),
            (t::F64, _) => one(self, "d2q", e, to),
            _ => {
                let sg = !is_int(from) || is_signed(from);
                let e = self.cast(e, if sg { t::I128 } else { t::U128 });
                one(self, if sg { "i2q" } else { "u2q" }, e, to)
            }
        }
    }
}
/// A literal takes the type it is cast to.
fn from_lit(s: &Fx, e: E) -> bool {
    let S(mut l) = e.v() else { return false };
    while rk(l) == TMP && s.b.insts[ri(l)].op == op::NEG {
        l = s.b.insts[ri(l)].a;
    }
    rk(l) == TMP && s.b.insts[ri(l)].op == op::FCONST
}
#[test]
fn numbers() {
    for s in [
        "0",
        "1",
        "1.5",
        "0.1",
        "65504",
        "65519.99",
        "65520",
        "5.9604644775390625e-8",
        "2.98e-8",
        "2.9802322387695312e-8",
        "6.1e-5",
        "1e400",
        "1e-9999999999999",
        "123456789.0",
    ] {
        assert_eq!(
            parse(s, HALF),
            half_of(0.0f64) as u128 | {
                let v: f64 = s.parse().unwrap();
                half_of(v) as u128
            },
            "{s}"
        );
    }
    for s in [
        "0.1",
        "1",
        "3.141592653589793238",
        "1.7976931348623157e308",
        "4.9e-324",
        "2.2250738585072011e-308",
        "123456789012345678901234567890",
        "1e309",
        "9007199254740993",
        "9007199254740992.9999999999999999999999999",
    ] {
        assert_eq!(parse(s, (53, 11)) as u64, s.parse::<f64>().unwrap().to_bits(), "{s}");
    }
    assert_eq!(parse("1", QUAD), 0x3fff << 112);
    let pi = concat!(
        "3.14159265358979323846264338327950288419716939937510",
        "582097494459230781640628620899862803482534211706798214"
    );
    assert_eq!(parse(pi, QUAD), 0x4000921fb54442d18469898cc51701b8);
    assert_eq!(parse("1.18973149535723176508575932662800702e+4932", QUAD), 0x7ffeffffffffffffffffffffffffffff);
    assert_eq!(parse("6.47517511943802511092443895822764655e-4966", QUAD), 1);
    // One and a half, a third and so on: as `f64` does it, where that is exact enough to tell.
    let q = |v: f64| convert(v.to_bits() as u128, (53, 11), QUAD);
    let back = |v: u128| f64::from_bits(convert(v, QUAD, (53, 11)) as u64);
    let l = [
        0.0,
        -0.0,
        1.0,
        -1.5,
        3.0,
        1e-300,
        4.9e-324,
        1e300,
        -7e22,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        0.1,
        123456789.0,
    ];
    for a in l {
        assert_eq!(back(q(a)).to_bits(), a.to_bits());
        for b in l {
            for (o, r) in [(op::ADD, a + b), (op::SUB, a - b), (op::MUL, a * b), (op::DIV, a / b)] {
                let v = back(quad(o, q(a), q(b)).unwrap());
                assert!(
                    v.is_nan() && r.is_nan()
                        || v == r && v.is_sign_negative() == r.is_sign_negative()
                        || (v - r).abs() <= r.abs() * 2.3e-16,
                    "{a} {o} {b}: {v} {r}"
                );
            }
        }
    }
    assert_eq!(quad(op::DIV, q(1.0), q(3.0)), Some(0x3ffd5555555555555555555555555555));
    assert_eq!(quad(op::ADD, q(1.0), 1), Some(0x3fff << 112));
    assert_eq!(quad(op::SUB, q(1.0), 1), Some(0x3fff << 112));
    for v in 0..0x7c00 {
        assert_eq!(half_of(half(v)), v);
    }
}
