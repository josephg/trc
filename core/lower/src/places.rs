//! Where the value of a place is: in registers, or at an address and an offset.

use crate::ir::{self, Op as Out, Ref, NAMED};
use crate::lower::{Changed, Pass, Res, FLOAT};
use crate::pointers::Access;
use crate::rows::{Class, Form, RowId, Tail, Tells};
use crate::target::{no, Refused, Target};
use derust_body::code::{Operand, Place as Named, PlaceId, Proj, View};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Spot {
    /// It has no content.
    Nothing,
    /// In this local, or in it and the next.
    Registers(u32),
    At(Ref, u32),
    /// Without a size: an address, and a length or table.
    Long(Ref, Ref),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub spot: Spot,
    pub row: RowId,
}
/// A value that was read or made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Way {
    Nothing,
    One(Ref),
    Two(Ref, Ref),
    Memory(Ref, u32),
    /// Which variant an enum is of: the scalar that tells it, or where layouts are open the enum's address. The row is
    /// that of the enum.
    Variant(Ref),
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Value {
    pub way: Way,
    pub row: Option<RowId>,
}
impl Value {
    pub const NONE: Value = Value { way: Way::Nothing, row: None };
    pub fn row(self) -> Res<RowId> {
        self.row.ok_or(Refused::NoSuchValue)
    }
}
/// A local of the reader, and where it is, once it has begun.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Home {
    pub spot: Option<Spot>,
    pub row: Option<RowId>,
    /// Something wants its address.
    pub in_memory: bool,
    /// It has had a value: nobody can look at it before.
    pub has_begun: bool,
    /// Of what a coroutine keeps, the field of the state in which it lies.
    pub field: Option<u32>,
}

