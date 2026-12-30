//! Which variables of a constant's body may have something to drop when they are dropped, by the ways that lead there:
//! after `x = None` there is nothing, whatever the type is. rustc: `check_consts/resolver.rs` with `NeedsDrop`.
use derust_body::code::{chain_of, BinOp, Borrow, Code, Const, ConstIx, FnCode, Inst, LocalId, Op, Operand, View};
use derust_body::items::ConstId;
use derust_body::types::Ty;

pub struct Held<'a> {
    pub code: &'a Code,
    pub f: &'a FnCode,
    pub has_own_drop: &'a dyn Fn(Ty) -> bool,
    /// May a value of this type have something to drop at all?
    pub may_type_drop: &'a dyn Fn(Ty) -> bool,
    /// Has the value of this constant something to drop?
    pub constant_drops: &'a dyn Fn(ConstId) -> bool,
}
/// By local: what is known here.
type State = Vec<Known>;
#[derive(Clone, Copy, Default, PartialEq)]
struct Known {
    /// It may have something to drop.
    drops: bool,
    /// Somebody may have a `&mut` to it: then even a move leaves something there, for all that rustc knows. It knows
    /// that only to the end of a basic block: behind a call, a check or a branch it has forgotten it.
    is_lent: bool,
}

/// Is it the last of a basic block of rustc?
fn ends_block(inst: &Inst) -> bool {
    match inst.op {
        Op::Call | Op::Drop | Op::Bounds | Op::Jump | Op::Unless | Op::Switch | Op::Exit | Op::Un => true,
        // The others can't fail.
        Op::Bin => matches!(
            BinOp::of_byte(inst.flags),
            Some(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Shl | BinOp::Shr)
        ),
        _ => false,
    }
}

