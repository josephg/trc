//! Loops: those that run a few times are written out, and others ask at the end whether they go on.
use crate::map::{HashMap, HashSet};
use crate::{
    copy::Copier,
    entity::Key,
    func::*,
    graph::{Graph, Loop},
    interp,
    values::simplify,
};

/// A loop is written out if it runs at most so many times, and is at most so large then.
const TIMES: usize = 16;
const LARGE: usize = 220;
/// So much of the beginning of a loop may be there twice.
const HEAD: usize = 8;

/// How many steps and values it is.
fn size(f: &Func, l: &Loop) -> usize {
    let mut seen = HashSet::default();
    let mut todo: Vec<Value> = vec![];
    let mut n = 0;
    let made_inside = |v: Value| match f.values[v].def {
        Def::Parameter(b) | Def::Result(b) => l.inside[b],
        Def::Pure(_) => true,
    };
    for (b, _) in l.inside.iter().filter(|x| *x.1) {
        n += 1 + f.blocks[b].steps.len();
        todo.extend(f.blocks[b].steps.iter().flat_map(|s| s.effect.operands()));
        todo.extend(f.blocks[b].end.operands());
    }
    while let Some(v) = todo.pop() {
        if let Def::Pure(p) = f.values[v].def {
            if seen.insert(v) && p.operands().any(made_inside) {
                n += !matches!(p, Pure::Convert(..)) as usize;
                todo.extend(p.operands());
            }
        }
    }
    n
}
/// `v`, if it follows from what is known of some values alone. `names` gets what is found out, `None` if it does not follow.
fn known(f: &Func, v: Value, frame: u64, names: &mut HashMap<Value, Option<u64>>) -> Option<u64> {
    if let Some(&n) = names.get(&v) {
        return n;
    }
    let n = follows(f, v, frame, names);
    names.insert(v, n);
    n
}
fn follows(f: &Func, v: Value, frame: u64, names: &mut HashMap<Value, Option<u64>>) -> Option<u64> {
    let Def::Pure(p) = f.values[v].def else { return None };
    match p {
        Pure::Const(_, n) if !f.type_of(v).is_vector() => Some(n),
        Pure::Select(q, a, b) => known(f, if known(f, q, frame, names)? != 0 { a } else { b }, frame, names),
        Pure::SlotAddress(s, at) => Some((frame * (s.index() as u64 + 1)).wrapping_add(at as i64 as u64)),
        Pure::Const(..) | Pure::SymbolAddress(..) | Pure::ThreadAddress(_) | Pure::Vector(..) => None,
        Pure::Convert(Convert::Low | Convert::Widen, ..) => None,
        _ => {
            let l: Vec<u64> = p.operands().map(|o| known(f, o, frame, names)).collect::<Option<_>>()?;
            Some(interp::compute(&p, f.type_of(p.operands().next()?), &l))
        }
    }
}
/// How often the loop goes back, if that is a small number and the same always.
fn times(f: &Func, g: &Graph, l: &Loop) -> Option<usize> {
    // Places in the frame lie anywhere. What is so for two ways to lie, does not depend on it.
    let one = times_if(f, g, l, 0x7000_0000_1010)?;
    (times_if(f, g, l, 0x1_2345_6787)? == one).then_some(one)
}
/// The same if slot `n` lies at `frame` times `n + 1`.
fn times_if(f: &Func, g: &Graph, l: &Loop, frame: u64) -> Option<usize> {
    let (backs, before): (Vec<Block>, Vec<Block>) = g.before[l.head].iter().partition(|b| l.inside[**b]);
    let ([back], [from]) = (&backs[..], &before[..]) else {
        return None;
    };
    let passed = |b: Block| {
        let mut e = f.blocks[b].end.edges().filter(|e| e.to == l.head);
        e.next().filter(|_| e.next().is_none()).map(|e| &e.arguments)
    };
    let (start, next) = (passed(*from)?, passed(*back)?);
    let parameters = &f.blocks[l.head].parameters;
    // Those that ask in each round whether it ends.
    let asks = |b: &Block| match &f.blocks[*b].end {
        End::Branch(c, yes, no) if l.inside[yes.to] != l.inside[no.to] && g.dominates(*b, *back) => {
            Some((*c, l.inside[no.to]))
        }
        _ => None,
    };
    let ends: Vec<(Value, bool)> = g.order.iter().filter(|b| l.inside[**b]).filter_map(asks).collect();
    // The parameters in one round, and what follows from them.
    let given = |l: &[Value], names: &mut HashMap<Value, Option<u64>>| -> HashMap<Value, Option<u64>> {
        parameters
            .iter()
            .zip(l)
            .map(|(p, v)| (*p, known(f, *v, frame, names)))
            .collect()
    };
    let mut names = given(start, &mut HashMap::default());
    for n in 0..=TIMES {
        // One that is not known may end it earlier; that stays in each copy.
        if ends
            .iter()
            .any(|(c, out_if)| known(f, *c, frame, &mut names).is_some_and(|c| (c != 0) == *out_if))
        {
            return Some(n);
        }
        names = given(next, &mut names);
        if names.values().all(|n| n.is_none()) {
            return None;
        }
    }
    None
}

