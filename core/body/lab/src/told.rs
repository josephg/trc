//! Is what a body tells of scopes (`derust_body::told`) whole? It is followed along all ways through the code: each
//! scope ends as it began, a jump leaves scopes and enters none, and a local lives wherever it is used.

use derust_body::code::*;
use derust_body::told::{LiveScope, Tell};
use derust_body::types::{kind, TyKind};
use derust_traits::terms::Terms;
use std::collections::{HashMap, HashSet};

/// What holds at one moment: the scopes that are open, and for each local that lives on all ways here, its scope.
#[derive(Clone, PartialEq)]
struct State {
    scopes: Vec<LiveScope>,
    lives: HashMap<LocalId, LiveScope>,
}

impl State {
    /// What is left of it where only these scopes are open.
    fn left_for(&self, scopes: &[LiveScope]) -> State {
        let lives = self.lives.iter().filter(|(_, scope)| scopes.contains(scope));
        State {
            scopes: scopes.to_vec(),
            lives: lives.map(|(local, scope)| (*local, *scope)).collect(),
        }
    }
}

/// The places that an instruction reads, borrows or drops, or writes a part of. A whole variable may be written before
/// it begins to live.
fn places_of(code: &Code, inst: &Inst) -> Vec<PlaceId> {
    let of_operand = |bits: u32| match Operand::of_bits(bits) {
        op if op == Operand::NOTHING => None,
        op => match op.view() {
            View::Copy(place) | View::Move(place) => Some(place),
            View::Value(_) | View::Const(_) => None,
        },
    };
    let of_list = |from: u32, count: u32| {
        let list = &code.lists[from as usize..][..count as usize];
        list.iter().filter_map(|op| of_operand(op.bits())).collect()
    };
    let written = |place: PlaceId| (code.places[place.index()].len > 0).then_some(place);
    let Inst { op, n, a, b, .. } = *inst;
    match op {
        Op::Nop | Op::Unreachable | Op::Jump | Op::Exit | Op::Closure => Vec::new(),
        Op::Use | Op::Un | Op::Cast | Op::Coerce | Op::Repeat | Op::Return | Op::Yield | Op::Unless | Op::Switch => {
            of_operand(a).into_iter().collect()
        }
        Op::Bin => of_operand(a).into_iter().chain(of_operand(b)).collect(),
        // It may have begun on one of the ways only.
        Op::Drop if inst.flags == DropState::Flag as u8 => Vec::new(),
        Op::Borrow | Op::Variant | Op::Len | Op::Drop => vec![PlaceId(a)],
        Op::Bounds => std::iter::once(PlaceId(a)).chain(of_operand(b)).collect(),
        Op::Store => written(PlaceId(a)).into_iter().chain(of_operand(b)).collect(),
        Op::Join => of_operand(b).into_iter().collect(),
        Op::Make => of_list(a, b),
        Op::Call | Op::Format => of_list(a, n.into()),
    }
}

