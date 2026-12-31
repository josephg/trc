//! `asm!`: its values go through a block of memory, from which the code loads its registers.

use crate::calls::CallAs;
use crate::ir::{Kind, Op as Out, Ref, Ty};
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Value, Way};
use crate::rows::{Form, RowId};
use crate::target::{no, Input, Refused, Target};
use derust_body::code::{Const, Op, Operand, View};

impl<T: Target> Pass<'_, T> {
    /// `input` is a tuple of what goes in, `ret` one of what comes out, or `!`.
    pub fn assembly(&mut self, number: Ty, input: Operand, ret: RowId) -> Res<Way> {
        let value = self.operand(input)?;
        let from = value.row()?;
        let mut inputs = vec![];
        for n in 0..self.s.rows.row(from).count {
            let part = self.s.rows.field(self.t, from, 0, n)?;
            // One that goes into the text has to be what it was in the tuple, and not read from it.
            let known = match self.part_of_tuple(input, n) {
                Some(part) => self.operand(part)?,
                None => Value::NONE,
            };
            inputs.push((part.row, known));
        }
        let mut is_symbol = vec![];
        for (row, known) in &mut inputs {
            // The address of a static may have been put into a variable first.
            if let Way::One(r) = known.way
                && r.kind() == Kind::Local
                && let Some(set) = self.w.only_value_of(r.n())
            {
                known.way = Way::One(set);
            }
            is_symbol.push(match (self.symbol(*row)?, known.way) {
                (Some(address), _) => {
                    known.way = Way::One(address);
                    true
                }
                (None, Way::One(r)) => r.kind() == Kind::Object,
                _ => false,
            });
        }
        let never = self.s.rows.row(ret).ty == self.k.never;
        let mut outputs = vec![];
        let results = if never { 0 } else { self.s.rows.row(ret).count };
        for n in 0..results {
            outputs.push(self.s.rows.field(self.t, ret, 0, n)?.row);
        }
        let types = |this: &Self, rows: &mut dyn Iterator<Item = RowId>| -> Vec<Ty> {
            rows.map(|row| this.s.rows.row(row).ty).collect()
        };
        let input_types = types(self, &mut inputs.iter().map(|input| input.0));
        let output_types = types(self, &mut outputs.iter().copied());
        let made = self.t.assembly(number, &input_types, &is_symbol, &output_types)?;

        let block = self.w.new_memory(made.block);
        let mut late = vec![];
        for (n, (input, (row, known))) in made.inputs.iter().zip(&inputs).enumerate() {
            match *input {
                Input::Unused => {}
                Input::At(offset) => {
                    let Way::Memory(at, before) = value.way else {
                        return no(Refused::NotInMemory);
                    };
                    let place = self.field(Place { spot: Spot::At(at, before), row: from }, 0, n as u32)?;
                    let (value, row) = if self.s.rows.row(*row).form == Form::FnName {
                        let address = self.address_of_fn(self.s.rows.row(*row).ty);
                        let word = self.s.rows.of_ty(self.t, self.k.usize_)?;
                        (Value { way: Way::One(address), row: Some(word) }, word)
                    } else {
                        (self.read(place), *row)
                    };
                    self.write(Place { spot: Spot::At(block, offset), row }, value)?;
                }
                Input::Late(which) => late.push((which, self.one(*known)?)),
            }
        }
        if let Some(first) = made.jumps_to {
            late.push((0, self.address_of_fn(first)))
        }
        late.sort_unstable_by_key(|(which, _)| *which);
        let (callee, how) = self.t.runs_assembly()?;
        self.s.args.extend([(block, Ty::NONE), (Ref::object(made.code), Ty::NONE)]);
        self.s.args.extend(late.iter().map(|(_, r)| (*r, Ty::NONE)));
        let unit = self.s.rows.of_ty(self.t, self.k.unit)?;
        self.emit_to(callee, unit, CallAs { flag: how, ..CallAs::PLAIN }, None)?;
        if never {
            self.w.trap_never();
            return Ok(Way::Nothing);
        }
        if outputs.is_empty() {
            return Ok(Way::Nothing);
        }
        let room = self.room(ret)?;
        for (n, (row, offset)) in outputs.into_iter().zip(made.outputs).enumerate() {
            let value = self.read(Place { spot: Spot::At(block, offset), row });
            self.put_part(ret, 0, n as u32, room, value)?;
        }
        Ok(Way::Memory(room.0, room.1))
    }
    /// What part `n` of a tuple was made of, if that is seen from here.
    fn part_of_tuple(&self, tuple: Operand, n: u32) -> Option<Operand> {
        match tuple.view() {
            View::Const(at) => match &self.code.consts[at.index()].1 {
                Const::Tree { parts, .. } => parts.get(n as usize).map(|part| Operand::constant(*part)),
                _ => None,
            },
            View::Value(inst) => {
                let made = self.fun.insts[inst.index()];
                let part = || self.code.lists[made.a as usize..][..made.b as usize].get(n as usize).copied();
                if made.op == Op::Make {
                    part()
                } else {
                    None
                }
            }
            View::Move(_) | View::Copy(_) => None,
        }
    }
    /// The address of a fn, if this is the type of a pointer to one by its name.
    fn symbol(&mut self, pointer: RowId) -> Res<Option<Ref>> {
        if self.s.rows.row(pointer).form != Form::Pointer {
            return Ok(None);
        }
        let of = self.s.rows.inner(self.t, pointer)?;
        let of = *self.s.rows.row(of);
        Ok((of.form == Form::FnName).then(|| self.address_of_fn(of.ty)))
    }
    fn address_of_fn(&mut self, name: Ty) -> Ref {
        self.w.raw(Out::FNADDR, 0, self.k.usize_, 0, name.bits())
    }
}
