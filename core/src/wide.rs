//! `i128`, `u128` and the bits of `f128`: values in memory, like other aggregates, that operators take apart into two
//! `u64` and put together again. What takes more than a few steps is a routine of the runtime. Only this file and
//! `cabi` know of them.
//!  An integer literal is a scalar until its type is known. If that turns out to be one of these, `rewide` starts the
//! fn again, and the type variable is bound from the start.
use super::*;
use crate::routines::*;
use soft::is_soft;

/// `V::F` of a wide type: the halves of an operand that was read, only within an expression.
pub const W: Ty = t::U64;
#[inline(always)]
pub const fn is_wide(t: Ty) -> bool {
    matches!(t, t::I128 | t::U128 | t::F128)
}
/// These, or `f16`: a variable that turns out to stand for one starts the fn again.
#[inline(always)]
pub const fn is_odd(t: Ty) -> bool {
    matches!(t, t::I128 | t::U128 | t::F128 | t::F16)
}
/// Folds an operation; `None` if it would panic. `sg`: signed.
pub fn fold128(o: u8, a: u128, b: u128, sg: bool) -> Option<u128> {
    let (x, y) = (a as i128, b as i128);
    Some(match o {
        op::MUL => {
            if sg {
                x.checked_mul(y)? as u128
            } else {
                a.checked_mul(b)?
            }
        }
        op::DIV => {
            if sg {
                x.checked_div(y)? as u128
            } else {
                a.checked_div(b)?
            }
        }
        op::REM => {
            if sg {
                x.checked_rem(y)? as u128
            } else {
                a.checked_rem(b)?
            }
        }
        op::ADD => {
            if sg {
                x.checked_add(y)? as u128
            } else {
                a.checked_add(b)?
            }
        }
        op::SUB => {
            if sg {
                x.checked_sub(y)? as u128
            } else {
                a.checked_sub(b)?
            }
        }
        op::SHL => {
            if b < 128 {
                a << b
            } else {
                return None;
            }
        }
        op::SHR => {
            if b >= 128 {
                return None;
            } else if sg {
                (x >> b) as u128
            } else {
                a >> b
            }
        }
        op::AND => a & b,
        op::OR => a | b,
        op::XOR => a ^ b,
        op::WMUL => a.wrapping_mul(b),
        op::WADD => a.wrapping_add(b),
        op::WSUB => a.wrapping_sub(b),
        op::EQ => (a == b) as u128,
        op::NE => (a != b) as u128,
        op::LT => (if sg { x < y } else { a < b }) as u128,
        op::GT => (if sg { x > y } else { a > b }) as u128,
        op::LE => (if sg { x <= y } else { a <= b }) as u128,
        op::GE => (if sg { x >= y } else { a >= b }) as u128,
        _ => return None,
    })
}
/// What routine `r` does, for constants: `None` if it panics. Scalars are in the low half.
pub fn native(r: u32, a: &[u128]) -> Option<u128> {
    let f = |x: u128| f64::from_bits(x as u64);
    Some(match r {
        FMOD => {
            let v = f(a[0]) % f(a[1]);
            if v.is_nan() {
                0x7ff8 << 48
            } else {
                v.to_bits() as u128
            }
        }
        UMULH => (a[0] * a[1]) >> 64,
        MULU => fold128(op::MUL, a[0], a[1], false)?,
        MULI => fold128(op::MUL, a[0], a[1], true)?,
        DIVU => fold128(op::DIV, a[0], a[1], false)?,
        DIVI => fold128(op::DIV, a[0], a[1], true)?,
        REMU => fold128(op::REM, a[0], a[1], false)?,
        REMI => fold128(op::REM, a[0], a[1], true)?,
        SHL => fold128(op::SHL, a[0], a[1], false)?,
        SHR => fold128(op::SHR, a[0], a[1], false)?,
        SAR => fold128(op::SHR, a[0], a[1], true)?,
        U2D => (a[0] as f64).to_bits() as u128,
        I2D => (a[0] as i128 as f64).to_bits() as u128,
        U2S => (a[0] as f32).to_bits() as u128,
        I2S => (a[0] as i128 as f32).to_bits() as u128,
        FLOOR => f(a[0]).floor().to_bits() as u128,
        CEIL => f(a[0]).ceil().to_bits() as u128,
        TRUNC => f(a[0]).trunc().to_bits() as u128,
        RINT => f(a[0]).round_ties_even().to_bits() as u128,
        ROUND => f(a[0]).round().to_bits() as u128,
        D2U => f(a[0]) as u128,
        D2I => f(a[0]) as i128 as u128,
        _ => return None,
    })
}
/// Which arguments of routine `r` are wide, as bits, and is its result?
pub fn shape(r: u32) -> (u32, bool) {
    match r {
        FMOD | UMULH | FLOOR..=ROUND => (0, false),
        MULU | MULI | DIVU | DIVI | REMU | REMI => (3, true),
        SHL | SHR | SAR => (1, true),
        U2D | I2D | U2S | I2S => (1, false),
        _ => (0, true),
    }
}

