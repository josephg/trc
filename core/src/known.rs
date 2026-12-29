//! Operations that panic or overflow for certain because of what variables hold: `let y = 0; 1 / y`. rustc finds them
//! by propagating constants through its MIR, and denies them (`unconditional_panic`, `arithmetic_overflow`). Here each
//! operation asks, when it is written, what its operands were last set to. Only if that would fail is the body looked
//! at: was it surely that value? In doubt nothing is said.
use crate::fx::Fx;
use crate::glob::{t, Ty};
use crate::ir::{fold, op, ri, rk, Op, Ref, LOC, NOREF, TMP};

/// Such an operation: instruction `at`, written at token `q`, of `a` and `b`, which hold `x` and `y`; `a` is `NOREF` if
/// it does not matter.
pub struct Odd {
    at: u32,
    q: u32,
    op: Op,
    ty: Ty,
    a: Ref,
    b: Ref,
    x: i64,
    y: i64,
}

/// How many variables one is a copy of another.
const CHAIN: usize = 3;
/// How many operations on constants are followed.
const SUM: usize = 30;

impl Fx<'_> {
    /// What `r` was last set to, wherever that was.
    #[inline]
    fn last_set(&self, mut r: Ref) -> Option<i64> {
        for _ in 0..CHAIN {
            if rk(r) != LOC {
                break;
            }
            let i = self.b.insts.get((self.b.locals[ri(r)].last_mod as usize).wrapping_sub(1))?;
            if i.op() != op::SET || i.a as usize != ri(r) {
                return None;
            }
            r = i.b;
        }
        self.b.cval(r).or_else(|| self.folded(r, SUM))
    }
    /// What operations on constants give, whose type is not known yet: `2 * 3 + 1`. As wide as constants are here.
    fn folded(&self, r: Ref, left: usize) -> Option<i64> {
        if rk(r) != TMP || r == NOREF || left == 0 {
            return self.b.cval(r);
        }
        let i = &self.b.insts[ri(r)];
        match i.op() {
            op::checked!() => {
                let y = self.folded(i.b, left - 1)?;
                fold(i.op(), self.folded(i.a, left - 1)?, y, 8 | 7)
            }
            op::NEG => fold(op::SUB, 0, self.folded(i.a, left - 1)?, 8 | 7),
            _ => None,
        }
    }
    /// The next instruction is the checked operation `o` of `a` and `b`.
    #[inline]
    pub(super) fn may_fail(&mut self, o: Op, ty: Ty, a: Ref, b: Ref) {
        let alone = matches!(o, op::DIV | op::REM | op::SHL | op::SHR);
        if rk(b) != LOC && rk(a) != LOC && !alone && !ty.is_local() {
            return;
        }
        let Some(y) = self.last_set(b) else { return };
        // `x / 2` and `x << 3` are always right.
        if alone && (1..8).contains(&y) {
            return;
        }
        let x = self.last_set(a);
        if x.is_none() && !alone {
            return;
        }
        let kd = self.kind(ty);
        // Of a type that is not known yet: what fits the smallest ones fits all.
        let fits = |v: i64| {
            if kd != 0 {
                fold(o, v, y, kd).is_some()
            } else {
                fold(o, v, y, 0).is_some() && fold(o, v, y, 4).is_some()
            }
        };
        if alone && !fits(1) {
            // Whatever is divided or shifted.
            self.odd(o, ty, NOREF, b, 1, y);
        } else if x.is_some_and(|x| !fits(x)) {
            self.odd(o, ty, a, b, x.unwrap(), y);
        }
    }
    /// The next instruction checks that index `a` is below `b`.
    #[inline]
    pub(super) fn may_miss(&mut self, a: Ref, b: Ref) {
        if rk(a) != LOC && rk(b) != LOC {
            return;
        }
        let (Some(x), Some(y)) = (self.last_set(a), self.last_set(b)) else {
            return;
        };
        if x as u64 >= y as u64 {
            self.odd(op::CHKIDX, t::USIZE, a, b, x, y);
        }
    }
    #[cold]
    #[inline(never)]
    fn odd(&mut self, op: Op, ty: Ty, a: Ref, b: Ref, x: i64, y: i64) {
        let q = self.p - 1;
        if self.doubts_here(q) {
            self.room
                .odds
                .push(Odd { at: self.room.b.insts.len() as u32, q, op, ty, a, b, x, y });
        }
    }
}
