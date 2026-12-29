//! Patterns: reads one at the cursor, tests the value, binds names. What it is made of is noted for `exh`, which
//! decides later whether something is missing.
use super::*;

/// What a pattern asks of a value. `len`: with its parts, which follow; `fi`: part of the node around it.
#[derive(Clone, Copy)]
pub struct Pn {
    pub k: u8,
    pub x: u8,
    pub len: u32,
    pub fi: u32,
    pub ty: Ty,
    pub a: i128,
    pub b: i128,
}
/// Alternatives | anything | variant `a` | the `a` fields of a struct or tuple | `a..=b`: the bits, extended as the
/// type is | `a` elements, then if `x` any number, then `b` | text | text with hash `a`, length `b`
pub mod pn {
    pub const OR: u8 = 0;
    pub const WILD: u8 = 1;
    pub const VAR: u8 = 2;
    pub const NUM: u8 = 4;
    pub const SEQ: u8 = 5;
    pub const STR: u8 = 6;
    /// `x` of `NUM`: without start, without end, without the end itself.
    pub const NOLO: u8 = 1;
    pub const NOHI: u8 = 2;
    pub const EXCL: u8 = 4;
}
/// `v` of type `ty` as a number in its order: a large `u128` has no other.
#[inline]
pub(super) fn order(ty: Ty, v: i128) -> i128 {
    if ty == t::U128 {
        v ^ i128::MIN
    } else {
        v
    }
}

impl Fx<'_> {
    // ---- what the pattern is made of
}