/// Which of two ways `Fx::both_ways` makes: with checks for overflow or without.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Checks {
    With,
    Without,
}
impl Fx<'_> {
    #[inline]
    pub(super) fn wide(&self, t: Ty) -> bool {
        is_wide(self.sh(t))
    }
    pub(super) fn wval(&self, x: (Ref, Ref)) -> Option<u128> {
        Some(self.b.cval(x.0)? as u64 as u128 | (self.b.cval(x.1)? as u64 as u128) << 64)
    }
    /// A value from its halves. They are found again without a load if nothing comes in between.
    pub(super) fn wjoin(&mut self, ty: Ty, a: Ref, b: Ref) -> E {
        let d = self.memlocal(ty);
        self.store(W, d.p, 0, a);
        self.store(W, d.p, 8, b);
        self.whalf = (d.p, a, b, self.pos());
        E::new(ty, M(d.p, 0))
    }
    pub(super) fn wlit(&mut self, ty: Ty, v: u128) -> E {
        let (a, b) = (self.imm(v as i64), self.imm((v >> 64) as i64));
        self.wjoin(ty, a, b)
    }
    fn wconst(&self, ob: usize, o: u32) -> Option<(i64, i64)> {
        let ob = self.g.ob(ob);
        if !ob.cst {
            return None;
        }
        Some((ob.number(o, 8)? as i64, ob.number(o + 8, 8)? as i64))
    }
    pub(super) fn halves(&mut self, e: E) -> (Ref, Ref) {
        match e.v() {
            F(a, b) => (a, b),
            _ if self.sh(e.ty()) == t::NEVER => {
                let z = self.imm(0);
                (z, z)
            }
            M(p, 0)
                if {
                    let w = self.whalf;
                    w.0 == p && w.3 == self.last_side && self.block_start <= w.3 && w.3 <= self.pos()
                } =>
            {
                (self.whalf.1, self.whalf.2)
            }
            // Of a const the value is known, such as a base in which numbers are written.
            M(p, o)
                if rk(p) == OBJ
                    && let Some(v) = self.wconst(ri(p), o) =>
            {
                (self.imm(v.0), self.imm(v.1))
            }
            M(..) | L(..) => {
                // What a closure reads of a variable is a whole value.
                let e = if self.incl {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    E::new(e.ty(), M(d.p, 0))
                } else {
                    e
                };
                let (M(p, o) | L(p, o)) = e.v() else { unreachable!() };
                (self.load(W, p, o), self.load(W, p, o + 8))
            }
            _ => {
                let m = format!("expected a value of type `{}`", self.tn(e.ty()));
                self.err(m)
            }
        }
    }
    /// The same, where the operand may change before it is used.
    pub(super) fn wread(&mut self, e: E) -> E {
        let e = self.rv(e);
        let (a, b) = self.halves(e);
        E::new(e.ty(), F(a, b))
    }
    pub(super) fn wmem(&mut self, e: E) -> E {
        match e.v() {
            F(a, b) => self.wjoin(e.ty(), a, b),
            _ => e,
        }
    }
    fn flag(&mut self, c: Ref) -> Ref {
        match self.b.cval(c) {
            Some(_) => c,
            _ => self.e1(op::CAST, W, c, t::BOOL.bits()),
        }
    }
    /// Panics if `c`.
    fn never_if(&mut self, c: Ref, kind: u32) {
        if let Some(v) = self.b.cval(c) {
            if v == 0 {
                return;
            }
            if self.cmode && !self.dead {
                return self.fails(|_| "constant evaluation overflows or panics".into());
            }
        }
        let z = self.imm(0);
        self.chk(op::CHKLE, c, z, kind);
    }
    fn wrt(&mut self, r: u32, args: &[E], ret: Ty) -> E {
        let base = self.args.len();
        let l: Vec<E> = args
            .iter()
            .map(|a| if self.wide(a.ty()) { self.wmem(*a) } else { *a })
            .collect();
        for a in l {
            if let M(p, o) = a.v() {
                let p = self.addr(p, o);
                self.args.push((p, NONE));
            } else {
                self.push_arg(a);
            }
        }
        self.rt_call(r, ret, base)
    }
    /// The high half of the product of two `u64`.
    pub(super) fn umulh(&mut self, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            return self.imm(((x as u64 as u128 * y as u64 as u128) >> 64) as i64);
        }
        if self.b.cval(a) == Some(0) || self.b.cval(b) == Some(0) {
            return self.imm(0);
        }
        if self.g.target.arch != crate::target::Arch::Wasm32 {
            return self.e2(op::UMULH, W, a, b);
        }
        let e = self.wrt(UMULH, &[E::new(W, S(a)), E::new(W, S(b))], W);
        self.s(e)
    }
    fn wbin(&mut self, o: u8, a: Ref, b: Ref) -> Ref {
        // 0 is common: the upper half of what was a `u64`.
        match (o, self.b.cval(a), self.b.cval(b)) {
            (op::WMUL | op::AND, Some(0), _) => return a,
            (op::WMUL | op::AND, _, Some(0)) => return b,
            (op::WADD | op::OR | op::XOR, Some(0), _) => return b,
            (op::WADD | op::WSUB | op::OR | op::XOR | op::SHL | op::SHR, _, Some(0)) => return a,
            _ => {}
        }
        self.bin(o, W, a, b)
    }
    fn wsh(&mut self, o: u8, a: Ref, n: u32) -> Ref {
        let n = self.imm(n as i64);
        self.wbin(o, a, n)
    }
    /// An operator that wraps, or whose operands need no check.
    fn wwrap(&mut self, o: u8, a: (Ref, Ref), b: (Ref, Ref)) -> (Ref, Ref) {
        match o {
            op::WADD => {
                let l = self.wbin(o, a.0, b.0);
                let c = if self.b.cval(b.0) == Some(0) {
                    self.imm(0)
                } else {
                    self.bin(op::LT, W, l, b.0)
                };
                let c = self.flag(c);
                let h = self.wbin(o, a.1, b.1);
                (l, self.wbin(o, h, c))
            }
            op::WSUB => {
                let c = self.bin(op::LT, W, a.0, b.0);
                let c = self.flag(c);
                let l = self.wbin(o, a.0, b.0);
                let h = self.wbin(o, a.1, b.1);
                (l, self.wbin(o, h, c))
            }
            op::WMUL => {
                let l = self.wbin(o, a.0, b.0);
                let h = self.umulh(a.0, b.0);
                let x = self.wbin(o, a.0, b.1);
                let y = self.wbin(o, a.1, b.0);
                let h = self.wbin(op::WADD, h, x);
                (l, self.wbin(op::WADD, h, y))
            }
            _ => (self.wbin(o, a.0, b.0), self.wbin(o, a.1, b.1)),
        }
    }
    /// Without checks for overflow. The body of a constant always has them, unless it is promoted: that is code of the
    /// fn.
    pub(super) fn nochk(&self) -> bool {
        if let Some(way) = self.one_way {
            return way == Checks::Without;
        }
        self.b.nochk(self.g) && (self.b.lib & crate::pre::NOCHK != 0 || !self.cmode || self.prom)
    }
    /// Does whoever makes the code say whether this body has checks for overflow? So it is with some of the library,
    /// whose bodies all programs of a project share, and with generic fns where crates have different checks. Smaller
    /// numbers have one instruction for both, which is settled when code is made.
    fn is_for_programs(&self) -> bool {
        use crate::pre::{CHECKED, DEPENDS, NOCHK};
        let is_mixed = self.g.mixes_overflow();
        (is_mixed || crate::project::on() && self.b.lib & DEPENDS != 0)
            && self.one_way.is_none()
            && !self.cmode
            && self.b.lib & (NOCHK | CHECKED) == 0
    }
    /// `l o r` with checks and without, one behind the other, and a branch for the program to choose.
    #[cold]
    fn both_ways(&mut self, o: u8, l: E, r: E) -> E {
        let ty = self.sh(l.ty());
        // What both branches read has to be in variables.
        let (l, r) = (self.in_variables(l), self.in_variables(r));
        let result = [self.newlocal(W, 0), self.newlocal(W, 0)];
        let (without, end) = (self.label(), self.label());
        let checks = self.raw(op::SIZEOF, Mode::NONE, t::U8, crate::builtin::intr::OFLOW as u32, 0);
        self.br(false, checks, without);
        for way in [Checks::With, Checks::Without] {
            self.one_way = Some(way);
            let e = self.warith(o, l, r);
            let (low, high) = self.halves(e);
            self.set(result[0], low);
            self.set(result[1], high);
            if way == Checks::With {
                self.jmp(end);
                self.bind(without);
            }
        }
        self.one_way = None;
        self.bind(end);
        self.wjoin(ty, mk(LOC, result[0]), mk(LOC, result[1]))
    }
    fn in_variables(&mut self, e: E) -> E {
        let ty = self.sh(e.ty());
        if self.wide(ty) {
            let (low, high) = self.halves(e);
            let l = [self.newlocal(W, 0), self.newlocal(W, 0)];
            self.set(l[0], low);
            self.set(l[1], high);
            return E::new(ty, F(mk(LOC, l[0]), mk(LOC, l[1])));
        }
        let v = self.s(e);
        let l = self.newlocal(ty, 0);
        self.set(l, v);
        E::new(ty, S(mk(LOC, l)))
    }
    /// `l o r` for a wide `l`; a shift also takes other types for `r`.
    pub(super) fn warith(&mut self, o: u8, l: E, r: E) -> E {
        let is_checked = crate::cg::wraps(o) != o || matches!(o, op::SHL | op::SHR);
        if is_checked && self.is_for_programs() && self.sh(l.ty()) != t::F128 {
            return self.both_ways(o, l, r);
        }
        // `0 - x`, whose panic says what it was.
        let (o, sub) = if o == op::NEG { (op::SUB, pn::NEG) } else { (o, pn::SUB) };
        let ty = self.sh(l.ty());
        if ty == t::F128 {
            return self.quad_op(o, l, r);
        }
        let o = if self.nochk() { crate::cg::wraps(o) } else { o };
        let sg = ty == t::I128;
        let a = self.halves(l);
        if o == op::SHL || o == op::SHR {
            let n = self.wamount(r, if o == op::SHL { pn::SHL } else { pn::SHR });
            return self.wshift(o, ty, a, n);
        }
        let b = self.halves(r);
        if let (Some(x), Some(y)) = (self.wval(a), self.wval(b)) {
            match fold128(o, x, y, sg) {
                Some(v) => return self.wlit(ty, v),
                _ if self.cmode && !self.dead => {
                    self.fails(|_| "constant evaluation overflows or panics".into());
                    return self.wlit(ty, 0);
                }
                _ => self.doubt128(o, (x, y), sg),
            }
        }
        let small = self.b.cval(a.1) == Some(0) && self.b.cval(b.1) == Some(0);
        let r = match o {
            op::ADD => {
                let (x, y) = self.wwrap(op::WADD, a, b);
                // Unsigned: less than an operand. Signed: another sign than both.
                let c = if small {
                    self.imm(0)
                } else if sg {
                    let p = self.bin(op::XOR, W, a.1, y);
                    let q = self.bin(op::XOR, W, b.1, y);
                    let p = self.bin(op::AND, W, p, q);
                    self.sign(p)
                } else {
                    self.wless((x, y), a, false)
                };
                self.never_if(c, pn::ADD);
                (x, y)
            }
            op::SUB => {
                let (x, y) = self.wwrap(op::WSUB, a, b);
                let c = if sg {
                    let p = self.bin(op::XOR, W, a.1, b.1);
                    let q = self.bin(op::XOR, W, a.1, y);
                    let p = self.bin(op::AND, W, p, q);
                    self.sign(p)
                } else {
                    self.wless(a, b, false)
                };
                self.never_if(c, sub);
                (x, y)
            }
            op::MUL if !sg && small => self.wwrap(op::WMUL, a, b),
            // By a power of two, as numbers are printed in base 2, 8 and 16; and where both halves are small and it is
            // not 0.
            op::DIV | op::REM if !sg && self.wval(b).is_some_and(|v| v.is_power_of_two()) => {
                let v = self.wval(b).unwrap();
                if o == op::DIV {
                    let n = self.imm(v.trailing_zeros() as i64);
                    return self.wshift(op::SHR, ty, a, n);
                }
                let (x, y) = (self.imm((v - 1) as i64), self.imm(((v - 1) >> 64) as i64));
                (self.wbin(op::AND, a.0, x), self.wbin(op::AND, a.1, y))
            }
            op::DIV | op::REM if !sg && small && self.b.cval(b.0).is_some_and(|v| v != 0) => {
                (self.wbin(o, a.0, b.0), self.imm(0))
            }
            op::MUL | op::DIV | op::REM => {
                let (l, r) = (E::new(ty, F(a.0, a.1)), E::new(ty, F(b.0, b.1)));
                let e = self.wrt(
                    match o {
                        op::MUL => MULU,
                        op::DIV => DIVU,
                        _ => REMU,
                    } + sg as u32,
                    &[l, r],
                    ty,
                );
                let i = self.last_call;
                self.tell_at(
                    i,
                    match o {
                        op::MUL => pn::MUL,
                        op::DIV => pn::DIV + pn::ZERO,
                        _ => pn::REM + pn::ZERO,
                    },
                );
                return e;
            }
            _ => self.wwrap(o, a, b),
        };
        self.wjoin(ty, r.0, r.1)
    }
    /// `a + b` and the carry, both in 64 bits.
    fn carried(&mut self, a: Ref, b: Ref) -> (Ref, Ref) {
        let l = self.wbin(op::WADD, a, b);
        let c = self.bin(op::LT, W, l, b);
        (l, self.flag(c))
    }
    /// `intrinsics::carrying_mul_add` for `u128`: all 256 bits of `x * y + c + d`, as `(low, high)`. By it numbers are
    /// written in base 10, and core's own body, in terms of `u128`, takes twice as many instructions. The operands are
    /// in memory.
    pub(super) fn wide_mul(&mut self, base: usize) -> Option<E> {
        if self.dead || self.args.len() != base + 4 || self.args[base..].iter().any(|a| a.1 < ARGT) {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let at = [0, 1, 2, 3].map(|i| self.args[base + i].0);
        self.args.truncate(base);
        let [x, y, c, d] = at.map(|p| self.halves(E::new(t::U128, L(p, 0))));
        // Row by row: `x * y + c + d` of 64 bits each is never more than 128 bits.
        let row = |s: &mut Self, y: Ref, c: (Ref, Ref), d: Ref| {
            let mut out = [d; 3];
            for (i, (x, c)) in [(x.0, c.0), (x.1, c.1)].into_iter().enumerate() {
                let (l, h) = (s.wbin(op::WMUL, x, y), s.umulh(x, y));
                let (l, k) = s.carried(l, c);
                let h = s.wbin(op::WADD, h, k);
                let (l, k) = s.carried(l, out[i]);
                out[i] = l;
                out[i + 1] = s.wbin(op::WADD, h, k);
            }
            out
        };
        let [r0, m, h] = row(self, y.0, c, d.0);
        let [r1, r2, r3] = row(self, y.1, (m, h), d.1);
        let ret = self.intern_tuple(&[t::U128, t::U128]);
        let to = self.memlocal(ret);
        for (i, (a, b)) in [(r0, r1), (r2, r3)].into_iter().enumerate() {
            let o = self.g.field_off(ret, i as u32) as u32;
            self.store(W, to.p, o, a);
            self.store(W, to.p, o + 8, b);
        }
        Some(E::new(ret, M(to.p, 0)))
    }
    fn sign(&mut self, a: Ref) -> Ref {
        let z = self.imm(0);
        self.bin(op::LT, t::I64, a, z)
    }
    /// Is `a < b`?
    fn wless(&mut self, a: (Ref, Ref), b: (Ref, Ref), sg: bool) -> Ref {
        let h = if sg { t::I64 } else { W };
        let lo = self.bin(op::LT, W, a.0, b.0);
        if a.1 == b.1 && self.b.cval(a.1).is_some() {
            return lo;
        }
        let eq = self.bin(op::EQ, W, a.1, b.1);
        let hi = self.bin(op::LT, h, a.1, b.1);
        let c = self.bin(op::AND, t::BOOL, eq, lo);
        self.bin(op::OR, t::BOOL, hi, c)
    }
    /// A comparison: a `bool`.
    pub(super) fn wcmp(&mut self, o: u8, l: E, r: E) -> Ref {
        let sg = self.sh(l.ty()) == t::I128;
        let [l, r] = [l, r].map(|e| {
            if matches!(e.v(), M(..) | L(..) | F(..)) {
                e
            } else {
                self.rv(e)
            }
        });
        let (a, b) = (self.halves(l), self.halves(r));
        if self.sh(l.ty()) == t::F128 {
            return self.quad_cmp(o, a, b);
        }
        if let (Some(x), Some(y)) = (self.wval(a), self.wval(b)) {
            return self.imm(fold128(o, x, y, sg).unwrap() as i64);
        }
        match o {
            op::EQ | op::NE => {
                let x = self.wbin(op::XOR, a.0, b.0);
                let y = self.wbin(op::XOR, a.1, b.1);
                let x = self.wbin(op::OR, x, y);
                let z = self.imm(0);
                self.bin(o, W, x, z)
            }
            op::LT => self.wless(a, b, sg),
            op::GT => self.wless(b, a, sg),
            _ => {
                let c = if o == op::LE {
                    self.wless(b, a, sg)
                } else {
                    self.wless(a, b, sg)
                };
                let one = self.imm(1);
                self.bin(op::XOR, t::BOOL, c, one)
            }
        }
    }
    /// The amount of a shift, of any type, as a `u64` that is too large if it is negative or too large.
    pub(super) fn wamount(&mut self, r: E, what: u32) -> Ref {
        if self.wide(r.ty()) {
            let (l, h) = self.halves(r);
            let z = self.imm(0);
            if !self.nochk() {
                let c = self.bin(op::NE, W, h, z);
                self.never_if(c, what);
            }
            return l;
        }
        let ty = self.sh(r.ty());
        let v = self.s(r);
        if self.b.cval(v).is_some() {
            v
        } else {
            self.e1(op::CAST, W, v, ty.bits())
        }
    }
    fn wshift(&mut self, o: u8, ty: Ty, (l, h): (Ref, Ref), n: Ref) -> E {
        let sg = ty == t::I128 && o == op::SHR;
        let n = if !self.nochk() {
            n
        } else {
            let m = self.imm(127);
            self.bin(op::AND, W, n, m)
        };
        if let Some(n) = self.b.cval(n).filter(|n| (*n as u64) < 128) {
            let n = n as u32;
            let ht = if sg { t::I64 } else { W };
            let (a, b) = if n == 0 {
                (l, h)
            } else if o == op::SHL {
                if n > 63 {
                    (self.imm(0), self.wsh(op::SHL, l, n - 64))
                } else {
                    let x = self.wsh(op::SHL, h, n);
                    let y = self.wsh(op::SHR, l, 64 - n);
                    (self.wsh(op::SHL, l, n), self.wbin(op::OR, x, y))
                }
            } else {
                let m = self.imm(n as i64 & 63);
                let top = if n.kind() == 0 { h } else { self.bin(op::SHR, ht, h, m) };
                if n > 63 {
                    (
                        top,
                        if sg {
                            let m = self.imm(63);
                            self.bin(op::SHR, ht, h, m)
                        } else {
                            self.imm(0)
                        },
                    )
                } else {
                    let x = self.wsh(op::SHR, l, n);
                    let y = self.wsh(op::SHL, h, 64 - n);
                    (self.wbin(op::OR, x, y), top)
                }
            };
            return self.wjoin(ty, a, b);
        }
        if !self.nochk() {
            if let Some(far) = self.b.cval(n) {
                self.doubt128(o, (0, far as u128), ty == t::I128);
            }
            let top = self.imm(128);
            let c = self.bin(op::GE, W, n, top);
            self.never_if(c, if o == op::SHL { pn::SHL } else { pn::SHR });
        }
        self.wrt(
            if o == op::SHL {
                SHL
            } else if sg {
                SAR
            } else {
                SHR
            },
            &[E::new(ty, F(l, h)), E::new(W, S(n))],
            ty,
        )
    }
    /// `-e`; `lit`: of a literal, which may be one more than there is without the sign.
    pub(super) fn wneg(&mut self, e: E, lit: bool) -> E {
        if self.sh(e.ty()) == t::F128 {
            let (a, b) = self.halves(e);
            let m = self.imm(i64::MIN);
            let b = self.bin(op::XOR, W, b, m);
            return self.wjoin(t::F128, a, b);
        }
        let (r, z) = (self.wread(e), self.imm(0));
        let z = E::new(e.ty(), F(z, z));
        self.warith(if lit { op::WSUB } else { op::NEG }, z, r)
    }
    pub(super) fn wnot(&mut self, e: E) -> E {
        let (a, b) = self.halves(e);
        let m = self.imm(-1);
        let (a, b) = (self.bin(op::XOR, W, a, m), self.bin(op::XOR, W, b, m));
        self.wjoin(e.ty(), a, b)
    }
    /// A cast from or to a wide type.
    #[cold]
    pub(super) fn wcast(&mut self, e: E, from: Ty, to: Ty) -> E {
        if is_soft(from) || is_soft(to) {
            return self.soft_cast(e, from, to);
        }
        let sg = from == t::I128;
        if is_wide(from) {
            let (a, b) = self.halves(e);
            if is_wide(to) {
                return self.wjoin(to, a, b);
            }
            if self.is_flo(to) {
                if to.is_local() {
                    self.must(to, t::F64);
                }
                let single = self.sh(to) == t::F32;
                let r = match (single, sg) {
                    (false, false) => U2D,
                    (false, true) => I2D,
                    (true, false) => U2S,
                    _ => I2S,
                };
                if let Some(v) = self.wval((a, b)) {
                    return E::new(to, S(self.imm(native(r, &[v]).unwrap() as i64)));
                }
                return self.wrt(r, &[E::new(from, F(a, b))], to);
            }
            if !(is_int(to) || mods(to) != 0 && self.is_thin_raw(to) || to == t::CHAR && from == t::U8)
                || self.kctx && mods(to) != 0
            {
                return self.bad_cast(from, to);
            }
            let kt = self.kind(to);
            if let Some(v) = self.b.cval(a) {
                return E::new(to, S(self.imm(wrap(v, kt))));
            }
            return E::new(
                to,
                S(if kt & 3 == 3 {
                    a
                } else {
                    self.e1(op::CAST, to, a, W.bits())
                }),
            );
        }
        if self.is_flo(from) {
            let r = self.s(e);
            let v = self.e1(op::CAST, t::F64, r, from.bits());
            if self.is_var(from) {
                self.room.later.push((from, self.room.p - 1, 1));
            }
            return self.wrt(if to == t::I128 { D2I } else { D2U }, &[E::new(t::F64, S(v))], to);
        }
        // An enum that is not held in a register goes by its discriminant.
        if self.cls(from) != Cls::Scalar && self.adt_of(from).is_some() {
            return self.cast_fn(e, from, to);
        }
        let e = if is_int(from) || self.is_var(from) {
            e
        } else {
            self.decay(e)
        };
        // A fn is a pointer to it by now.
        let from = self.sh(e.ty());
        let ptr = mods(from) != 0 && self.g.deref(from).0 >= CPTR || matches!(self.lk_any(e.ty()), Lt::FnPtr(_, _));
        if self.is_var(from) {
            self.narrow_(from);
            self.room.later.push((from, self.room.p - 1, 0));
        } else if self.cls(from) != Cls::Scalar || mods(from) != 0 && !(ptr && self.is_thin_raw(from)) {
            return self.bad_cast(from, to);
        }
        if self.kctx && ptr {
            self.err("pointers cannot be cast to integers during const eval");
        }
        let r = self.s(e);
        if let Some(v) = self.b.cval(r) {
            let v = if is_signed(from) || !is_int(from) && self.adt_of(from).is_none_or(|_| self.kind(from) & 4 != 0) {
                v as i128 as u128
            } else {
                v as u64 as u128
            };
            return self.wlit(to, v);
        }
        let (lo, z) = (self.e1(op::CAST, W, r, if ptr { t::USIZE.bits() } else { from.bits() }), self.imm(0));
        if ptr || from == t::BOOL || from == t::CHAR || is_int(from) && !is_signed(from) {
            return self.wjoin(to, lo, z);
        }
        // Whether it is signed may not be known yet: then it is a comparison in its own type that tells.
        let hi = if is_signed(from) {
            let n = self.imm(63);
            self.bin(op::SHR, t::I64, lo, n)
        } else {
            let c = self.e2(op::LT, from, r, z);
            let c = self.flag(c);
            self.bin(op::WSUB, W, z, c)
        };
        self.wjoin(to, lo, hi)
    }
    #[cold]
    pub(super) fn wide_method(&mut self, ty: Ty, name: u32, a: E) -> E {
        if name == s::WNEG {
            self.p += 1;
            return self.wneg(a, true);
        }
        let b = self.arg1(ty);
        let b = self.rv(b);
        self.warith(
            match name {
                s::WADD => op::WADD,
                s::WSUB => op::WSUB,
                _ => op::WMUL,
            },
            a,
            b,
        )
    }
    /// For a loop over a wide range: compares local `i` with what is at `end`; adds 1.
    pub(super) fn wide_end(&mut self, o: u8, ty: Ty, i: u32, end: Ref) -> Ref {
        self.wcmp(o, E::new(ty, M(mk(ADDR, i), 0)), E::new(ty, M(end, 0)))
    }
    pub(super) fn wide_step(&mut self, ty: Ty, i: u32) {
        let a = self.wread(E::new(ty, M(mk(ADDR, i), 0)));
        let one = self.wlit(ty, 1);
        let r = self.warith(op::WADD, a, one);
        self.put(Dst { p: mk(ADDR, i), off: 0 }, r);
    }
    /// Something was done with a value of type `t`, which is not known, that is right only if it is not wide.
    #[cold]
    pub(super) fn narrow_(&mut self, t: Ty) {
        let t = self.sh(t);
        if t.is_local() && mods(t) == 0 {
            self.narrow.push(t.local_number());
        }
    }
    /// Variable `a` gets linked to `b`. `var`: 1: it is an integer, 2: anything, 3: a float. Starts again if the values
    /// of its type were taken for scalars but `b` is wide or no number, or operated on and `b` is `f16`.
    #[cold]
    pub(super) fn relink(&mut self, a: Ty, b: Ty, var: u32) {
        // An impl for `i128` that is only looked at says nothing of the values.
        if self.trying {
            return;
        }
        let i = a.local_number();
        let b = if b.is_local() && !self.is_var(b) {
            self.norm(b, false)
        } else {
            b
        };
        if if var == 2 {
            !self.narrow.contains(&i)
        } else {
            is_odd(b) && is_int(b) != (var == 1)
        } {
            return;
        }
        if !is_odd(b) {
            if b.is_local() && mods(b) == 0 {
                self.narrow.push(b.local_number());
            }
            // A type with operators of its own, or a parameter, was read like a number, too.
            if b.is_local() || mods(b) != 0 || !matches!(self.cls(b), Cls::Agg) {
                return;
            }
        }
        let i = self.first_of(a);
        self.again_with(i, b);
    }
    /// The first variable of the class of `a`: up to there nothing changes.
    fn first_of(&self, a: Ty) -> u32 {
        (0..=a.local_number()).find(|j| self.sh(Ty::local(*j)) == a).unwrap()
    }
    /// Which reading of the body this is, for `wides`: one that expects nothing of operands (`strict`) has other
    /// variables, and so has one that knows from an earlier one what casts and operators are about.
    fn pass(&self) -> u32 {
        (self.found_types.len() as u32) << 1 | self.strict as u32
    }
    /// Starts again, and variable `i` is a `b` from the beginning.
    fn again_with(&mut self, i: u32, b: Ty) {
        let s = self.pass();
        self.wides.retain(|w| w.0 != s || w.1 < i);
        self.wides.push((s, i, b));
        self.wides.sort_unstable();
        self.rewide = true;
        self.err("type annotations needed: this is known only later on");
    }
    /// `t` is what a pointer leads to where one to an object is expected: if nothing is known of it, it is taken for
    /// the object.
    #[cold]
    pub(super) fn guess_dyn(&mut self, t: Ty) {
        let t = self.sh(t);
        if self.is_var(t) {
            let i = self.first_of(t);
            self.dyns.push((t.local_number(), i));
        }
    }
    /// The second type in `args` should be `b`. Starts again if it was taken for an object: `Box::new(e)` where only
    /// later is known what `e` is.
    #[cold]
    pub(super) fn guessed(&mut self, args: Ty, b: Ty) {
        let (t, b) = (self.pair(args).1, self.norm(b, false));
        if !b.is_local() {
            if let Some(first) = self.for_object(t) {
                self.again_with(first, b);
            }
        }
    }
    /// The same if `a` and `b` are no one type, but may be pointers to such.
    #[cold]
    pub(super) fn no_object(&mut self, a: Ty, b: Ty) {
        if mods(a) != mods(b) {
            return;
        }
        for (t, b) in [(a.base(), b.base()), (b.base(), a.base())] {
            let b = self.norm(b, false);
            if b.is_local() || self.dynamic(b) {
                continue;
            }
            // Where a name is used its type may be resolved already.
            let mut same = self.dyns.iter().filter(|x| self.sh(Ty::local(x.0)) == self.sh(t));
            let only = same.next().map(|x| x.1).filter(|_| same.next().is_none());
            if let Some(first) = self.for_object(t).or(only) {
                self.again_with(first, b);
            }
        }
    }
    /// Is that bound for a type that was taken for an object?
    #[inline]
    pub(super) fn about_object(&self, tr: TraitId, args: Ty) -> bool {
        !self.dyns.is_empty()
            && args.is_local()
            && self
                .for_object(if self.g.traits[tr].np == 1 {
                    args
                } else {
                    self.pair(args).0
                })
                .is_some()
    }
    /// `args: tr` does not hold, and is about a closure with a parameter that was taken for an object: `|mut c|
    /// read(&mut c)`. Starts again if an impl for all that is `FnOnce(A)` tells what it is.
    #[cold]
    pub(super) fn closure_of_object(&mut self, tr: TraitId, args: Ty) {
        let g = self.g;
        let me = self.trself(tr, args);
        let Some((_, params, _)) = self.callable(me) else {
            return;
        };
        let params = self.elems(params);
        if !params.iter().any(|p| self.for_object(*p).is_some()) {
            return;
        }
        let mut l = g.impls_for(tr, ANY, || self.second(tr, args));
        while let Some((_, im)) = l.next(g) {
            let gv = self.ltl.len() as u32;
            self.room.ltl.resize(self.room.ltl.len() + im.np as usize, Ty::NONE);
            if self.mat(im.args, args, gv) == Answer::No {
                continue;
            }
            for b in g
                .bounds
                .slice(im.b0 as usize, im.nb as usize)
                .iter()
                .filter(|b| is_fn_trait(b.tr))
            {
                for i in gv..gv + im.np {
                    if self.ltl[i as usize] == Ty::NONE {
                        let v = self.newvar(false);
                        self.ltl[i as usize] = v;
                    }
                }
                let x = self.inst(b.args, gv);
                let (f, wanted) = self.pair(x);
                if self.sh(f) != me {
                    continue;
                }
                for (p, w) in params.iter().zip(self.elems(wanted)) {
                    let w = self.norm(w, false);
                    if !w.is_local() && !self.dynamic(w) {
                        if let Some(first) = self.for_object(*p) {
                            self.again_with(first, w);
                        }
                    }
                }
            }
        }
    }
    /// The first variable of `t` if that was taken for an object.
    #[cold]
    pub(super) fn for_object(&self, mut t: Ty) -> Option<u32> {
        while t.is_local() && mods(t) == 0 {
            let i = t.local_number();
            if let Some(x) = self.dyns.iter().find(|x| x.0 == i) {
                return Some(x.1);
            }
            let Lt::Link(next) = self.lt.at(i as usize) else {
                return None;
            };
            t = next;
        }
        None
    }
    /// The variable that is made next is known to be wide.
    #[cold]
    pub(super) fn forced(&mut self) -> Ty {
        let t = self.wides[self.wat].2;
        self.wat += 1;
        self.next_wide();
        self.lt.push(Lt::Link(t));
        t
    }
    fn next_wide(&mut self) {
        self.wnext = self.wides.get(self.wat).filter(|w| w.0 == self.pass()).map_or(NONE, |w| w.1);
    }
    #[cold]
    pub(super) fn first_wide(&mut self) {
        let n = self.lt.len() as u32;
        let pass = self.pass();
        self.wat = self.wides.partition_point(|w| (w.0, w.1) < (pass, n));
        self.next_wide();
    }
    /// After an error, to go on with another attempt.
    #[cold]
    pub(super) fn fresh_start(&mut self) {
        let w = std::mem::take(&mut self.wides);
        let l = (self.puts_off, self.deferred);
        let new = Fx::new(self.g);
        let mut old = std::mem::replace(self, new);
        std::mem::swap(&mut self.x, &mut old.x);
        self.x.again();
        (self.puts_off, self.deferred) = l;
        self.wides = w;
        // Why the body is read stays the same.
        (self.telling, self.watching, self.trial) = (old.telling, old.watching, old.trial);
        self.given_types = std::mem::take(&mut old.given_types);
    }
    /// Runs `f`, again and again while it finds types to be wide that it took for others. What it found is all that the
    /// next attempt gets: if that was so before, it would go on for ever.
    pub fn retry<R>(&mut self, mut f: impl FnMut(&mut Self) -> R) -> R {
        let mut tried = vec![];
        loop {
            match guard(|| f(self)) {
                Ok(r) => {
                    if !self.wides.is_empty() {
                        self.wides.clear();
                        self.wnext = NONE;
                    }
                    return r;
                }
                Err(e) if !self.rewide || self.wides.len() > 2000 => std::panic::resume_unwind(Box::new(e)),
                Err(e) => {
                    let sum = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::hash::DefaultHasher::new();
                        self.wides.hash(&mut h);
                        h.finish()
                    };
                    if tried.contains(&sum) {
                        std::panic::resume_unwind(Box::new(e));
                    }
                    tried.push(sum);
                    self.fresh_start();
                }
            }
        }
    }
}
