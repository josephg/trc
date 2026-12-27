//! Places in the frame that are one: if all that is done with one is to put something together there, which is then copied into another
//! that nobody has used until then, it is put together where it is to be. From here on two slots may lie in the same place, so no stage
//! that asks what a store may change comes behind this one.
use crate::{entity::Table, func::*, graph::Graph};
use std::collections::HashSet;

/// What a step does with a slot, the bytes from one offset to another, or if this is `None`, whatever it likes from then on.
struct Touch {
    slot: Slot,
    at: (Block, usize),
    bytes: Option<(i64, i64)>,
    /// It only gets the address to write a result there.
    is_room: bool,
}
struct Slots<'a> {
    f: &'a Func,
    graph: Graph,
    touches: Vec<Touch>,
}
/// Which slots go into which, and at what offset.
pub fn unite(mut f: Func) -> Func {
    loop {
        let s = Slots::of(&f);
        let Some((copy, slot, into, at)) = s.first() else {
            return f;
        };
        let (b, n) = copy;
        f.blocks[b].steps.remove(n);
        f.slots[slot].lies = Some((into, at as u32));
    }
}
impl<'a> Slots<'a> {
    /// The slot that `s` lies in now, and where.
    fn home(f: &Func, s: Slot) -> (Slot, i64) {
        let (mut s, mut at) = (s, 0);
        while let Some((into, more)) = f.slots[s].lies {
            (s, at) = (into, at + more as i64);
        }
        (s, at)
    }
    fn of(f: &'a Func) -> Self {
        let graph = Graph::of(f);
        let mut touches = vec![];
        for &b in &graph.order {
            for (n, s) in f.blocks[b].steps.iter().enumerate() {
                let at = (b, n);
                let place = |p: &Place, bytes: u32, touches: &mut Vec<Touch>| {
                    match f.values[p.base].def {
                        Def::Pure(Pure::SlotAddress(s, o)) => {
                            let (slot, more) = Self::home(f, s);
                            let from = o as i64 + p.offset as i64 + more;
                            let bytes = Some((from, from + bytes as i64));
                            touches.push(Touch { slot, at, bytes, is_room: false });
                        }
                        // Somewhere in it.
                        _ => Self::all_in(f, p.base, at, touches),
                    }
                };
                match &s.effect {
                    Effect::Load(t, p) | Effect::Atomic(t, p, _) => place(p, t.bytes(), &mut touches),
                    Effect::Store(p, v) => {
                        place(p, f.type_of(*v).bytes(), &mut touches);
                        Self::all_in(f, *v, at, &mut touches);
                    }
                    Effect::Copy { to, from, bytes } => {
                        place(to, *bytes, &mut touches);
                        place(from, *bytes, &mut touches);
                    }
                    Effect::Call { room, seen, .. } => {
                        let is_slot = |v: Value| match f.values[v].def {
                            Def::Pure(Pure::SlotAddress(s, _)) => Some(s),
                            _ => None,
                        };
                        for v in s.effect.operands() {
                            if Some(v) == *room && is_slot(v).is_some() {
                                let slot = Self::home(f, is_slot(v).expect("just asked")).0;
                                touches.push(Touch { slot, at, bytes: None, is_room: true });
                            } else {
                                Self::all_in(f, v, at, &mut touches);
                            }
                        }
                        for s in seen {
                            let (slot, more) = Self::home(f, *s);
                            let bytes = Some((more, more + f.slots[*s].bytes as i64));
                            touches.push(Touch { slot, at, bytes, is_room: false });
                        }
                    }
                    e => e.operands().into_iter().for_each(|v| Self::all_in(f, v, at, &mut touches)),
                }
            }
            let end = f.blocks[b].steps.len();
            f.blocks[b]
                .end
                .operands()
                .into_iter()
                .for_each(|v| Self::all_in(f, v, (b, end), &mut touches));
        }
        Slots { f, graph, touches }
    }
    /// Somebody gets an address that `v` is made of.
    fn all_in(f: &Func, v: Value, at: (Block, usize), touches: &mut Vec<Touch>) {
        let mut seen = HashSet::new();
        let mut todo = vec![v];
        while let Some(v) = todo.pop() {
            if !seen.insert(v) {
                continue;
            }
            if let Def::Pure(p) = f.values[v].def {
                todo.extend(p.operands());
                if let Pure::SlotAddress(s, _) = p {
                    let slot = Self::home(f, s).0;
                    touches.push(Touch { slot, at, bytes: None, is_room: false });
                }
            }
        }
    }
    /// A copy that can go: where it is, the slot that it reads, that into which this goes, and where there.
    fn first(&self) -> Option<((Block, usize), Slot, Slot, i64)> {
        for &b in &self.graph.order {
            for (n, s) in self.f.blocks[b].steps.iter().enumerate() {
                let Effect::Copy { to, from, bytes } = s.effect else {
                    continue;
                };
                let slot = |p: Place| match self.f.values[p.base].def {
                    Def::Pure(Pure::SlotAddress(s, o)) => {
                        let (s, more) = Self::home(self.f, s);
                        Some((s, o as i64 + p.offset as i64 + more))
                    }
                    _ => None,
                };
                let (Some((a, from)), Some((c, to))) = (slot(from), slot(to)) else {
                    continue;
                };
                let (own, other) = (self.f.slots[a], self.f.slots[c]);
                let fits = from == 0
                    && bytes == own.bytes
                    && a != c
                    && to >= 0
                    && to + bytes as i64 <= other.bytes as i64
                    && own.align <= other.align
                    && to % own.align.max(1) as i64 == 0;
                if fits && self.can_be_one((b, n), a, c, (to, to + bytes as i64)) {
                    return Some(((b, n), a, c, to));
                }
            }
        }
        None
    }
    /// Can `a`, all of which is copied to those bytes of `c` at `copy`, have been there from the beginning?
    fn can_be_one(&self, copy: (Block, usize), a: Slot, c: Slot, there: (i64, i64)) -> bool {
        let of = |s: Slot| self.touches.iter().filter(move |t| t.slot == s && t.at != copy);
        if of(a).any(|t| t.bytes.is_none() && !t.is_room) {
            return false;
        }
        let steps = |b: Block| self.f.blocks[b].steps.len() + 1;
        // From which step on what is put together may be there already.
        let mut from: Table<Block, usize> = Table::filled(self.f.blocks.len(), usize::MAX);
        let mut todo: Vec<Block> = vec![];
        let mark = |from: &mut Table<Block, usize>, todo: &mut Vec<Block>, b: Block, n: usize| {
            if n < from[b] {
                // Behind the copy it is no more.
                if !(b == copy.0 && n <= copy.1) && from[b] == usize::MAX {
                    todo.push(b);
                }
                from[b] = n;
            }
        };
        of(a).for_each(|t| mark(&mut from, &mut todo, t.at.0, t.at.1));
        while let Some(b) = todo.pop() {
            for e in self.f.blocks[b].end.edges() {
                mark(&mut from, &mut todo, e.to, 0);
            }
        }
        // And from where one gets to the copy.
        let mut reaches = Table::filled(self.f.blocks.len(), false);
        let mut todo = self.graph.before[copy.0].clone();
        while let Some(b) = todo.pop() {
            if b != copy.0 && !std::mem::replace(&mut reaches[b], true) {
                todo.extend(&self.graph.before[b]);
            }
        }
        let is_between = |(b, n): (Block, usize)| {
            let is_before = if b == copy.0 { n < copy.1 } else { reaches[b] };
            is_before && from[b] <= n
        };
        // All that is done with `a` is done on the way there. If the copy is in a loop, its own block may lie behind it as well.
        if !of(a).all(|t| is_between(t.at)) {
            return false;
        }
        // From the first touch until the copy nobody touches those bytes of the other one, nor calls somebody who has its address. That
        // goes for the ways that never come to the copy, too: there the other one still has what it had.
        let is_open = |(b, n): (Block, usize)| from[b] <= n && (b != copy.0 || n < copy.1);
        let escapes: Vec<(Block, usize)> = of(c).filter(|t| t.bytes.is_none()).map(|t| t.at).collect();
        let after = |at: (Block, usize)| {
            let mut seen = Table::filled(self.f.blocks.len(), false);
            let mut todo: Vec<Block> = self.f.blocks[at.0].end.edges().map(|e| e.to).collect();
            while let Some(b) = todo.pop() {
                if !std::mem::replace(&mut seen[b], true) {
                    todo.extend(self.f.blocks[b].end.edges().map(|e| e.to));
                }
            }
            seen
        };
        let known: Vec<((Block, usize), Table<Block, bool>)> = escapes.into_iter().map(|e| (e, after(e))).collect();
        let is_known = |(b, n): (Block, usize)| known.iter().any(|(e, l)| l[b] || e.0 == b && e.1 < n);
        for &b in &self.graph.order {
            for n in (0..steps(b)).filter(|n| is_open((b, *n))) {
                let is_touched = of(c)
                    .filter(|t| t.at == (b, n))
                    .any(|t| t.bytes.is_none_or(|(x, y)| x < there.1 && there.0 < y));
                let calls = self.f.blocks[b].steps.get(n).is_some_and(|s| {
                    matches!(s.effect, Effect::Call { .. } | Effect::Atomic(..) | Effect::Hide(_))
                        || matches!(&s.effect, Effect::Load(_, p) | Effect::Store(p, _) if self.is_unknown(p.base))
                        || matches!(&s.effect, Effect::Copy { to, from, .. } if self.is_unknown(to.base) || self.is_unknown(from.base))
                });
                if is_touched || calls && is_known((b, n)) {
                    return false;
                }
            }
        }
        true
    }
    /// May this address lead anywhere?
    fn is_unknown(&self, v: Value) -> bool {
        !matches!(self.f.values[v].def, Def::Pure(Pure::SlotAddress(..) | Pure::SymbolAddress(..)))
    }
}
