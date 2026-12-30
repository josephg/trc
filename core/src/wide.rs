//! `i128`, `u128` and the bits of `f128`: values in memory, like other aggregates, that operators take apart into two
//! `u64` and put together again. What takes more than a few steps is a routine of the runtime. Only this file and
//! `cabi` know of them.
use super::*;
use crate::routines::*;

#[inline(always)]
pub const fn is_wide(t: Ty) -> bool {
    matches!(t, t::I128 | t::U128 | t::F128)
}
/// Folds an operation; `None` if it would panic. `sg`: signed.
pub fn fold128(o: Op, a: u128, b: u128, sg: bool) -> Option<u128> {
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
    /// Without checks for overflow. The body of a constant always has them, unless it is promoted: that is code of the
    /// fn.
    pub(super) fn nochk(&self) -> bool {
        if let Some(way) = self.one_way {
            return way == Checks::Without;
        }
        self.b.nochk(self.g) && (self.b.lib & crate::pre::NOCHK != 0 || !self.cmode)
    }
    /// Does whoever makes the code say whether this body has checks for overflow? So it is with some of the library,
    /// whose bodies all programs of a project share, and with generic fns where crates have different checks. Smaller
    /// numbers have one instruction for both, which is settled when code is made.
    pub(super) fn leaves_overflow_open(&self) -> bool {
        use crate::pre::{CHECKED, DEPENDS, NOCHK};
        let is_mixed = self.g.mixes_overflow();
        (is_mixed || crate::project::on() && self.b.lib & DEPENDS != 0)
            && self.one_way.is_none()
            && !self.cmode
            && self.b.lib & (NOCHK | CHECKED) == 0
    }
}
