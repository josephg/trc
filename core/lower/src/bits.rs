//! Arithmetic that only intrinsics ask for: counting and turning bits, sums that say whether they fit, rounding.

use crate::ir::{Op as Out, Ref, Ty};
use crate::lower::{wrapped, Pass, Res, FLOAT};
use crate::places::{Value, Way};
use crate::rows::{Class, Form, Row, RowId};
use crate::target::{Routine, Sum, Target, Unary};

/// An integer type and its kind, as `Row::scalar` has it.
type Int = (Ty, u8);
const SIGNED: u8 = 4;

impl Row {
    /// It is in one register, and an integer or a `char` or `bool`.
    pub fn is_small_integer(&self) -> bool {
        self.class == Class::One && self.form == Form::Other && self.scalar & FLOAT == 0
    }
}

impl<T: Target> Pass<'_, T> {
    fn int(&self, scalar: u8) -> Int {
        (self.k.ints[(scalar & 7) as usize], scalar & 7)
    }
    /// An operator that never panics, with a number.
    fn with(&mut self, op: Out, of: Int, a: Ref, n: i64) -> Res<Ref> {
        let n = self.w.number(wrapped(n, of.1));
        self.quiet(op, of, a, n)
    }
    /// The same, with an amount that is small enough for the type if it is a shift.
    fn quiet(&mut self, op: Out, (ty, scalar): Int, a: Ref, b: Ref) -> Res<Ref> {
        if matches!(op, Out::SHL | Out::SHR) && (self.w.known(a).is_none() || self.w.known(b).is_none()) {
            self.w.uses(a);
            self.w.uses(b);
            return Ok(self.w.raw(op, 0, ty, a.0, b.0));
        }
        self.operator(op, ty, scalar, a, b)
    }

    /// `ret`: a tuple of the type and a `bool`.
    pub fn overflowing(&mut self, sum: Sum, of: Row, a: Ref, b: Ref, ret: RowId) -> Res<Way> {
        let int = (of.ty, of.scalar);
        let is_signed = of.scalar & SIGNED != 0;
        let (result, is_wrong) = match sum {
            Sum::Add | Sum::Sub => {
                let op = if sum == Sum::Add { Out::WADD } else { Out::WSUB };
                let r = self.quiet(op, int, a, b)?;
                let is_wrong = match (is_signed, sum) {
                    // Its sign differs from that of both, or that of `a` from that of `b` and of the result.
                    (true, _) => {
                        let (x, y) = if sum == Sum::Add {
                            ((a, r), (b, r))
                        } else {
                            ((a, b), (a, r))
                        };
                        let x = self.quiet(Out::XOR, int, x.0, x.1)?;
                        let y = self.quiet(Out::XOR, int, y.0, y.1)?;
                        let both = self.quiet(Out::AND, int, x, y)?;
                        self.with(Out::LT, int, both, 0)?
                    }
                    (false, Sum::Add) => self.quiet(Out::LT, int, r, a)?,
                    (false, _) => self.quiet(Out::LT, int, a, b)?,
                };
                (r, is_wrong)
            }
            // Exact in 64 bits.
            Sum::Mul if of.scalar & 3 != 3 => {
                let wide = self.int(3 | of.scalar & SIGNED);
                let (x, y) = (self.recast(a, int, wide), self.recast(b, int, wide));
                let exact = self.quiet(Out::WMUL, wide, x, y)?;
                let r = self.recast(exact, wide, int);
                let again = self.recast(r, int, wide);
                (r, self.quiet(Out::NE, wide, exact, again)?)
            }
            Sum::Mul => {
                let (word, signed) = (self.int(3), self.int(3 | SIGNED));
                let r = self.quiet(Out::WMUL, int, a, b)?;
                let mut high = self.high_of_product(a, b);
                let mut expected = self.w.number(0);
                if is_signed {
                    // Of negative numbers the other one counts too often.
                    for (x, y) in [(a, b), (b, a)] {
                        let sign = self.with(Out::SHR, signed, x, 63)?;
                        let too_much = self.quiet(Out::AND, word, sign, y)?;
                        high = self.quiet(Out::WSUB, word, high, too_much)?;
                    }
                    expected = self.with(Out::SHR, signed, r, 63)?;
                }
                (r, self.quiet(Out::NE, word, high, expected)?)
            }
        };
        self.with_flag(result, is_wrong, ret)
    }
    /// `(value, flag)`
    pub fn with_flag(&mut self, value: Ref, flag: Ref, ret: RowId) -> Res<Way> {
        let room = self.room(ret)?;
        for (n, part) in [value, flag].into_iter().enumerate() {
            let row = self.s.rows.field(self.t, ret, 0, n as u32)?.row;
            self.put_part(ret, 0, n as u32, room, Value { way: Way::One(part), row: Some(row) })?;
        }
        Ok(Way::Memory(room.0, room.1))
    }

    /// An integer as one of at least 32 bits without a sign: that, and the one of its own size.
    fn widened(&mut self, a: Ref, of: Row) -> (Ref, Int, Int) {
        let (own, wide) = (self.int(of.scalar & 3), self.int((of.scalar & 3).max(2)));
        // Without its sign first, so that nothing stands above it.
        let a = self.recast(a, (of.ty, of.scalar), own);
        (self.recast(a, own, wide), own, wide)
    }
    pub fn rotated(&mut self, of: Row, mut a: Ref, by: Ref, left: bool) -> Res<Ref> {
        let count = self.int(2);
        let own;
        let wide;
        (a, own, wide) = self.widened(a, of);
        let zero = self.w.number(0);
        let by = if left {
            self.quiet(Out::WSUB, count, zero, by)?
        } else {
            by
        };
        let by = self.recast(by, count, wide);
        // Repeated until it fills 32 bits.
        a = match own.1 {
            0 => self.with(Out::WMUL, wide, a, 0x0101_0101)?,
            1 => self.with(Out::WMUL, wide, a, 0x1_0001)?,
            _ => a,
        };
        let r = self.turned(wide, a, by);
        let r = self.recast(r, wide, own);
        Ok(self.recast(r, own, (of.ty, of.scalar)))
    }
    /// To the right, of 32 or 64 bits.
    fn turned(&mut self, (ty, scalar): Int, a: Ref, by: Ref) -> Ref {
        let Some(n) = self.w.known(by) else {
            return self.w.two(Out::ROR, ty, a, by);
        };
        let n = n as u32 & if scalar == 3 { 63 } else { 31 };
        if let Some(a) = self.w.known(a) {
            return self.w.number(if scalar == 3 {
                (a as u64).rotate_right(n) as i64
            } else {
                (a as u32).rotate_right(n) as i64
            });
        }
        if n == 0 {
            return a;
        }
        let n = self.w.number(n.into());
        self.w.two(Out::ROR, ty, a, n)
    }

    /// What `what` gives of a float, or of an integer: a count is a `u32`.
    pub fn unary(&mut self, what: Unary, of: Row, a: Ref) -> Res<Ref> {
        if of.scalar & FLOAT != 0 {
            return Ok(self.w.one(Out::UN, of.ty, a, what as u32));
        }
        let (mut a, own, wide) = self.widened(a, of);
        let bits = 8i64 << own.1;
        // How much of the 32 bits is not its own.
        let above = (32 - bits).max(0);
        if what == Unary::SwapBytes && bits == 8 {
            return Ok(self.recast(a, wide, (of.ty, of.scalar)));
        }
        if what == Unary::TrailingZeros && above != 0 {
            a = self.with(Out::OR, wide, a, 1 << bits)?;
        }
        let r = match (self.w.known(a), what) {
            (Some(n), _) => self.w.number(counted(what, n, wide.1 == 3)),
            // Whole bytes first. Then what is in them.
            (None, Unary::ReverseBits) => {
                let a = self.bytes_swapped(wide, a)?;
                self.halves_swapped(wide, a, &IN_BYTES)?
            }
            (None, Unary::SwapBytes) => self.bytes_swapped(wide, a)?,
            (None, _) => self.w.one(Out::UN, wide.0, a, what as u32),
        };
        match what {
            Unary::SwapBytes | Unary::ReverseBits => {
                let r = if above != 0 {
                    self.with(Out::SHR, wide, r, above)?
                } else {
                    r
                };
                let r = self.recast(r, wide, own);
                Ok(self.recast(r, own, (of.ty, of.scalar)))
            }
            Unary::LeadingZeros if above != 0 => self.with(Out::WSUB, wide, r, above),
            _ => {
                let count = self.int(2);
                Ok(self.recast(r, wide, count))
            }
        }
    }
    fn bytes_swapped(&mut self, wide: Int, a: Ref) -> Res<Ref> {
        if !self.k.is_wasm {
            return Ok(self.w.one(Out::UN, wide.0, a, Unary::SwapBytes as u32));
        }
        let steps = if wide.1 == 3 { 3 } else { 2 };
        self.halves_swapped(wide, a, &BYTES[..steps])
    }
    /// In groups of so many bits, of which the lower ones are told by the mask, swaps each with its neighbour.
    fn halves_swapped(&mut self, wide: Int, mut a: Ref, steps: &[(i64, i64)]) -> Res<Ref> {
        for &(n, mask) in steps {
            let mask = if wide.1 == 3 { mask } else { mask as i32 as i64 };
            let high = self.with(Out::SHR, wide, a, n)?;
            let high = self.with(Out::AND, wide, high, mask)?;
            let low = self.with(Out::AND, wide, a, mask)?;
            let low = self.with(Out::SHL, wide, low, n)?;
            a = self.quiet(Out::OR, wide, high, low)?;
        }
        Ok(a)
    }

    /// Rounds `a` as an `f64`: for that every `f32` is exact.
    pub fn rounded(&mut self, by: Routine, of: Row, a: Ref) -> Res<Ref> {
        let double = self.k.floats[1];
        let is_double = of.ty == double;
        let a = if is_double {
            a
        } else {
            self.w.one(Out::CAST, double, a, of.ty.bits())
        };
        let row = self.s.rows.of_ty(self.t, double)?;
        let way = self.routine(by, row, &[Way::One(a)], None, None)?;
        let r = self.one(Value { way, row: Some(row) })?;
        Ok(if is_double {
            r
        } else {
            self.w.one(Out::CAST, of.ty, r, double.bits())
        })
    }
}

