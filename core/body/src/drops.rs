//! What is there and what is gone, wherever something is dropped. One walk over the events, in the order in which they
//! run, when all types and captures are known.

use crate::check::Check;
use crate::code::*;
use crate::door::Door;
use crate::emit::*;

/// Ranges in the order in which they run: `pieces` are (at, from, to), each to be run at `at` though it stands at
/// `from`.
pub fn in_order(len: u32, pieces: &[(u32, u32, u32)]) -> Vec<(u32, u32)> {
    if pieces.is_empty() {
        return Vec::new();
    }
    // Where something is put in (1) or left out (0).
    let mut marks: Vec<(u32, u32, u32, usize)> = Vec::new();
    for (i, &(at, from, to)) in pieces.iter().enumerate() {
        // Without events of its own, or with none between, it makes no difference.
        if at == from || from == to {
            continue;
        }
        marks.push((at, 1, from, i));
        marks.push((from, 0, from, i));
    }
    marks.sort();
    let mut out = Vec::new();
    run(0, len, usize::MAX, pieces, &marks, &mut out);
    out
}
fn run(
    from: u32,
    to: u32,
    own: usize,
    pieces: &[(u32, u32, u32)],
    marks: &[(u32, u32, u32, usize)],
    out: &mut Vec<(u32, u32)>,
) {
    let push = |a: u32, b: u32, out: &mut Vec<(u32, u32)>| {
        if a < b {
            out.push((a, b))
        }
    };
    let mut now = from;
    let mut i = marks.partition_point(|m| m.0 < from);
    while let Some(&(pos, puts, _, n)) = marks.get(i) {
        if pos >= to {
            break;
        }
        i += 1;
        if n == own || pos < now {
            continue;
        }
        push(now, pos, out);
        now = pos;
        let (_, start, end) = pieces[n];
        if puts == 1 {
            run(start, end, n, pieces, marks, out)
        } else {
            now = end;
            i = marks.partition_point(|m| m.0 < end);
        }
    }
    push(now, to, out);
}

#[derive(Default, Clone)]
struct LabelState {
    log: usize,
    step: u32,
    reached: bool,
    diff: Vec<(u32, bool)>,
}

struct Dropped {
    path: u32,
    inst: u32,
    full: bool,
    gone: Vec<u32>,
}

#[derive(Default)]
pub struct Walk {
    full: Vec<bool>,
    /// Ways that meet do not agree on it: a flag at run time tells.
    flagged: Vec<bool>,
    log: Vec<(u32, bool)>,
    /// By root: when it last changed, when it was scheduled, and the nodes that stand for it.
    last: Vec<(u32, u32)>,
    entered: Vec<u32>,
    nodes: Vec<Vec<u32>>,
    seen: Vec<u8>,
    labels: Vec<LabelState>,
    drops: Vec<Dropped>,
    stamps: Vec<u32>,
    stamp: u32,
}

const FULL: u8 = 1;
const EMPTY: u8 = 2;
const PARTS: u8 = 4;

