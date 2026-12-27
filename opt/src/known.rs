//! What a load gives, if that is known: it was stored or loaded before, and nobody can have written there since. Then the load goes.
use crate::map::{HashMap, HashSet};
use crate::{
    entity::Table,
    func::*,
    graph::Graph,
    place::first_blocks,
    values::{simplify, simplify_with},
};

/// `value` is in memory at `place`.
#[derive(Clone, Copy, Debug)]
struct Fact {
    place: Place,
    value: Value,
}
/// No result is larger.
const ROOM: u32 = 1 << 30;
/// Does `f` write nothing that was there before it, but its result?
pub fn is_quiet(f: &Func) -> bool {
    let g = Graph::of(f);
    let room = f.blocks[f.entry()].parameters.last().copied().filter(|_| f.has_room);
    let is_ours = |base: Value| {
        let mut todo = vec![base];
        while let Some(v) = todo.pop() {
            match f.values[v].def {
                Def::Pure(Pure::SlotAddress(..)) => return true,
                Def::Pure(Pure::Binary(Binary::Add, a, b)) => todo.extend([a, b]),
                _ if Some(v) == room => return true,
                _ => {}
            }
        }
        false
    };
    // What only comes before a panic nobody finds who goes on behind the call.
    let goes_on = |b: &&Block| !matches!(f.blocks[**b].end, End::Trap(_) | End::Unreachable);
    g.order
        .iter()
        .filter(goes_on)
        .flat_map(|b| &f.blocks[*b].steps)
        .all(|s| match &s.effect {
            Effect::Load(..) | Effect::Divide(..) => true,
            Effect::Store(p, _) | Effect::Copy { to: p, .. } => is_ours(p.base),
            Effect::Call { is_quiet, room, .. } => *is_quiet && room.is_none_or(is_ours),
            Effect::Atomic(..) | Effect::Hide(_) => false,
        })
}
/// More than these are not kept: the oldest go.
const FACTS: usize = 128;