impl Held<'_> {
    /// Each with the instruction that drops it.
    pub fn dropped(&self) -> Vec<(LocalId, u32)> {
        let run: Vec<u32> = match &self.f.order[..] {
            [] => (0..self.f.insts.len() as u32).collect(),
            ranges => ranges.iter().flat_map(|(from, to)| *from..*to).collect(),
        };
        let mut place_of = vec![0; self.f.insts.len()];
        for (n, inst) in run.iter().enumerate() {
            place_of[*inst as usize] = n;
        }
        let mut begins = vec![false; run.len() + 1];
        for label in &self.f.labels {
            begins[place_of[label.at as usize]] = true
        }
        // Parameters may have anything, all others nothing before they are written.
        let mut first = vec![Known::default(); self.code.locals.len()];
        first[..self.f.params as usize].fill(Known { drops: true, is_lent: false });
        let mut before: Vec<Option<State>> = vec![None; run.len() + 1];
        before[0] = Some(first);
        let mut waits = vec![0];
        while let Some(n) = waits.pop() {
            let Some(&number) = run.get(n) else { continue };
            let inst = &self.f.insts[number as usize];
            let mut state = before[n].clone().expect("it is reached");
            self.step(inst, &mut state);
            let labels: Vec<u32> = match inst.op {
                Op::Jump => vec![inst.a],
                Op::Unless | Op::Exit => vec![inst.b],
                Op::Switch => self.code.cases[inst.b as usize..][..inst.n as usize]
                    .iter()
                    .map(|case| case.1 .0)
                    .collect(),
                _ => vec![],
            };
            let is_end = ends_block(inst);
            let next = labels.iter().map(|label| place_of[self.f.labels[*label as usize].at as usize]);
            let goes_on = !matches!(inst.op, Op::Jump | Op::Exit | Op::Return | Op::Unreachable);
            for to in next.chain(goes_on.then_some(n + 1)) {
                if is_end || begins[to] {
                    state.iter_mut().for_each(|known| known.is_lent = false)
                }
                match &mut before[to] {
                    Some(there) => {
                        let mut is_more = false;
                        for (old, new) in there.iter_mut().zip(&state) {
                            let both = Known { drops: old.drops || new.drops, is_lent: old.is_lent || new.is_lent };
                            is_more |= *old != both;
                            *old = both;
                        }
                        if is_more {
                            waits.push(to)
                        }
                    }
                    none => {
                        *none = Some(state.clone());
                        waits.push(to)
                    }
                }
            }
        }
        let mut dropped = vec![];
        for (n, number) in run.iter().enumerate() {
            if let Some(state) = &before[n] {
                self.drops_at(&self.f.insts[*number as usize], |local| {
                    if state[local.index()].drops {
                        dropped.push((local, *number))
                    }
                });
            }
        }
        dropped
    }
    /// The whole variables that an instruction drops. For rustc one that is gone is still dropped, unless it knows that
    /// nothing was left there.
    fn drops_at(&self, inst: &Inst, mut drops: impl FnMut(LocalId)) {
        let mut one = |place: derust_body::code::PlaceId| {
            let place = self.code.places[place.index()];
            if place.len == 0 {
                drops(place.local)
            }
        };
        let (mut next, count) = match inst.op {
            Op::Drop => return one(derust_body::code::PlaceId(inst.a)),
            Op::Return => (chain_of(inst.b), usize::MAX),
            Op::Exit => (chain_of(inst.a), inst.n as usize),
            _ => return,
        };
        for _ in 0..count {
            let Some(id) = next else { return };
            let node = self.f.drops[id.index()];
            one(node.place);
            next = node.next;
        }
    }
    fn step(&self, inst: &Inst, state: &mut State) {
        let to = match inst.op {
            Op::Store => Some(self.code.places[inst.a as usize]),
            Op::Join => Some(self.code.places[self.code.joins[inst.a as usize].place.index()]),
            _ => None,
        };
        let has = to.is_some() && self.may_drop(Operand::of_bits(inst.b), state);
        self.code.each_operand(inst, |operand| {
            let View::Move(place) = operand.view() else { return };
            let place = self.code.places[place.index()];
            let known = &mut state[place.local.index()];
            if place.len == 0 && !known.is_lent {
                known.drops = false
            }
        });
        if let Some(to) = to {
            let old = &mut state[to.local.index()];
            old.drops = has || (to.len > 0 || old.is_lent) && old.drops;
        }
        let is_mut = matches!(Borrow::of_byte(inst.flags), Some(Borrow::Mut | Borrow::TwoPhase | Borrow::RawMut));
        match inst.op {
            Op::Drop => self.drops_at(inst, |local| state[local.index()].drops = false),
            // Whoever has it may put anything there.
            Op::Borrow if is_mut => {
                state[self.code.places[inst.a as usize].local.index()] = Known { drops: true, is_lent: true }
            }
            _ => {}
        }
    }
    fn may_drop(&self, value: Operand, state: &State) -> bool {
        match value.view() {
            View::Const(at) => self.constant_may_drop(at),
            View::Copy(_) => false,
            View::Move(place) => state[self.code.places[place.index()].local.index()].drops,
            View::Value(_) => {
                let Some(inst) = value.inst() else { return false };
                let inst = self.f.insts[inst.index()];
                let operand = Operand::of_bits(inst.a);
                match inst.op {
                    Op::Make if !(self.has_own_drop)(inst.ty) => {
                        let parts = &self.code.lists[inst.a as usize..][..inst.b as usize];
                        // What was moved in before is gone by now: then the type of the part tells.
                        parts.iter().any(|part| match part.view() {
                            View::Move(place) => {
                                let place = self.code.places[place.index()];
                                place.len > 0 || (self.may_type_drop)(self.code.locals[place.local.index()].ty)
                            }
                            _ => self.may_drop(*part, state),
                        })
                    }
                    Op::Use | Op::Coerce | Op::Repeat if !matches!(operand.view(), View::Move(_)) => {
                        self.may_drop(operand, state)
                    }
                    _ => (self.may_type_drop)(inst.ty),
                }
            }
        }
    }
    fn constant_may_drop(&self, at: ConstIx) -> bool {
        let (ty, value) = &self.code.consts[at.index()];
        match value {
            Const::Tree { parts, .. } => {
                (self.has_own_drop)(*ty) || parts.iter().any(|part| self.constant_may_drop(*part))
            }
            Const::Empty => (self.has_own_drop)(*ty),
            Const::Item(id, _) => (self.constant_drops)(*id),
            Const::Int(_) | Const::Float(_) | Const::Str(_) | Const::Ref(_) => false,
            _ => true,
        }
    }
}