impl Walk {
    /// As new, but the lists keep their memory.
    fn clear(&mut self) {
        let Walk { full, flagged, log, last, entered, nodes, seen, labels, drops, stamps, stamp } = self;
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
        *stamp = 0;
    }
    fn grow(&mut self, paths: usize) {
        self.full.resize(paths, false);
        self.flagged.resize(paths, false);
        self.last.resize(paths, (0, 0));
        self.entered.resize(paths, 0);
        if self.nodes.len() < paths {
            self.nodes.resize(paths, Vec::new())
        }
        self.stamps.resize(paths, 0);
    }
    fn root(paths: &[Path], mut path: u32) -> u32 {
        while paths[path as usize].parent != NONE {
            path = paths[path as usize].parent
        }
        path
    }
    fn each_child(paths: &[Path], path: u32, f: &mut dyn FnMut(u32)) {
        let mut child = paths[path as usize].child;
        while child != NONE {
            f(child);
            child = paths[child as usize].next;
        }
    }
    fn any_gone(&self, paths: &[Path], path: u32) -> bool {
        let mut gone = false;
        Self::each_child(paths, path, &mut |child| gone |= !self.full[child as usize] || self.any_gone(paths, child));
        gone
    }
    /// What the nodes of this root have seen until now, if something could look since the last change.
    fn observe(&mut self, paths: &[Path], root: u32, now: (u32, u32)) {
        if self.last[root as usize] == now {
            return;
        }
        self.last[root as usize] = now;
        if self.nodes[root as usize].is_empty() {
            return;
        }
        let is = if !self.full[root as usize] {
            EMPTY
        } else if self.any_gone(paths, root) {
            PARTS
        } else {
            FULL
        };
        for &node in &self.nodes[root as usize] {
            self.seen[node as usize] |= is
        }
    }
    fn set(&mut self, paths: &[Path], path: u32, full: bool, now: (u32, u32)) {
        self.observe(paths, Self::root(paths, path), now);
        self.set_all(paths, path, full);
    }
    fn set_all(&mut self, paths: &[Path], path: u32, full: bool) {
        if self.full[path as usize] != full {
            self.log.push((path, !full));
            self.full[path as usize] = full;
        }
        let mut child = paths[path as usize].child;
        while child != NONE {
            self.set_all(paths, child, full);
            child = paths[child as usize].next;
        }
    }
    /// What is different from when the label's state began.
    fn diff(&mut self, paths: &[Path], from: usize, step: u32) -> Vec<(u32, bool)> {
        self.stamp += 1;
        let mut out = Vec::new();
        for i in from..self.log.len() {
            let (path, before) = self.log[i];
            if std::mem::replace(&mut self.stamps[path as usize], self.stamp) == self.stamp {
                continue;
            }
            // What was scheduled later is gone where the label is.
            if self.full[path as usize] != before && self.entered[Self::root(paths, path) as usize] <= step {
                out.push((path, self.full[path as usize]))
            }
        }
        out
    }
    fn edge(&mut self, paths: &[Path], label: u32) {
        let LabelState { log, step, reached, .. } = self.labels[label as usize];
        let diff = self.diff(paths, log.min(self.log.len()), step);
        let state = &mut self.labels[label as usize];
        if !reached {
            state.reached = true;
            state.diff = diff;
            return;
        }
        self.stamp += 1;
        for (path, _) in &diff {
            self.stamps[*path as usize] = self.stamp
        }
        for (path, _) in &state.diff {
            if self.stamps[*path as usize] != self.stamp {
                self.flagged[*path as usize] = true
            }
        }
        self.stamp += 1;
        for (path, _) in &state.diff {
            self.stamps[*path as usize] = self.stamp
        }
        for (path, _) in &diff {
            if self.stamps[*path as usize] != self.stamp {
                self.flagged[*path as usize] = true
            }
        }
    }
    fn any_flagged(&self, paths: &[Path], path: u32) -> bool {
        let mut is = self.flagged[path as usize];
        Self::each_child(paths, path, &mut |child| is |= self.any_flagged(paths, child));
        is
    }
}

impl<W: Door> Check<'_, '_, W> {
    /// Fills in the states of all drops. Gives how many there are, and how many need a flag.
    pub fn settle_drops(&mut self) -> (u64, u64) {
        let mut counts = (0, 0);
        // One for all functions of the body, as each path is of one of them.
        let mut walk = std::mem::take(&mut self.s.walk);
        walk.clear();
        for id in 0..self.s.done.len() {
            let Some(done) = self.s.done[id].take() else { continue };
            // Only instructions that drop and nodes of the chains get anything from the walk.
            if !done
                .events
                .iter()
                .any(|event| matches!(event.kind, EventKind::Enter | EventKind::Drop))
            {
                self.s.done[id] = Some(done);
                continue;
            }
            // Captures by value empty what they take: their paths have to be there before the walk.
            let mut f = self.s.new_fn(id as u32);
            f.outer_paths.extend_from_slice(&done.outer_paths);
            let before = std::mem::replace(&mut self.s.f, f);
            self.s.give_back(before);
            let mut captured: Vec<Vec<u32>> = Vec::new();
            for event in &done.events {
                if event.kind != EventKind::Capture {
                    continue;
                }
                let captures = self
                    .s
                    .done
                    .get(event.a as usize)
                    .and_then(|d| d.as_ref())
                    .map(|d| d.code.captures.clone())
                    .unwrap_or_default();
                let mut paths = Vec::new();
                for capture in captures.iter().filter(|c| c.by == By::Move) {
                    let Place { local, from, len } = self.s.out.places[capture.place.index()];
                    if let Some(path) = self.path_of(Pl { local, from, len, over: NONE }) {
                        paths.push(path)
                    }
                }
                captured.push(paths);
            }
            let outer = std::mem::take(&mut self.s.f.outer_paths);
            self.s.done[id] = Some(done);
            let found = self.walk_events(&mut walk, id, &outer, captured);
            counts.0 += found.0;
            counts.1 += found.1;
        }
        self.s.walk = walk;
        counts
    }

