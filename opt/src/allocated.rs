//! Checks an allocation: follows on all ways which values are in which places, and says where one is read that is not there. It
//! shares nothing with the allocator but the moves that this has asked for.
use crate::allocate::*;
use std::collections::{BTreeMap, BTreeSet};

/// The values that a place holds: several, after a move.
type State = BTreeMap<Place, BTreeSet<Virtual>>;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    Register(Register),
    Spill(Spill),
}
fn place(w: Where) -> Place {
    match w {
        Where::Register(r) => Place::Register(r),
        Where::Spill(s) => Place::Spill(s),
    }
}
fn moved(s: &mut State, l: Option<&Vec<Move>>) {
    let l = l.map_or(&[][..], |l| l);
    let read: Vec<_> = l.iter().map(|m| s.get(&place(m.from)).cloned().unwrap_or_default()).collect();
    for (m, v) in l.iter().zip(read) {
        s.insert(place(m.to), v);
    }
}

pub fn check(m: &impl Machine, a: &Allocation) -> Vec<String> {
    let blocks = m.blocks();
    let mut at_start: Vec<Option<State>> = vec![None; blocks.len()];
    at_start[0] = Some(State::new());
    let mut todo = vec![0];
    while let Some(n) = todo.pop() {
        let mut s = at_start[n].clone().expect("somebody comes here");
        block(m, a, n, &mut s, &mut vec![]);
        for &to in &blocks[n].next {
            let mut s = s.clone();
            moved(&mut s, a.between.get(&(n, to)));
            // Only what is there on every way.
            let new = match &at_start[to] {
                None => s,
                Some(old) => {
                    let both = |(p, l): (&Place, &BTreeSet<Virtual>)| Some((*p, l & s.get(p)?));
                    old.iter().filter_map(both).filter(|x| !x.1.is_empty()).collect()
                }
            };
            if at_start[to].as_ref() != Some(&new) {
                at_start[to] = Some(new);
                todo.push(to);
            }
        }
    }
    let mut wrong = vec![];
    // Moves on a way are done where it begins, or where it ends: nobody else may leave there, or come there.
    let ways = |n: usize| blocks.iter().flat_map(|b| &b.next).filter(|to| **to == n).count();
    for (from, to) in a.between.keys() {
        if blocks[*from].next.len() > 1 && ways(*to) > 1 {
            wrong.push(format!("the way from block {from} to {to} has no place for its moves"));
        }
    }
    for (n, s) in at_start.into_iter().enumerate() {
        if let Some(mut s) = s {
            block(m, a, n, &mut s, &mut wrong);
        }
    }
    wrong
}
fn block(m: &impl Machine, a: &Allocation, n: usize, s: &mut State, wrong: &mut Vec<String>) {
    let blocks: &[Span] = m.blocks();
    for i in blocks[n].from..blocks[n].to {
        moved(s, a.before.get(&i));
        moved(s, a.into.get(&i));
        let l = m.operands(i);
        for (k, o) in l.iter().enumerate() {
            let here = a.places[&(i, k)];
            let fits = match o.needs {
                Needs::Any => true,
                Needs::Register => matches!(here, Where::Register(r) if m.registers(m.class(o.value)).contains(&r)),
                Needs::Fixed(r) => here == Where::Register(r),
            };
            if !fits {
                wrong.push(format!("instruction {i} in block {n}: operand {k} may not be in {here:?}"));
            }
            if o.role != Role::Write && !s.get(&place(here)).is_some_and(|l| l.contains(&o.value)) {
                wrong.push(format!("instruction {i} in block {n} reads {:?}, which is not in {here:?}", o.value));
            }
            // What changes one may not change another that is read there.
            let clash =
                |other: &(usize, &Operand)| other.0 != k && other.1.value != o.value && a.places[&(i, other.0)] == here;
            if o.role == Role::Change && l.iter().enumerate().any(|x| clash(&x)) {
                wrong.push(format!("instruction {i} in block {n} changes {here:?}, where something else is"));
            }
        }
        for r in m.lost(i).iter().chain(m.lost_early(i)) {
            s.remove(&Place::Register(*r));
        }
        if let Some((from, to)) = m.moves(i) {
            // Wherever the one is, the other is now, too.
            for l in s.values_mut() {
                l.remove(&to);
                if l.contains(&from) {
                    l.insert(to);
                }
            }
            if a.places[&(i, 0)] != a.places[&(i, 1)] {
                s.insert(place(a.places[&(i, 0)]), BTreeSet::from([from, to]));
            }
            moved(s, a.out_of.get(&i));
            moved(s, a.behind.get(&i));
            continue;
        }
        for (k, o) in l.iter().enumerate().filter(|x| x.1.role != Role::Read) {
            s.values_mut().for_each(|l| {
                l.remove(&o.value);
            });
            s.insert(place(a.places[&(i, k)]), BTreeSet::from([o.value]));
        }
        moved(s, a.out_of.get(&i));
        moved(s, a.behind.get(&i));
    }
}
