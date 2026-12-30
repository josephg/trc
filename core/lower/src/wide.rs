//! Integers of 128 bits. They lie in memory like other aggregates; operators take them apart into two words and give
//! two words back, `Way::Two`, low one first. What takes more than a few steps is a routine of the runtime.

use crate::calls::CallAs;
use crate::ir::{told, Op as Out, Ref};
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Class, Form, Row, RowId};
use crate::target::{no, Overflow, Refused, Routine, Target};

pub(crate) type Halves = (Ref, Ref);

/// `Row::scalar` of a `u64` and of an `i64`.
const WORD: u8 = 8 | 3;
const SIGNED_WORD: u8 = WORD | 4;

impl<T: Target> Pass<'_, T> {
    /// The two words of a wide value.
    pub fn halves(&mut self, value: Value) -> Res<Halves> {
        match value.way {
            Way::Two(low, high) => Ok((low, high)),
            Way::Memory(at, offset) => {
                let word = self.k.ints[3];
                Ok((self.w.load(word, at, offset), self.w.load(word, at, offset + 8)))
            }
            Way::Nothing => Ok((self.w.number(0), self.w.number(0))),
            Way::One(_) | Way::Variant(_) => no(Refused::DoesNotFit),
        }
    }
    pub fn wide_number(&mut self, n: u128) -> Way {
        Way::Two(self.w.number(n as i64), self.w.number((n >> 64) as i64))
    }
    fn known_wide(&self, (low, high): Halves) -> Option<u128> {
        Some(self.w.known(low)? as u64 as u128 | (self.w.known(high)? as u64 as u128) << 64)
    }

    /// An operator of which one side at least is wide. Only the right side of a shift is of another type than the left.
    pub fn binary_wide(&mut self, op: Out, left: Value, right: Value) -> Res<Way> {
        let is_shift = matches!(op, Out::SHL | Out::SHR);
        let row = *self.s.rows.row(left.row()?);
        let Form::Wide { signed } = row.form else {
            if !is_shift || row.class != Class::One {
                return no(Refused::DoesNotFit);
            }
            let left = self.one(left)?;
            let amount = self.amount(right, op)?;
            return Ok(Way::One(self.operator(op, row.ty, row.scalar, left, amount)?));
        };
        let a = self.halves(left)?;
        if is_shift {
            let amount = self.amount(right, op)?;
            return self.shift(op, left.row()?, a, amount);
        }
        let b = self.halves(right)?;
        if let (Some(x), Some(y)) = (self.known_wide(a), self.known_wide(b))
            && let Some(n) = folded(op, x, y, signed)
        {
            return Ok(if op.is_comparison() {
                Way::One(self.w.number(n as i64))
            } else {
                self.wide_number(n)
            });
        }
        if op.is_comparison() {
            return Ok(Way::One(self.compare(op, a, b, signed)));
        }
        let (low, high) = match op {
            Out::ADD => {
                let sum = self.wrapping_wide(Out::WADD, a, b);
                // Unsigned: less than an operand. Signed: another sign than both.
                let over = if signed {
                    self.differs_from_both(sum.1, a.1, b.1)
                } else {
                    self.is_less(sum, a, false)
                };
                self.panics_if(over, told::ADD)?;
                sum
            }
            Out::SUB => self.subtract(a, b, signed, told::SUB)?,
            Out::MUL => return self.multiply(left.row()?, a, b, signed),
            Out::DIV | Out::REM => return self.divide(op, left.row()?, a, b, signed),
            _ => self.wrapping_wide(op, a, b),
        };
        Ok(Way::Two(low, high))
    }
    /// `Op::Un` for a wide value.
    pub fn unary_wide(&mut self, not: bool, value: Value, signed: bool) -> Res<Way> {
        let of = self.halves(value)?;
        let (low, high) = if not {
            let ones = self.w.number(-1);
            (self.word(Out::XOR, of.0, ones), self.word(Out::XOR, of.1, ones))
        } else {
            let zero = self.w.number(0);
            self.subtract((zero, zero), of, signed, told::NEGATE)?
        };
        Ok(Way::Two(low, high))
    }

    // Steps of one word.

    fn plain(&mut self, op: Out, signed: bool, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.w.known(a), self.w.known(b))
            && let Some(n) = crate::lower::folded(op, x, y, if signed { SIGNED_WORD } else { WORD })
        {
            return self.w.number(n);
        }
        // Shifts among them are by less than 64, so none of them panics.
        let ty = self.k.ints[if signed { 7 } else { 3 }];
        self.w.uses(a);
        self.w.uses(b);
        self.w.raw(op, 0, ty, a.0, b.0)
    }
    /// 0 is common: the upper half of what was a `u64`.
    pub fn word(&mut self, op: Out, a: Ref, b: Ref) -> Ref {
        match (op, self.w.known(a), self.w.known(b)) {
            (Out::WMUL | Out::AND, Some(0), _) => a,
            (Out::WMUL | Out::AND, _, Some(0)) => b,
            (Out::WADD | Out::OR | Out::XOR, Some(0), _) => b,
            (Out::WADD | Out::WSUB | Out::OR | Out::XOR | Out::SHL | Out::SHR, _, Some(0)) => a,
            _ => self.plain(op, false, a, b),
        }
    }
    fn by(&mut self, op: Out, a: Ref, n: u32) -> Ref {
        let n = self.w.number(n as i64);
        self.word(op, a, n)
    }
    /// A `bool` as a word.
    fn flag(&mut self, is: Ref) -> Ref {
        if self.w.known(is).is_some() {
            return is;
        }
        self.w.one(Out::CAST, self.k.ints[3], is, self.k.bool_.0)
    }
    pub fn is_negative(&mut self, high: Ref) -> Ref {
        let zero = self.w.number(0);
        self.plain(Out::LT, true, high, zero)
    }
    /// Has `n` another sign than both `a` and `b`?
    fn differs_from_both(&mut self, n: Ref, a: Ref, b: Ref) -> Ref {
        let (a, b) = (self.plain(Out::XOR, false, a, n), self.plain(Out::XOR, false, b, n));
        let both = self.plain(Out::AND, false, a, b);
        self.is_negative(both)
    }
    pub fn high_of_product(&mut self, a: Ref, b: Ref) -> Ref {
        match (self.w.known(a), self.w.known(b)) {
            (Some(0), _) => a,
            (_, Some(0)) => b,
            (Some(a), Some(b)) => self.w.number(((a as u64 as u128 * b as u64 as u128) >> 64) as i64),
            _ => self.w.two(Out::UMULH, self.k.ints[3], a, b),
        }
    }

    // Operators.

    /// One that wraps, or that works on each bit.
    fn wrapping_wide(&mut self, op: Out, a: Halves, b: Halves) -> Halves {
        match op {
            Out::WADD => {
                let low = self.word(op, a.0, b.0);
                let carry = if self.w.known(b.0) == Some(0) {
                    self.w.number(0)
                } else {
                    self.plain(Out::LT, false, low, b.0)
                };
                let carry = self.flag(carry);
                let high = self.word(op, a.1, b.1);
                (low, self.word(op, high, carry))
            }
            Out::WSUB => {
                let carry = self.plain(Out::LT, false, a.0, b.0);
                let carry = self.flag(carry);
                let low = self.word(op, a.0, b.0);
                let high = self.word(op, a.1, b.1);
                (low, self.word(op, high, carry))
            }
            Out::WMUL => {
                let low = self.word(op, a.0, b.0);
                let high = self.high_of_product(a.0, b.0);
                let (x, y) = (self.word(op, a.0, b.1), self.word(op, a.1, b.0));
                let high = self.word(Out::WADD, high, x);
                (low, self.word(Out::WADD, high, y))
            }
            _ => (self.word(op, a.0, b.0), self.word(op, a.1, b.1)),
        }
    }
    fn subtract(&mut self, a: Halves, b: Halves, signed: bool, kind: u32) -> Res<Halves> {
        let rest = self.wrapping_wide(Out::WSUB, a, b);
        let over = if signed {
            let (x, y) = (self.plain(Out::XOR, false, a.1, b.1), self.plain(Out::XOR, false, a.1, rest.1));
            let both = self.plain(Out::AND, false, x, y);
            self.is_negative(both)
        } else {
            self.is_less(a, b, false)
        };
        self.panics_if(over, kind)?;
        Ok(rest)
    }
    fn is_less(&mut self, a: Halves, b: Halves, signed: bool) -> Ref {
        let low = self.plain(Out::LT, false, a.0, b.0);
        if a.1 == b.1 && self.w.known(a.1).is_some() {
            return low;
        }
        let same = self.plain(Out::EQ, false, a.1, b.1);
        let high = self.plain(Out::LT, signed, a.1, b.1);
        let both = self.on_flags(Out::AND, same, low);
        self.on_flags(Out::OR, high, both)
    }
    fn on_flags(&mut self, op: Out, a: Ref, b: Ref) -> Ref {
        match (op, self.w.known(a), self.w.known(b)) {
            (Out::AND, Some(0), _) | (Out::OR, _, Some(0)) => a,
            (Out::AND, _, Some(0)) | (Out::OR, Some(0), _) => b,
            (Out::AND, Some(_), _) => b,
            (Out::AND, _, Some(_)) => a,
            _ => self.w.two(op, self.k.bool_, a, b),
        }
    }
    pub fn compare(&mut self, op: Out, a: Halves, b: Halves, signed: bool) -> Ref {
        match op {
            Out::EQ | Out::NE => {
                let (low, high) = (self.word(Out::XOR, a.0, b.0), self.word(Out::XOR, a.1, b.1));
                let differs = self.word(Out::OR, low, high);
                let zero = self.w.number(0);
                self.plain(op, false, differs, zero)
            }
            Out::LT => self.is_less(a, b, signed),
            Out::GT => self.is_less(b, a, signed),
            Out::LE => {
                let more = self.is_less(b, a, signed);
                self.not(more)
            }
            _ => {
                let less = self.is_less(a, b, signed);
                self.not(less)
            }
        }
    }
    /// Panics if `over`, a `bool`, unless the body does without checks for overflow.
    fn panics_if(&mut self, over: Ref, kind: u32) -> Res<()> {
        let over = match self.overflow {
            Overflow::Wraps => return Ok(()),
            Overflow::Checked => over,
            Overflow::ByInstance => {
                let checks = self.checks_overflow();
                self.on_flags(Out::AND, over, checks)
            }
        };
        if self.w.known(over) == Some(0) {
            return Ok(());
        }
        self.due_now()?;
        let zero = self.w.number(0);
        self.w.two(Out::CHKLE, self.k.usize_, over, zero);
        self.tell(kind);
        Ok(())
    }
    /// A `bool` that whoever makes the code decides about.
    fn checks_overflow(&mut self) -> Ref {
        self.w.raw(Out::SIZEOF, 0, self.k.ints[0], self.k.asks_overflow, 0)
    }

    fn multiply(&mut self, id: RowId, a: Halves, b: Halves, signed: bool) -> Res<Way> {
        let small = !signed && self.w.known(a.1) == Some(0) && self.w.known(b.1) == Some(0);
        if small || self.overflow == Overflow::Wraps {
            let (low, high) = self.wrapping_wide(Out::WMUL, a, b);
            return Ok(Way::Two(low, high));
        }
        let routine = if signed {
            Routine::MultiplySigned
        } else {
            Routine::Multiply
        };
        let args = [Way::Two(a.0, a.1), Way::Two(b.0, b.1)];
        if self.overflow == Overflow::Checked {
            return self.routine(routine, id, &args, None, Some(told::MULTIPLY));
        }
        // Two ways, and the instance goes one of them.
        let at = self.w.new_memory(self.s.rows.row(id).ty);
        let (without, end) = (self.w.new_label(), self.w.new_label());
        let checks = self.checks_overflow();
        self.w.branch(false, checks, without);
        self.routine(routine, id, &args, Some((at, 0)), Some(told::MULTIPLY))?;
        self.w.jump(end);
        self.w.bind(without);
        let (low, high) = self.wrapping_wide(Out::WMUL, a, b);
        self.write(Place { spot: Spot::At(at, 0), row: id }, Value { way: Way::Two(low, high), row: Some(id) })?;
        self.w.bind(end);
        Ok(Way::Memory(at, 0))
    }
    fn divide(&mut self, op: Out, id: RowId, a: Halves, b: Halves, signed: bool) -> Res<Way> {
        if !signed && let Some(by) = self.known_wide(b) {
            // As numbers are printed in base 2, 8 and 16.
            if by.is_power_of_two() {
                if op == Out::DIV {
                    let n = self.w.number(by.trailing_zeros() as i64);
                    return self.shift(Out::SHR, id, a, n);
                }
                let mask = by - 1;
                let (low, high) = (self.w.number(mask as i64), self.w.number((mask >> 64) as i64));
                return Ok(Way::Two(self.word(Out::AND, a.0, low), self.word(Out::AND, a.1, high)));
            }
            if by != 0 && by >> 64 == 0 && self.w.known(a.1) == Some(0) {
                let low = self.plain(op, false, a.0, b.0);
                return Ok(Way::Two(low, self.w.number(0)));
            }
        }
        let (routine, kind) = match (op == Out::DIV, signed) {
            (true, false) => (Routine::Divide, told::DIVIDE_BY_ZERO),
            (true, true) => (Routine::DivideSigned, told::DIVIDE_BY_ZERO),
            (false, false) => (Routine::Remainder, told::REMAINDER_BY_ZERO),
            (false, true) => (Routine::RemainderSigned, told::REMAINDER_BY_ZERO),
        };
        self.routine(routine, id, &[Way::Two(a.0, a.1), Way::Two(b.0, b.1)], None, Some(kind))
    }

    /// By how much is shifted, whatever type says it, as a word: one that is negative is too large.
    pub fn amount(&mut self, value: Value, op: Out) -> Res<Ref> {
        let row = *self.s.rows.row(value.row()?);
        if let Form::Wide { .. } = row.form {
            let (low, high) = self.halves(value)?;
            let zero = self.w.number(0);
            let far = self.plain(Out::NE, false, high, zero);
            self.panics_if(far, shift_kind(op))?;
            return Ok(low);
        }
        let n = self.one(value)?;
        Ok(if self.w.known(n).is_some() || row.scalar & 3 == 3 {
            n
        } else {
            self.w.one(Out::CAST, self.k.ints[3], n, row.ty.0)
        })
    }
    fn shift(&mut self, op: Out, id: RowId, (low, high): Halves, amount: Ref) -> Res<Way> {
        let signed = op == Out::SHR && self.s.rows.row(id).form == Form::Wide { signed: true };
        let most = self.w.number(128);
        let far = self.plain(Out::GE, false, amount, most);
        self.panics_if(far, shift_kind(op))?;
        let amount = if self.overflow == Overflow::Checked {
            amount
        } else {
            let mask = self.w.number(127);
            self.plain(Out::AND, false, amount, mask)
        };
        let Some(n) = self.w.known(amount).filter(|n| (0..128).contains(n)) else {
            let routine = match (op, signed) {
                (Out::SHL, _) => Routine::ShiftLeft,
                (_, true) => Routine::ShiftRightSigned,
                _ => Routine::ShiftRight,
            };
            return self.routine(routine, id, &[Way::Two(low, high), Way::One(amount)], None, None);
        };
        let n = n as u32;
        let (low, high) = match (op, n) {
            (_, 0) => (low, high),
            (Out::SHL, 64..) => (self.w.number(0), self.by(Out::SHL, low, n - 64)),
            (Out::SHL, _) => {
                let (x, y) = (self.by(Out::SHL, high, n), self.by(Out::SHR, low, 64 - n));
                (self.by(Out::SHL, low, n), self.word(Out::OR, x, y))
            }
            (_, 64..) => {
                let less = self.w.number((n - 64) as i64);
                let rest = if n == 64 {
                    high
                } else {
                    self.plain(Out::SHR, signed, high, less)
                };
                let top = if signed {
                    let all = self.w.number(63);
                    self.plain(Out::SHR, true, high, all)
                } else {
                    self.w.number(0)
                };
                (rest, top)
            }
            _ => {
                let (x, y) = (self.by(Out::SHR, low, n), self.by(Out::SHL, high, 64 - n));
                let less = self.w.number(n as i64);
                (self.word(Out::OR, x, y), self.plain(Out::SHR, signed, high, less))
            }
        };
        Ok(Way::Two(low, high))
    }

    /// A cast from or to a wide type.
    pub fn cast_wide(&mut self, value: Value, to: RowId) -> Res<Way> {
        let (from, row) = (*self.s.rows.row(value.row()?), *self.s.rows.row(to));
        if let Form::Wide { signed } = from.form {
            let (low, high) = self.halves(value)?;
            if let Form::Wide { .. } = row.form {
                return Ok(Way::Two(low, high));
            }
            if row.class != Class::One {
                return no(Refused::Cast);
            }
            if row.scalar & crate::lower::FLOAT != 0 {
                let single = row.ty == self.k.floats[0];
                let routine = match (single, signed) {
                    (false, false) => Routine::ToDouble,
                    (false, true) => Routine::SignedToDouble,
                    (true, false) => Routine::ToSingle,
                    (true, true) => Routine::SignedToSingle,
                };
                return self.routine(routine, to, &[Way::Two(low, high)], None, None);
            }
            return Ok(Way::One(if let Some(n) = self.w.known(low) {
                self.w.number(crate::lower::wrapped(n, row.scalar))
            } else if row.scalar & 3 == 3 {
                low
            } else {
                self.w.one(Out::CAST, row.ty, low, self.k.ints[3].0)
            }));
        }
        let Form::Wide { signed } = row.form else {
            return no(Refused::Cast);
        };
        if from.class != Class::One {
            return no(Refused::Cast);
        }
        let r = self.one(value)?;
        if from.scalar & crate::lower::FLOAT != 0 {
            let double = self.k.floats[1];
            let r = if from.ty == double {
                r
            } else {
                self.w.one(Out::CAST, double, r, from.ty.0)
            };
            let routine = if signed {
                Routine::DoubleToSigned
            } else {
                Routine::DoubleTo
            };
            return self.routine(routine, to, &[Way::One(r)], None, None);
        }
        let is_signed = from.scalar & 4 != 0;
        if let Some(n) = self.w.known(r) {
            return Ok(self.wide_number(if is_signed { n as i128 as u128 } else { n as u64 as u128 }));
        }
        let low = self.w.one(Out::CAST, self.k.ints[3], r, from.ty.0);
        let high = if is_signed {
            let all = self.w.number(63);
            self.plain(Out::SHR, true, low, all)
        } else {
            self.w.number(0)
        };
        Ok(Way::Two(low, high))
    }
    /// The rest of a division of floats: always that of `f64`, for which exact is exact.
    pub fn float_remainder(&mut self, row: Row, id: RowId, left: Ref, right: Ref) -> Res<Ref> {
        let double = self.k.floats[1];
        if row.ty == double {
            let way = self.routine(Routine::FloatRemainder, id, &[Way::One(left), Way::One(right)], None, None)?;
            return self.one(Value { way, row: Some(id) });
        }
        let args = [left, right].map(|r| Way::One(self.w.one(Out::CAST, double, r, row.ty.0)));
        let of_double = self.s.rows.of_ty(self.t, double)?;
        let way = self.routine(Routine::FloatRemainder, of_double, &args, None, None)?;
        let r = self.one(Value { way, row: Some(of_double) })?;
        Ok(self.w.one(Out::CAST, row.ty, r, double.0))
    }

    /// Calls a routine of the runtime. Wide arguments go by address, and are only read. `to`: where a result in memory
    /// goes, if not where the instruction wants it. `kind`: what a panic in it says.
    pub fn routine(
        &mut self,
        routine: Routine,
        ret: RowId,
        args: &[Way],
        to: Option<(Ref, u32)>,
        kind: Option<u32>,
    ) -> Res<Way> {
        let wide = self.k.wide;
        // Beside wide numbers they take only how far to shift, and floats.
        let is_shift = matches!(routine, Routine::ShiftLeft | Routine::ShiftRight | Routine::ShiftRightSigned);
        let scalar = if is_shift { self.k.ints[3] } else { self.k.floats[1] };
        for arg in args {
            let r = match *arg {
                Way::Two(low, high) => {
                    let at = self.w.new_memory(wide);
                    self.w.store(self.k.ints[3], at, 0, low);
                    self.w.store(self.k.ints[3], at, 8, high);
                    at
                }
                Way::One(r) => self.typed(r, scalar),
                _ => return no(Refused::DoesNotFit),
            };
            self.s.args.push((r, crate::ir::Ty::NONE));
        }
        let first = self.w.b.gargs.len() as u32;
        self.w.b.gargs.push(self.k.unit);
        let target = self.generic(self.k.routines[routine as usize], first);
        let (inst, way) = self.emit_to(target, ret, CallAs::PLAIN, to)?;
        if let Some(kind) = kind {
            let token = self.fun.at.get(self.inst as usize).copied().unwrap_or(0);
            self.w.tell_at(inst, token, kind);
        }
        Ok(way)
    }
}