    fn walk_events(
        &mut self,
        walk: &mut Walk,
        id: usize,
        outer: &[(crate::code::LocalId, u32)],
        captured: Vec<Vec<u32>>,
    ) -> (u64, u64) {
        let mut done = self.s.done[id].take().expect("put back");
        if done.events.is_empty() {
            self.s.done[id] = Some(done);
            return (0, 0);
        }
        walk.grow(self.s.paths.len());
        walk.seen.clear();
        walk.seen.resize(done.code.drops.len(), 0);
        walk.labels.clear();
        walk.labels.resize(done.code.labels.len(), LabelState::default());
        // What a closure captures is there when it is called.
        for &(_, root) in outer {
            walk.set_all(&self.s.paths, root, true)
        }
        walk.log.clear();
        let pieces: Vec<_> = done.moved.iter().map(|m| (m.event_at, m.event_from, m.event_to)).collect();
        for &(at, from, _) in &pieces {
            for event in &done.events[at as usize..from as usize] {
                if event.kind == EventKind::Enter {
                    walk.flagged[event.a as usize] = true
                }
            }
        }
        let mut order = in_order(done.events.len() as u32, &pieces);
        if order.is_empty() {
            order.push((0, done.events.len() as u32))
        }
        // The captures are found in the order of the text.
        let mut nth = vec![0u32; if captured.is_empty() { 0 } else { done.events.len() }];
        let mut n = 0;
        for (i, event) in done.events.iter().enumerate() {
            if event.kind == EventKind::Capture {
                nth[i] = n;
                n += 1;
            }
        }
        let mut step = 0;
        for (epoch, (from, to)) in order.into_iter().enumerate() {
            for i in from..to {
                let Event { kind, a, b, seq } = done.events[i as usize];
                let now = (epoch as u32 + 1, seq);
                step += 1;
                let paths = &self.s.paths;
                match kind {
                    EventKind::Full => walk.set(paths, a, true, now),
                    EventKind::Empty => walk.set(paths, a, false, now),
                    EventKind::Flagged => walk.flagged[a as usize] = true,
                    EventKind::Drop => {
                        let mut gone = Vec::new();
                        walk.gone(paths, a, &mut gone);
                        walk.drops.push(Dropped { path: a, inst: b, full: walk.full[a as usize], gone });
                        walk.set(paths, a, false, now);
                    }
                    EventKind::Enter => {
                        walk.observe(paths, a, now);
                        walk.nodes[a as usize].push(b);
                        walk.entered[a as usize] = step;
                    }
                    EventKind::Leave => {
                        walk.observe(paths, a, now);
                        walk.nodes[a as usize].retain(|node| *node != b);
                    }
                    EventKind::Capture => {
                        for path in &captured[nth[i as usize] as usize] {
                            walk.set(paths, *path, false, now)
                        }
                    }
                    EventKind::Call => {
                        if self.sol.s.closures[b as usize].kind == Some(ClosureKind::FnOnce) {
                            walk.set(paths, a, false, now)
                        }
                    }
                    EventKind::Open => {
                        walk.labels[a as usize] = if b == NONE {
                            LabelState { log: walk.log.len(), step, reached: false, diff: Vec::new() }
                        } else {
                            let LabelState { log, step, .. } = walk.labels[b as usize];
                            LabelState { log, step, reached: false, diff: Vec::new() }
                        };
                    }
                    EventKind::Loop => {
                        walk.labels[a as usize] =
                            LabelState { log: walk.log.len(), step, reached: true, diff: Vec::new() }
                    }
                    EventKind::Edge => walk.edge(paths, a),
                    EventKind::Place => {
                        if b == 1 {
                            walk.edge(paths, a)
                        }
                        let LabelState { log, reached, diff, .. } = std::mem::take(&mut walk.labels[a as usize]);
                        while walk.log.len() > log {
                            let (path, before) = walk.log[walk.log.len() - 1];
                            walk.observe(paths, Walk::root(paths, path), now);
                            walk.log.pop();
                            walk.full[path as usize] = before;
                        }
                        if !reached {
                            continue;
                        }
                        for (path, full) in diff {
                            walk.observe(paths, Walk::root(paths, path), now);
                            walk.log.push((path, walk.full[path as usize]));
                            walk.full[path as usize] = full;
                        }
                    }
                }
            }
        }
        let mut counts = (0, 0);
        for Dropped { path, inst, full, gone } in std::mem::take(&mut walk.drops) {
            let mut parts = Vec::new();
            let state = if walk.flagged[path as usize] {
                DropState::Flag
            } else if !full {
                DropState::Empty
            } else if self.parts_of(walk, path, &gone, &mut parts) {
                if parts.is_empty() {
                    DropState::Full
                } else {
                    DropState::Parts
                }
            } else {
                DropState::Flag
            };
            if state != DropState::Parts {
                parts.clear()
            }
            // BACK: every instruction that drops gets its state when all that comes before and behind it is known.
            let slot = &mut done.code.insts[inst as usize];
            slot.flags = state as u8;
            slot.n = parts.len() as u16;
            slot.b = done.code.parts.len() as u32;
            done.code.parts.extend(parts);
            counts.0 += 1;
            counts.1 += u64::from(state == DropState::Flag);
        }
        // The nodes of the chains, by the root that each stands for.
        for event in &done.events {
            if event.kind != EventKind::Enter {
                continue;
            }
            let node = &mut done.code.drops[event.b as usize];
            // BACK: so does every node of the chains.
            node.state = if walk.any_flagged(&self.s.paths, event.a) {
                DropState::Flag
            } else {
                match walk.seen[event.b as usize] {
                    0 | EMPTY => DropState::Empty,
                    FULL => DropState::Full,
                    _ => DropState::Flag,
                }
            };
        }
        self.s.done[id] = Some(done);
        counts
    }

