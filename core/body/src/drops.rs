//! The chains of drops. While a function is read, it is only noted what happens to the values that a scope drops
//! (`What`). When all types and captures are known, one walk follows these events in the order in which they run.
//!  The rule: at each point where a panic may start, a drop itself included, the chain names exactly the values that
//! exist then, in rustc's order, with their state at that point. A value that is being dropped is not in it; one that
//! waits to be stored where the old value is dropped is, as if it were there already (`FnCode::replacement`). What a
//! `return` or a block gives back is in no chain: rustc 1.101 loses it, too, if a drop on the way out panics
//! (`due_returns` and `due_block_value` in `lab/small/programs.rs`).
//!
//! Nodes are never changed: another state is another node, and equal ones are shared.

use crate::check::Check;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::paths::{PathId, Paths};
use crate::problem::Missing;
use crate::solve::Tri;
use rustc_hash::FxHashMap;

/// A piece of a list that runs at `at`, though it stands at `from..to`.
#[derive(Clone, Copy)]
pub struct Piece {
    pub at: u32,
    pub from: u32,
    pub to: u32,
}

/// Where something else goes on than what stands there. Those of one place come in this order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    LeavesOut,
    PutsIn,
}

/// Position, what happens there, where the piece begins, and its number.
type Mark = (u32, Turn, u32, usize);

/// Ranges in the order in which they run. Empty: as they stand.
pub fn in_order(len: u32, pieces: &[Piece]) -> Vec<(u32, u32)> {
    if pieces.is_empty() {
        return Vec::new();
    }
    let mut marks: Vec<Mark> = Vec::new();
    for (i, &Piece { at, from, to }) in pieces.iter().enumerate() {
        // Without events of its own, or with none between, it makes no difference.
        if at == from || from == to {
            continue;
        }
        marks.push((at, Turn::PutsIn, from, i));
        marks.push((from, Turn::LeavesOut, from, i));
    }
    marks.sort();
    let mut out = Vec::new();
    run((0, len), None, pieces, &marks, &mut out);
    out
}
fn run((from, to): (u32, u32), own: Option<usize>, pieces: &[Piece], marks: &[Mark], out: &mut Vec<(u32, u32)>) {
    let push = |a: u32, b: u32, out: &mut Vec<(u32, u32)>| {
        if a < b {
            out.push((a, b))
        }
    };
    let mut now = from;
    let mut i = marks.partition_point(|m| m.0 < from);
    while let Some(&(pos, turn, _, n)) = marks.get(i) {
        if pos >= to {
            break;
        }
        i += 1;
        if own == Some(n) || pos < now {
            continue;
        }
        push(now, pos, out);
        now = pos;
        let piece = pieces[n];
        match turn {
            Turn::PutsIn => run((piece.from, piece.to), Some(n), pieces, marks, out),
            Turn::LeavesOut => {
                now = piece.to;
                i = marks.partition_point(|m| m.0 < now);
            }
        }
    }
    push(now, to, out);
}

/// Whether the value of a path is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum There {
    Yes,
    No,
    /// The ways that met here do not agree: a flag at run time tells.
    Maybe,
}

/// A path, and what is or was known of it.
type Change = (PathId, There);

/// Something that is dropped when its scope ends.
#[derive(Clone, Copy)]
struct Entry {
    path: PathId,
    root: PathId,
    depth: u32,
    /// Where the chain begins that has this and all below it, and how many nodes it has.
    head: Option<DropId>,
    count: u32,
}

#[derive(Default, Clone)]
struct LabelState {
    /// How long `Walk::log` was when the state that counts for it began.
    log: usize,
    is_loop: bool,
    reached: bool,
    /// What the ways that came there have changed since.
    diff: Vec<Change>,
    /// Of its scope: what was scheduled there last, and how deep it is.
    top: Option<PathId>,
    depth: u32,
}

