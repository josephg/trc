//! Fns of core that are one or a few instructions. Where this pass does not know better, their body is called: core
//! has one for each of them.

use crate::calls::CallAs;
use crate::ir::{self, Op as Out, Ref, Ty, NONE};
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Class, Form, RowId, Tail};
use crate::target::{no, Intrinsic, Ordering, Refused, Setting, Target, Unary};
use derust_body::code::{ClosureId, Operand};
use derust_body::types::Tys;

/// What a `FNADDR` gives with this in place of a fn: where the name of a type is.
const NAME_OF_TYPE: u32 = 2;

/// An argument, if the program has declared the fn as it is.
fn nth(list: &[Operand], n: usize) -> Res<Operand> {
    list.get(n).copied().ok_or(Refused::Intrinsic)
}

impl<T: Target> Pass<'_, T> {
    /// The number of the variant that the enum at `at` has, as a `to`.
    fn variant_as(&mut self, of: Ty, at: Ref, to: Ty) -> Ref {
        let n = self.w.one(Out::DISC, of, at, 0);
        if self.k.is_wasm {
            self.w.one(Out::CAST, to, n, self.k.ints[7].bits())
        } else {
            n
        }
    }
    /// The value of a call, or `None` if its body has to be called.
    pub fn intrinsic(&mut self, what: Intrinsic, args: Tys, list: &[Operand], ret: RowId) -> Res<Option<Way>> {
        // By its first type argument it is decided before anything is read.
        let mut of = None;
        for term in self.types_of(args) {
            let row = self.s.rows.of(self.t, term.term())?;
            of = of.or(Some(row).filter(|row| self.s.rows.row(*row).form != Form::Lifetime));
        }
        let given = *self.s.rows.row(ret);
        let word = self.k.usize_;
        Ok(Some(match what {
            Intrinsic::Stop | Intrinsic::Nowhere => {
                let x = if what == Intrinsic::Nowhere { ir::Mode::from(ir::Trap::Never).bits() } else { 0 };
                self.w.raw(Out::TRAP, x, self.k.unit, 0, 1);
                self.w.dead = true;
                Way::Nothing
            }
            Intrinsic::Asks(what) => {
                let ty = self.s.rows.row(of.ok_or(Refused::NotAType)?).ty;
                Way::One(self.w.raw(Out::SIZEOF, 0, ty, what, 0))
            }
            Intrinsic::AsksProgram(what) => Way::One(self.w.raw(Out::SIZEOF, 0, self.k.ints[0], what, 0)),
            Intrinsic::HasChecks(which) => Way::One(match self.t.has_checks(which) {
                Setting::Is(yes) => self.w.number(yes.into()),
                Setting::ByInstance(what) => self.w.raw(Out::SIZEOF, 0, self.k.ints[0], what, 0),
            }),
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
                    return Ok(Some(Way::One(self.variant_as(ty.ty, at, given.ty))));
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
                let n = self.variant_as(ty.ty, at, given.ty);
                self.w.store(given.ty, to, before, n);
                self.w.bind(end);
                Way::Memory(to, before)
            }
            Intrinsic::Number => {
                let ty = self.s.rows.row(of.ok_or(Refused::NotAType)?).ty;
                let at = self.nth_one(list, 0)?;
                Way::One(self.variant_as(ty, at, given.ty))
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
            Intrinsic::Offset { stays } => {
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
                if stays && self.is_interpreted {
                    self.w.stays_within(inner, pointer, by)
                }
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
            Intrinsic::Overflowing(sum) => {
                let row = *self.s.rows.row(of.ok_or(Refused::NotAType)?);
                if !row.is_small_integer() {
                    return Ok(None);
                }
                let (left, right) = (self.nth_one(list, 0)?, self.nth_one(list, 1)?);
                self.overflowing(sum, row, left, right, ret)?
            }
            Intrinsic::Rotates { left } => {
                if !given.is_small_integer() {
                    return Ok(None);
                }
                let (value, by) = (self.nth_one(list, 0)?, self.nth_one(list, 1)?);
                Way::One(self.rotated(given, value, by, left)?)
            }
            Intrinsic::Unary(_) | Intrinsic::Rounds(_) => {
                // Generic or for one type: of that of its argument.
                let id = match of {
                    Some(id) => id,
                    None => ret,
                };
                let row = *self.s.rows.row(id);
                if row.class != Class::One || !matches!(row.form, Form::Other | Form::SoftFloat) {
                    return Ok(None);
                }
                let value = self.nth_one(list, 0)?;
                let (is_abs, by) = match what {
                    Intrinsic::Rounds(routine) => (false, Err(routine)),
                    Intrinsic::Unary(what) => (what == Unary::Abs, Ok(what)),
                    _ => unreachable!("the arm is for these two"),
                };
                let one = |this: &mut Self, row, value| match by {
                    Ok(what) => this.unary(what, row, value),
                    Err(routine) => this.rounded(routine, row, value),
                };
                Way::One(match (row.form, is_abs) {
                    (Form::SoftFloat, true) => self.absolute_half(value),
                    (Form::SoftFloat, false) => self.unary_half(id, value, one)?,
                    _ => one(self, row, value)?,
                })
            }
            Intrinsic::Drops => {
                let id = of.ok_or(Refused::NotAType)?;
                let value = self.operand(nth(list, 0)?)?;
                let pointer = value.way;
                self.drop_behind(id, pointer)?;
                Way::Nothing
            }
            Intrinsic::SizeOfValue | Intrinsic::AlignOfValue => {
                let id = of.ok_or(Refused::NotAType)?;
                let value = self.operand(nth(list, 0)?)?;
                let pointer = value.way;
                Way::One(self.measured(id, pointer, what == Intrinsic::SizeOfValue)?)
            }
            Intrinsic::TypeName => {
                let ty = self.s.rows.row(of.ok_or(Refused::NotAType)?).ty;
                let name = self.w.raw(Out::FNADDR, 0, word, NAME_OF_TYPE, ty.bits());
                Way::Two(name, self.w.raw(Out::SIZEOF, 0, ty, self.k.asks_name, 0))
            }
            Intrinsic::Caller => {
                let token = self.token();
                match self.t.location(token, self.id != ClosureId(0)) {
                    Some(object) => Way::One(Ref::object(object)),
                    None => return Ok(None),
                }
            }
            Intrinsic::Assembly => {
                let number = self.s.rows.row(of.ok_or(Refused::NotAType)?).ty;
                self.assembly(number, nth(list, 0)?, ret)?
            }
            // It has been moved, and nobody drops it.
            Intrinsic::Forgets => {
                self.operand(nth(list, 0)?)?;
                Way::Nothing
            }
            Intrinsic::Hides => {
                let at = self.nth_one(list, 0)?;
                self.w.uses(at);
                self.w.raw(Out::HIDE, 0, self.k.unit, at.0, 0);
                Way::Nothing
            }
            Intrinsic::Fence { only_compiler } => {
                let how = self.ordering(args)?;
                if !only_compiler {
                    self.fence(how);
                }
                Way::Nothing
            }
            Intrinsic::AtomicLoad | Intrinsic::AtomicStore | Intrinsic::Exchanges(_) | Intrinsic::ComparesAndSwaps => {
                let row = *self.s.rows.row(of.ok_or(Refused::NotAType)?);
                if !row.is_atomic() {
                    return Ok(None);
                }
                let at = self.nth_one(list, 0)?;
                match what {
                    Intrinsic::AtomicLoad => {
                        let how = self.ordering(args)?;
                        Way::One(self.atomic_load(row, at, how))
                    }
                    Intrinsic::AtomicStore => {
                        let (value, how) = (self.nth_one(list, 1)?, self.ordering(args)?);
                        self.atomic_store(row, at, value, how);
                        Way::Nothing
                    }
                    Intrinsic::Exchanges(op) => {
                        let by = self.nth_one(list, 1)?;
                        Way::One(self.w.two(op, row.ty, at, by))
                    }
                    _ => {
                        let (expected, new) = (self.nth_one(list, 1)?, self.nth_one(list, 2)?);
                        self.compare_and_swap(row, at, expected, new, ret)?
                    }
                }
            }
        }))
    }
    /// An argument that is in one register.
    fn nth_one(&mut self, list: &[Operand], n: usize) -> Res<Ref> {
        let value = self.operand(nth(list, n)?)?;
        self.one(value)
    }
    /// The first ordering among the type arguments: that of a success, if there are two.
    fn ordering(&mut self, args: Tys) -> Res<Ordering> {
        for term in self.types_of(args) {
            let row = self.s.rows.of(self.t, term.term())?;
            let ty = self.s.rows.row(row).ty;
            if let Some(how) = self.t.ordering(ty) {
                return Ok(how);
            }
        }
        Ok(Ordering::SeqCst)
    }
    /// Drops what this pointer leads to, a value of that row.
    pub fn drop_behind(&mut self, of: RowId, pointer: Way) -> Res<()> {
        let row = *self.s.rows.row(of);
        if !row.drops {
            return Ok(());
        }
        match pointer {
            Way::One(at) => {
                self.due_now()?;
                self.w.drop_at(row.ty, at, 0, 0, NONE);
                Ok(())
            }
            Way::Two(at, tail) => {
                let unit = self.s.rows.of_ty(self.t, self.k.unit)?;
                self.by_tail(self.k.drop_with_tail, row.ty, &[at, tail], unit)?;
                Ok(())
            }
            _ => no(Refused::NotAScalar),
        }
    }
    /// The size, or the alignment, of what this pointer leads to.
    pub fn measured(&mut self, of: RowId, pointer: Way, size: bool) -> Res<Ref> {
        let row = *self.s.rows.row(of);
        let asks = if size { self.k.asks_size } else { self.k.asks_align };
        let Way::Two(_, tail) = pointer else {
            return Ok(self.w.raw(Out::SIZEOF, 0, row.ty, asks, 0));
        };
        if row.form == Form::Slice && row.tail == Tail::Slice {
            let inner = self.s.rows.inner(self.t, of)?;
            let one = self.w.raw(Out::SIZEOF, 0, self.s.rows.row(inner).ty, asks, 0);
            return Ok(if size {
                self.w.two(Out::WMUL, self.k.usize_, tail, one)
            } else {
                one
            });
        }
        let word = self.s.rows.of_ty(self.t, self.k.usize_)?;
        let by = if size {
            self.k.size_of_tail
        } else {
            self.k.align_of_tail
        };
        let way = self.by_tail(by, row.ty, &[tail], word)?;
        self.one(Value { way, row: Some(word) })
    }
    /// Calls one of the fns that know what to do with a type by what comes with a pointer to it.
    fn by_tail(&mut self, number: u32, ty: Ty, args: &[Ref], ret: RowId) -> Res<Way> {
        self.s.args.extend(args.iter().map(|r| (*r, Ty::NONE)));
        let first = self.w.b.gargs.len() as u32;
        self.w.b.gargs.push(ty);
        let target = self.generic(number, first);
        let (_, way) = self.emit_to(target, ret, CallAs::PLAIN, None)?;
        Ok(way)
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
                } else {
                    Way::One(self.recast(r, (from.ty, from.scalar), (row.ty, row.scalar)))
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
