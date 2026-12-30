//! `f16` and `f128`, for which no processor here has instructions: fns of core compute with them. An `f16` is in a
//! register like a `u16` and is computed with as an `f32`, which is exact enough; an `f128` lies in memory or is two
//! words, like a `u128`.

use crate::calls::CallAs;
use crate::ir::{Op as Out, Ref, Ty};
use crate::lower::{Pass, Res};
use crate::places::{Value, Way};
use crate::rows::{Class, Form, Row, RowId};
use crate::target::{no, Refused, Target};

/// What a fn of core does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Soft {
    Cast {
        from: Ty,
        to: Ty,
    },
    /// Arithmetic or a comparison of two `f128`.
    Operate(Out),
}

impl Row {
    pub fn is_half(&self) -> bool {
        self.form == Form::SoftFloat && self.class == Class::One
    }
}

impl<T: Target> Pass<'_, T> {
    fn call_soft(&mut self, what: Soft, args: &[Value], ret: RowId) -> Res<Way> {
        let number = self.t.soft(what)?;
        for arg in args {
            self.argument(*arg, false)?;
        }
        let (_, way) = self.emit_to(number, ret, CallAs::PLAIN, None)?;
        Ok(way)
    }
    fn cast_soft(&mut self, value: Value, to: RowId) -> Res<Way> {
        let from = self.s.rows.row(value.row()?).ty;
        let what = Soft::Cast { from, to: self.s.rows.row(to).ty };
        self.call_soft(what, &[value], to)
    }
    fn single(&mut self) -> Res<RowId> {
        self.s.rows.of_ty(self.t, self.k.floats[0])
    }
    /// An `f16` as an `f32`.
    fn half_up(&mut self, half: Value) -> Res<Value> {
        let single = self.single()?;
        Ok(Value { way: self.cast_soft(half, single)?, row: Some(single) })
    }

    /// An operator whose left side is one of these.
    pub fn binary_soft(&mut self, op: Out, left: Value, right: Value) -> Res<Way> {
        let id = left.row()?;
        if self.s.rows.row(id).is_half() {
            let (left, right) = (self.half_up(left)?, self.half_up(right)?);
            let way = self.operate(op, left, right)?;
            if op.is_comparison() {
                return Ok(way);
            }
            return self.cast_soft(Value { way, ..left }, id);
        }
        let ret = if op.is_comparison() {
            self.s.rows.of_ty(self.t, self.k.bool_)?
        } else {
            id
        };
        self.call_soft(Soft::Operate(op), &[left, right], ret)
    }
    pub fn negated_soft(&mut self, value: Value) -> Res<Way> {
        if self.s.rows.row(value.row()?).is_half() {
            let r = self.one(value)?;
            return Ok(Way::One(self.half_bits(Out::XOR, r, 1 << 15)));
        }
        let (low, high) = self.halves(value)?;
        let sign = self.wide_number(1 << 127);
        let (_, sign) = self.halves(Value { way: sign, ..value })?;
        Ok(Way::Two(low, self.word(Out::XOR, high, sign)))
    }
    fn half_bits(&mut self, op: Out, half: Ref, n: i64) -> Ref {
        if let Some(half) = self.w.known(half) {
            return self.w.number(if op == Out::XOR { half ^ n } else { half & n });
        }
        let n = self.w.number(n);
        self.w.two(op, self.k.ints[1], half, n)
    }
    pub fn absolute_half(&mut self, half: Ref) -> Ref {
        self.half_bits(Out::AND, half, 0x7fff)
    }
    /// `with` of an `f16`, by way of an `f32`.
    pub fn unary_half(&mut self, id: RowId, half: Ref, with: impl Fn(&mut Self, Row, Ref) -> Res<Ref>) -> Res<Ref> {
        let single = self.half_up(Value { way: Way::One(half), row: Some(id) })?;
        let (row, r) = (*self.s.rows.row(single.row()?), self.one(single)?);
        let r = with(self, row, r)?;
        let way = self.cast_soft(Value { way: Way::One(r), ..single }, id)?;
        self.one(Value { way, row: Some(id) })
    }

    /// A cast from or to one of them, of two different types.
    pub fn cast_with_soft(&mut self, value: Value, to: RowId) -> Res<Way> {
        let (from, row) = (*self.s.rows.row(value.row()?), *self.s.rows.row(to));
        let is_float = |row: &Row| row.form == Form::Other && row.scalar & crate::lower::FLOAT != 0;
        let is_quad = |row: &Row| row.form == Form::SoftFloat && !row.is_half();
        if is_quad(&from) || is_quad(&row) && (from.is_half() || is_float(&from)) {
            return self.cast_soft(value, to);
        }
        if from.is_half() {
            let single = self.half_up(value)?;
            return self.cast(single, to);
        }
        if row.is_half() {
            // An integer of more than 24 bits is too large for it in any case.
            let is_double = is_float(&from) && from.ty == self.k.floats[1];
            let value = if is_double {
                value
            } else {
                self.cast_to(value, self.k.floats[0])?
            };
            return self.cast_soft(value, to);
        }
        let signed = match from.form {
            Form::Wide { signed } => signed,
            _ if from.class == Class::One => from.scalar & 4 != 0,
            _ => return no(Refused::Cast),
        };
        let wide = self.cast_to(value, if signed { self.k.signed_wide } else { self.k.wide })?;
        self.cast_soft(wide, to)
    }
    fn cast_to(&mut self, value: Value, to: Ty) -> Res<Value> {
        let row = self.s.rows.of_ty(self.t, to)?;
        Ok(Value { way: self.cast(value, row)?, row: Some(row) })
    }
}
