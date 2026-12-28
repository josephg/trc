//! What is there and what is gone, wherever something is dropped. One walk over the events, in the order in which they
//! run, when all types and captures are known.

use crate::check::Check;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;
use crate::paths::{PathId, Paths};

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

/// A path, and whether its value is there.
type Change = (PathId, bool);

/// When something could look at the state: the range of events, and how many instructions before it may panic or leave.
type Moment = (u32, u32);

#[derive(Default, Clone)]
struct LabelState {
    /// How long `Walk::log` was, and which step it was, when the state that counts for it began.
    log: usize,
    step: u32,
    reached: bool,
    /// What the ways that came there have changed since.
    diff: Vec<Change>,
}

/// An instruction that drops, with the state of what it drops.
struct Dropped {
    path: PathId,
    inst: InstId,
    full: bool,
    gone: Vec<PathId>,
}

/// How a node of the chains was found at the moments when something could look.
#[derive(Clone, Copy, Default)]
struct Seen {
    full: bool,
    empty: bool,
    in_parts: bool,
}

#[derive(Default)]
pub struct Walk {
    /// By path.
    full: Vec<bool>,
    /// By path: ways that meet do not agree on it, so a flag at run time tells.
    flagged: Vec<bool>,
    /// What was changed, with the state before.
    log: Vec<Change>,
    /// By root: when it was looked at last, when it was scheduled, and the nodes that stand for it.
    last: Vec<Moment>,
    entered: Vec<u32>,
    nodes: Vec<Vec<DropId>>,
    /// By node.
    seen: Vec<Seen>,
    labels: Vec<LabelState>,
    drops: Vec<Dropped>,
    /// By path: the last comparison that has met it.
    stamps: Vec<u32>,
    stamp: u32,
    step: u32,
}

impl Walk {
    /// As new, but the lists keep their memory.
    fn clear(&mut self) {
        let Walk {
            full,
            flagged,
            log,
            last,
            entered,
            nodes,
            seen,
            labels,
            drops,
            stamps,
            stamp,
            step,
        } = self;
        full.clear();
        flagged.clear();
        log.clear();
        last.clear();
        entered.clear();
        for list in nodes {
            list.clear()
        }
        seen.clear();
        labels.clear();
        drops.clear();
        stamps.clear();
        (*stamp, *step) = (0, 0);
    }
    /// Ready for one more function: with `paths` in all, and so many nodes and labels of its own.
    fn begin(&mut self, paths: usize, nodes: usize, labels: usize) {
        self.full.resize(paths, false);
        self.flagged.resize(paths, false);
        self.last.resize(paths, (0, 0));
        self.entered.resize(paths, 0);
        if self.nodes.len() < paths {
            self.nodes.resize(paths, Vec::new())
        }
        self.stamps.resize(paths, 0);
        self.seen.clear();
        self.seen.resize(nodes, Seen::default());
        self.labels.clear();
        self.labels.resize(labels, LabelState::default());
        self.step = 0;
    }

    fn any_gone(&self, paths: &Paths, path: PathId) -> bool {
        paths
            .children(path)
            .any(|child| !self.full[child.index()] || self.any_gone(paths, child))
    }
    fn any_flagged(&self, paths: &Paths, path: PathId) -> bool {
        self.flagged[path.index()] || paths.children(path).any(|child| self.any_flagged(paths, child))
    }
    /// The outermost parts that are gone.
    fn gone(&self, paths: &Paths, path: PathId, out: &mut Vec<PathId>) {
        for child in paths.children(path) {
            if self.full[child.index()] {
                self.gone(paths, child, out)
            } else {
                out.push(child)
            }
        }
    }

