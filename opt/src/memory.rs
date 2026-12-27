//! Places in the frame become values, if nobody has their address and each part is always read and written as the same thing.
use crate::map::HashMap;
use crate::{
    build::{Builder, Variable},
    entity::Table,
    func::*,
    graph::Graph,
    values::Renamed,
};
use std::collections::{BTreeMap, BTreeSet};

/// What a slot consists of: the parts that somebody reads or writes, by where they begin.
type Parts = BTreeMap<i32, Type>;

/// Where in which slot a place is, as `values::simplify` leaves it.
fn within(f: &Func, p: Place) -> Option<(Slot, i32)> {
    match f.values[p.base].def {
        Def::Pure(Pure::SlotAddress(s, at)) => Some((s, at.checked_add(p.offset)?)),
        _ => None,
    }
}
type Seen = BTreeSet<(i32, Type)>;
/// More parts than these are better copied as a whole.
const PARTS: usize = 8;
/// `l` with more parts, so that each byte of these is in one. `None`: that cannot be, or there would be too many.
fn fill(l: &Seen, at: i32, bytes: u32) -> Option<Seen> {
    let (mut next, end) = (at, at.checked_add_unsigned(bytes)?);
    let mut all = l.clone();
    let inside: Vec<(i32, i32)> = l
        .iter()
        .map(|(a, t)| (*a, *a + t.bytes() as i32))
        .filter(|x| x.1 > at && x.0 < end)
        .collect();
    for (from, to) in inside.into_iter().chain([(end, end)]) {
        if from < next && from < end || to > end {
            return None;
        }
        while next < from {
            let types = [Type::I64, Type::I32, Type::I16, Type::I8];
            let fits = |t: &Type| next % t.bytes() as i32 == 0 && next + t.bytes() as i32 <= from;
            let t = types.into_iter().find(fits)?;
            all.insert((next, t));
            next += t.bytes() as i32;
        }
        next = next.max(to);
        if all.len() > PARTS {
            return None;
        }
    }
    Some(all)
}
/// What is copied has the same parts on both sides; and if one side has to stay in memory, so has the other.
fn same_on_both(found: &mut Table<Slot, Option<Seen>>, copies: &[((Slot, i32), (Slot, i32), u32)]) {
    loop {
        let mut changed = false;
        for &((to, a), (from, b), bytes) in copies {
            for ((x, ax), (y, by)) in [((to, a), (from, b)), ((from, b), (to, a))] {
                let Some(mine) = found[x].clone() else {
                    changed |= found[y].take().is_some();
                    continue;
                };
                let end = ax as i64 + bytes as i64;
                for (at, t) in mine {
                    let (first, last) = (at as i64, at as i64 + t.bytes() as i64);
                    if last <= ax as i64 || first >= end {
                        continue;
                    }
                    if first < ax as i64 || last > end {
                        // Only a piece of it is copied.
                        changed |= found[x].take().is_some();
                        break;
                    }
                    if let Some(theirs) = &mut found[y] {
                        changed |= theirs.insert((at - ax + by, t));
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}
/// The slots whose parts are known, with these.
fn apart(f: &Func, g: &Graph) -> HashMap<Slot, Parts> {
    let mut found: Table<Slot, Option<BTreeSet<(i32, Type)>>> = Table::filled(f.slots.len(), Some(BTreeSet::new()));
    let mut copies = vec![];
    // Those from or to somewhere else.
    let mut outside = vec![];
    let mut seen = Table::filled(f.values.len(), false);
    // Whoever reads an address in another way than to load and store there may do anything with it.
    let mut open: Vec<Value> = vec![];
    for &b in &g.order {
        for s in &f.blocks[b].steps {
            let mut touch = |p: Place, t: Type, open: &mut Vec<Value>| match within(f, p) {
                Some((slot, at)) => {
                    if let Some(l) = &mut found[slot] {
                        l.insert((at, t));
                    }
                }
                None => open.push(p.base),
            };
            match &s.effect {
                Effect::Load(t, p) => touch(*p, *t, &mut open),
                Effect::Store(p, v) => {
                    touch(*p, f.type_of(*v), &mut open);
                    open.push(*v);
                }
                Effect::Copy { to, from, bytes } => match (within(f, *to), within(f, *from)) {
                    (Some(to), Some(from)) => copies.push((to, from, *bytes)),
                    (Some(slot), None) => {
                        outside.push((slot, *bytes));
                        open.push(from.base);
                    }
                    (None, Some(slot)) => {
                        outside.push((slot, *bytes));
                        open.push(to.base);
                    }
                    (None, None) => open.extend([to.base, from.base]),
                },
                e => open.extend(e.operands()),
            }
        }
        open.extend(f.blocks[b].end.operands());
    }
    while let Some(v) = open.pop() {
        if std::mem::replace(&mut seen[v], true) {
            continue;
        }
        if let Def::Pure(p) = f.values[v].def {
            open.extend(p.operands());
            if let Pure::SlotAddress(s, _) = p {
                found[s] = None;
            }
        }
    }
    same_on_both(&mut found, &copies);
    // What goes elsewhere goes with every byte, also with those that nobody here looks at.
    for &((s, at), bytes) in &outside {
        let filled = found[s].as_ref().and_then(|l| fill(l, at, bytes));
        found[s] = filled;
    }
    same_on_both(&mut found, &copies);
    // By that, others may have got parts now, and between them something may be missing again.
    for &((s, at), bytes) in &outside {
        if found[s].as_ref().is_some_and(|l| fill(l, at, bytes).as_ref() != Some(l)) {
            found[s] = None;
        }
    }
    same_on_both(&mut found, &copies);
    let mut parts = HashMap::default();
    for (s, l) in found.iter() {
        let Some(l) = l else { continue };
        let all: Vec<(i32, Type)> = l.iter().copied().collect();
        let whole = all.windows(2).all(|w| w[0].0 as i64 + w[0].1.bytes() as i64 <= w[1].0 as i64);
        let inside = all
            .iter()
            .all(|(at, t)| *at >= 0 && *at as i64 + t.bytes() as i64 <= f.slots[s].bytes as i64);
        if whole && inside {
            parts.insert(s, all.into_iter().collect());
        }
    }
    // One whose parts overlap stays, and so do those that it is copied to or from.
    loop {
        let n = parts.len();
        for ((to, _), (from, _), _) in &copies {
            if !(parts.contains_key(to) && parts.contains_key(from)) {
                parts.remove(to);
                parts.remove(from);
            }
        }
        if parts.len() == n {
            return parts;
        }
    }
}

/// The same body with fewer slots. It wants places as `values::simplify` leaves them, and leaves much for that to do.
pub fn promote(old: &Func) -> Func {
    let g = Graph::of(old);
    let parts = apart(old, &g);
    let mut b = Builder::default();
    let mut names = Renamed::default();
    b.f.slots = old.slots.clone();
    b.f.has_room = old.has_room;
    b.f.promises = old.promises.clone();
    b.f.own = old.own;
    b.f.data = old.data.clone();
    for (s, _) in parts.iter() {
        // The number stays, or addresses of the others would have to be renamed.
        b.f.slots[*s].bytes = 0;
    }
    let mut variables: HashMap<(Slot, i32), Variable> = HashMap::default();
    let mut sorted: Vec<_> = parts.iter().collect();
    sorted.sort_by_key(|x| *x.0);
    for (s, l) in sorted {
        for (at, t) in l {
            variables.insert((*s, *at), b.variable(*t));
        }
    }
    // What a panic may read has to be there when something is called, and has its place for that.
    for s in g.order.iter().flat_map(|o| &old.blocks[*o].steps) {
        if let Effect::Call { seen, .. } = &s.effect {
            seen.iter().for_each(|s| b.f.slots[*s].bytes = old.slots[*s].bytes);
        }
    }
    let place_of: HashMap<Block, Block> = g.order.iter().map(|o| (*o, b.f.block())).collect();
    for &o in &g.order {
        for &p in &old.blocks[o].parameters {
            let n = b.f.parameter(place_of[&o], old.type_of(p));
            names.set(p, n);
        }
    }
    for &o in &g.order {
        let to_block = place_of[&o];
        for s in &old.blocks[o].steps {
            let known = |p: &Place| within(old, *p).filter(|x| parts.contains_key(&x.0));
            match &s.effect {
                Effect::Load(_, p) if known(p).is_some() => {
                    let v = b.read(to_block, variables[&known(p).expect("just seen")]);
                    names.set(s.results[0], v);
                }
                Effect::Store(p, v) if known(p).is_some() => {
                    let v = names.of(old, &mut b.f, *v);
                    b.write(to_block, variables[&known(p).expect("just seen")], v);
                }
                Effect::Copy { to, from, bytes } if known(to).is_some() && known(from).is_none() => {
                    let (x, ax) = known(to).expect("just seen");
                    let from = names.place(old, &mut b.f, *from);
                    for (at, t) in parts[&x].range(ax..ax.saturating_add_unsigned(*bytes)) {
                        let v =
                            b.f.step(to_block, Effect::Load(*t, Place { offset: from.offset + at - ax, ..from }))[0];
                        b.write(to_block, variables[&(x, *at)], v);
                    }
                }
                Effect::Copy { to, from, bytes } if known(to).is_some() => {
                    let ((x, ax), (y, ay)) = (known(to).expect("just seen"), known(from).expect("both or none"));
                    let l: Vec<i32> = parts[&x].range(ax..ax.saturating_add_unsigned(*bytes)).map(|p| *p.0).collect();
                    // All are read before any is written.
                    let read: Vec<Value> = l.iter().map(|at| b.read(to_block, variables[&(y, at - ax + ay)])).collect();
                    for (at, v) in l.iter().zip(read) {
                        b.write(to_block, variables[&(x, *at)], v);
                    }
                }
                // From elsewhere, or to it: part by part.
                Effect::Copy { to, from, bytes } if known(from).is_some() => {
                    let (y, ay) = known(from).expect("just seen");
                    let to = names.place(old, &mut b.f, *to);
                    for (at, _) in parts[&y].range(ay..ay.saturating_add_unsigned(*bytes)) {
                        let v = b.read(to_block, variables[&(y, *at)]);
                        b.f.step(to_block, Effect::Store(Place { offset: to.offset + at - ay, ..to }, v));
                    }
                }
                e => {
                    if let Effect::Call { seen, .. } = e {
                        for s in seen.iter().filter(|s| parts.contains_key(s)) {
                            let base = b.f.pure(Pure::SlotAddress(*s, 0));
                            for at in parts[s].keys() {
                                let v = b.read(to_block, variables[&(*s, *at)]);
                                b.f.step(to_block, Effect::Store(Place { base, offset: *at }, v));
                            }
                        }
                    }
                    let e = names.effect(old, &mut b.f, e);
                    for (&r, n) in s.results.iter().zip(b.f.step(to_block, e)) {
                        names.set(r, n);
                    }
                }
            }
        }
        let mut end = old.blocks[o].end.clone();
        match &mut end {
            End::Branch(v, ..) | End::Switch(v, ..) => *v = names.of(old, &mut b.f, *v),
            End::Return(l) => *l = names.all(old, &mut b.f, l),
            End::Jump(_) | End::Trap(_) | End::Unreachable => {}
        }
        for e in end.edges_mut() {
            e.to = place_of[&e.to];
            e.arguments = names.all(old, &mut b.f, &e.arguments);
        }
        b.f.blocks[to_block].end = end;
    }
    b.finish()
}
