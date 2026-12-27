//! Copies that need not be: what is read from a copy is read from where that came from, as long as both are as they were. And what
//! nobody reads any more is not written.
use crate::map::{HashMap, HashSet};
use crate::{
    entity::Table,
    func::*,
    known::{Memory, Root},
    values::simplify_with,
};

/// The `bytes` at `to` are those at `from`.
#[derive(Clone, Copy)]
struct Copied {
    to: Place,
    from: Place,
    bytes: u32,
}
/// More than these are not kept: the oldest go.
const KEPT: usize = 32;
impl Copied {
    /// Where the `bytes` at `p` come from, if this copy has made them.
    fn origin(&self, p: Place, bytes: u32) -> Option<Place> {
        let at = p.offset as i64 - self.to.offset as i64;
        let is_inside = p.base == self.to.base && at >= 0 && at + bytes as i64 <= self.bytes as i64;
        let offset = i32::try_from(self.from.offset as i64 + at).ok()?;
        is_inside.then_some(Place { offset, ..self.from })
    }
}

/// The same body with fewer copies.
pub fn forward(old: &Func) -> Func {
    let mut f = old.clone();
    let m = Memory::of(old);
    let mut at_end: Table<Block, Vec<Copied>> = Table::filled(old.blocks.len(), vec![]);
    let mut idle: HashSet<(Block, usize)> = HashSet::default();
    for &b in &m.graph.order {
        let mut known: Vec<Copied> = m.graph.above(b).map_or(vec![], |above| {
            let mut l = at_end[above].clone();
            if m.graph.before[b][..] != [above] {
                let between = m.between(above, b);
                let is_spoiled =
                    |p: Place, n: u32| between.iter().any(|y| m.writes[*y].iter().any(|w| m.touches(w, p, n)));
                l.retain(|x| !is_spoiled(x.to, x.bytes) && !is_spoiled(x.from, x.bytes));
            }
            l
        });
        for (n, s) in f.blocks[b].steps.iter_mut().enumerate() {
            let find = |p: Place, bytes: u32| known.iter().rev().find_map(|x| x.origin(p, bytes));
            match &mut s.effect {
                Effect::Load(t, p) => {
                    if let Some(from) = find(*p, t.bytes()) {
                        *p = from;
                    }
                }
                Effect::Copy { to, from, bytes } => {
                    if let Some(origin) = find(*from, *bytes) {
                        if origin == *to {
                            // Back to where it came from.
                            idle.insert((b, n));
                            continue;
                        }
                        // Two that have some bytes in common would not be copied right.
                        if !m.meet(*to, *bytes, origin, *bytes) {
                            *from = origin;
                        }
                    }
                }
                _ => {}
            }
            if let Some(w) = m.written(&s.effect) {
                known.retain(|x| !m.touches(&w, x.to, x.bytes) && !m.touches(&w, x.from, x.bytes));
            }
            if let Effect::Copy { to, from, bytes } = s.effect {
                // Only of places that may vanish by it.
                if m.is_own(m.root(to.base)) && !m.meet(to, bytes, from, bytes) {
                    known.push(Copied { to, from, bytes });
                }
            }
            let more = known.len().saturating_sub(KEPT);
            known.drain(..more);
        }
        at_end[b] = known;
    }
    overwritten(&f, &m, &mut idle);
    unread(&f, &m, &mut idle);
    simplify_with(&f, &HashMap::default(), &idle)
}
/// Adds to `idle` what writes to a place that is written again in the same block before anybody can read it. A call may read
/// anything, and may panic; accesses that have to stay as they are (`write_volatile`) are calls.
fn overwritten(f: &Func, m: &Memory, idle: &mut HashSet<(Block, usize)>) {
    for &b in &m.graph.order {
        // What is written further down with nobody reading it before.
        let mut later: Vec<(Place, u32)> = vec![];
        for (n, s) in f.blocks[b].steps.iter().enumerate().rev() {
            if idle.contains(&(b, n)) {
                continue;
            }
            let written = match &s.effect {
                Effect::Store(p, v) => Some((*p, f.type_of(*v).bytes())),
                Effect::Copy { to, bytes, .. } => Some((*to, *bytes)),
                Effect::Load(..) | Effect::Divide(..) => None,
                Effect::Atomic(..) | Effect::Hide(_) | Effect::Call { .. } => {
                    later.clear();
                    None
                }
            };
            if let Some((p, bytes)) = written {
                let (from, to) = (p.offset as i64, p.offset as i64 + bytes as i64);
                let covers = |q: &(Place, u32)| {
                    q.0.base == p.base && q.0.offset as i64 <= from && to <= q.0.offset as i64 + q.1 as i64
                };
                if later.iter().any(covers) {
                    idle.insert((b, n));
                    continue;
                }
                later.push((p, bytes));
                let more = later.len().saturating_sub(KEPT);
                later.drain(..more);
            }
            let read = match &s.effect {
                Effect::Load(t, p) => Some((*p, t.bytes())),
                Effect::Copy { from, bytes, .. } => Some((*from, *bytes)),
                _ => None,
            };
            if let Some((p, bytes)) = read {
                later.retain(|q| !m.meet(p, bytes, q.0, q.1));
            }
        }
    }
}
/// Adds to `idle` what only writes to places in the frame that nobody reads.
fn unread(f: &Func, m: &Memory, idle: &mut HashSet<(Block, usize)>) {
    loop {
        let mut read: Table<Slot, bool> = m.shared.clone();
        let mut look = |p: &Place| {
            if let Root::Slot(s) = m.root(p.base) {
                read[s] = true;
            }
        };
        let mut seen_by_calls = vec![];
        for &b in &m.graph.order {
            for (_, s) in f.blocks[b].steps.iter().enumerate().filter(|(n, _)| !idle.contains(&(b, *n))) {
                match &s.effect {
                    Effect::Load(_, p) | Effect::Copy { from: p, .. } => look(p),
                    Effect::Call { seen, .. } => seen_by_calls.extend(seen),
                    _ => {}
                }
            }
        }
        seen_by_calls.into_iter().for_each(|s: Slot| read[s] = true);
        let before = idle.len();
        for &b in &m.graph.order {
            for (n, s) in f.blocks[b].steps.iter().enumerate() {
                if let Effect::Store(p, _) | Effect::Copy { to: p, .. } = &s.effect {
                    if matches!(m.root(p.base), Root::Slot(s) if !read[s]) {
                        idle.insert((b, n));
                    }
                }
            }
        }
        if idle.len() == before {
            return;
        }
    }
}
