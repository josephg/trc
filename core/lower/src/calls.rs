//! Calls, and what `format_args!` makes.

use crate::ir::{self, goes, told, Op as Out, Ref, Ty};
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Class, Form, Passing, RowId, Tail};
use crate::target::{no, CallBy, ForeignAbi, FormatArg, Refused, Target};
use derust_body::code::{Callee, FormatRoom, Inst, Operand, View};
use derust_body::types::Tys;
use derust_traits::ids::FnId;

/// How a call is written, beside its callee and arguments.
#[derive(Clone, Copy)]
pub(crate) struct CallAs {
    /// The argument types go along whatever they are, as an instance decides how they travel.
    pub typed: bool,
    /// A result of two registers comes in memory, as from a C fn.
    pub pairs_in_memory: bool,
    /// For the first word of the call.
    pub flag: u32,
}
impl CallAs {
    pub const PLAIN: CallAs = CallAs { typed: false, pairs_in_memory: false, flag: 0 };
    pub const TYPED: CallAs = CallAs { typed: true, ..CallAs::PLAIN };
    /// A pointer to a C fn: its type says that it is one.
    pub const FOREIGN_POINTER: CallAs = CallAs { pairs_in_memory: true, ..CallAs::TYPED };
    pub fn foreign(abi: ForeignAbi) -> CallAs {
        let typed = abi.by_signature || abi.fixed.is_some();
        CallAs { typed, pairs_in_memory: true, flag: ir::FOREIGN }
    }
}

