//! Numbers and pointers in memory that several threads use.

use crate::ir::{Op as Out, Ref};
use crate::lower::{Pass, Res};
use crate::places::Way;
use crate::rows::{Class, Form, Row, RowId};
use crate::target::{Ordering, Target};

impl Row {
    /// Can a processor change it as one?
    pub fn is_atomic(&self) -> bool {
        self.is_small_integer() || self.class == Class::One && matches!(self.form, Form::Pointer | Form::FnPointer)
    }
}

impl<T: Target> Pass<'_, T> {
    pub fn atomic_load(&mut self, of: Row, at: Ref, how: Ordering) -> Ref {
        // Never a `LOAD`: a loop that waits for another thread has to look each time.
        let is_plain = !self.t.needs_atomic_load(how);
        self.w.one(Out::ALOAD, of.ty, at, is_plain as u32)
    }
    pub fn atomic_store(&mut self, of: Row, at: Ref, value: Ref, how: Ordering) {
        if self.t.needs_atomic_store(how) {
            self.w.two(Out::ASTORE, of.ty, at, value);
        } else {
            self.w.store(of.ty, at, 0, value);
        }
    }
    /// `ret`: a tuple of what was there and whether that was `expected`.
    pub fn compare_and_swap(&mut self, of: Row, at: Ref, expected: Ref, new: Ref, ret: RowId) -> Res<Way> {
        let both = self.w.b.extra.len() as u32;
        self.w.b.extra.extend([expected.0, new.0]);
        for r in [at, expected, new] {
            self.w.uses(r);
        }
        let was = self.w.raw(Out::ACAS, 0, of.ty, at.0, both);
        let is_same = self.w.two(Out::EQ, of.ty, was, expected);
        self.with_flag(was, is_same, ret)
    }
    pub fn fence(&mut self, how: Ordering) {
        if self.t.needs_fence(how) {
            let only_loads = how == Ordering::Acquire;
            self.w.raw(Out::FENCE, 0, self.k.unit, only_loads as u32, 0);
        }
    }
}