/// `what` of a known number of 32 or 64 bits.
fn counted(what: Unary, n: i64, is_long: bool) -> i64 {
    let (short, long) = (n as u32, n as u64);
    let count = |of_short: u32, of_long: u32| if is_long { of_long as i64 } else { of_short as i64 };
    let bits = |of_short: u32, of_long: u64| if is_long { of_long as i64 } else { of_short as i64 };
    match what {
        Unary::CountOnes => count(short.count_ones(), long.count_ones()),
        Unary::LeadingZeros => count(short.leading_zeros(), long.leading_zeros()),
        Unary::TrailingZeros => count(short.trailing_zeros(), long.trailing_zeros()),
        Unary::SwapBytes => bits(short.swap_bytes(), long.swap_bytes()),
        Unary::ReverseBits => bits(short.reverse_bits(), long.reverse_bits()),
        Unary::Sqrt | Unary::Abs | Unary::Floor | Unary::Ceil | Unary::Trunc | Unary::RoundTiesEven | Unary::Round => {
            unreachable!("floats do not come here")
        }
    }
}

const IN_BYTES: [(i64, i64); 3] = [(1, 0x5555_5555_5555_5555), (2, 0x3333_3333_3333_3333), (4, 0x0f0f_0f0f_0f0f_0f0f)];
const BYTES: [(i64, i64); 3] = [(8, 0x00ff_00ff_00ff_00ff), (16, 0x0000_ffff_0000_ffff), (32, 0xffff_ffff)];