/// If something changes far down in a chain, all nodes above it are made anew. A function in which that is done more
/// than so often for each event, and a few times more, is walked again: what has changed deeper than `DEEP` then has
/// one node for all states, with a flag. So nodes and time stay in line with the length of the function.
const REMADE: usize = 8;
const DEEP: usize = 16;
/// So often a function is walked with what its loops have told. After that, everything that changes is unknown where a
/// loop begins, which settles it.
const ROUNDS: u32 = 4;

/// What the walk keeps from function to function is only memory.
#[derive(Default)]
pub struct Walk {
    /// By path.
    there: Vec<There>,
    /// What was changed, with the state before.
    log: Vec<Change>,
    /// What scopes will drop, the outermost first, and how many of them have a `head` that still holds.
    stack: Vec<Entry>,
    valid: usize,
    /// By root: the lowest place in the stack where it stands, if it does; and whether it ever did.
    stands: Vec<Option<u32>>,
    entered: Vec<bool>,
    labels: Vec<LabelState>,
    /// By path: the last comparison that has met it.
    stamps: Vec<u32>,
    stamp: u32,
    nodes: FxHashMap<(Option<DropId>, PlaceId, u8), DropId>,
    unwind: Vec<(u32, Option<DropId>)>,
    /// What an earlier round has told: what the end of a loop knows otherwise than its start, and what changes at all.
    loops: FxHashMap<LabelId, Vec<PathId>>,
    changing: Vec<PathId>,
    /// By root: it has one node for all states; and whether it should have, as this round has found.
    deep: Vec<bool>,
    found_deep: Vec<bool>,
    /// How many nodes may still be made anew in this round.
    budget: usize,
    round: u32,
    /// There has to be one more round, so no chains are made in this one any more.
    again: bool,
}

/// One function that is walked.
struct Run<'a> {
    walk: &'a mut Walk,
    paths: &'a mut Paths,
    code: &'a mut FnCode,
    places: &'a mut Vec<Place>,
    projs: &'a mut Vec<Proj>,
    too_many: bool,
}

/// What a function takes from those around it and gives to those within.
struct Captures {
    /// Of a closure that can be called only once: what it has taken and has to drop, in order.
    own: Vec<PathId>,
    /// By closure that is made here, in the order of the text: what it takes.
    given: Vec<Vec<PathId>>,
}

impl Walk {
    /// Ready for another function.
    fn begin(&mut self, paths: usize) {
        self.loops.clear();
        self.changing.clear();
        self.deep.clear();
        self.deep.resize(paths, false);
        self.found_deep.clear();
        self.found_deep.resize(paths, false);
        self.round = 0;
    }
    /// Ready for one more round, with so many labels and events.
    fn next_round(&mut self, labels: usize, events: usize) {
        let paths = self.deep.len();
        self.there.clear();
        self.there.resize(paths, There::No);
        self.stands.clear();
        self.stands.resize(paths, None);
        self.entered.clear();
        self.entered.resize(paths, false);
        self.stamps.resize(paths, 0);
        self.log.clear();
        self.stack.clear();
        self.valid = 0;
        self.labels.clear();
        self.labels.resize(labels, LabelState::default());
        self.nodes.clear();
        self.unwind.clear();
        if self.budget == 0 && self.round > 0 {
            self.deep.clone_from(&self.found_deep)
        }
        // The last rounds have to come to an end.
        self.budget = if self.round > ROUNDS + 2 {
            usize::MAX
        } else {
            REMADE * events + 256
        };
        self.again = false;
        self.round += 1;
    }
    /// How many of the stack are still there at the label.
    fn staying(&self, label: LabelId) -> usize {
        let LabelState { top, depth, .. } = self.labels[label.index()];
        let outer = self.stack.partition_point(|entry| entry.depth < depth);
        let Some(top) = top else { return outer };
        let stands = |entry: &Entry| entry.path == top;
        match self.stands[top.index()].map(|at| at as usize) {
            Some(at) if self.stack.get(at).is_some_and(stands) => at + 1,
            _ => self.stack.iter().rposition(stands).map_or(outer, |at| at + 1),
        }
    }
    /// What stands from `at` on has moved.
    fn stand(&mut self, at: usize) {
        for (i, entry) in self.stack.iter().enumerate().skip(at).rev() {
            // Two captures of one variable may be there: what counts is the lower one.
            let lowest = self.stands[entry.root.index()].filter(|low| (*low as usize) < at);
            self.stands[entry.root.index()] = lowest.or(Some(i as u32))
        }
        self.valid = self.valid.min(at)
    }
}