    /// What the nodes of this root have seen until now, if something could look since the last change.
    fn observe(&mut self, paths: &Paths, root: PathId, now: Moment) {
        let at = root.index();
        if self.last[at] == now {
            return;
        }
        self.last[at] = now;
        if self.nodes[at].is_empty() {
            return;
        }
        let full = self.full[at];
        let in_parts = full && self.any_gone(paths, root);
        for node in &self.nodes[at] {
            let seen = &mut self.seen[node.index()];
            seen.empty |= !full;
            seen.in_parts |= in_parts;
            seen.full |= full && !in_parts;
        }
    }
    fn set(&mut self, paths: &Paths, path: PathId, full: bool, now: Moment) {
        self.observe(paths, paths.root(path), now);
        self.set_all(paths, path, full);
    }
    fn set_all(&mut self, paths: &Paths, path: PathId, full: bool) {
        if self.full[path.index()] != full {
            self.log.push((path, !full));
            self.full[path.index()] = full;
        }
        for child in paths.children(path) {
            self.set_all(paths, child, full)
        }
    }

    /// Marks these paths, so that `is_marked` knows them until the next call.
    fn mark(&mut self, changes: &[Change]) {
        self.stamp += 1;
        for (path, _) in changes {
            self.stamps[path.index()] = self.stamp
        }
    }
    fn is_marked(&self, path: PathId) -> bool {
        self.stamps[path.index()] == self.stamp
    }
    /// What is different from when the log had length `from`, at step `step`.
    fn diff(&mut self, paths: &Paths, from: usize, step: u32) -> Vec<Change> {
        self.mark(&[]);
        let mut out = Vec::new();
        for i in from..self.log.len() {
            let (path, before) = self.log[i];
            if self.is_marked(path) {
                continue;
            }
            self.stamps[path.index()] = self.stamp;
            let full = self.full[path.index()];
            // What was scheduled later is gone where the label is.
            if full != before && self.entered[paths.root(path).index()] <= step {
                out.push((path, full))
            }
        }
        out
    }
    /// One more way leads to a label.
    fn edge(&mut self, paths: &Paths, label: LabelId) {
        let LabelState { log, step, reached, .. } = self.labels[label.index()];
        let new = self.diff(paths, log.min(self.log.len()), step);
        if !reached {
            let state = &mut self.labels[label.index()];
            (state.reached, state.diff) = (true, new);
            return;
        }
        // What only one of the ways has changed is there on one, and gone on the other.
        let old = std::mem::take(&mut self.labels[label.index()].diff);
        for (some, others) in [(&new, &old), (&old, &new)] {
            self.mark(some);
            for (path, _) in others {
                if !self.is_marked(*path) {
                    self.flagged[path.index()] = true
                }
            }
        }
        self.labels[label.index()].diff = old;
    }
    /// The state that counts for a label begins.
    fn open(&mut self, label: LabelId, like: Option<LabelId>, reached: bool) {
        let (log, step) = match like {
            None => (self.log.len(), self.step),
            Some(like) => (self.labels[like.index()].log, self.labels[like.index()].step),
        };
        self.labels[label.index()] = LabelState { log, step, reached, diff: Vec::new() };
    }
    /// The label is here: from now on the state is the one of the ways that lead to it.
    fn place(&mut self, paths: &Paths, label: LabelId, now: Moment) {
        let LabelState { log, reached, diff, .. } = std::mem::take(&mut self.labels[label.index()]);
        while self.log.len() > log {
            let (path, before) = self.log[self.log.len() - 1];
            self.observe(paths, paths.root(path), now);
            self.log.pop();
            self.full[path.index()] = before;
        }
        if !reached {
            return;
        }
        for (path, full) in diff {
            self.observe(paths, paths.root(path), now);
            self.log.push((path, self.full[path.index()]));
            self.full[path.index()] = full;
        }
    }
    /// `captured`: what a closure that is made here takes; `is_once`: whether a closure can be called only once.
    fn event(
        &mut self,
        paths: &Paths,
        event: What,
        now: Moment,
        captured: &[PathId],
        is_once: impl Fn(ClosureId) -> bool,
    ) {
        match event {
            What::Full(path) => self.set(paths, path, true, now),
            What::Empty(path) => self.set(paths, path, false, now),
            What::Flagged(path) => self.flagged[path.index()] = true,
            What::Drop(path, inst) => {
                let mut gone = Vec::new();
                self.gone(paths, path, &mut gone);
                self.drops.push(Dropped { path, inst, full: self.full[path.index()], gone });
                self.set(paths, path, false, now);
            }
            What::Enter(path, node) => {
                self.observe(paths, path, now);
                self.nodes[path.index()].push(node);
                self.entered[path.index()] = self.step;
            }
            What::Leave(path, node) => {
                self.observe(paths, path, now);
                self.nodes[path.index()].retain(|other| *other != node);
            }
            What::Capture(_) => {
                for path in captured {
                    self.set(paths, *path, false, now)
                }
            }
            What::Call(path, closure) => {
                if is_once(closure) {
                    self.set(paths, path, false, now)
                }
            }
            What::Open { label, like } => self.open(label, like, false),
            What::Loop(label) => self.open(label, None, true),
            What::Edge(label) => self.edge(paths, label),
            What::Place { label, from_above } => {
                if from_above {
                    self.edge(paths, label)
                }
                self.place(paths, label, now)
            }
        }
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// Fills in the states of all drops.
    pub fn settle_drops(&mut self) {
        // One for all functions of the body, as each path is of one of them.
        let mut walk = std::mem::take(&mut self.s.walk);
        walk.clear();
        for id in 0..self.s.done.len() {
            let Some(mut done) = self.s.done[id].take() else {
                continue;
            };
            // Only instructions that drop and nodes of the chains get anything from the walk.
            if done
                .events
                .iter()
                .any(|event| matches!(event.what, What::Enter(..) | What::Drop(..)))
            {
                let captured = self.captured_paths(id, &mut done);
                self.walk_events(&mut walk, &done, &captured);
                self.settle_insts(&mut walk, &mut done);
                self.settle_nodes(&walk, &mut done);
            }
            self.s.done[id] = Some(done);
        }
        self.s.walk = walk;
    }

    /// By closure that is made in this function: the paths of what it takes by value. They have to be there before the
    /// walk, as it needs all paths.
    fn captured_paths(&mut self, id: usize, done: &mut FnCx) -> Vec<Vec<PathId>> {
        // Paths are looked up as from within the function.
        let mut f = self.s.new_fn(ClosureId::new(id));
        f.outer_paths = std::mem::take(&mut done.outer_paths);
        let before = std::mem::replace(&mut self.s.f, f);
        self.s.give_back(before);
        let mut captured = Vec::new();
        for event in &done.events {
            let What::Capture(closure) = event.what else { continue };
            let captures = match self.s.done.get(closure.index()) {
                Some(Some(closure)) => closure.code.captures.clone(),
                _ => Vec::new(),
            };
            let mut paths = Vec::new();
            for capture in captures.iter().filter(|c| c.by == By::Move) {
                let Place { local, from, len } = self.s.out.places[capture.place.index()];
                paths.extend(self.path_of(Pl { from, len, ..Pl::of(local) }))
            }
            captured.push(paths);
        }
        done.outer_paths = std::mem::take(&mut self.s.f.outer_paths);
        captured
    }

    fn walk_events(&self, walk: &mut Walk, done: &FnCx, captured: &[Vec<PathId>]) {
        let paths = &self.s.paths;
        walk.begin(paths.len(), done.code.drops.len(), done.code.labels.len());
        // What a closure captures is there when it is called.
        for &(_, root) in &done.outer_paths {
            walk.set_all(paths, root, true)
        }
        walk.log.clear();
        let pieces: Vec<Piece> = done.moved.iter().map(|m| m.events).collect();
        for piece in &pieces {
            for event in &done.events[piece.at as usize..piece.from as usize] {
                if let What::Enter(path, _) = event.what {
                    walk.flagged[path.index()] = true
                }
            }
        }
        let mut order = in_order(done.events.len() as u32, &pieces);
        if order.is_empty() {
            order.push((0, done.events.len() as u32))
        }
        // The captures are found in the order of the text.
        let made: Vec<u32> = if captured.is_empty() {
            Vec::new()
        } else {
            let places = done.events.iter().zip(0..);
            places
                .filter(|(event, _)| matches!(event.what, What::Capture(_)))
                .map(|(_, i)| i)
                .collect()
        };
        let is_once = |id: ClosureId| self.sol.s.closures[id.index()].kind == Some(ClosureKind::FnOnce);
        for (range, (from, to)) in order.into_iter().enumerate() {
            for i in from..to {
                let Event { what, seq } = done.events[i as usize];
                let takes = match what {
                    What::Capture(_) => &captured[made.binary_search(&i).expect("found above")][..],
                    _ => &[],
                };
                walk.step += 1;
                walk.event(paths, what, (range as u32 + 1, seq), takes, is_once);
            }
        }
    }

    /// The state of what each instruction drops.
    fn settle_insts(&mut self, walk: &mut Walk, done: &mut FnCx) {
        for Dropped { path, inst, full, gone } in std::mem::take(&mut walk.drops) {
            let mut parts = Vec::new();
            let state = if walk.flagged[path.index()] {
                DropState::Flag
            } else if !full {
                DropState::Empty
            } else if !self.parts_of(walk, path, &gone, &mut parts) {
                DropState::Flag
            } else if parts.is_empty() {
                DropState::Full
            } else {
                DropState::Parts
            };
            if state != DropState::Parts {
                parts.clear()
            }
            // BACK: every instruction that drops gets its state when all that comes before and behind it is known.
            let slot = &mut done.code.insts[inst.index()];
            slot.flags = state as u8;
            slot.n = parts.len() as u16;
            slot.b = done.code.parts.len() as u32;
            done.code.parts.extend(parts);
        }
    }

    /// The nodes of the chains, by the root that each stands for.
    fn settle_nodes(&self, walk: &Walk, done: &mut FnCx) {
        for event in &done.events {
            let What::Enter(path, node) = event.what else { continue };
            let seen = walk.seen[node.index()];
            // BACK: so does every node of the chains.
            done.code.drops[node.index()].state = if walk.any_flagged(&self.s.paths, path) || seen.in_parts {
                DropState::Flag
            } else {
                match (seen.full, seen.empty) {
                    (true, true) => DropState::Flag,
                    (true, false) => DropState::Full,
                    (false, _) => DropState::Empty,
                }
            };
        }
    }

    /// The parts that are gone or may be. `false`: they cannot be named, as they are of an enum or array.
    fn parts_of(&mut self, walk: &Walk, path: PathId, gone: &[PathId], out: &mut Vec<Part>) -> bool {
        let children: Vec<PathId> = self.s.paths.children(path).collect();
        for child in children {
            let state = if walk.flagged[child.index()] {
                DropState::Flag
            } else if gone.contains(&child) {
                DropState::Empty
            } else {
                if !self.parts_of(walk, child, gone, out) {
                    return false;
                }
                continue;
            };
            if self.s.paths[child].coarse {
                return false;
            }
            let place = self.path_place(child);
            out.push(Part { place, state });
        }
        true
    }
    fn path_place(&mut self, path: PathId) -> PlaceId {
        let mut way = Vec::new();
        let mut now = path;
        while let Some(parent) = self.s.paths[now].parent {
            way.push(self.s.paths[now].key);
            now = parent;
        }
        let mut pl = Pl::of(self.s.paths[now].local);
        for proj in way.into_iter().rev() {
            pl = self.project(pl, proj)
        }
        self.place_id(pl)
    }
}