/// What an address leads to.
#[derive(Clone, Copy, PartialEq)]
pub enum Root {
    Slot(Slot),
    Symbol(Symbol),
    /// A parameter of the fn with a promise.
    Parameter(Value),
    Unknown,
}
/// What a step may write.
#[derive(Clone, Copy)]
pub enum Writes {
    At(Place, u32),
    /// Whatever others know the address of.
    Shared,
}
pub struct Memory<'a> {
    f: &'a Func,
    pub graph: Graph,
    /// Slots whose addresses somebody else may know.
    pub shared: Table<Slot, bool>,
    /// The parameters with a promise.
    promises: HashMap<Value, Promise>,
    /// Those of them whose addresses are also somewhere else.
    given_away: HashSet<Value>,
    /// What each block may write.
    pub writes: Table<Block, Vec<Writes>>,
}
impl<'a> Memory<'a> {
    pub fn of(f: &'a Func) -> Self {
        let graph = Graph::of(f);
        let (shared, given_away) = known_elsewhere(f, &graph);
        let mut m = Memory {
            shared,
            given_away,
            promises: promises(f).collect(),
            graph,
            f,
            writes: Table::filled(f.blocks.len(), vec![]),
        };
        for &b in &m.graph.order {
            let l = f.blocks[b].steps.iter().filter_map(|s| m.written(&s.effect)).collect();
            m.writes[b] = l;
        }
        m
    }
    pub fn root(&self, v: Value) -> Root {
        match self.f.values[v].def {
            Def::Pure(Pure::SlotAddress(s, _)) => Root::Slot(s),
            Def::Pure(Pure::SymbolAddress(s, _) | Pure::ThreadAddress(s)) => Root::Symbol(s),
            // An address with something added; which of the two is the address nobody says.
            Def::Pure(Pure::Binary(Binary::Add, a, b)) => match self.root(a) {
                Root::Unknown => self.root(b),
                r => r,
            },
            Def::Parameter(_) if self.promises.contains_key(&v) => Root::Parameter(v),
            _ => Root::Unknown,
        }
    }
    /// The same for `bytes` at `p`: what is promised holds of a part only.
    pub fn root_of(&self, p: Place, bytes: u32) -> Root {
        match self.root(p.base) {
            Root::Parameter(v) => match self.promises[&v] {
                Promise::Fixed(n) => {
                    let is_inside = p.base == v && p.offset >= 0 && p.offset as i64 + bytes as i64 <= n as i64;
                    if n == ALL || is_inside {
                        Root::Parameter(v)
                    } else {
                        Root::Unknown
                    }
                }
                _ => Root::Parameter(v),
            },
            r => r,
        }
    }
    /// Can nobody else write there?
    pub fn is_own(&self, r: Root) -> bool {
        match r {
            Root::Slot(s) => !self.shared[s],
            Root::Parameter(v) => matches!(self.promises[&v], Promise::Fixed(_)) || !self.given_away.contains(&v),
            _ => false,
        }
    }
    /// Can these two have a byte in common?
    pub fn meet(&self, a: Place, a_bytes: u32, b: Place, b_bytes: u32) -> bool {
        if a.base == b.base {
            let (x, y) = (a.offset as i64, b.offset as i64);
            return x < y + b_bytes as i64 && y < x + a_bytes as i64;
        }
        match (self.root_of(a, a_bytes), self.root_of(b, b_bytes)) {
            (Root::Unknown, r) | (r, Root::Unknown) => !self.is_own(r),
            (a, b) => a == b,
        }
    }
    fn spoils(&self, w: &Writes, fact: &Fact) -> bool {
        self.touches(w, fact.place, self.f.type_of(fact.value).bytes())
    }
    /// May that write to one of the `bytes` at `p`?
    pub fn touches(&self, w: &Writes, p: Place, bytes: u32) -> bool {
        match w {
            Writes::At(to, n) => self.meet(*to, *n, p, bytes),
            Writes::Shared => !self.is_own(self.root_of(p, bytes)),
        }
    }
    pub fn written(&self, e: &Effect) -> Option<Writes> {
        match e {
            Effect::Store(p, v) => Some(Writes::At(*p, self.f.type_of(*v).bytes())),
            Effect::Copy { to, bytes, .. } => Some(Writes::At(*to, *bytes)),
            Effect::Load(..) | Effect::Divide(..) => None,
            Effect::Call { is_quiet: true, room, .. } => room.map(|base| Writes::At(Place { base, offset: 0 }, ROOM)),
            Effect::Atomic(..) | Effect::Hide(_) | Effect::Call { .. } => Some(Writes::Shared),
        }
    }
    /// What may be written on any way from the end of `above` to the beginning of `b`, by blocks between them. That is `b` itself,
    /// too, if it is in a loop below `above`.
    pub fn between(&self, above: Block, b: Block) -> Vec<Block> {
        let mut seen = Table::filled(self.f.blocks.len(), false);
        let mut todo = self.graph.before[b].clone();
        let mut l = vec![];
        while let Some(x) = todo.pop() {
            if x != above && !std::mem::replace(&mut seen[x], true) {
                l.push(x);
                todo.extend(&self.graph.before[x]);
            }
        }
        l
    }
}
/// Slots of which an address goes anywhere but into a load, a store or a copy as the place.
pub fn shared(f: &Func, g: &Graph) -> Table<Slot, bool> {
    known_elsewhere(f, g).0
}
fn promises(f: &Func) -> impl Iterator<Item = (Value, Promise)> + '_ {
    let l = f.blocks[f.entry()].parameters.iter().copied().zip(f.promises.iter().copied());
    l.filter(|x| x.1 != Promise::None)
}
/// The slots, and the parameters with a promise, whose addresses go somewhere where one cannot follow them.
fn known_elsewhere(f: &Func, g: &Graph) -> (Table<Slot, bool>, HashSet<Value>) {
    let promised: HashSet<Value> = promises(f).map(|x| x.0).collect();
    let mut given_away = HashSet::default();
    let mut shared = Table::filled(f.slots.len(), false);
    let mut todo: Vec<Value> = vec![];
    // An index that is computed from an address is no place, but whoever does that keeps the address.
    let place = |p: &Place, todo: &mut Vec<Value>| {
        let mut l = vec![p.base];
        while let Some(v) = l.pop() {
            match f.values[v].def {
                Def::Pure(Pure::Binary(Binary::Add, a, b)) => l.extend([a, b]),
                Def::Pure(Pure::SlotAddress(..)) => {}
                Def::Parameter(_) if promised.contains(&v) => {}
                _ => todo.push(v),
            }
        }
    };
    for &b in &g.order {
        for s in &f.blocks[b].steps {
            match &s.effect {
                Effect::Load(_, p) => place(p, &mut todo),
                Effect::Store(p, v) => {
                    place(p, &mut todo);
                    todo.push(*v);
                }
                Effect::Copy { to, from, .. } => {
                    place(to, &mut todo);
                    place(from, &mut todo);
                }
                e => todo.extend(e.operands()),
            }
        }
        todo.extend(f.blocks[b].end.operands());
    }
    let mut seen = Table::filled(f.values.len(), false);
    while let Some(v) = todo.pop() {
        if std::mem::replace(&mut seen[v], true) {
            continue;
        }
        if promised.contains(&v) {
            given_away.insert(v);
        }
        if let Def::Pure(p) = f.values[v].def {
            // Whoever knows that two addresses are the same, or that one is not 0, has none by that.
            if matches!(p, Pure::Compare(..)) {
                continue;
            }
            todo.extend(p.operands());
            if let Pure::SlotAddress(s, _) = p {
                shared[s] = true;
            }
        }
    }
    (shared, given_away)
}