impl<T: Target> Pass<'_, T> {
    pub fn is_own(&self, local: usize) -> bool {
        self.code.locals[local].owner == self.owner
    }
    pub fn way_of(&self, place: Named) -> &[Proj] {
        &self.code.projs[place.from as usize..][..place.len as usize]
    }
    /// Which capture a variable of the fn around this closure is in, and how many steps of the way that has done.
    pub fn captured(&self, place: Named) -> Res<(usize, u32)> {
        let is_in = |capture: &derust_body::code::Capture| {
            let whole = self.code.places[capture.place.index()];
            whole.local == place.local && self.way_of(place).starts_with(self.way_of(whole))
        };
        let n = self.fun.captures.iter().position(is_in);
        let n = n.ok_or(Refused::NoSuchCapture)?;
        Ok((n, self.code.places[self.fun.captures[n].place.index()].len))
    }

    /// Gives a local its place, if it has none.
    pub fn begin_local(&mut self, n: usize) -> Res<Place> {
        let Home { spot, row, in_memory, field, .. } = self.s.homes[n];
        self.s.homes[n].has_begun = true;
        let id = match row {
            Some(row) => row,
            None => self.row_of(self.code.locals[n].ty.term())?,
        };
        if let (Some(field), None) = (field, spot) {
            return self.own_field(field, id);
        }
        if let Some(spot) = spot {
            return Ok(Place { spot, row: id });
        }
        let row = *self.s.rows.row(id);
        let spot = match row.class {
            _ if row.tail != Tail::Sized => return no(Refused::Unsized),
            Class::Memory => Spot::At(self.w.new_memory(row.ty), 0),
            Class::One | Class::Two if in_memory => Spot::At(self.w.new_memory(row.ty), 0),
            Class::One => Spot::Registers(self.w.new_local(row.ty, 0)),
            Class::Two => {
                let first = self.w.new_local(self.k.usize_, 0);
                self.w.new_local(self.k.usize_, 0);
                Spot::Registers(first)
            }
            // A reference to it needs no place, but a drop does.
            Class::Unit if in_memory && row.drops => Spot::At(self.w.new_memory(row.ty), 0),
            Class::Unit if in_memory && self.is_interpreted && self.code.locals[n].name.is_some() => {
                Spot::At(self.w.new_memory(row.ty), 0)
            }
            Class::Unit => Spot::Nothing,
        };
        if let Spot::At(at, _) = spot
            && self.is_interpreted
            && self.code.locals[n].name.is_some()
        {
            self.w.b.change_local(at.n(), |x| x.flags |= NAMED)
        }
        let home = &mut self.s.homes[n];
        (home.spot, home.row) = (Some(spot), Some(id));
        Ok(Place { spot, row: id })
    }
    /// Where a place is, for one who does not touch it.
    pub fn place(&mut self, id: PlaceId) -> Res<Place> {
        self.place_for(id, Access::Named)
    }
    pub fn place_for(&mut self, id: PlaceId, access: Access) -> Res<Place> {
        let named = self.code.places[id.index()];
        let n = named.local.index();
        // Most places are a variable that has begun.
        if named.len == 0
            && let Home { spot: Some(spot), row: Some(row), .. } = self.s.homes[n]
        {
            return Ok(Place { spot, row });
        }
        let mut done = 0;
        let mut place = if self.is_own(n) {
            self.begin_local(n)?
        } else {
            let capture;
            (capture, done) = self.captured(named)?;
            self.capture(capture)?
        };
        let code = self.code;
        let steps = &code.projs[(named.from + done) as usize..(named.from + named.len) as usize];
        // The raw pointer that led there, if only what is borrowed says whether it is a good one.
        let mut lent_by = None;
        for (n, step) in steps.iter().enumerate() {
            let is_raw = self.checks_pointers && *step == Proj::Deref && self.t.is_raw(self.s.rows.row(place.row).ty);
            place = self.go(place, *step)?;
            if is_raw && let Spot::At(pointer, 0) = place.spot {
                if steps[n + 1..].contains(&Proj::Deref) {
                    self.check_pointer(pointer, place, Access::Value)
                } else if access == Access::Lent {
                    lent_by = Some(pointer)
                } else {
                    self.check_pointer(pointer, place, access)
                }
            }
        }
        if let Some(pointer) = lent_by {
            self.check_pointer(pointer, place, Access::Lent)
        }
        Ok(place)
    }
    /// What this closure drops at its end is found at its beginning: chains share the address wherever they are used.
    pub fn find_captures(&mut self) -> Res<()> {
        self.s.captures.clear();
        if self.env.is_none() {
            return Ok(());
        }
        for node in &self.fun.drops {
            let named = self.code.places[node.place.index()];
            if !self.is_own(named.local.index()) {
                let (n, _) = self.captured(named)?;
                if self.s.captures.is_empty() {
                    self.s.captures.resize(self.fun.captures.len(), None);
                }
                if self.s.captures[n].is_none() {
                    self.s.captures[n] = Some(self.capture(n)?);
                }
            }
        }
        Ok(())
    }
    /// What capture `n` of this closure stands for.
    pub fn capture(&mut self, n: usize) -> Res<Place> {
        if let Some(Some(place)) = self.s.captures.get(n) {
            return Ok(*place);
        }
        let (at, closure) = self.env.ok_or(Refused::NoSuchCapture)?;
        let part = self.s.rows.field(self.t, closure, 0, n as u32)?;
        let spot = if self.s.rows.row(part.row).class == Class::Unit {
            Spot::Nothing
        } else {
            let ty = self.s.rows.row(closure).ty;
            Spot::At(self.w.one(Out::FIELD, ty, at, part.number), 0)
        };
        let place = Place { spot, row: part.row };
        match self.fun.captures[n].by {
            derust_body::code::By::Move => Ok(place),
            _ => self.behind(place),
        }
    }
    fn go(&mut self, place: Place, step: Proj) -> Res<Place> {
        match step {
            Proj::Deref => self.behind(place),
            Proj::Field { variant, field } => self.field(place, variant, field),
            Proj::Index(index) => {
                let index = self.operand(index)?;
                let index = self.one(index)?;
                self.element(place, index)
            }
            Proj::At { index, from_end } => {
                let mut n = self.w.number(index as i64);
                if from_end {
                    let length = self.length(place)?;
                    n = self.minus(length, n);
                }
                self.element(place, n)
            }
            Proj::Sub { from, to } => {
                let length = self.length(place)?;
                let first = self.w.number(from as i64);
                let element = self.element(place, first)?;
                let Spot::At(at, offset) = element.spot else {
                    return Ok(Place { spot: Spot::Nothing, row: place.row });
                };
                let whole = *self.s.rows.row(place.row);
                if whole.form == Form::Array {
                    let ty = self.t.array(self.s.rows.row(element.row).ty, whole.count - from - to);
                    return Ok(Place { spot: Spot::At(at, offset), row: self.s.rows.of_ty(self.t, ty)? });
                }
                let at = self.w.address(at, offset);
                let less = self.w.number((from + to) as i64);
                Ok(Place { spot: Spot::Long(at, self.minus(length, less)), row: place.row })
            }
        }
    }
    fn minus(&mut self, a: Ref, b: Ref) -> Ref {
        match (self.w.known(a), self.w.known(b)) {
            (Some(a), Some(b)) => self.w.number(a - b),
            _ => self.w.two(Out::WSUB, self.k.usize_, a, b),
        }
    }
    /// `at`, up to a multiple of `align`.
    pub fn round_up(&mut self, at: Ref, align: Ref) -> Ref {
        let one = self.w.number(1);
        let less = self.minus(align, one);
        let above = self.w.two(Out::WADD, self.k.usize_, at, less);
        let mask = self.w.one(Out::NOT, self.k.usize_, less, 0);
        self.w.two(Out::AND, self.k.usize_, above, mask)
    }
    /// The smaller of two alignments: of `a | b` the lowest bit.
    fn at_most(&mut self, align: Ref, limit: Option<u32>) -> Ref {
        let Some(limit) = limit else { return align };
        let limit = self.w.number(limit.into());
        let zero = self.w.number(0);
        let usize_ = self.k.usize_;
        let both = self.w.two(Out::OR, usize_, align, limit);
        let less = self.w.two(Out::WSUB, usize_, zero, both);
        self.w.two(Out::AND, usize_, both, less)
    }
    /// What a pointer or box leads to.
    fn behind(&mut self, place: Place) -> Res<Place> {
        let row = self.s.rows.inner(self.t, place.row)?;
        let way = match (self.s.rows.row(place.row).form, place.spot) {
            (Form::Box { offset, wide }, Spot::At(at, before)) => {
                let first = self.w.load(self.k.usize_, at, before + offset);
                if wide {
                    Way::Two(first, self.w.load(self.k.usize_, at, before + offset + self.k.word_size()))
                } else {
                    Way::One(first)
                }
            }
            (Form::Pointer, _) => self.read(place).way,
            _ => return no(Refused::NoSuchPart),
        };
        let spot = match way {
            Way::One(at) => Spot::At(at, 0),
            Way::Two(at, length) => Spot::Long(at, length),
            _ => return no(Refused::NotAScalar),
        };
        Ok(Place { spot, row })
    }
    pub fn field(&mut self, place: Place, variant: u32, n: u32) -> Res<Place> {
        let of = *self.s.rows.row(place.row);
        let part = self.s.rows.field(self.t, place.row, variant, n)?;
        let row = *self.s.rows.row(part.row);
        let spot = match place.spot {
            Spot::Long(at, length) if row.tail != Tail::Sized => {
                let at = if of.laid {
                    self.w.address(at, part.offset)
                } else {
                    self.w.one(Out::FIELD, of.ty, at, part.number)
                };
                let at = match (row.tail, row.form) {
                    (Tail::Slice, _) => at,
                    // The offset is for what is known: the object may have to stand further on.
                    (_, Form::Unsized) if self.t.is_object(row.ty) => {
                        // It stands behind the drop and the size.
                        let align = self.w.load(self.k.usize_, length, 2 * self.k.word_size());
                        let align = self.at_most(align, of.packed);
                        self.round_up(at, align)
                    }
                    _ => {
                        let align = self.measured(part.row, Way::Two(at, length), false)?;
                        let align = self.at_most(align, of.packed);
                        self.round_up(at, align)
                    }
                };
                Spot::Long(at, length)
            }
            Spot::At(at, offset) if of.laid => Spot::At(at, offset + part.offset),
            Spot::At(at, offset) => {
                let at = self.w.address(at, offset);
                Spot::At(self.w.one(Out::FIELD, of.ty, at, part.number), 0)
            }
            Spot::Long(at, _) if of.laid => Spot::At(at, part.offset),
            Spot::Long(at, _) => Spot::At(self.w.one(Out::FIELD, of.ty, at, part.number), 0),
            Spot::Nothing => Spot::Nothing,
            Spot::Registers(_) => return no(Refused::NotInMemory),
        };
        Ok(Place { spot, row: part.row })
    }
    pub fn element(&mut self, place: Place, index: Ref) -> Res<Place> {
        let row = self.s.rows.inner(self.t, place.row)?;
        let (at, offset) = match place.spot {
            Spot::At(at, offset) => (at, offset),
            Spot::Long(at, _) => (at, 0),
            Spot::Nothing => return Ok(Place { spot: Spot::Nothing, row }),
            Spot::Registers(_) => return no(Refused::NotInMemory),
        };
        let of = self.s.rows.row(row).ty;
        let at = self.w.two(Out::ELEM, of, at, index);
        Ok(Place { spot: Spot::At(at, offset), row })
    }
    pub fn length(&mut self, place: Place) -> Res<Ref> {
        match place.spot {
            Spot::Long(_, length) => Ok(length),
            _ => match self.s.rows.row(place.row).form {
                Form::Array | Form::OpenArray => Ok(self.length_of(place.row)),
                _ => no(Refused::NoSuchPart),
            },
        }
    }
    /// Of an array.
    pub fn length_of(&mut self, array: RowId) -> Ref {
        let row = *self.s.rows.row(array);
        if row.form == Form::Array {
            self.w.number(row.count as i64)
        } else {
            self.w
                .raw(Out::ACONST, 0, self.k.usize_, self.k.const_param, row.count & !(1 << 31))
        }
    }

    pub fn in_registers(&self, class: Class, first: u32) -> Way {
        if class == Class::Two {
            Way::Two(Ref::local(first), Ref::local(first + 1))
        } else {
            Way::One(Ref::local(first))
        }
    }
    pub fn read(&mut self, place: Place) -> Value {
        let (class, ty) = {
            let row = self.s.rows.row(place.row);
            (row.class, row.ty)
        };
        let way = match place.spot {
            Spot::Nothing => Way::Nothing,
            Spot::Registers(first) => self.in_registers(class, first),
            Spot::At(at, offset) => match class {
                Class::Unit => Way::Nothing,
                Class::One => Way::One(self.w.load(ty, at, offset)),
                Class::Two => {
                    let first = self.w.load(self.k.usize_, at, offset);
                    Way::Two(first, self.w.load(self.k.usize_, at, offset + self.k.word_size()))
                }
                Class::Memory => Way::Memory(at, offset),
            },
            Spot::Long(at, length) => Way::Two(at, length),
        };
        Value { way, row: Some(place.row) }
    }
    /// Reads it now, or as late as the instruction that uses it: the reader promises that nothing is between.
    pub fn operand(&mut self, operand: Operand) -> Res<Value> {
        match operand.view() {
            View::Value(inst) => {
                if !self.resting.kept.is_empty()
                    && let Some(value) = self.kept_result(inst)?
                {
                    return Ok(value);
                }
                let value = self.s.values.get(inst.index()).copied();
                let value = value.ok_or(Refused::NoSuchValue)?;
                if !matches!(value.way, Way::Variant(_)) {
                    self.release(value.way);
                }
                Ok(value)
            }
            View::Copy(place) => {
                let place = self.place_for(place, Access::Value)?;
                Ok(self.read(place))
            }
            View::Move(id) => {
                let place = self.place_for(id, Access::Value)?;
                let value = self.read(place);
                self.is_moved(id)?;
                Ok(value)
            }
            View::Const(at) => self.constant(at),
        }
    }
    #[inline]
    pub fn release(&mut self, way: Way) {
        match way {
            Way::One(r) | Way::Memory(r, _) if r.kind() == ir::Kind::Local => self.w.release(r.n()),
            Way::Two(..) => way.locals().for_each(|n| self.w.release(n)),
            _ => {}
        }
    }
    /// The value of a scalar.
    pub fn one(&mut self, value: Value) -> Res<Ref> {
        match value.way {
            Way::One(r) => Ok(r),
            Way::Nothing => Ok(self.w.number(0)),
            Way::Variant(_) => no(Refused::VariantAsValue),
            Way::Two(..) => no(Refused::NotAScalar),
            Way::Memory(..) => no(Refused::NotAScalar),
        }
    }
    /// The same value, but one that stays as it is if the variable changes that it was read from. `always`: also where
    /// that happens hardly ever.
    pub fn held(&mut self, way: Way, row: RowId, always: bool) -> Way {
        if !always && !self.careful {
            way.locals().for_each(|n| self.w.hold(n));
            return way;
        }
        let (class, ty, scalar) = {
            let row = self.s.rows.row(row);
            (row.class, row.ty, row.scalar)
        };
        let (word, _) = self.word_of(class);
        match way {
            Way::One(r) if r.kind() == ir::Kind::Local => Way::One(if scalar & FLOAT != 0 {
                self.w.one(Out::CAST, ty, r, ty.bits())
            } else {
                let zero = self.w.number(0);
                self.w.two(Out::OR, ty, r, zero)
            }),
            Way::Two(a, b) if [a, b].iter().any(|r| r.kind() == ir::Kind::Local) => {
                let zero = self.w.number(0);
                let a = self.w.two(Out::WADD, word, a, zero);
                Way::Two(a, self.w.two(Out::WADD, word, b, zero))
            }
            way => way,
        }
    }
    /// The type and the size of the two words of a value of this class: a number of 128 bits, which is in memory, has
    /// two of 64 bits everywhere.
    fn word_of(&self, class: Class) -> (crate::ir::Ty, u32) {
        match class {
            Class::Memory => (self.k.ints[3], 8),
            _ => (self.k.usize_, self.k.word_size()),
        }
    }
    pub fn write(&mut self, place: Place, value: Value) -> Res<()> {
        let (class, ty) = {
            let row = self.s.rows.row(place.row);
            (row.class, row.ty)
        };
        let (word, size) = self.word_of(class);
        match (place.spot, value.way) {
            (Spot::Nothing, _) | (_, Way::Nothing) => {}
            (Spot::At(at, offset), Way::One(r)) => self.w.store(ty, at, offset, r),
            (Spot::At(at, offset), Way::Two(a, b)) => {
                self.w.store(word, at, offset, a);
                self.w.store(word, at, offset + size, b);
            }
            (Spot::At(at, offset), Way::Memory(from, before)) => {
                if class != Class::Memory {
                    return no(Refused::DoesNotFit);
                }
                self.w.copy(ty, at, offset, from, before);
            }
            (Spot::Registers(n), Way::One(r)) => self.set(n, r),
            (Spot::Registers(n), Way::Two(a, b)) if class == Class::Two => {
                self.set(n, a);
                self.set(n + 1, b);
            }
            _ => return no(Refused::DoesNotFit),
        }
        Ok(())
    }
    fn set(&mut self, n: u32, r: Ref) {
        if self.w.set(n, r) && !self.careful {
            self.changed = Changed::Yes;
        }
    }
    pub fn store(&mut self, id: PlaceId, value: Value) -> Res<()> {
        let place = self.place_for(id, Access::Value)?;
        self.write(place, value)?;
        self.is_there(id)
    }

    // Variants.

    /// `Op::Variant`: looks at what tells the variant, once for all that ask.
    pub fn variant(&mut self, x: derust_body::code::Inst) -> Res<()> {
        self.s.values[self.inst as usize] = self.variant_of(x)?;
        Ok(())
    }
    pub fn variant_of(&mut self, x: derust_body::code::Inst) -> Res<Value> {
        let place = self.place_for(PlaceId(x.a), Access::Value)?;
        let row = *self.s.rows.row(place.row);
        if row.form != Form::Enum {
            return no(Refused::NoSuchPart);
        }
        let r = match (place.spot, row.class) {
            (Spot::Nothing, _) | (_, Class::Unit) => self.w.number(0),
            _ if row.count == 0 => self.w.number(0),
            (_, Class::One) => {
                let value = self.read(place);
                self.one(value)?
            }
            (Spot::At(at, offset), _) if row.laid => {
                let first = self.s.rows.variant(self.t, place.row, 0)?;
                // With one variant nothing tells it.
                if first.tells == Tells::Always {
                    self.w.number(0)
                } else if first.tells == Tells::Asked {
                    self.w.address(at, offset)
                } else {
                    let (at, offset) = (at, offset + first.at);
                    self.w.load(self.k.ints[(first.kind & 7) as usize], at, offset)
                }
            }
            (Spot::At(at, offset), _) => self.w.address(at, offset),
            _ => return no(Refused::NotInMemory),
        };
        Ok(Value { way: Way::Variant(r), row: Some(place.row) })
    }
    /// Is the enum, of which `Way::Variant` has `r`, of this variant?
    pub fn is_variant(&mut self, id: RowId, r: Ref, n: u32) -> Res<Ref> {
        let row = *self.s.rows.row(id);
        let variant = self.s.rows.variant(self.t, id, n)?;
        if variant.tells == Tells::Asked || !row.laid && row.class == Class::Memory {
            return Ok(self.w.one(Out::ISVAR, row.ty, r, variant.number));
        }
        let ty = if row.class == Class::One {
            row.ty
        } else {
            self.k.ints[(variant.kind & 7) as usize]
        };
        let (yes, value, count) = match variant.tells {
            Tells::Always => return Ok(self.w.number(1)),
            Tells::Never => return Ok(self.w.number(0)),
            Tells::In { value, count } => (true, value, count),
            Tells::NotIn { value, count } => (false, value, count),
            Tells::Asked => return no(Refused::NotInMemory),
        };
        let first = self.w.number(value);
        if count == 1 {
            return self.operator(if yes { Out::EQ } else { Out::NE }, ty, variant.kind, r, first);
        }
        let from_first = self.operator(Out::WSUB, ty, variant.kind, r, first)?;
        let count = self.w.number(count as i64);
        self.operator(if yes { Out::LT } else { Out::GE }, ty, variant.kind, from_first, count)
    }
    /// Makes what is at an address variant `n`, whose fields are written.
    pub fn set_variant(&mut self, id: RowId, n: u32, at: Ref, offset: u32) -> Res<()> {
        let row = *self.s.rows.row(id);
        let variant = self.s.rows.variant(self.t, id, n)?;
        if !row.laid || variant.tells == Tells::Asked {
            let (at, offset) = if offset > ir::Inst::FAR {
                (self.w.address(at, offset), 0)
            } else {
                (at, offset)
            };
            self.w.uses(at);
            self.w.raw(Out::SETVAR, ir::Mode::at_offset(offset).bits(), row.ty, at.0, variant.number);
        } else if let Some(value) = variant.writes {
            let value = self.w.number(value);
            self.w
                .store(self.k.ints[(variant.kind & 7) as usize], at, offset + variant.at, value);
        }
        Ok(())
    }
}

impl Way {
    /// The locals in registers that it is read from.
    fn locals(self) -> impl Iterator<Item = u32> {
        let (first, second) = match self {
            Way::One(r) | Way::Memory(r, _) => (Some(r), None),
            Way::Two(a, b) => (Some(a), Some(b)),
            Way::Nothing | Way::Variant(_) => (None, None),
        };
        [first, second]
            .into_iter()
            .flatten()
            .filter(|r| r.kind() == ir::Kind::Local)
            .map(Ref::n)
    }
}