impl Run<'_> {
    fn set_one(&mut self, path: PathId, there: There) {
        let known = &mut self.walk.there[path.index()];
        let before = *known;
        *known = there;
        if before != there {
            self.walk.log.push((path, before));
            self.changed(path)
        }
    }
    fn set(&mut self, path: PathId, there: There) {
        self.set_one(path, there);
        let mut child = self.paths.first_child(path);
        while let Some(now) = child {
            self.set(now, there);
            child = self.paths.next_child(now)
        }
    }
    /// The same for what it is a part of: a value is gone when all that it had to drop is gone, field by field, and it
    /// is there again when one of them is.
    fn set_with_outer(&mut self, mut path: PathId, there: There) {
        self.set(path, there);
        while let Some(parent) = self.paths[path].parent {
            let known = self.walk.there[parent.index()];
            let there = &self.walk.there;
            match there[path.index()] {
                There::No if self.paths.is_last(path, |path| there[path.index()] == There::No) => {
                    self.set_one(parent, There::No)
                }
                There::Yes if known == There::No => self.set_one(parent, There::Yes),
                _ => return,
            }
            path = parent
        }
    }
    /// Chains that have it are to be made anew.
    fn changed(&mut self, path: PathId) {
        let root = self.paths.root(path);
        let Some(at) = self.walk.stands[root.index()].filter(|_| !self.walk.deep[root.index()]) else {
            return;
        };
        let at = at as usize;
        if self.walk.stack.len() - at > DEEP {
            self.walk.found_deep[root.index()] = true
        }
        self.walk.valid = self.walk.valid.min(at)
    }

    // What is scheduled.

    fn enter(&mut self, path: PathId, depth: u32) {
        // Operands that wait are scheduled again above what comes later.
        self.leave(path);
        let root = self.paths.root(path);
        self.walk.entered[root.index()] = true;
        let at = self.walk.stack.partition_point(|entry| entry.depth <= depth);
        self.walk.stack.insert(at, Entry { path, root, depth, head: None, count: 0 });
        self.walk.stand(at);
    }
    fn leave(&mut self, path: PathId) {
        let root = self.paths.root(path);
        if self.walk.stands[root.index()].is_none() {
            return;
        }
        if let Some(at) = self.walk.stack.iter().rposition(|entry| entry.path == path) {
            self.walk.stack.remove(at);
            self.walk.stands[root.index()] = None;
            self.walk.stand(at);
            // Of a closure's captures, others of the same variable may be there.
            if let Some(other) = self.walk.stack[..at].iter().position(|entry| at < DEEP && entry.root == root) {
                self.walk.stands[root.index()] = Some(other as u32)
            }
        }
    }

    // Chains.

    /// The chain of all that is there now. `Err`: too many had to be made for that.
    fn head(&mut self) -> Result<Option<DropId>, ()> {
        let count = self.walk.stack.len() - self.walk.valid;
        self.walk.budget = self.walk.budget.saturating_sub(count);
        if self.walk.budget == 0 {
            return Err(());
        }
        let mut below = self.below(self.walk.valid);
        for i in self.walk.valid..self.walk.stack.len() {
            let Entry { path, root, .. } = self.walk.stack[i];
            let (state, parts) = if self.walk.deep[root.index()] {
                (DropState::Flag, (0, 0))
            } else {
                self.state(path)
            };
            if state != DropState::Empty {
                let place = self.place(path);
                below = (Some(self.node(DropNode { next: below.0, place, state, parts })), below.1 + 1)
            }
            (self.walk.stack[i].head, self.walk.stack[i].count) = below;
        }
        self.walk.valid = self.walk.stack.len();
        Ok(below.0)
    }
    /// The chain of the lowest `len` in the stack, and how many nodes it has.
    fn below(&self, len: usize) -> (Option<DropId>, u32) {
        let last = len.checked_sub(1).map(|i| self.walk.stack[i]);
        last.map_or((None, 0), |entry| (entry.head, entry.count))
    }
    fn node(&mut self, node: DropNode) -> DropId {
        let key = (node.next, node.place, node.state as u8);
        let shared = node.state != DropState::Parts;
        if shared && let Some(id) = self.walk.nodes.get(&key) {
            return *id;
        }
        let id = DropId::new(self.code.drops.len());
        self.code.drops.push(node);
        if shared {
            self.walk.nodes.insert(key, id);
        }
        id
    }
    /// What is known of a value now, and the range of its parts in `FnCode::parts`.
    fn state(&mut self, path: PathId) -> (DropState, (u32, u32)) {
        let from = self.code.parts.len();
        let there = self.walk.there[path.index()];
        let state = match there {
            There::Maybe => DropState::Flag,
            There::No => DropState::Empty,
            There::Yes if !self.parts_of(path) => DropState::Flag,
            There::Yes if self.code.parts.len() == from => DropState::Full,
            There::Yes => DropState::Parts,
        };
        if state != DropState::Parts {
            self.code.parts.truncate(from);
            return (state, (0, 0));
        }
        (state, (from as u32, self.code.parts.len() as u32))
    }
    /// The outermost parts that are gone or may be. `false`: they cannot be named, as they are of an enum or array.
    fn parts_of(&mut self, path: PathId) -> bool {
        let mut next = self.paths.first_child(path);
        while let Some(child) = next {
            next = self.paths.next_child(child);
            let there = self.walk.there[child.index()];
            let state = match there {
                There::Yes if self.parts_of(child) => continue,
                There::Yes => return false,
                There::No => DropState::Empty,
                There::Maybe => DropState::Flag,
            };
            if self.paths[child].coarse {
                return false;
            }
            let place = self.place(child);
            self.code.parts.push(Part { place, state });
        }
        true
    }
    fn place(&mut self, path: PathId) -> PlaceId {
        if let Some(place) = self.paths[path].place {
            return place;
        }
        let from = self.projs.len();
        let mut now = path;
        while let Some(parent) = self.paths[now].parent {
            self.projs.push(self.paths[now].key);
            now = parent;
        }
        self.projs[from..].reverse();
        let len = (self.projs.len() - from) as u32;
        let from = if len == 0 { 0 } else { from as u32 };
        self.places.push(Place { local: self.paths[path].local, from, len });
        *self.paths[path].place.insert(PlaceId::new(self.places.len() - 1))
    }

    /// This instruction may panic, or leaves.
    fn look(&mut self, inst: InstId) {
        if self.walk.again {
            return;
        }
        let Ok(head) = self.head() else {
            self.walk.again = true;
            return;
        };
        let slot = &mut self.code.insts[inst.index()];
        match slot.op {
            Op::Return => slot.b = chain_bits(head),
            Op::Exit => {
                let staying = self.walk.staying(LabelId(slot.b));
                let count = self.below(self.walk.stack.len()).1 - self.below(staying).1;
                let slot = &mut self.code.insts[inst.index()];
                slot.a = chain_bits(head);
                slot.n = u16::try_from(count).unwrap_or(u16::MAX);
                self.too_many |= count > u16::MAX.into()
            }
            _ => self.walk.unwind.push((inst.index() as u32, head)),
        }
    }
    fn drop(&mut self, path: PathId, inst: InstId, stored: bool) {
        let (state, (from, to)) = self.state(path);
        // BACK: every instruction that drops gets its state when all that comes before it is known.
        let slot = &mut self.code.insts[inst.index()];
        (slot.flags, slot.n, slot.b) = (state as u8, (to - from) as u16, from);
        self.set_with_outer(path, if stored { There::Yes } else { There::No });
        self.look(inst)
    }

    // Labels.

    /// What is different from when the state of the label began, among what is still there at the label.
    fn diff(&mut self, label: LabelId) -> Vec<Change> {
        let from = self.walk.labels[label.index()].log.min(self.walk.log.len());
        if from == self.walk.log.len() {
            return Vec::new();
        }
        let staying = self.walk.staying(label) as u32;
        self.walk.stamp += 1;
        let mut out = Vec::new();
        for i in from..self.walk.log.len() {
            let (path, before) = self.walk.log[i];
            let stamp = &mut self.walk.stamps[path.index()];
            if *stamp == self.walk.stamp {
                continue;
            }
            *stamp = self.walk.stamp;
            let there = self.walk.there[path.index()];
            let root = self.paths.root(path).index();
            // What was scheduled later is gone where the label is. A variable of a function around this one, or a
            // place that no scope drops, is there everywhere.
            if there != before && (!self.walk.entered[root] || self.walk.stands[root].is_some_and(|at| at < staying)) {
                // What a loop does not know at its start may be known at its end.
                if !(self.walk.labels[label.index()].is_loop && before == There::Maybe) {
                    out.push((path, there))
                }
            }
        }
        out
    }
    /// One more way leads to a label.
    fn edge(&mut self, label: LabelId) {
        let new = self.diff(label);
        let state = &mut self.walk.labels[label.index()];
        if state.is_loop {
            if !new.is_empty() {
                self.walk.again = true;
                let known = self.walk.loops.entry(label).or_default();
                known.extend(new.iter().map(|(path, _)| *path))
            }
            return;
        }
        if !state.reached {
            (state.reached, state.diff) = (true, new);
            return;
        }
        // What only one of the ways has changed is on the other as it was before.
        let mut old = std::mem::take(&mut state.diff);
        let told: FxHashMap<PathId, There> = new.iter().copied().collect();
        self.walk.stamp += 1;
        for (path, there) in &mut old {
            self.walk.stamps[path.index()] = self.walk.stamp;
            if told.get(path) != Some(there) {
                *there = There::Maybe
            }
        }
        let only_new = new.iter().filter(|(path, _)| self.walk.stamps[path.index()] != self.walk.stamp);
        old.extend(only_new.map(|(path, _)| (*path, There::Maybe)));
        self.walk.labels[label.index()].diff = old;
    }
    /// The state that counts for a label begins.
    fn open(&mut self, label: LabelId, depth: u32) {
        let below = self.walk.stack.partition_point(|entry| entry.depth <= depth);
        let top = below.checked_sub(1).map(|i| self.walk.stack[i]);
        let top = top.filter(|entry| entry.depth == depth).map(|entry| entry.path);
        self.walk.labels[label.index()] = LabelState { log: self.walk.log.len(), top, depth, ..LabelState::default() };
    }
    fn open_loop(&mut self, label: LabelId, depth: u32) {
        let unknown = if self.walk.round > ROUNDS {
            self.walk.changing.clone()
        } else {
            self.walk.loops.get(&label).cloned().unwrap_or_default()
        };
        for path in unknown {
            self.set_one(path, There::Maybe)
        }
        self.open(label, depth);
        self.walk.labels[label.index()].is_loop = true
    }
    /// The label is here: from now on the state is the one of the ways that lead to it.
    fn put(&mut self, label: LabelId) {
        let LabelState { log, reached, diff, .. } = std::mem::take(&mut self.walk.labels[label.index()]);
        while self.walk.log.len() > log
            && let Some((path, before)) = self.walk.log.pop()
        {
            self.walk.there[path.index()] = before;
            self.changed(path)
        }
        if reached {
            for (path, there) in diff {
                self.set_one(path, there)
            }
        }
    }

    fn event(&mut self, what: What, given: &[PathId], is_once: impl Fn(ClosureId) -> bool) {
        match what {
            What::Full(path) => self.set_with_outer(path, There::Yes),
            What::Empty(path) => self.set_with_outer(path, There::No),
            What::Look(inst) => self.look(inst),
            What::Drop { path, inst, stored } => self.drop(path, inst, stored),
            What::Enter { path, depth } => self.enter(path, depth),
            What::Leave(path) => self.leave(path),
            What::Told(_) => {}
            What::Capture(_) => {
                for path in given {
                    self.set_with_outer(*path, There::No)
                }
            }
            What::Call(path, closure) => {
                if is_once(closure) {
                    self.set(path, There::No)
                }
            }
            What::Open { label, depth } => self.open(label, depth),
            What::Like { label, like } => {
                let LabelState { log, top, depth, .. } = self.walk.labels[like.index()];
                self.walk.labels[label.index()] = LabelState { log, top, depth, ..LabelState::default() }
            }
            What::Loop { label, depth } => self.open_loop(label, depth),
            What::Edge(label) => self.edge(label),
            What::Place { label, from_above } => {
                if from_above {
                    self.edge(label)
                }
                self.put(label)
            }
        }
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// Makes the chains of all functions, and says what is known of each value that is dropped.
    pub fn settle_drops(&mut self) {
        // One for all functions of the body, as each path is of one of them.
        let mut walk = std::mem::take(&mut self.s.walk);
        for id in 0..self.s.done.len() {
            let Some(mut done) = self.s.done[id].take() else {
                continue;
            };
            let captures = self.captures_of(id, &mut done);
            let is_told = |event: &What| matches!(event, What::Enter { .. } | What::Drop { .. });
            if !captures.own.is_empty() || done.events.iter().any(is_told) {
                walk.begin(self.s.paths.len());
                while self.walk_events(&mut walk, &mut done, &captures) {}
                settle_exits(&mut done.code);
                settle_unwind(&mut walk.unwind, &mut done.code.unwind);
            }
            self.s.done[id] = Some(done);
        }
        self.s.walk = walk;
    }

    /// The paths of all captures have to be there before the walk, as it needs all paths.
    fn captures_of(&mut self, id: usize, done: &mut FnCx) -> Captures {
        let is_once = id > 0 && self.sol.s.closures[id].kind == Some(ClosureKind::FnOnce);
        if !is_once && !done.events.iter().any(|event| matches!(event, What::Capture(_))) {
            return Captures { own: Vec::new(), given: Vec::new() };
        }
        // Paths are looked up as from within the function.
        let mut f = self.s.new_fn(ClosureId::new(id));
        f.outer_paths = std::mem::take(&mut done.outer_paths);
        let before = std::mem::replace(&mut self.s.f, f);
        self.s.give_back(before);
        let own = if is_once {
            self.dropped_captures(&done.code.captures.clone())
        } else {
            Vec::new()
        };
        let mut given = Vec::new();
        for event in &done.events {
            let What::Capture(closure) = event else { continue };
            let captures = match self.s.done.get(closure.index()) {
                Some(Some(closure)) => closure.code.captures.clone(),
                _ => Vec::new(),
            };
            given.push(self.dropped_captures(&captures))
        }
        done.outer_paths = std::mem::take(&mut self.s.f.outer_paths);
        Captures { own, given }
    }
    /// What is captured by value and has something to drop. The rest is never gone for a scope.
    fn dropped_captures(&mut self, captures: &[Capture]) -> Vec<PathId> {
        let mut paths = Vec::new();
        for capture in captures.iter().filter(|c| c.by == By::Move) {
            let Place { local, from, len } = self.s.out.places[capture.place.index()];
            let mut ty = self.s.out.locals[local.index()].ty;
            for i in from..from + len {
                let proj = self.s.out.projs[i as usize];
                ty = self.proj_ty(ty, proj)
            }
            if self.sol.drops(ty) != Tri::No {
                paths.extend(self.path_of(Pl { from, len, ..Pl::of(local) }))
            }
        }
        paths
    }

    /// One round. `true`: it has told something that has to be known from the start.
    fn walk_events(&mut self, walk: &mut Walk, done: &mut FnCx, captures: &Captures) -> bool {
        walk.next_round(done.code.labels.len(), done.events.len() - done.telling.list.len());
        done.code.drops.clear();
        done.code.parts.clear();
        let closures = &self.sol.s.closures;
        let is_once = |id: ClosureId| closures[id.index()].kind == Some(ClosureKind::FnOnce);
        let mut run = Run {
            walk,
            paths: &mut self.s.paths,
            code: &mut done.code,
            places: &mut self.s.out.places,
            projs: &mut self.s.out.projs,
            too_many: false,
        };
        // What a closure captures is there when it is called.
        for &(_, root) in &done.outer_paths {
            run.set(root, There::Yes)
        }
        for path in captures.own.iter().rev() {
            run.enter(*path, 0)
        }
        run.walk.log.clear();
        let pieces: Vec<Piece> = done.moved.iter().map(|m| m.events).collect();
        let mut order = in_order(done.events.len() as u32, &pieces);
        if order.is_empty() {
            order.push((0, done.events.len() as u32))
        }
        // The captures are found in the order of the text.
        let places = done.events.iter().zip(0..);
        let made: Vec<u32> = if captures.given.is_empty() {
            Vec::new()
        } else {
            places
                .filter(|(event, _)| matches!(event, What::Capture(_)))
                .map(|(_, i)| i)
                .collect()
        };
        let last_round = run.walk.round == ROUNDS;
        for i in order.into_iter().flat_map(|(from, to)| from..to) {
            let what = done.events[i as usize];
            let given = match what {
                What::Capture(_) => &captures.given[made.binary_search(&i).expect("found above")][..],
                _ => &[],
            };
            if let What::Drop { inst, stored, .. } = what {
                debug_assert_eq!(stored, run.code.replacement(inst).is_some(), "a drop and its store are torn apart");
                let behind = inst.index() as u32 + 1;
                debug_assert!(
                    !stored
                        || done
                            .moved
                            .iter()
                            .all(|m| [m.insts.at, m.insts.from, m.insts.to].iter().all(|at| *at != behind)),
                    "a moved piece begins between a drop and its store"
                );
            }
            run.event(what, given, is_once);
        }
        let too_many = run.too_many;
        if last_round {
            // Whatever has changed at all.
            for what in &done.events {
                match what {
                    What::Full(path) | What::Empty(path) | What::Drop { path, .. } | What::Call(path, _) => {
                        walk.changing.push(*path)
                    }
                    _ => {}
                }
            }
            walk.changing.extend(captures.given.iter().flatten());
            let mut i = 0;
            while i < walk.changing.len() {
                let path = walk.changing[i];
                walk.changing.extend(self.s.paths.children(path));
                i += 1
            }
            walk.changing.sort();
            walk.changing.dedup()
        }
        if too_many && !walk.again {
            self.s.errors.push((Missing::TooManyDrops.into(), 0))
        }
        walk.again
    }
}

/// An `Exit` that drops nothing is a `Jump`.
fn settle_exits(code: &mut FnCode) {
    for inst in &mut code.insts {
        if inst.op == Op::Exit && inst.n == 0 {
            // BACK: how much an `Exit` drops is told by the walk.
            *inst = Inst { a: inst.b, ..Inst::of(Op::Jump, inst.ty) }
        }
    }
}
/// By instruction as they stand, one entry for all that have the same chain.
fn settle_unwind(found: &mut [(u32, Option<DropId>)], out: &mut Vec<(u32, Option<DropId>)>) {
    found.sort_unstable_by_key(|(inst, _)| *inst);
    out.clear();
    for &(inst, head) in found.iter() {
        if out.last().map_or(None, |last| last.1) != head {
            out.push((inst, head))
        }
    }
}