    /// The parts that are gone or may be. `false`: they cannot be named, as they are of an enum or array.
    fn parts_of(&mut self, walk: &Walk, path: u32, gone: &[u32], out: &mut Vec<Part>) -> bool {
        let mut children = Vec::new();
        Walk::each_child(&self.s.paths, path, &mut |child| children.push(child));
        for child in children {
            let state = if walk.flagged[child as usize] {
                DropState::Flag
            } else if gone.contains(&child) {
                DropState::Empty
            } else {
                if !self.parts_of(walk, child, gone, out) {
                    return false;
                }
                continue;
            };
            if self.s.paths[child as usize].coarse {
                return false;
            }
            let place = self.path_place(child);
            out.push(Part { place, state });
        }
        true
    }
    fn path_place(&mut self, path: u32) -> PlaceId {
        let mut way = Vec::new();
        let mut now = path;
        while self.s.paths[now as usize].parent != NONE {
            way.push(self.s.paths[now as usize].key);
            now = self.s.paths[now as usize].parent;
        }
        let mut pl = Pl::of(self.s.paths[now as usize].local);
        for proj in way.into_iter().rev() {
            pl = self.project(pl, proj)
        }
        self.place_id(pl)
    }
}

impl Walk {
    /// The outermost parts that are gone.
    fn gone(&self, paths: &[Path], path: u32, out: &mut Vec<u32>) {
        Self::each_child(paths, path, &mut |child| {
            if self.full[child as usize] {
                self.gone(paths, child, out)
            } else {
                out.push(child)
            }
        });
    }
}