fn shift_kind(op: Out) -> u32 {
    if op == Out::SHL {
        told::SHIFT_LEFT
    } else {
        told::SHIFT_RIGHT
    }
}
/// What an operator gives for two known numbers, if that is no panic.
fn folded(op: Out, a: u128, b: u128, signed: bool) -> Option<u128> {
    let (x, y) = (a as i128, b as i128);
    let either = |s: Option<i128>, u: Option<u128>| if signed { s.map(|n| n as u128) } else { u };
    Some(match op {
        Out::ADD => either(x.checked_add(y), a.checked_add(b))?,
        Out::SUB => either(x.checked_sub(y), a.checked_sub(b))?,
        Out::MUL => either(x.checked_mul(y), a.checked_mul(b))?,
        Out::DIV => either(x.checked_div(y), a.checked_div(b))?,
        Out::REM => either(x.checked_rem(y), a.checked_rem(b))?,
        Out::AND => a & b,
        Out::OR => a | b,
        Out::XOR => a ^ b,
        Out::EQ => (a == b) as u128,
        Out::NE => (a != b) as u128,
        Out::LT => (if signed { x < y } else { a < b }) as u128,
        Out::LE => (if signed { x <= y } else { a <= b }) as u128,
        Out::GT => (if signed { x > y } else { a > b }) as u128,
        Out::GE => (if signed { x >= y } else { a >= b }) as u128,
        _ => return None,
    })
}
