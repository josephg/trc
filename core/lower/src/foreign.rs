//! Calls of C fns, and C fns themselves: what is a pair of registers in Rust travels in memory there. The rest of the
//! rules is the business of who makes the machine code, which knows the whole signature.

use crate::calls::CallAs;
use crate::ir::Ty;
use crate::lower::{Pass, Res};
use crate::places::{Place, Spot, Way};
use crate::rows::{Class, Form, Passing, RowId};
use crate::target::{Callee, ForeignAbi, Target};
use derust_body::code::Operand;

impl<T: Target> Pass<'_, T> {
    /// Gets the arguments ready. The types of those behind the last parameter of a fn that takes any number.
    pub fn foreign_arguments(&mut self, abi: ForeignAbi, list: &[Operand]) -> Res<Vec<Ty>> {
        let mut rest = vec![];
        for (n, operand) in list.iter().enumerate() {
            let value = self.operand(*operand)?;
            let id = value.row()?;
            let row = *self.s.rows.row(id);
            if abi.fixed.is_some_and(|fixed| n >= fixed as usize) && row.class != Class::Unit {
                rest.push(row.ty)
            }
            // The table that comes with an object says which method it is, so it stays in its register.
            let is_object = abi.is_method && n == 0 && row.class == Class::Two && row.form == Form::Pointer && {
                let inner = self.s.rows.inner(self.t, id)?;
                let inner = self.s.rows.row(inner).ty;
                self.t.is_object(inner)
            };
            match value.way {
                Way::Nothing => {}
                Way::One(r) => {
                    let r = self.typed(r, row.ty);
                    self.s.args.push((r, Ty::NONE))
                }
                Way::Two(a, b) if is_object => self.s.args.extend([(a, Ty::NONE), (b, Ty::NONE)]),
                _ => {
                    // The callee may change it, so it gets one of its own.
                    let at = self.w.new_memory(row.ty);
                    self.write(Place { spot: Spot::At(at, 0), row: id }, value)?;
                    // An instance looks what it is, as it may be a scalar there.
                    let is_open = row.class == Class::Memory && row.passing != Passing::ByAddress;
                    self.s.args.push((at, if is_open { row.ty } else { Ty::NONE }));
                }
            }
        }
        if abi.fixed.is_some() && self.k.is_wasm {
            let room = self.t.array(self.k.ints[3], rest.len().max(1) as u32);
            let room = self.w.new_memory(room);
            self.s.args.push((room, Ty::NONE));
        }
        Ok(rest)
    }
    /// Writes the call of a C fn whose arguments are ready. Its type arguments stand in the body from `first` on;
    /// `rest`: see `foreign_arguments`.
    pub fn call_foreign(&mut self, callee: Callee, abi: ForeignAbi, first: u32, rest: Vec<Ty>, ret: RowId) -> Res<()> {
        self.w.b.gargs.extend(rest);
        let target = if callee.generic || abi.fixed.is_some() {
            self.generic(callee.number, first)
        } else {
            callee.number
        };
        self.emit(target, ret, CallAs::foreign(abi))?;
        Ok(())
    }
}
