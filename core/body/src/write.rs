//! Writing instructions, one function for each kind. In code that is never reached nothing is written.

use crate::problem::Missing;
use crate::check::Check;
use crate::code::open::Inst;
use crate::code::*;
use crate::door::Door;
use crate::emit::What;
use crate::token::Symbol;
use crate::types::{IntTy, Ty};

/// Where a list of operands begins, in `Code::lists`.
#[derive(Clone, Copy, Debug)]
pub struct ListAt(pub u32);

impl<W: Door> Check<'_, '_, W> {
    /// Puts an instruction behind the others, whatever waits.
    pub fn write(&mut self, inst: Inst) -> InstId {
        let f = &mut self.s.f;
        f.code.insts.push(inst);
        f.code.at.push(self.told_at);
        InstId::new(f.code.insts.len() - 1)
    }

    /// Writes an instruction after the operands that it could change.
    pub fn emit(&mut self, inst: Inst) -> Option<InstId> {
        if !self.s.f.live {
            return None;
        }
        // A move that waits comes before whatever is written next, and what waited before it comes first: else a use of
        // what was moved could seem to come before the move.
        let changes = !self.s.f.moves.is_empty()
            || match inst.op {
                // From here on, only the borrow may be used: what was read before must be read before.
                Op::Borrow => inst.flags != Borrow::Shared as u8,
                Op::Call
                | Op::Exit
                | Op::Return
                | Op::Yield
                | Op::Store
                | Op::Join
                | Op::Drop
                | Op::Jump
                | Op::Unless
                | Op::Switch => true,
                Op::Closure | Op::Format => true,
                Op::Make | Op::Use | Op::Coerce | Op::Cast | Op::Repeat => self.s.f.moving,
                _ => false,
            };
        let panics = inst.can_leave();
        if changes {
            self.flush_waits()
        } else if panics {
            self.flush_drops()
        }
        self.s.f.moving = false;
        let id = self.write(inst);
        // Before anything was scheduled there is nothing to know.
        if panics && (!self.s.f.events.is_empty() || self.s.f.id != ClosureId(0)) {
            self.s.f.events.push(What::Look(id))
        }
        Some(id)
    }
    pub fn emit_value(&mut self, inst: Inst) -> Operand {
        Operand::result(self.emit(inst))
    }

    /// A number that an instruction has 16 bits for. Else the body gives no code.
    fn counted(&mut self, count: u32, too_many: Missing) -> u16 {
        u16::try_from(count).unwrap_or_else(|_| {
            self.error(too_many, self.at);
            0
        })
    }
    /// Reads an operand now.
    pub fn emit_use(&mut self, ty: Ty, op: Operand) -> Operand {
        self.emit_value(Inst { a: op.bits(), ..Inst::of(Op::Use, ty) })
    }
    pub fn emit_store(&mut self, ty: Ty, place: PlaceId, op: Operand) {
        self.emit(Inst { a: place.0, b: op.bits(), ..Inst::of(Op::Store, ty) });
    }
    /// Stores to the place of a join.
    pub fn emit_join(&mut self, ty: Ty, join: JoinId, op: Operand) {
        self.emit(Inst { a: join.0, b: op.bits(), ..Inst::of(Op::Join, ty) });
    }
    /// `ty`: the type of the reference.
    pub fn emit_borrow(&mut self, kind: Borrow, ty: Ty, place: PlaceId) -> Option<InstId> {
        self.emit(Inst { flags: kind as u8, a: place.0, ..Inst::of(Op::Borrow, ty) })
    }
    pub fn emit_call(&mut self, ret: Ty, callee: CalleeId, args: ListAt, count: u32) -> Option<InstId> {
        let n = self.counted(count, Missing::TooManyArguments);
        self.emit(Inst { n, a: args.0, b: callee.0, ..Inst::of(Op::Call, ret) })
    }
    pub fn emit_bin(&mut self, op: BinOp, ty: Ty, lhs: Operand, rhs: Operand) -> Operand {
        self.emit_value(Inst { flags: op as u8, a: lhs.bits(), b: rhs.bits(), ..Inst::of(Op::Bin, ty) })
    }
    /// `!op`, or `-op`.
    pub fn emit_un(&mut self, not: bool, ty: Ty, op: Operand) -> Operand {
        let flags = if not { Inst::NOT } else { Inst::NEGATE };
        self.emit_value(Inst { flags, a: op.bits(), ..Inst::of(Op::Un, ty) })
    }
    pub fn emit_cast(&mut self, ty: Ty, op: Operand, flags: u8) -> Operand {
        self.emit_value(Inst { flags, a: op.bits(), ..Inst::of(Op::Cast, ty) })
    }
    pub fn emit_coerce(&mut self, coercion: Coercion, ty: Ty, op: Operand) -> Operand {
        self.emit_value(Inst { flags: coercion as u8, a: op.bits(), ..Inst::of(Op::Coerce, ty) })
    }
    /// A tuple, array, struct or enum, of its parts.
    pub fn emit_make(&mut self, ty: Ty, variant: u32, parts: ListAt, count: u32) -> Operand {
        let make = Inst::making(ty, variant).unwrap_or_else(|| {
            self.error(Missing::TooManyVariants, self.at);
            Inst::of(Op::Make, ty)
        });
        self.emit_value(Inst { a: parts.0, b: count, ..make })
    }
    pub fn emit_repeat(&mut self, ty: Ty, op: Operand, count: u32) -> Operand {
        self.emit_value(Inst { a: op.bits(), b: count, ..Inst::of(Op::Repeat, ty) })
    }
    pub fn emit_closure(&mut self, ty: Ty, closure: ClosureId) -> Operand {
        self.emit_value(Inst { a: closure.0, ..Inst::of(Op::Closure, ty) })
    }
    /// Which variant is there, a `u32`.
    pub fn emit_variant(&mut self, place: PlaceId) -> Operand {
        let ty = self.sol.ty.int(IntTy::U32);
        self.emit_value(Inst { a: place.0, ..Inst::of(Op::Variant, ty) })
    }
    /// How many elements there are, a `usize`.
    pub fn emit_len(&mut self, place: PlaceId) -> Operand {
        let ty = self.sol.ty.int(IntTy::Usize);
        self.emit_value(Inst { a: place.0, ..Inst::of(Op::Len, ty) })
    }
    pub fn emit_bounds(&mut self, place: PlaceId, index: Operand) {
        let ty = self.sol.ty.int(IntTy::Usize);
        self.emit(Inst { a: place.0, b: index.bits(), ..Inst::of(Op::Bounds, ty) });
    }
    pub fn emit_drop(&mut self, state: DropState, place: PlaceId) -> Option<InstId> {
        let unit = self.sol.ty.plain.unit;
        self.emit(Inst { flags: state as u8, a: place.0, ..Inst::of(Op::Drop, unit) })
    }
    pub fn emit_format(&mut self, ty: Ty, args: ListAt, count: usize, text: Symbol, room: FormatRoom) -> Operand {
        let flags = room as u8;
        let n = self.counted(count as u32, Missing::TooManyArguments);
        self.emit_value(Inst { flags, n, a: args.0, b: text.0, ..Inst::of(Op::Format, ty) })
    }
    pub fn emit_unreachable(&mut self) {
        let never = self.sol.ty.plain.never;
        self.emit(Inst::of(Op::Unreachable, never));
    }
    pub fn emit_nop(&mut self) {
        let unit = self.sol.ty.plain.unit;
        self.emit(Inst::of(Op::Nop, unit));
    }
}
