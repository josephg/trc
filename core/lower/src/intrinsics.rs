//! Fns of core that are one or a few instructions. Where this pass does not know better, their body is called: core
//! has one for each of them.

use crate::ir::{Op as Out, NEVER};
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Class, Form, RowId};
use crate::target::{no, Intrinsic, Refused, Target};
use derust_body::code::Operand;
use derust_body::types::Tys;

/// An argument, if the program has declared the fn as it is.
fn nth(list: &[Operand], n: usize) -> Res<Operand> {
    list.get(n).copied().ok_or(Refused::Intrinsic)
}

impl<T: Target> Pass<'_, T> {
    /// The value of a call, or `None` if its body has to be called.
    pub fn intrinsic(&mut self, what: Intrinsic, args: Tys, list: &[Operand], ret: RowId) -> Res<Option<Way>> {
        // By its first type argument it is decided before anything is read.
        let mut of = None;
        for term in self.types_of(args) {
            of = of.or(self.s.rows.of_argument(self.t, *term)?);
        }
        let given = *self.s.rows.row(ret);
        let word = self.k.usize_;
        Ok(Some(match what {
            Intrinsic::Stop | Intrinsic::Nowhere => {
                let x = if what == Intrinsic::Nowhere { NEVER } else { 0 };
                self.w.raw(Out::TRAP, x, self.k.unit, 0, 1);
                self.w.dead = true;
                Way::Nothing
            }
            Intrinsic::Asks(what) => {
                let ty = self.s.rows.row(of.ok_or(Refused::NotAType)?).ty;
                Way::One(self.w.raw(Out::SIZEOF, 0, ty, what, 0))
            }
            Intrinsic::Transmute => {
                let value = self.operand(nth(list, 0)?)?;
                let from = value.row()?;
                self.t.may_transmute(self.s.rows.row(from).ty, given.ty)?;
                let way = self.transmuted(value, ret)?;
                if self.checks_pointers && self.s.rows.row(ret).form == Form::Enum {
                    self.check_variant(from, Value { way, row: Some(ret) })?.way
                } else {
                    way
                }
            }
            Intrinsic::Discriminant => {
                let ty = *self.s.rows.row(of.ok_or(Refused::NotAType)?);
                let is_known = given.class == Class::One && ty.form == Form::Enum && ty.laid;
                let is_wide = matches!(given.form, Form::Wide { .. });
                if !is_known && !is_wide && given.class != Class::Memory {
                    return Ok(None);
                }
                let value = self.operand(nth(list, 0)?)?;
                let at = self.one(value)?;
                if is_known {
                    return Ok(Some(Way::One(self.w.one(Out::DISC, ty.ty, at, 0))));
                }
                // 16 bytes are the enum's first. Whether it has so many is known in an instance.
                let (to, before) = self.room(ret)?;
                if is_wide {
                    self.w.copy(given.ty, to, before, at, 0);
                    return Ok(Some(Way::Memory(to, before)));
                }
                let size = self.w.raw(Out::SIZEOF, 0, given.ty, self.k.asks_size, 0);
                let (few, end) = (self.w.new_label(), self.w.new_label());
                let sixteen = self.w.number(16);
                let is_wide = self.w.two(Out::EQ, word, size, sixteen);
                self.w.branch(false, is_wide, few);
                self.w.copy(given.ty, to, before, at, 0);
                self.w.jump(end);
                self.w.bind(few);
                let n = self.w.one(Out::DISC, ty.ty, at, 0);
                self.w.store(given.ty, to, before, n);
                self.w.bind(end);
                Way::Memory(to, before)
            }
            Intrinsic::Read => {
                if matches!(given.form, Form::Slice | Form::Unsized) {
                    return no(Refused::Unsized);
                }
                let value = self.operand(nth(list, 0)?)?;
                let at = self.one(value)?;
                match self.read(Place { spot: Spot::At(at, 0), row: ret }).way {
                    Way::Memory(at, offset) => {
                        let (to, before) = self.room(ret)?;
                        self.w.copy(given.ty, to, before, at, offset);
                        Way::Memory(to, before)
                    }
                    way => way,
                }
            }
            Intrinsic::Offset => {
                if given.class != Class::One || given.form != Form::Pointer {
                    return Ok(None);
                }
                let (pointer, by) = (self.operand(nth(list, 0)?)?, self.operand(nth(list, 1)?)?);
                let count = self.s.rows.row(by.row()?).ty;
                if count != word && count != self.k.isize_ {
                    return no(Refused::DoesNotFit);
                }
                let inner = self.s.rows.inner(self.t, ret)?;
                let inner = self.s.rows.row(inner).ty;
                let (pointer, by) = (self.one(pointer)?, self.one(by)?);
                Way::One(self.w.two(Out::ELEM, inner, pointer, by))
            }
            Intrinsic::Wraps(op) => {
                let is_number = given.form == Form::Other && given.class == Class::One;
                if !is_number && !matches!(given.form, Form::Wide { .. }) {
                    return Ok(None);
                }
                let (left, right) = (self.operand(nth(list, 0)?)?, self.operand(nth(list, 1)?)?);
                self.operate(op, left, right)?
            }
        }))
    }
    /// The bytes of a value as one of another type.
    fn transmuted(&mut self, value: Value, to: RowId) -> Res<Way> {
        let (from, row) = (*self.s.rows.row(value.row()?), *self.s.rows.row(to));
        Ok(match (value.way, row.class) {
            (_, Class::Unit) => Way::Nothing,
            (Way::One(r), Class::One) => {
                if from.scalar & 3 != row.scalar & 3 {
                    return no(Refused::DoesNotFit);
                }
                if from.scalar == row.scalar {
                    Way::One(r)
                } else if (from.scalar ^ row.scalar) & crate::lower::FLOAT != 0 {
                    Way::One(self.w.one(Out::BITS, row.ty, r, 0))
                } else if let Some(n) = self.w.known(r) {
                    Way::One(self.w.number(crate::lower::wrapped(n, row.scalar)))
                } else {
                    Way::One(self.w.one(Out::CAST, row.ty, r, from.ty.0))
                }
            }
            // A number of 128 bits is two words, but none that are passed on so.
            (Way::Two(a, b), Class::Two) => Way::Two(a, b),
            (Way::Memory(at, offset), Class::One | Class::Two) => {
                self.read(Place { spot: Spot::At(at, offset), row: to }).way
            }
            // The place has the size and the alignment of the new type.
            (way, Class::Memory) => {
                let (at, offset) = self.room(to)?;
                self.write(Place { spot: Spot::At(at, offset), row: value.row()? }, Value { way, ..value })?;
                Way::Memory(at, offset)
            }
            (way, _) => {
                let at = self.w.new_memory(row.ty);
                self.write(Place { spot: Spot::At(at, 0), row: value.row()? }, Value { way, ..value })?;
                self.read(Place { spot: Spot::At(at, 0), row: to }).way
            }
        })
    }
}