/// If the `bytes` at `p` were put there in several pieces, which all lie side by side somewhere else, too: that place. Read in one go
/// there, they need not be waited for.
fn whole(f: &Func, facts: &[Fact], p: Place, bytes: u32) -> Option<Place> {
    let size = |x: &Fact| f.type_of(x.value).bytes();
    let mut pieces: Vec<(i32, Value)> = vec![];
    let mut at = 0;
    while at < bytes {
        let offset = p.offset.checked_add_unsigned(at)?;
        let is_next = |x: &&Fact| x.place.base == p.base && x.place.offset == offset && size(x) <= bytes - at;
        let x = facts.iter().rev().find(is_next)?;
        pieces.push((at as i32, x.value));
        at += size(x);
    }
    let first = pieces.first().filter(|_| pieces.len() > 1)?.1;
    let is_there = |base: Value, offset: i32, value: Value| {
        facts.iter().any(|x| x.place == Place { base, offset } && x.value == value)
    };
    facts
        .iter()
        .filter(|x| x.value == first && x.place.base != p.base)
        .map(|x| x.place)
        .find(|q| {
            pieces
                .iter()
                .all(|(at, v)| q.offset.checked_add(*at).is_some_and(|o| is_there(q.base, o, *v)))
        })
}
/// A load right at the beginning of a block whose value is known on some of the ways there: the others load it before they come, and
/// the block is given it. In a loop that is one load before it in place of one in each round.
fn passed_on(f: &mut Func, at_end: &Table<Block, Vec<Fact>>, g: &Graph) -> bool {
    let mut changed = false;
    let first = first_blocks(f, g);
    for &b in &g.order {
        if g.before[b].len() < 2 || b == f.entry() {
            continue;
        }
        let mut n = 0;
        while let Some(s) = f.blocks[b].steps.get(n) {
            n += 1;
            let (Effect::Load(t, p), [v]) = (&s.effect, &s.results[..]) else {
                // Until something may write there, or may not go on.
                if matches!(s.effect, Effect::Load(..)) {
                    continue;
                }
                break;
            };
            let (t, p, v) = (*t, *p, *v);
            // All that it needs has to be there before `b` begins.
            if first[p.base] == b || !g.dominates(first[p.base], b) {
                continue;
            }
            let known = |x: Block| {
                at_end[x]
                    .iter()
                    .find(|y| y.place == p && f.type_of(y.value) == t)
                    .map(|y| y.value)
            };
            let ways: Vec<(Block, Option<Value>)> = g.before[b].iter().map(|x| (*x, known(*x))).collect();
            let can_load = |x: Block| matches!(f.blocks[x].end, End::Jump(_));
            let is_good = ways.iter().any(|w| w.1.is_some()) && ways.iter().all(|w| w.1.is_some() || can_load(w.0));
            let mut from: Vec<Block> = ways.iter().map(|w| w.0).collect();
            from.sort();
            from.dedup();
            if !is_good || from.len() != ways.len() {
                continue;
            }
            for (x, known) in ways {
                let given = known.unwrap_or_else(|| f.step(x, Effect::Load(t, p))[0]);
                f.blocks[x]
                    .end
                    .edges_mut()
                    .filter(|e| e.to == b)
                    .for_each(|e| e.arguments.push(given));
            }
            // The value stays the same, and is made in another way.
            f.blocks[b].steps.remove(n - 1);
            n -= 1;
            f.values[v].def = Def::Parameter(b);
            f.blocks[b].parameters.push(v);
            changed = true;
        }
    }
    changed
}
/// The same body without loads of what is known.
pub fn reuse(f: &Func) -> Func {
    let m = Memory::of(f);
    let mut at_end: Table<Block, Vec<Fact>> = Table::filled(f.blocks.len(), vec![]);
    let mut known: HashMap<Value, Value> = HashMap::default();
    // Stores of what is there already.
    let mut idle: HashSet<(Block, usize)> = HashSet::default();
    // Loads that find the same elsewhere.
    let mut elsewhere: Vec<((Block, usize), Place)> = vec![];
    for &b in &m.graph.order {
        let mut facts = match m.graph.above(b) {
            None => vec![],
            Some(above) => {
                let mut l = at_end[above].clone();
                if m.graph.before[b][..] != [above] {
                    let between = m.between(above, b);
                    l.retain(|x| !between.iter().any(|y| m.writes[*y].iter().any(|w| m.spoils(w, x))));
                }
                l
            }
        };
        for (n, s) in f.blocks[b].steps.iter().enumerate() {
            if let Effect::Store(p, v) = &s.effect {
                if facts.iter().any(|x| x.place == *p && x.value == *v) {
                    idle.insert((b, n));
                    continue;
                }
            }
            // What is copied is known in the new place, too.
            let mut copied = vec![];
            if let Effect::Copy { to, from, bytes } = &s.effect {
                for x in facts.iter().filter(|x| x.place.base == from.base) {
                    let at = x.place.offset as i64 - from.offset as i64;
                    if at >= 0 && at + f.type_of(x.value).bytes() as i64 <= *bytes as i64 {
                        let place = Place { base: to.base, offset: to.offset + at as i32 };
                        copied.push(Fact { place, value: x.value });
                    }
                }
            }
            if let Some(w) = m.written(&s.effect) {
                facts.retain(|x| !m.spoils(&w, x));
            }
            facts.extend(copied);
            match &s.effect {
                Effect::Store(p, v) => facts.push(Fact { place: *p, value: *v }),
                Effect::Load(t, p) => {
                    let v = s.results[0];
                    match facts.iter().find(|x| x.place == *p && f.type_of(x.value) == *t) {
                        Some(x) => {
                            known.insert(v, x.value);
                        }
                        None => {
                            if let Some(place) = whole(f, &facts, *p, t.bytes()) {
                                elsewhere.push(((b, n), place));
                            }
                            facts.push(Fact { place: *p, value: v });
                        }
                    }
                }
                _ => {}
            }
            let more = facts.len().saturating_sub(FACTS);
            facts.drain(..more);
        }
        at_end[b] = facts;
    }
    if !elsewhere.is_empty() {
        let mut new = f.clone();
        for ((b, n), place) in elsewhere {
            if let Effect::Load(_, p) = &mut new.blocks[b].steps[n].effect {
                *p = place;
            }
        }
        return simplify_with(&new, &known, &idle);
    }
    if !known.is_empty() || !idle.is_empty() {
        return simplify_with(f, &known, &idle);
    }
    let mut new = f.clone();
    if passed_on(&mut new, &at_end, &m.graph) {
        simplify(&new)
    } else {
        new
    }
}