impl<T: Target> Pass<'_, T> {
    pub fn call(&mut self, x: Inst) -> Res<()> {
        let ret = self.row_of(x.ty)?;
        let list = &self.code.lists[x.a as usize..][..x.n as usize];
        let first = self.s.args.len();
        debug_assert_eq!(first, 0);
        match self.code.callees[x.b as usize] {
            Callee::Fn { id, args, .. } => {
                let callee = self.s.rows.callee(self.t, id)?;
                if let Some(what) = callee.intrinsic
                    && let Some(way) = self.intrinsic(what, args, list, ret)?
                {
                    self.s.values[self.inst as usize] = Value { way, row: Some(ret) };
                    // `transmute` to a `!`: nobody gets further.
                    if self.s.rows.row(ret).ty == self.k.never && !self.w.dead {
                        self.w.trap_never()
                    }
                    return Ok(());
                }
                if !callee.has_body {
                    return no(Refused::Intrinsic);
                }
                if let Some(abi) = callee.foreign {
                    let rest = self.foreign_arguments(abi, list)?;
                    let first = self.w.b.gargs.len() as u32;
                    self.type_arguments(args)?;
                    return self.call_foreign(callee, abi, first, rest, ret);
                }
                self.arguments(list)?;
                let target = self.named(callee, args, ret)?;
                if callee.is_clone {
                    return self.clone_of(ret);
                }
                let flag = if callee.is_instruction {
                    self.t.as_instruction()
                } else {
                    0
                };
                let inst = self.emit(target, ret, CallAs { flag, ..CallAs::PLAIN })?;
                self.tell_call(inst, callee.told);
                Ok(())
            }
            Callee::Value => {
                let value = self.operand(list[0])?;
                self.call_value(value, &list[1..], ret, None)
            }
            Callee::Closure { of, args } => {
                let by = self.t.call_by(of);
                let value = self.operand(list[0])?;
                if self.t.is_async_call(of) && !self.is_called_by_itself(value.row()?)? {
                    return self.call_method(of, args, value, &list[1..], ret);
                }
                self.call_value(value, &list[1..], ret, Some((by, args)))
            }
        }
    }
    /// Is it a fn, a closure or the like, perhaps behind references?
    fn is_called_by_itself(&mut self, mut id: RowId) -> Res<bool> {
        while self.s.rows.row(id).form == Form::Pointer {
            id = self.s.rows.inner(self.t, id)?;
        }
        let row = *self.s.rows.row(id);
        Ok(matches!(row.form, Form::FnName | Form::FnPointer) || self.t.has_own_call(row.ty))
    }
    /// `value(list..)` by a method of an `AsyncFn` trait, which takes the arguments as a tuple. `value` is what it takes
    /// as `self`.
    fn call_method(&mut self, of: FnId, args: Tys, value: Value, list: &[Operand], ret: RowId) -> Res<()> {
        self.argument(value, false)?;
        let tuple = self.types_of(args).last().ok_or(Refused::CallWithoutArguments)?;
        let tuple = self.row_of(*tuple)?;
        let row = *self.s.rows.row(tuple);
        if row.class != Class::Unit {
            let at = self.w.new_memory(row.ty);
            for (n, operand) in (0..).zip(list) {
                let part = self.operand(*operand)?;
                self.put_part(tuple, 0, n, (at, 0), part)?;
            }
            let value = self.read(Place { spot: Spot::At(at, 0), row: tuple });
            self.argument(value, false)?;
        }
        let callee = self.s.rows.callee(self.t, of)?;
        let target = self.named(callee, args, ret)?;
        let inst = self.emit(target, ret, CallAs::PLAIN)?;
        self.tell_call(inst, callee.told);
        Ok(())
    }
    /// Instruction `inst` is a call whose place the called fn may tell.
    fn tell_call(&mut self, inst: u32, kind: Option<u32>) {
        if let Some(kind) = kind {
            let token = self.token();
            self.w.tell_at(inst, token, kind);
        }
    }
    /// How a call names this fn with these arguments.
    pub fn named(&mut self, callee: crate::target::Callee, args: Tys, ret: RowId) -> Res<u32> {
        if !callee.generic {
            return Ok(callee.number);
        }
        let at = self.w.b.gargs.len() as u32;
        if callee.takes_result {
            self.w.b.gargs.push(self.s.rows.row(ret).ty);
        }
        self.type_arguments(args)?;
        Ok(self.generic(callee.number, at))
    }
    fn type_arguments(&mut self, args: Tys) -> Res<()> {
        for term in self.types_of(args) {
            if let Some(row) = self.s.rows.of_argument(self.t, *term)? {
                let ty = self.s.rows.row(row).ty;
                self.w.b.gargs.push(ty);
            }
        }
        Ok(())
    }
    /// The number of a callee with the type arguments from `at` on.
    pub fn generic(&mut self, number: u32, at: u32) -> u32 {
        let b = &mut self.w.b;
        b.gcalls.push((number, at, b.gargs.len() as u32 - at));
        ir::GENERIC | (b.gcalls.len() as u32 - 1)
    }

    /// Gets the arguments ready. One in memory goes by address, and is the callee's: what is moved there is not looked
    /// at again, but of what is only read the callee gets a copy.
    fn arguments(&mut self, list: &[Operand]) -> Res<()> {
        for operand in list {
            let value = self.operand(*operand)?;
            let is_copy = matches!(operand.view(), View::Copy(_) | View::Const(_));
            self.argument(value, is_copy)?;
        }
        Ok(())
    }
    /// A number as an argument, see `Known::is_wasm`.
    pub fn typed(&mut self, r: Ref, ty: Ty) -> Ref {
        if self.k.is_wasm && self.w.known(r).is_some() {
            self.w.one(Out::CAST, ty, r, ty.0)
        } else {
            r
        }
    }
    pub fn argument(&mut self, value: Value, is_copy: bool) -> Res<()> {
        let id = value.row()?;
        match value.way {
            Way::Nothing => {}
            Way::One(r) => {
                let r = self.typed(r, self.s.rows.row(id).ty);
                self.s.args.push((r, Ty::NONE))
            }
            // Of one without a size the callee gets the place.
            Way::Two(at, tail) if self.s.rows.row(id).tail != Tail::Sized => {
                self.s.args.extend([(at, Ty::NONE), (tail, Ty::NONE)])
            }
            // The two words of a wide number, which goes by address.
            Way::Two(..) if self.s.rows.row(id).class == Class::Memory => {
                let row = *self.s.rows.row(id);
                let at = self.w.new_memory(row.ty);
                self.write(Place { spot: Spot::At(at, 0), row: id }, value)?;
                self.s.args.push((at, Ty::NONE));
            }
            Way::Two(a, b) => self.s.args.extend([(a, Ty::NONE), (b, Ty::NONE)]),
            Way::Memory(at, offset) => {
                let row = *self.s.rows.row(id);
                let at = if is_copy {
                    let to = self.w.new_memory(row.ty);
                    self.w.copy(row.ty, to, 0, at, offset);
                    to
                } else {
                    self.w.address(at, offset)
                };
                let ty = if row.passing == Passing::ByAddress {
                    Ty::NONE
                } else {
                    row.ty
                };
                self.s.args.push((at, ty));
            }
            Way::Variant(_) => return no(Refused::VariantAsValue),
        }
        Ok(())
    }
    /// Writes the call with these arguments, and what it gives. Returns its instruction.
    pub fn emit(&mut self, target: u32, ret: RowId, how: CallAs) -> Res<u32> {
        let (inst, way) = self.emit_to(target, ret, how, None)?;
        self.s.values[self.inst as usize] = Value { way, row: Some(ret) };
        Ok(inst)
    }
    /// The same, but only returns what it gives. `room`: where a result in memory goes, if not where the instruction
    /// wants it.
    pub fn emit_to(&mut self, target: u32, ret: RowId, how: CallAs, room: Option<(Ref, u32)>) -> Res<(u32, Way)> {
        let row = *self.s.rows.row(ret);
        let mut args = std::mem::take(&mut self.s.args);
        let in_registers = row.class == Class::Memory && row.passing != Passing::ByAddress;
        let typed = how.typed || in_registers || args.iter().any(|(_, ty)| *ty != Ty::NONE);
        let (mut to, mut way) = (Ref::NONE, Way::Nothing);
        let is_pair = how.pairs_in_memory && row.class == Class::Two;
        if is_pair {
            to = self.w.new_memory(row.ty);
        } else if row.class == Class::Memory {
            let (at, offset) = match room {
                Some(room) => room,
                None => self.room(ret)?,
            };
            // What an instance brings in registers can only be put into a local.
            let is_local = at.kind() == ir::Kind::Address && offset == 0;
            let (at, offset) = if in_registers && !is_local {
                (self.w.new_memory(row.ty), 0)
            } else {
                (at, offset)
            };
            to = self.w.address(at, offset);
            way = Way::Memory(at, offset);
        }
        self.due_now()?;
        let w = &mut self.w;
        if to != Ref::NONE {
            w.uses(to);
        }
        let at = w.b.extra.len() as u32;
        let count = args.len() as u32;
        w.b.extra
            .extend([count | how.flag | if in_registers { ir::RESULT_AT_ADDRESS } else { 0 }, to.0]);
        for (n, (r, _)) in args.iter().enumerate() {
            if n < 8 && !typed {
                w.goes_to_argument(*r, n as u16);
            }
            w.uses(*r);
            w.b.extra.push(r.0);
        }
        if typed {
            w.b.extra.extend(args.iter().map(|(_, ty)| ty.0));
        }
        w.b.most_args = w.b.most_args.max(if typed { 2 * count } else { count });
        args.clear();
        let r = w.raw_panics(if typed { Out::CALLG } else { Out::CALL }, goes::OPEN, row.ty, target, at);
        w.b.calls += 1;
        w.called(r);
        self.s.args = args;
        if row.ty == self.k.never {
            // Nothing comes back, so what follows is no panic, only a trap.
            self.w.raw(Out::TRAP, 0, self.k.unit, 0, 1);
            self.w.dead = true;
            return Ok((r.n(), Way::Nothing));
        }
        let way = match row.class {
            Class::Unit => Way::Nothing,
            Class::Two if is_pair => self.read(Place { spot: Spot::At(to, 0), row: ret }).way,
            Class::One => Way::One(r),
            Class::Two => Way::Two(r, self.w.raw(Out::RET2, goes::OPEN, self.k.usize_, r.0, 0)),
            Class::Memory => way,
        };
        Ok((r.n(), way))
    }
    /// `Clone::clone` with its argument: of what is a scalar for sure, a load. An enum may have an impl of its own.
    fn clone_of(&mut self, ret: RowId) -> Res<()> {
        let row = *self.s.rows.row(ret);
        if matches!(row.class, Class::One | Class::Two) && row.form != Form::Enum && !row.drops {
            let (at, _) = self.s.args.pop().ok_or(Refused::CallWithoutArguments)?;
            self.w.b.gcalls.pop();
            let value = self.read(Place { spot: Spot::At(at, 0), row: ret });
            self.s.values[self.inst as usize] = value;
            return Ok(());
        }
        // It stands for a copy where an instance needs no more.
        let at = self.w.b.gargs.len() as u32 - 1;
        self.w.b.gcalls.pop();
        let target = self.generic(self.k.clone, at);
        self.emit(target, ret, CallAs::PLAIN)?;
        Ok(())
    }

    /// A call of a closure, of a fn pointer or of something else that is `Fn`. `by`: what the trait's fn takes, with
    /// the trait's arguments.
    fn call_value(&mut self, value: Value, list: &[Operand], ret: RowId, by: Option<(CallBy, Tys)>) -> Res<()> {
        let mut kind = by.map_or(CallBy::Shared, |(kind, _)| kind);
        let mut id = value.row()?;
        let mut place = match value.way {
            Way::Memory(at, offset) => Place { spot: Spot::At(at, offset), row: id },
            Way::Two(at, tail) if self.s.rows.row(id).form == Form::Unsized => {
                Place { spot: Spot::Long(at, tail), row: id }
            }
            _ => Place { spot: Spot::Nothing, row: id },
        };
        let (mut way, mut through) = (value.way, None);
        let me = match by.and_then(|(_, args)| self.types_of(args).first()) {
            Some(term) => Some(self.row_of(*term)?),
            None => None,
        };
        let mut has_it = None;
        // Behind references is what is called.
        while self.s.rows.row(id).form == Form::Pointer {
            if Some(id) == me {
                has_it = Some((place, way, through));
            }
            let is_mut = self.t.is_mut(self.s.rows.row(id).ty);
            through = Some(if is_mut && through != Some(CallBy::Shared) {
                CallBy::Mut
            } else {
                CallBy::Shared
            });
            id = self.s.rows.inner(self.t, id)?;
            let spot = match way {
                Way::One(at) => Spot::At(at, 0),
                Way::Two(at, tail) => Spot::Long(at, tail),
                _ => return no(Refused::NotAScalar),
            };
            place = Place { spot, row: id };
            if self.s.rows.row(id).form == Form::Pointer {
                way = self.read(place).way;
            }
        }
        // Or it is a reference to something that can't be called, as in `impl FnMut<(u8,)> for &mut Mine`.
        if let Some((seat, held, by_now)) = has_it {
            let is_called = match self.s.rows.row(id).form {
                Form::FnName | Form::FnPointer | Form::Param => true,
                _ => self.t.has_own_call(self.s.rows.row(id).ty),
            };
            if !is_called {
                (place, way, through, id) = (seat, held, by_now, seat.row);
                if let (Spot::Nothing, Way::One(_) | Way::Two(..)) = (place.spot, way) {
                    let at = self.w.new_memory(self.s.rows.row(id).ty);
                    place.spot = Spot::At(at, 0);
                    self.write(place, Value { way, row: Some(id) })?;
                }
            }
        }
        if let (CallBy::Once, Some(through)) = (kind, through) {
            kind = through;
        }
        let row = *self.s.rows.row(id);
        match row.form {
            Form::FnName => {
                let first = self.w.b.gargs.len() as u32;
                let (callee, args) = self.t.fn_named(row.ty)?;
                if let Some(abi) = callee.foreign {
                    let rest = self.foreign_arguments(abi, list)?;
                    let first = self.w.b.gargs.len() as u32;
                    self.w.b.gargs.extend(args);
                    return self.call_foreign(callee, abi, first, rest, ret);
                }
                self.arguments(list)?;
                let target = if callee.generic {
                    self.w.b.gargs.extend(args);
                    self.generic(callee.number, first)
                } else {
                    callee.number
                };
                let inst = self.emit(target, ret, CallAs::PLAIN)?;
                self.tell_call(inst, callee.told);
                Ok(())
            }
            Form::FnPointer => {
                let pointer = if through.is_some() { self.read(place) } else { value };
                let pointer = self.one(pointer)?;
                self.s.args.push((pointer, Ty::NONE));
                let (rest, how) = match self.t.foreign_pointer(row.ty) {
                    Some(abi) => (self.foreign_arguments(abi, list)?, CallAs::FOREIGN_POINTER),
                    None => {
                        self.arguments(list)?;
                        (vec![], CallAs::TYPED)
                    }
                };
                let first = self.w.b.gargs.len() as u32;
                self.w.b.gargs.push(row.ty);
                self.w.b.gargs.extend(rest);
                let target = self.generic(self.k.call_pointer, first);
                self.emit(target, ret, how)?;
                Ok(())
            }
            // Others have the trait by an impl, or by what is behind a `dyn`.
            _ => {
                let (at, tail) = match place.spot {
                    Spot::At(at, offset) => (self.w.address(at, offset), None),
                    Spot::Long(at, tail) => (at, Some(tail)),
                    Spot::Nothing | Spot::Registers(_) => (self.w.number(1), None),
                };
                let is_owed = kind == CallBy::Once && row.drops;
                self.s.args.push((at, Ty::NONE));
                self.s.args.extend(tail.map(|tail| (tail, Ty::NONE)));
                self.arguments(list)?;
                let first = self.w.b.gargs.len() as u32;
                self.w.b.gargs.push(row.ty);
                let is_known = self.t.has_own_call(row.ty);
                if !is_known {
                    let (_, args) = by.ok_or(Refused::NotCallable)?;
                    let tuple = self.types_of(args).last();
                    let tuple = self.row_of(*tuple.ok_or(Refused::CallWithoutArguments)?)?;
                    let tuple = self.s.rows.row(tuple).ty;
                    self.w.b.gargs.extend([tuple, self.k.call_by[kind as usize]]);
                } else if kind == CallBy::Once {
                    self.w.b.gargs.push(self.k.unit);
                }
                if is_owed && self.w.unwinds {
                    self.owe_callee(id, at)?;
                }
                let number = if tail.is_some() {
                    self.k.call_unsized
                } else {
                    self.k.call_value
                };
                let target = self.generic(number, first);
                let inst = self.emit(target, ret, CallAs::TYPED)?;
                if !is_known {
                    self.tell_call(inst, Some(told::MAYBE_CALL));
                }
                if is_owed && !self.w.dead {
                    self.drop_callee(id, at)?;
                }
                self.pinned = false;
                Ok(())
            }
        }
    }

    /// `Op::Format`: `fmt::Arguments`, a text and an array of what is shown in it.
    pub fn format(&mut self, x: Inst) -> Res<()> {
        let mut list = &self.code.lists[x.a as usize..][..x.n as usize];
        let mut room = None;
        if let (Some(FormatRoom::Given), Some((last, others))) = (FormatRoom::of_byte(x.flags), list.split_last()) {
            list = others;
            let value = self.operand(*last)?;
            let whole = self.s.rows.inner(self.t, value.row()?)?;
            let whole = Place { spot: Spot::At(self.one(value)?, 0), row: whole };
            room = Some((self.field(whole, 0, 0)?, self.field(whole, 0, 1)?))
        }
        let mut parts = std::mem::take(&mut self.s.parts);
        self.s.arg_types.clear();
        let mut types = vec![];
        for (n, operand) in list.iter().enumerate() {
            let value = self.operand(*operand)?;
            let id = value.row()?;
            // One without a size is shown by a reference to it, which can be shown as well.
            let (value, shown) = match value.way {
                Way::One(_) => (value, self.s.rows.inner(self.t, id)?),
                _ => {
                    let place = match room {
                        Some((_, refs)) => self.field(refs, 0, n as u32)?,
                        None => {
                            let at = self.w.new_memory(self.s.rows.row(id).ty);
                            Place { spot: Spot::At(at, 0), row: id }
                        }
                    };
                    self.write(place, value)?;
                    let Spot::At(at, offset) = place.spot else {
                        return no(Refused::NotInMemory);
                    };
                    (Value { way: Way::One(self.w.address(at, offset)), row: Some(id) }, id)
                }
            };
            parts.push(value);
            types.push(self.s.rows.row(shown).ty);
        }
        let ret = self.row_of(x.ty)?;
        let (at, offset) = self.room(ret)?;
        let word = self.k.usize_;
        let (text, args) = self.t.format(derust_body::token::Symbol(x.b), &types)?;
        self.w.store(word, at, offset, Ref::object(text));
        let second = match args {
            Err(length) => self.w.number((length as i64) << 1 | 1),
            Ok(args) => {
                let ty = self.t.format_args(args.len() as u32);
                let array = match room {
                    Some((Place { spot: Spot::At(at, offset), .. }, _)) => self.w.address(at, offset),
                    Some(_) => return no(Refused::NotInMemory),
                    None => self.w.new_memory(ty),
                };
                for (n, arg) in args.iter().enumerate() {
                    let offset = 2 * self.k.word_size() * n as u32;
                    let (arg, by) = match *arg {
                        FormatArg::Show { arg, by } => (arg, by),
                        FormatArg::Count { arg, by } => {
                            let value = self.one(parts[arg as usize])?;
                            self.s.args.push((value, Ty::NONE));
                            let whole = self.s.rows.of_ty(self.t, ty)?;
                            let one = self.s.rows.inner(self.t, whole)?;
                            self.emit_to(by, one, CallAs::PLAIN, Some((array, offset)))?;
                            continue;
                        }
                    };
                    let value = self.one(parts[arg as usize])?;
                    self.w.store(word, array, offset, value);
                    let show = self.w.raw(Out::FNADDR, 0, word, 0, by.0);
                    self.w.store(word, array, offset + self.k.word_size(), show);
                }
                array
            }
        };
        self.w.store(word, at, offset + self.k.word_size(), second);
        parts.clear();
        self.s.parts = parts;
        self.s.values[self.inst as usize] = Value { way: Way::Memory(at, offset), row: Some(ret) };
        Ok(())
    }
}
