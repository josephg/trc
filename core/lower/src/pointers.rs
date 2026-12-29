//! Checks that builds for debugging have, as those of rustc (`compiler/rustc_mir_transform/src/check_{alignment,null,
//! enums}.rs`): is a raw pointer that is read, written or borrowed through null or not aligned, and does `transmute`
//! give a value that the enum has? A check that fails ends the program.

use crate::ir::{told, Op as Out, Ref, Ty};
use crate::lower::{wrapped, Pass, Res, FLOAT};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{RowId, Tail};
use crate::target::{Tags, Target, Unary};

/// What is done with a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// Read or written.
    Value,
    /// Borrowed as a reference: only the part that is borrowed has to be aligned, but it may not be null.
    Lent,
    /// A raw pointer is made to it, or only its type is asked for: anything goes.
    Named,
}

impl<T: Target> Pass<'_, T> {
    /// `pointer` leads to `place`, or to the whole that `place` is part of.
    pub fn check_pointer(&mut self, pointer: Ref, place: Place, access: Access) {
        let row = *self.s.rows.row(place.row);
        if access == Access::Named || self.w.dead || row.tail != Tail::Sized || row.ty == self.k.never {
            return;
        }
        let is_lent = access == Access::Lent;
        if !row.laid {
            return self.check_late(pointer, row.ty, is_lent);
        }
        // Nothing of a value without a size is read, so null is good for that.
        let may_be_null = !is_lent && self.t.size(row.ty) == 0;
        let shift = self.t.align(row.ty).trailing_zeros();
        if shift == 0 {
            if !may_be_null {
                let zero = self.w.number(0);
                match self.w.known(pointer) {
                    Some(0) => self.w.two(Out::CHKIDX, self.k.usize_, zero, zero),
                    Some(_) => return,
                    None => self.w.two(Out::CHKNE, self.k.usize_, pointer, zero),
                };
                self.tell(if is_lent { told::NULL_LENT } else { told::NULL });
            }
            return;
        }
        // Is it a multiple? The low bits come to the top, where they make it too large, as 1 less makes null.
        let all = u64::MAX >> (64 - self.k.pointer_bits);
        let one = self.w.number(1);
        let turned = match self.w.known(pointer) {
            Some(n) => {
                let n = n as u64 & all;
                self.w.number(((n >> shift | n << (self.k.pointer_bits - shift)) & all) as i64)
            }
            None => {
                let shift = self.w.number(shift.into());
                self.w.two(Out::ROR, self.k.word, pointer, shift)
            }
        };
        let turned = if may_be_null {
            self.w.two(Out::OR, self.k.word, turned, one)
        } else {
            turned
        };
        let less = self.less_one(turned);
        let most = self.w.number((all >> shift) as i64);
        self.check_multiple(less, most, is_lent);
    }
    /// The same where only the instance knows the type.
    fn check_late(&mut self, pointer: Ref, ty: Ty, is_lent: bool) {
        let word = self.k.word;
        let align = self.w.raw(Out::SIZEOF, 0, ty, self.k.asks_align, 0);
        let zero = self.w.number(0);
        let shift = self.w.one(Out::UN, word, align, Unary::TrailingZeros as u32);
        let below = self.w.two(Out::WSUB, word, zero, align);
        let most = self.w.two(Out::ROR, word, below, shift);
        let mut turned = self.w.two(Out::ROR, word, pointer, shift);
        if !is_lent {
            let size = self.w.raw(Out::SIZEOF, 0, ty, self.k.asks_size, 0);
            let is_empty = self.w.two(Out::EQ, self.k.usize_, size, zero);
            turned = self.w.two(Out::OR, word, turned, is_empty);
        }
        let less = self.less_one(turned);
        self.check_multiple(less, most, is_lent);
    }
    fn less_one(&mut self, n: Ref) -> Ref {
        if let Some(n) = self.w.known(n) {
            return self.w.number(n.wrapping_sub(1));
        }
        let one = self.w.number(1);
        self.w.two(Out::WSUB, self.k.word, n, one)
    }
    /// Which of the two comparisons it is tells the message what null is.
    fn check_multiple(&mut self, n: Ref, most: Ref, is_lent: bool) {
        let (check, most) = if is_lent {
            (Out::CHKIDX, most)
        } else {
            (Out::CHKLE, self.less_one(most))
        };
        if let (Some(n), Some(most)) = (self.w.known(n), self.w.known(most))
            && ((n as u64) < most as u64 || check == Out::CHKLE && n == most)
        {
            return;
        }
        self.w.two(check, self.k.usize_, n, most);
        self.tell(told::MISALIGNED);
    }

    /// `value` comes from a `transmute` to the type of this row: if that is an enum, is it of one of its variants?
    pub fn check_variant(&mut self, from: RowId, value: Value) -> Res<Value> {
        let row = value.row()?;
        let (from, to) = (*self.s.rows.row(from), *self.s.rows.row(row));
        let (at, kind, runs) = match self.t.valid_tags(from.ty, to.ty) {
            Tags::Any => return Ok(value),
            Tags::None => {
                let zero = self.w.number(0);
                self.w.two(Out::CHKIDX, self.k.usize_, zero, zero);
                self.tell(told::NO_VARIANT);
                return Ok(value);
            }
            Tags::Runs { at, kind, runs } => (at, kind, runs),
        };
        let int = self.k.ints[kind as usize];
        let (value, tag) = match value.way {
            Way::One(r) if at == 0 && self.t.size(to.ty) == 1 << kind => {
                (value, self.recast(r, (to.ty, to.scalar), (int, kind)))
            }
            Way::Memory(place, before) => (value, self.w.load(int, place, before + at)),
            _ => {
                let place = self.w.new_memory(to.ty);
                self.write(Place { spot: Spot::At(place, 0), row }, value)?;
                (
                    Value { way: self.read(Place { spot: Spot::At(place, 0), row }).way, ..value },
                    self.w.load(int, place, at),
                )
            }
        };
        let good = self.w.new_label();
        for (low, high) in runs {
            let low_number = self.w.number(wrapped(low as i64, kind));
            let from_low = if low == 0 {
                tag
            } else {
                self.w.two(Out::WSUB, int, tag, low_number)
            };
            let width = self.w.number(wrapped(high.wrapping_sub(low) as i64, kind));
            let is_in = self.w.two(Out::LE, int, from_low, width);
            self.w.branch(true, is_in, good);
            if self.w.dead {
                break;
            }
        }
        if !self.w.dead {
            let wide = self.k.ints[3];
            let tag = self.recast(tag, (int, kind), (wide, 3));
            self.w.two(Out::CHKNE, wide, tag, tag);
            self.tell(told::NO_VARIANT);
        }
        self.w.bind(good);
        Ok(value)
    }
    /// The bits of a scalar as one of another type, both with their kinds.
    pub fn recast(&mut self, r: Ref, from: (Ty, u8), to: (Ty, u8)) -> Ref {
        // All that has 8 bytes fills a register, whatever it is: an address stays one, which constants rely on.
        if from.1 == to.1 || (from.1 | to.1) & FLOAT == 0 && from.1 & to.1 & 3 == 3 {
            return r;
        }
        match self.w.known(r) {
            Some(n) => self.w.number(wrapped(n, to.1)),
            None => self.w.one(Out::CAST, to.0, r, from.0 .0),
        }
    }
}