/// The first loop that gains by it, changed.
fn change(f: &Func) -> Option<Func> {
    let g = Graph::of(f);
    let loops = g.loops();
    let is_inner = |l: &Loop| loops.iter().all(|o| o.head == l.head || !l.inside[o.head]);
    for l in loops.iter().rev().filter(|l| is_inner(l)) {
        if let Some(n) = times(f, &g, l).filter(|n| (n + 1) * size(f, l) <= LARGE) {
            return Some(written_out(f, &g, l, n));
        }
    }
    loops.iter().rev().filter(|l| is_inner(l)).find_map(|l| asks_last(f, &g, l))
}
fn written_out(f: &Func, g: &Graph, l: &Loop, times: usize) -> Func {
    let mut c = Copier::new(f, g, l.inside.clone());
    let inside: Vec<Block> = g.order.iter().copied().filter(|b| l.inside[*b]).collect();
    let copies: Vec<HashMap<Block, Block>> =
        (0..=times).map(|_| inside.iter().map(|b| (*b, c.block())).collect()).collect();
    // Nobody goes back for one time more.
    let nowhere = c.block();
    c.rest(|_, to| copies[0][&to]);
    for (n, copy) in copies.iter().enumerate() {
        for &b in &inside {
            c.write(b, copy[&b], &|_, to| {
                if to != l.head {
                    copy[&to]
                } else {
                    copies.get(n + 1).map_or(nowhere, |next| next[&to])
                }
            });
        }
    }
    simplify(&c.finish())
}
/// A loop that asks at its beginning whether it goes on: once before it, and then at the end of each round.
fn asks_last(f: &Func, g: &Graph, l: &Loop) -> Option<Func> {
    let End::Branch(_, yes, no) = &f.blocks[l.head].end else {
        return None;
    };
    let backs: Vec<Block> = g.before[l.head].iter().copied().filter(|b| l.inside[*b]).collect();
    let is_last = |b: &Block| matches!(&f.blocks[*b].end, End::Branch(..)) || *b == l.head;
    if l.inside[yes.to] == l.inside[no.to] || backs.iter().any(is_last) {
        return None;
    }
    // Nothing is done behind the question: then it is the end of the round that it stands at.
    let is_empty = |b: &Block| f.blocks[*b].steps.is_empty() && matches!(f.blocks[*b].end, End::Jump(_));
    if l.inside.iter().filter(|x| *x.1).all(|(b, _)| b == l.head || is_empty(&b)) {
        return None;
    }
    let steps = &f.blocks[l.head].steps;
    let is_short = steps.len() <= HEAD && steps.iter().all(|s| matches!(s.effect, Effect::Load(..)));
    // Whoever goes on goes there, and from nowhere else.
    let on = if l.inside[yes.to] { yes.to } else { no.to };
    if !is_short || on == l.head || g.before[on].len() != 1 {
        return None;
    }
    let mut c = Copier::new(f, g, l.inside.clone());
    let inside: Vec<Block> = g.order.iter().copied().filter(|b| l.inside[*b]).collect();
    let copy: HashMap<Block, Block> = inside.iter().map(|b| (*b, c.block())).collect();
    let first = c.block();
    c.rest(|_, _| first);
    c.write(l.head, first, &|_, to| copy[&to]);
    for &b in &inside {
        c.write(b, copy[&b], &|_, to| copy[&to]);
    }
    Some(simplify(&c.finish()))
}
/// Changes loops until none gains by it any more.
pub fn shape(f: &Func) -> Func {
    let mut f = f.clone();
    let mut left = 2 * Graph::of(&f).loops().len();
    while left > 0 {
        left -= 1;
        match change(&f) {
            Some(new) => f = new,
            None => break,
        }
    }
    f
}