/// What is wrong with one function, first in the order of the code.
fn fault(terms: &Terms, code: &Code, id: usize) -> Option<String> {
    let f = &code.fns[id];
    let whole = [(0, f.insts.len() as u32)];
    let order = if f.order.is_empty() { &whole[..] } else { &f.order[..] };
    let insts: Vec<u32> = order.iter().flat_map(|(from, to)| *from..*to).collect();
    // The scopes that are open at each label, by the order of the text alone.
    let mut open: Vec<LiveScope> = Vec::new();
    let mut at_label: HashMap<LabelId, Vec<LiveScope>> = HashMap::new();
    for (_, tell) in &f.told {
        match tell {
            Tell::Open(scope) => open.push(*scope),
            Tell::Close(scope) if open.pop() != Some(*scope) => return Some(format!("{scope:?} ends within another")),
            Tell::Label(label) => drop(at_label.insert(*label, open.clone())),
            _ => {}
        }
    }
    if let Some((n, _)) = f.told.iter().find(|(n, _)| *n as usize > insts.len()) {
        return Some(format!("told at {n} of {}", insts.len()));
    }
    let mut reached: HashMap<LabelId, State> = HashMap::new();
    let taken: HashSet<PlaceId> = f
        .told
        .iter()
        .filter_map(|(_, tell)| {
            if let Tell::Taken(place) = tell {
                Some(*place)
            } else {
                None
            }
        })
        .collect();
    loop {
        let before = reached.clone();
        let mut now = Some(State { scopes: Vec::new(), lives: HashMap::new() });
        let mut told = f.told.iter().peekable();
        for n in 0..=insts.len() {
            while let Some((_, tell)) = told.next_if(|(at, _)| *at as usize == n) {
                match tell {
                    Tell::Label(label) => {
                        // From above, nothing ends here by itself.
                        now = match (now.take(), reached.get(label)) {
                            (Some(now), Some(there)) => {
                                let mut now = now;
                                now.lives.retain(|local, _| there.lives.contains_key(local));
                                Some(now)
                            }
                            (now, there) => now.or(there.cloned()),
                        };
                        if let Some(now) = &now {
                            reached.insert(*label, now.clone());
                        }
                    }
                    tell => {
                        let Some(now) = &mut now else { continue };
                        match tell {
                            Tell::Open(scope) => now.scopes.push(*scope),
                            Tell::Close(scope) => {
                                now.scopes.pop();
                                if let Some((local, _)) = now.lives.iter().find(|(_, of)| *of == scope) {
                                    return Some(format!("{local:?} lives on behind {scope:?}, at {n}"));
                                }
                            }
                            Tell::Begin(local, scope) if !now.scopes.contains(scope) => {
                                return Some(format!("{local:?} begins in {scope:?}, which is not open, at {n}"))
                            }
                            Tell::Begin(local, scope) => drop(now.lives.insert(*local, *scope)),
                            Tell::End(local) => drop(now.lives.remove(local)),
                            Tell::Taken(place) => {
                                let local = code.places[place.index()].local;
                                if code.locals[local.index()].owner.index() == id && !now.lives.contains_key(&local) {
                                    return Some(format!("{local:?} is taken and does not live, at {n}"));
                                }
                            }
                            Tell::Look(place, _) if code.locals[place.local.index()].owner.index() != id => {}
                            Tell::Look(place, _) | Tell::Mention(place) | Tell::Read(place) => {
                                if !now.lives.contains_key(&place.local) {
                                    return Some(format!("{:?} is looked at and does not live, at {n}", place.local));
                                }
                            }
                            Tell::Typed(..)
                            | Tell::Valued(..)
                            | Tell::ValuedAt(..)
                            | Tell::Stated(_)
                            | Tell::Result(_)
                            | Tell::Named(..) => {}
                            Tell::Label(_) => unreachable!("handled above"),
                        }
                    }
                }
            }
            let (Some(state), Some(at)) = (&now, insts.get(n)) else {
                continue;
            };
            let inst = &f.insts[*at as usize];
            for place in places_of(code, inst) {
                let local = code.places[place.index()].local;
                let is_own = code.locals[local.index()].owner.index() == id;
                if is_own && !taken.contains(&place) && !state.lives.contains_key(&local) {
                    return Some(format!("{local:?} is used by {inst:?} and does not live, at {n}"));
                }
            }
            let cases = &code.cases[..];
            let labels: Vec<LabelId> = match inst.op {
                Op::Jump => vec![LabelId(inst.a)],
                Op::Unless | Op::Exit => vec![LabelId(inst.b)],
                Op::Switch => cases[inst.b as usize..][..inst.n as usize].iter().map(|case| case.1).collect(),
                _ => Vec::new(),
            };
            for label in labels {
                let Some(scopes) = at_label.get(&label) else {
                    return Some(format!("nobody says where {label:?} is"));
                };
                if !state.scopes.starts_with(scopes) {
                    return Some(format!("a jump to {label:?} enters a scope, at {n}"));
                }
                let mut state = state.left_for(scopes);
                if let Some(there) = reached.get(&label) {
                    state.lives.retain(|local, _| there.lives.contains_key(local))
                }
                reached.insert(label, state);
            }
            // Nor does a call come back that gives a `!`.
            let is_never = kind(terms, inst.ty) == TyKind::Never;
            if matches!(inst.op, Op::Jump | Op::Exit | Op::Return | Op::Yield | Op::Unreachable) || is_never {
                now = None
            }
        }
        if before == reached {
            return None;
        }
    }
}

/// The first fault in what is told of a body.
pub fn fault_of(terms: &Terms, code: &Code) -> Option<String> {
    let is_open = |inst: &&Inst| inst.ty.is_local();
    if let Some(inst) = code.fns.iter().flat_map(|f| &f.insts).find(is_open) {
        return Some(format!("a type is still open: {inst:?}"));
    }
    let of_one = |id: usize| {
        let fault = fault(terms, code, id)?;
        // With what stands there: enough to see it without running this once more.
        let f = &code.fns[id];
        Some(format!("{fault}\n{:?}\n{:?}\n{:?}", f.told, f.insts, f.labels))
    };
    (0..code.fns.len()).find_map(of_one)
}
