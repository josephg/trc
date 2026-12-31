//! Constants: as operands, and those that a reference leads to and that live for ever.

use crate::calls::CallAs;
use crate::ir::{self, Body, Op as Out, Ref, Ty};
use crate::lower::{operator_of, wrapped, wrapping, Changed, Pass, Res, FLOAT};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Class, Form, RowId};
use crate::target::{no, Constants, Overflow, Refused, Target};
use crate::write::{Room, Writer};
use derust_body::code::{ClosureId, Const, ConstIx, Operand, View};
use derust_body::items::ConstId;
use derust_body::types::Tys;

/// Are the bytes of a constant known here, or does it take the compiler to evaluate them?
#[derive(Clone, Copy, PartialEq)]
enum Bytes {
    Known,
    ToEvaluate,
}

impl<T: Target> Pass<'_, T> {
    pub fn constant(&mut self, at: ConstIx) -> Res<Value> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(ty.term())?;
        if let Const::Cast(of) = what
            && let Some(number) = self.variant_number(*of)?
        {
            return Ok(Value { way: self.cast(number, id)?, row: Some(id) });
        }
        let row = *self.s.rows.row(id);
        let way = match what {
            Const::Int(n) => match row.form {
                Form::Wide { .. } => self.wide_number(*n),
                // A literal may be too large for its type, where the lint is allowed.
                _ if row.class == Class::One => Way::One(self.w.number(wrapped(*n as i64, row.scalar))),
                _ => return no(Refused::DoesNotFit),
            },
            Const::Float(text) => {
                let bits = self.t.float(*text, row.ty)?;
                if row.class == Class::One {
                    Way::One(self.w.number(bits as i64))
                } else {
                    self.wide_number(bits)
                }
            }
            Const::Empty if row.class == Class::Memory => Way::Memory(self.w.new_memory(row.ty), 0),
            Const::Empty => Way::Nothing,
            Const::Str(text) => {
                let (object, length) = self.t.text(*text)?;
                match length {
                    Some(length) => Way::Two(Ref::object(object), self.w.number(length as i64)),
                    None => Way::One(Ref::object(object)),
                }
            }
            Const::Block(_) if row.class == Class::Unit => Way::Nothing,
            Const::Block(block) => {
                let at = self.block(*block)?;
                self.read(Place { spot: Spot::At(at, 0), row: id }).way
            }
            Const::Item(item, args) => match self.item(*item, *args, row.ty)? {
                Constants::Number(n) => Way::One(self.w.number(n)),
                Constants::Wide(n) => self.wide_number(n),
                Constants::Object(object, offset) => {
                    self.read(Place { spot: Spot::At(Ref::object(object), offset), row: id }).way
                }
                Constants::Static(object) => Way::One(Ref::object(object)),
                Constants::OfThread(object) => {
                    Way::One(self.w.raw(Out::THREAD, 0, self.k.usize_, Ref::object(object).0, Ref::NONE.0))
                }
                Constants::Slot(object) => Way::One(self.w.load(self.k.usize_, Ref::object(object), 0)),
                Constants::Late(which, args) if row.class == Class::One && row.form == Form::Other => {
                    Way::One(self.w.raw(Out::ACONST, 0, row.ty, which, args))
                }
                Constants::Late(which, args) => {
                    let at = self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args);
                    self.read(Place { spot: Spot::At(at, 0), row: id }).way
                }
            },
            Const::Offset { of, way } => {
                let row = self.row_of(of.term())?;
                // As if the value began at address 0. A field without content has a place, too.
                let (mut at, mut offset, mut row) = (self.w.number(0), 0, row);
                for (variant, field) in way {
                    let of = *self.s.rows.row(row);
                    let part = self.s.rows.field(self.t, row, *variant, *field)?;
                    if of.laid {
                        offset += part.offset;
                    } else {
                        let from = self.w.address(at, offset);
                        (at, offset) = (self.w.one(Out::FIELD, of.ty, from, part.number), 0);
                    }
                    row = part.row;
                }
                Way::One(if self.w.known(at).is_some() {
                    self.w.number(offset.into())
                } else {
                    self.w.address(at, offset)
                })
            }
            Const::Param(term) => {
                let param = self.row_of(term.term())?;
                if let Form::Wide { .. } = row.form {
                    let (param, word) = (self.s.rows.row(param).ty, self.k.ints[3]);
                    let [low, high] = self
                        .k
                        .const_param_words
                        .map(|which| self.w.raw(Out::ACONST, 0, word, which, param.bits()));
                    return Ok(Value { way: Way::Two(low, high), row: Some(id) });
                }
                let param = self.s.rows.row(param).ty;
                if row.class == Class::Unit {
                    return Ok(Value { way: Way::Nothing, row: Some(id) });
                }
                if row.class != Class::One || row.form != Form::Other {
                    // A struct, a text and the like lies in an object.
                    let at = self.w.raw(Out::ACADDR, 0, self.k.usize_, self.k.const_param, param.bits());
                    return Ok(self.read(Place { spot: Spot::At(at, 0), row: id }));
                }
                Way::One(self.w.raw(Out::ACONST, 0, row.ty, self.k.const_param, param.bits()))
            }
            Const::Format => return no(Refused::Literal),
            Const::Ref(inner) => self.lent_constant(*inner)?,
            Const::Tree { variant, parts } => return self.constant_tree(id, *variant, parts),
            Const::Un { .. }
            | Const::Bin { .. }
            | Const::Cast(_)
            | Const::Coerce { .. }
            | Const::Repeat(_)
            | Const::Call { .. }
            | Const::Field { .. }
                if self.is_constant =>
            {
                self.computed(id, what)?
            }
            _ if row.class == Class::Unit => Way::Nothing,
            // Only whoever evaluates constants knows it.
            _ => {
                let Way::One(at) = self.evaluated(at, id)? else {
                    return no(Refused::ComputedConstant);
                };
                self.read(Place { spot: Spot::At(at, 0), row: id }).way
            }
        };
        Ok(Value { way, row: Some(id) })
    }
    /// The number of a variant without fields. The layout of its enum is not asked for, as that may hang on this
    /// number.
    fn variant_number(&mut self, at: ConstIx) -> Res<Option<Value>> {
        let (ty, Const::Tree { variant, parts }) = &self.code.consts[at.index()] else {
            return Ok(None);
        };
        if !parts.is_empty()
            || !{
                let ty = self.t.ty(ty.term(), &[])?;
                self.t.is_enum(ty)
            }
        {
            return Ok(None);
        }
        let ty = self.t.ty(ty.term(), &[])?;
        let n = self.t.discriminant(ty, *variant)?;
        let wide = self.s.rows.of_ty(self.t, self.k.wide)?;
        Ok(Some(Value { way: self.wide_number(n), row: Some(wide) }))
    }
    /// The address of what a `const { .. }` gives.
    fn block(&mut self, id: ClosureId) -> Res<Ref> {
        let (which, args) = self.s.blocks[id.index()].ok_or(Refused::NoSuchValue)?;
        Ok(self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args))
    }
    fn item(&mut self, id: ConstId, args: Tys, ty: Ty) -> Res<Constants> {
        self.s.arg_types.clear();
        for term in self.types_of(args) {
            let row = self.s.rows.of(self.t, term.term())?;
            self.s.arg_types.push(self.s.rows.row(row).ty);
        }
        let in_closure = self.id != ClosureId(0) && !self.fun.is_constant;
        self.t.constant(id, &self.s.arg_types, ty, in_closure)
    }
    /// Names the constants that must have a value, for whoever evaluates those of a finished body.
    pub fn required(&mut self) -> Res<()> {
        for at in &self.fun.required {
            let (ty, what) = &self.code.consts[at.index()];
            let (item, args) = match what {
                Const::Item(item, args) => (item, args),
                Const::Block(block) => {
                    self.block(*block)?;
                    continue;
                }
                _ => continue,
            };
            let ty = self.row_of(ty.term())?;
            let ty = self.s.rows.row(ty).ty;
            if let Constants::Late(which, args) = self.item(*item, *args, ty)? {
                self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args);
            }
        }
        Ok(())
    }
    #[inline(never)]
    fn constant_tree(&mut self, id: RowId, variant: u32, parts: &[ConstIx]) -> Res<Value> {
        let row = *self.s.rows.row(id);
        let way = match row.class {
            Class::Unit => Way::Nothing,
            Class::Memory => {
                let at = self.w.new_memory(row.ty);
                self.write_tree(id, variant, parts, at)?;
                Way::Memory(at, 0)
            }
            _ => {
                let variant = self.s.rows.variant(self.t, id, variant)?;
                Way::One(self.w.number(variant.writes.ok_or(Refused::DoesNotFit)?))
            }
        };
        Ok(Value { way, row: Some(id) })
    }
    fn write_tree(&mut self, id: RowId, variant: u32, parts: &[ConstIx], at: Ref) -> Res<()> {
        for (n, part) in parts.iter().enumerate() {
            let value = self.constant(*part)?;
            self.put_part(id, variant, n as u32, (at, 0), value)?;
        }
        if self.s.rows.row(id).form == Form::Enum {
            self.set_variant(id, variant, at, 0)?;
        }
        Ok(())
    }
    /// Writes what is returned to its place. One that is put together, as `Poll::Pending`, is made there.
    pub fn write_result(&mut self, a: Operand, ret: RowId, at: Ref) -> Res<()> {
        if let View::Const(of) = a.view()
            && let (_, Const::Tree { variant, parts }) = &self.code.consts[of.index()]
            && self.s.rows.row(ret).class == Class::Memory
        {
            return self.write_tree(ret, *variant, parts, at);
        }
        let value = self.operand(a)?;
        self.write(Place { spot: Spot::At(at, 0), row: ret }, Value { row: Some(ret), ..value })
    }
    /// The address of a constant that lives for ever.
    #[inline(never)]
    fn lent_constant(&mut self, at: ConstIx) -> Res<Way> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(ty.term())?;
        let row = *self.s.rows.row(id);
        if let Const::Block(block) = what {
            return Ok(Way::One(self.block(*block)?));
        }
        if let Const::Item(item, args) = what {
            match self.item(*item, *args, row.ty)? {
                Constants::Object(object, offset) => return Ok(Way::One(self.w.address(Ref::object(object), offset))),
                Constants::Late(which, args) => {
                    return Ok(Way::One(self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args)));
                }
                _ => {}
            }
        }
        // All of the constant lives for ever, whichever part is meant.
        if let Const::Field { of, field } = what
            && let Way::One(whole) = self.lent_constant(*of)?
        {
            let whole = Place {
                spot: Spot::At(whole, 0),
                row: self.row_of(self.code.consts[of.index()].0.term())?,
            };
            let part = if matches!(self.s.rows.row(whole.row).form, Form::Array | Form::OpenArray) {
                let n = self.w.number(*field as i64);
                self.element(whole, n)?
            } else {
                self.field(whole, 0, *field)?
            };
            if let Spot::At(at, offset) = part.spot {
                return Ok(Way::One(self.w.address(at, offset)));
            }
        }
        if row.laid {
            let mut bytes = vec![0; self.t.size(row.ty) as usize];
            let mut addresses = Vec::new();
            if self.bytes_of(at, &mut bytes, 0, &mut addresses)? == Bytes::Known {
                addresses.sort_unstable();
                return Ok(Way::One(Ref::object(self.t.object(row.ty, bytes, addresses))));
            }
        }
        self.evaluated(at, id)
    }
    /// The same for one whose bytes are not known here: its value gets instructions of its own, and the compiler runs
    /// them, for each instance if they depend on parameters.
    #[inline(never)]
    fn evaluated(&mut self, at: ConstIx, id: RowId) -> Res<Way> {
        let ty = self.s.rows.row(id).ty;
        // The arguments of a call may be in there, of which this is one.
        let args = std::mem::take(&mut self.s.args);
        let (mut body, mut room) = (Body::default(), Room::default());
        let mut w = Writer::new(&mut body, &mut room, self.k.unit, self.k.floats, false);
        w.b.ret = self.k.unit;
        // It is what the first local holds at the end.
        let result = w.new_memory(ty);
        let mut pass = Pass {
            w,
            code: self.code,
            fun: self.fun,
            id: self.id,
            owner: self.owner,
            convention: crate::Convention::Rust,
            rest: crate::Rest::No,
            ret: None,
            ret_at: None,
            env: None,
            here: self.here,
            inst: self.inst,
            entry: 0,
            stop: u32::MAX,
            next_loop: 0,
            next_unwind: 0,
            careful: false,
            changed: Changed::No,
            chain: None,
            pinned: false,
            overflow: Overflow::Wraps,
            resting: self.resting,
            is_constant: true,
            checks_pointers: false,
            notes_lines: false,
            names_constants: false,
            keeps_dead_branches: false,
            is_interpreted: false,
            t: &mut *self.t,
            s: &mut *self.s,
            k: self.k,
        };
        let value = pass.constant(at)?;
        pass.write(Place { spot: Spot::At(result, 0), row: id }, value)?;
        pass.w.raw(Out::RET, 0, self.k.unit, Ref::NONE.0, Ref::NONE.0);
        self.s.args = args;
        let (which, args) = self.t.evaluate(ty, &mut body)?;
        Ok(Way::One(self.w.raw(Out::ACADDR, 0, self.k.usize_, which, args)))
    }
    /// A constant that is made of others by an instruction.
    fn computed(&mut self, id: RowId, what: &Const) -> Res<Way> {
        let row = *self.s.rows.row(id);
        Ok(match what {
            Const::Un { not, of } => {
                let value = self.constant(*of)?;
                match row.form {
                    Form::Wide { signed } => return self.unary_wide(*not, value, signed),
                    Form::SoftFloat => return self.negated_soft(value),
                    _ => {}
                }
                let r = self.one(value)?;
                Way::One(match *not {
                    true if row.ty == self.k.bool_ => self.not(r),
                    true => self.w.one(Out::NOT, row.ty, r, 0),
                    false if row.scalar & FLOAT != 0 => self.w.one(Out::NEG, row.ty, r, 0),
                    false => self.w.one(Out::WNEG, row.ty, r, 0),
                })
            }
            Const::Bin { op, sides } => {
                let (left, mut right) = (self.constant(sides[0])?, self.constant(sides[1])?);
                let of = *self.s.rows.row(left.row()?);
                let mut op = operator_of(*op);
                if of.scalar & FLOAT == 0 && of.class == Class::One {
                    op = match op {
                        Out::ADD => Out::WADD,
                        Out::SUB => Out::WSUB,
                        Out::MUL => Out::WMUL,
                        op => op,
                    };
                    if matches!(op, Out::SHL | Out::SHR) {
                        let amount = self.amount(right, op)?;
                        let mask = self.w.number((8 << (of.scalar & 3)) - 1);
                        let word = self.s.rows.of_ty(self.t, self.k.ints[3])?;
                        let amount = self.operator(Out::AND, self.k.ints[3], 8 | 3, amount, mask)?;
                        right = Value { way: Way::One(amount), row: Some(word) };
                    }
                }
                self.operate(op, left, right)?
            }
            Const::Cast(of) => {
                let value = self.constant(*of)?;
                self.cast(value, id)?
            }
            Const::Coerce { coercion, of } => {
                let value = self.constant(*of)?;
                self.coerced(*coercion, value, id)?
            }
            Const::Repeat(of) => {
                let value = self.constant(*of)?;
                if row.class == Class::Unit {
                    Way::Nothing
                } else {
                    let room = (self.w.new_memory(row.ty), 0);
                    self.repeated(id, value, room)?
                }
            }
            Const::Call { of, args, parts } => {
                let values = parts.iter().map(|part| self.constant(*part)).collect::<Res<Vec<_>>>()?;
                let callee = self.s.rows.callee(self.t, *of)?;
                for value in values {
                    self.argument(value, true)?;
                }
                let target = self.named(callee, *args, id)?;
                let to = (row.class == Class::Memory).then(|| (self.w.new_memory(row.ty), 0));
                self.emit_to(target, id, CallAs::PLAIN, to)?.1
            }
            Const::Field { of, field } => {
                let value = self.constant(*of)?;
                let whole = value.row()?;
                if self.s.rows.row(whole).form == Form::Enum {
                    return no(Refused::FieldOfConstantEnum);
                }
                let spot = match value.way {
                    Way::Memory(at, offset) => Spot::At(at, offset),
                    Way::Nothing => Spot::Nothing,
                    _ => return no(Refused::NotInMemory),
                };
                let place = Place { spot, row: whole };
                let place = if matches!(self.s.rows.row(whole).form, Form::Array | Form::OpenArray) {
                    let n = self.w.number(*field as i64);
                    self.element(place, n)?
                } else {
                    self.field(place, 0, *field)?
                };
                self.read(place).way
            }
            _ => return no(Refused::ComputedConstant),
        })
    }
    /// The value of a scalar that is computed of constants.
    fn number_of(&mut self, at: ConstIx) -> Res<Option<i64>> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(ty.term())?;
        let scalar = self.s.rows.row(id).scalar;
        if self.s.rows.row(id).class != Class::One || scalar & FLOAT != 0 {
            return Ok(None);
        }
        // `None`: more than this has to work it out.
        let n = match what {
            Const::Int(n) => *n as i64,
            Const::Un { not, of } => {
                let is_bool = self.s.rows.row(id).ty == self.k.bool_;
                match self.number_of(*of)? {
                    Some(n) if !not => n.wrapping_neg(),
                    Some(n) if is_bool => 1 - n,
                    Some(n) => !n,
                    None => return Ok(None),
                }
            }
            Const::Cast(of) => match self.number_of(*of)? {
                Some(n) => n,
                None => return Ok(None),
            },
            Const::Bin { op, sides } => {
                let of = self.row_of(self.code.consts[sides[0].index()].0.term())?;
                let scalar = self.s.rows.row(of).scalar;
                let (Some(a), Some(b)) = (self.number_of(sides[0])?, self.number_of(sides[1])?) else {
                    return Ok(None);
                };
                match wrapping(operator_of(*op), a, b, scalar) {
                    Some(n) => n,
                    None => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(wrapped(n, scalar)))
    }
    fn bytes_of(&mut self, at: ConstIx, all: &mut [u8], offset: u32, addresses: &mut Vec<(u32, u32)>) -> Res<Bytes> {
        let (ty, what) = &self.code.consts[at.index()];
        let id = self.row_of(ty.term())?;
        let row = *self.s.rows.row(id);
        let size = self.t.size(row.ty) as usize;
        let mut put = |at: u32, n: i64, size: usize| {
            all[at as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]);
        };
        match what {
            Const::Empty => {}
            Const::Int(n) if size > 8 => all[offset as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]),
            Const::Int(n) => put(offset, *n as i64, size),
            Const::Float(text) => {
                let bits = self.t.float(*text, row.ty)?;
                all[offset as usize..][..size].copy_from_slice(&bits.to_le_bytes()[..size])
            }
            Const::Str(text) => {
                let (object, length) = self.t.text(*text)?;
                addresses.push((offset, object));
                if let Some(length) = length {
                    let word = self.k.word_size();
                    put(offset + word, length as i64, word as usize);
                }
            }
            Const::Ref(inner) => {
                let Way::One(r) = self.lent_constant(*inner)? else {
                    return no(Refused::NotAScalar);
                };
                if r.kind() != ir::Kind::Object {
                    return Ok(Bytes::ToEvaluate);
                }
                addresses.push((offset, r.n()));
            }
            Const::Tree { variant, parts } if row.form != Form::Enum => {
                for (n, part) in parts.iter().enumerate() {
                    let at = if row.form == Form::Array {
                        let inner = self.s.rows.inner(self.t, id)?;
                        n as u32 * self.t.size(self.s.rows.row(inner).ty)
                    } else {
                        self.s.rows.field(self.t, id, *variant, n as u32)?.offset
                    };
                    if self.bytes_of(*part, all, offset + at, addresses)? == Bytes::ToEvaluate {
                        return Ok(Bytes::ToEvaluate);
                    }
                }
            }
            Const::Un { .. } | Const::Bin { .. } | Const::Cast(_) => {
                let Some(n) = self.number_of(at)? else {
                    return Ok(Bytes::ToEvaluate);
                };
                put(offset, n, size);
            }
            Const::Item(item, args) => match self.item(*item, *args, row.ty)? {
                Constants::Number(n) if size <= 8 => put(offset, n, size),
                Constants::Wide(n) => all[offset as usize..][..size].copy_from_slice(&n.to_le_bytes()[..size]),
                _ => return Ok(Bytes::ToEvaluate),
            },
            _ => return Ok(Bytes::ToEvaluate),
        }
        Ok(Bytes::Known)
    }
}
