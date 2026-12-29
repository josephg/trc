//! Which variables of a constant's body may have something to drop when they are dropped, by the ways that lead there:
//! after `x = None` there is nothing, whatever the type is. rustc: `check_consts/resolver.rs` with `NeedsDrop`.
use derust_body::code::{chain_of, Borrow, Code, Const, ConstIx, DropState, FnCode, Inst, LocalId, Op, Operand, View};
use derust_body::items::ConstId;
use derust_body::types::Ty;

pub struct Held<'a> {
    pub code: &'a Code,
    pub f: &'a FnCode,
    pub has_own_drop: &'a dyn Fn(Ty) -> bool,
    /// Has the value of this constant something to drop?
    pub constant_drops: &'a dyn Fn(ConstId) -> bool,
}
/// By local: may it have something to drop here?
type State = Vec<bool>;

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
        // Parameters may have anything, all others nothing before they are written.
        let mut first = vec![false; self.code.locals.len()];
        first[..self.f.params as usize].fill(true);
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
                Op::Switch => self.code.cases[inst.b as usize..][..inst.n as usize].iter().map(|case| case.1 .0).collect(),
                _ => vec![],
            };
            let next = labels.iter().map(|label| place_of[self.f.labels[*label as usize].at as usize]);
            let goes_on = !matches!(inst.op, Op::Jump | Op::Exit | Op::Return | Op::Unreachable);
            for to in next.chain(goes_on.then_some(n + 1)) {
                match &mut before[to] {
                    Some(there) => {
                        let mut is_more = false;
                        for (old, new) in there.iter_mut().zip(&state) {
                            is_more |= *new && !*old;
                            *old |= *new;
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
                    if state[local.index()] {
                        dropped.push((local, *number))
                    }
                });
            }
        }
        dropped
    }
    /// The whole variables that an instruction drops. Those that surely are gone are left out.
    fn drops_at(&self, inst: &Inst, mut drops: impl FnMut(LocalId)) {
        let mut one = |place: derust_body::code::PlaceId, is_gone: bool| {
            let place = self.code.places[place.index()];
            if place.len == 0 && !is_gone {
                drops(place.local)
            }
        };
        let (mut next, count) = match inst.op {
            Op::Drop => return one(derust_body::code::PlaceId(inst.a), inst.flags == DropState::Empty as u8),
            Op::Return => (chain_of(inst.b), usize::MAX),
            Op::Exit => (chain_of(inst.a), inst.n as usize),
            _ => return,
        };
        for _ in 0..count {
            let Some(id) = next else { return };
            let node = self.f.drops[id.index()];
            one(node.place, node.state == DropState::Empty);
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
            if place.len == 0 {
                state[place.local.index()] = false
            }
        });
        if let Some(to) = to {
            let old = &mut state[to.local.index()];
            *old = has || to.len > 0 && *old;
        }
        let is_mut = matches!(Borrow::of_byte(inst.flags), Some(Borrow::Mut | Borrow::TwoPhase | Borrow::RawMut));
        match inst.op {
            Op::Drop => self.drops_at(inst, |local| state[local.index()] = false),
            // Whoever has it may put anything there.
            Op::Borrow if is_mut => state[self.code.places[inst.a as usize].local.index()] = true,
            _ => {}
        }
    }
    fn may_drop(&self, value: Operand, state: &State) -> bool {
        match value.view() {
            View::Const(at) => self.constant_may_drop(at),
            View::Copy(_) => false,
            View::Move(place) => state[self.code.places[place.index()].local.index()],
            View::Value(_) => {
                let Some(inst) = value.inst() else { return false };
                let inst = self.f.insts[inst.index()];
                let operand = Operand::of_bits(inst.a);
                match inst.op {
                    Op::Make if !(self.has_own_drop)(inst.ty) => {
                        let parts = &self.code.lists[inst.a as usize..][..inst.b as usize];
                        // What was moved in before is gone by now: then the type of the part tells.
                        parts.iter().any(|part| match part.view() {
                            View::Move(_) => true,
                            _ => self.may_drop(*part, state),
                        })
                    }
                    Op::Use | Op::Coerce | Op::Repeat if !matches!(operand.view(), View::Move(_)) => {
                        self.may_drop(operand, state)
                    }
                    _ => true,
                }
            }
        }
    }
    fn constant_may_drop(&self, at: ConstIx) -> bool {
        let (ty, value) = &self.code.consts[at.index()];
        match value {
            Const::Tree { parts, .. } => (self.has_own_drop)(*ty) || parts.iter().any(|part| self.constant_may_drop(*part)),
            Const::Empty => (self.has_own_drop)(*ty),
            Const::Item(id, _) => (self.constant_drops)(*id),
            Const::Int(_) | Const::Float(_) | Const::Str(_) | Const::Ref(_) => false,
            _ => true,
        }
    }
}
