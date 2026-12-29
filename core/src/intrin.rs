//! Intrinsics: fns of core with `#[rustc_intrinsic]` whose calls become instructions. Where the type is known and a
//! scalar they are made here, of the operations of the IR and of `UN`, `ROR` and `BITS`; for others (128 bits,
//! parameters of the fn around) the body that core gives them is called.
use super::*;
use crate::ir::un;

/// What `UN` makes of a constant `v` of kind `k`; also for `ceval`.
pub fn fold_un(w: u32, v: i64, k: u8) -> i64 {
    if k & FL != 0 {
        let f = |x: f64| match w {
            un::SQRT => x.sqrt(),
            un::FLOOR => x.floor(),
            un::CEIL => x.ceil(),
            un::TRUNC => x.trunc(),
            un::RINT => x.round_ties_even(),
            _ => x.round(),
        };
        // For these double rounding does no harm.
        return if w == un::ABS {
            v & !(1 << ((8 << (k & 3)) - 1))
        } else if k == KF32 {
            (f(f32::from_bits(v as u32) as f64) as f32).to_bits() as i64
        } else {
            f(f64::from_bits(v as u64)).to_bits() as i64
        };
    }
    let (x, y) = (v as u32, v as u64);
    if k & 3 == 3 {
        match w {
            un::CTPOP => y.count_ones() as i64,
            un::CLZ => y.leading_zeros() as i64,
            un::CTZ => y.trailing_zeros() as i64,
            un::BSWAP => y.swap_bytes() as i64,
            _ => y.reverse_bits() as i64,
        }
    } else {
        (match w {
            un::CTPOP => x.count_ones(),
            un::CLZ => x.leading_zeros(),
            un::CTZ => x.trailing_zeros(),
            un::BSWAP => x.swap_bytes(),
            _ => x.reverse_bits(),
        }) as i64
    }
}
/// `v` rotated right by `n`, both of kind `k` (32 or 64 bits).
pub fn fold_ror(v: i64, n: i64, k: u8) -> i64 {
    if k & 3 == 3 {
        (v as u64).rotate_right(n as u32 & 63) as i64
    } else {
        (v as u32).rotate_right(n as u32 & 31) as i64
    }
}

impl Fx<'_> {
    pub(super) fn ror(&mut self, u: Ty, a: Ref, n: Ref) -> Ref {
        if let Some(c) = self.b.cval(n) {
            let k = self.kind(u);
            if let Some(v) = self.b.cval(a) {
                return self.imm(fold_ror(v, c, k));
            }
            let c = c & if k & 3 == 3 { 63 } else { 31 };
            if c == 0 {
                return a;
            }
            let n = self.imm(c);
            return self.e2(op::ROR, u, a, n);
        }
        self.e2(op::ROR, u, a, n)
    }
}
