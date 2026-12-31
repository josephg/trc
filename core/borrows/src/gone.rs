//! What hangs on the way that led to a step: is the value there (E0381, E0382), and was a variable without `mut` set
//! before (E0384)? rustc: `MaybeUninitializedPlaces`, `EverInitializedPlaces` and the checks in `rustc_borrowck`.
//!
//! `first` finds the variables with which something can be wrong. In most functions there is none, and nothing else is
//! done.
use crate::first::First;
use crate::may::Judge;
use crate::steps::{each, Endless, How, Spot, Step};
use crate::{Fixed, Found, Use, What};
use derust_body::code::{ClosureId, ClosureKind, Code, FnCode, LocalId, Place, PlaceId, Proj, Within};
use derust_body::told::LiveScope;
use derust_body::types::{kind, length_of, TyKind};
use derust_traits::term::Global;
use derust_traits::terms::Terms;
use std::collections::BTreeSet;

pub fn check(terms: &Global, endless: Endless, code: &Code, f: usize, faults: &mut Vec<Found>) {
    let id = ClosureId::new(f);
    let f = &code.fns[f];
    let mut first = First::new(code, f, id);
    let mut own = Vec::new();
    let mut judge = Judge { terms, code, f, id, looks: Vec::new() };
    let mut count = 0;
    each(endless, code, f, |step, at| {
        judge.step(step, at, &mut own);
        count += 1;
        first.step(step, count)
    });
    if first.finds() {
        let mut graph = Graph::new(terms, code, f, id, first.follows);
        each(endless, code, f, |step, _| graph.name(step));
        each(endless, code, f, |step, at| graph.step(step, at));
        graph.end();
        graph.run(&mut own)
    }
    lent_often(code, id, &mut own);
    faults.append(&mut own)
}

/// What is not `mut` and is lent mutably more than once, rustc tells once, at its declaration.
fn lent_often(code: &Code, id: ClosureId, faults: &mut Vec<Found>) {
    let is_own = |local: LocalId| code.locals[local.index()].owner == id;
    let is_lent = |fault: &Found| fault.what == What::LentMut(Fixed::NotMut) && is_own(fault.place.local);
    let lent: Vec<LocalId> = faults
        .iter()
        .filter(|fault| is_lent(fault))
        .map(|fault| fault.place.local)
        .collect();
    for (n, local) in lent.iter().enumerate() {
        if lent[..n].contains(local) || !lent[n + 1..].contains(local) {
            continue;
        }
        let at = Spot::Text(code.locals[local.index()].at);
        let place = Place { local: *local, from: 0, len: 0 };
        faults.retain(|fault| !is_lent(fault) || fault.place.local != *local);
        faults.push(Found { what: What::LentMut(Fixed::NotMut), place, at, by_pattern: false, moved: vec![] })
    }
}

/// The block in which a function begins.
const BEGIN: usize = 0;

/// Before this act of a block.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Point {
    block: usize,
    act: usize,
}
/// The node of a place or the one that is the closest around it, and how many steps of its way lead there.
struct Closest {
    node: usize,
    steps: usize,
}
/// A place that is moved or set by itself, among the others of its variable.
struct Node {
    parent: Option<usize>,
    proj: Option<Proj>,
    root: usize,
}
#[derive(Clone, Copy, Debug)]
struct Act {
    how: How,
    place: Place,
    way: Option<PlaceId>,
    at: Spot,
    /// The variable begins with this: it is another one than before.
    is_first: bool,
}
#[derive(Clone, Copy, Debug)]
enum Do {
    Act(Act),
    End(LocalId),
}
#[derive(Default)]
struct Block {
    acts: Vec<Do>,
    /// Where it goes on, and the innermost scope that is open there, if that says something else than here.
    next: Vec<(usize, Option<LiveScope>)>,
    scope: Option<LiveScope>,
    /// By the text: twice the number of the block, and one more for what lies on the way of a jump.
    order: usize,
}
/// What may be so when a block begins: for each node that it is gone; for each root, as many bits behind them, that it
/// was set.
type State = Vec<u64>;

struct Graph<'a> {
    terms: &'a Global,
    code: &'a Code,
    id: ClosureId,
    kind: Option<ClosureKind>,
    follows: Vec<bool>,
    params: std::ops::Range<usize>,
    nodes: Vec<Node>,
    roots: Vec<Option<usize>>,
    blocks: Vec<Block>,
    labels: Vec<Option<usize>>,
    /// The scope around each, and the variables that belong to it.
    scopes: Vec<(Option<LiveScope>, Vec<LocalId>)>,
    open: Vec<LiveScope>,
    is_live: bool,
    now: usize,
    count: usize,
    /// Whole writes with nothing behind them so far: if the variable begins now, they were its first ones.
    fresh: Vec<(LocalId, usize, usize)>,
}

fn has(state: &State, bit: usize) -> bool {
    state[bit / 64] & 1 << (bit % 64) != 0
}
fn put(state: &mut State, bit: usize, on: bool) {
    let mask = 1 << (bit % 64);
    if on {
        state[bit / 64] |= mask
    } else {
        state[bit / 64] &= !mask
    }
}

impl<'a> Graph<'a> {
    fn new(terms: &'a Global, code: &'a Code, f: &FnCode, id: ClosureId, follows: Vec<bool>) -> Self {
        let first = code.locals.iter().position(|local| local.owner == id).unwrap_or(0);
        Graph {
            terms,
            code,
            id,
            kind: f.kind,
            params: first..first + f.params as usize,
            nodes: Vec::new(),
            roots: vec![None; follows.len()],
            follows,
            blocks: vec![Block::default()],
            labels: vec![None; f.labels.len()],
            scopes: Vec::new(),
            open: Vec::new(),
            is_live: true,
            now: 0,
            count: 0,
            fresh: Vec::new(),
        }
    }

    // ---- the places that are followed

    /// The first round: makes a node of all that is moved, or set again.
    fn name(&mut self, step: Step) {
        match step {
            Step::Do { how, place, way } if self.follows[place.local.index()] => {
                let len = if matches!(how, How::Move | How::Write) {
                    self.owned(place, way)
                } else {
                    None
                };
                self.node(place, len.unwrap_or(0));
            }
            Step::Label(label) if self.labels[label.index()].is_none() => {
                self.labels[label.index()] = Some(self.blocks.len());
                self.blocks.push(Block::default())
            }
            _ => {}
        }
    }
    fn projs(&self, place: Place) -> &'a [Proj] {
        &self.code.projs[place.from as usize..][..place.len as usize]
    }
    /// How many steps of its way lead to what is moved, or set, by itself. `None`: it is no value of this function.
    fn owned(&self, place: Place, way: Option<PlaceId>) -> Option<usize> {
        let is_captured = self.code.locals[place.local.index()].owner != self.id;
        if is_captured && self.kind != Some(ClosureKind::FnOnce) {
            return None;
        }
        let way = way.map_or(&[][..], |id| self.code.way(id));
        for (n, step) in way.iter().enumerate() {
            match step.from {
                Within::Plain | Within::Box => {}
                Within::Array if !matches!(self.projs(place)[n], Proj::Index(_)) => {}
                // With one field, all of it goes.
                Within::Union => return Some(n),
                _ => return None,
            }
        }
        Some(place.len as usize)
    }
    fn node(&mut self, place: Place, len: usize) -> usize {
        let mut node = match self.roots[place.local.index()] {
            Some(root) => root,
            None => {
                let root = self.nodes.len();
                self.nodes.push(Node { parent: None, proj: None, root });
                self.roots[place.local.index()] = Some(root);
                root
            }
        };
        for proj in &self.projs(place)[..len] {
            node = self.child(node, *proj).unwrap_or_else(|| {
                let root = self.nodes[node].root;
                self.nodes.push(Node { parent: Some(node), proj: Some(*proj), root });
                self.nodes.len() - 1
            })
        }
        node
    }
    fn child(&self, node: usize, proj: Proj) -> Option<usize> {
        self.nodes.iter().position(|n| n.parent == Some(node) && n.proj == Some(proj))
    }
    /// The node of the place, or the closest one around it, and how many steps lead there.
    fn closest(&self, place: Place) -> Closest {
        let mut node = self.roots[place.local.index()].expect("it is followed");
        for (n, proj) in self.projs(place).iter().enumerate() {
            match self.child(node, *proj) {
                Some(child) => node = child,
                None => return Closest { node, steps: n },
            }
        }
        Closest { node, steps: place.len as usize }
    }
    fn is_within(&self, mut node: usize, around: usize) -> bool {
        loop {
            if node == around {
                return true;
            }
            match self.nodes[node].parent {
                Some(parent) => node = parent,
                None => return false,
            }
        }
    }
    fn within(&self, around: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.nodes.len()).filter(move |node| self.is_within(*node, around))
    }

    // ---- the blocks

    fn step(&mut self, step: Step, at: Spot) {
        match step {
            Step::Open(scope) => {
                let around = self.open.last().copied();
                if self.scopes.len() <= scope.index() {
                    self.scopes.resize(scope.index() + 1, (None, Vec::new()))
                }
                self.scopes[scope.index()].0 = around;
                self.open.push(scope)
            }
            Step::Close => drop(self.open.pop()),
            Step::Begin(local, scope) => {
                if !self.follows[local.index()] {
                    return;
                }
                if !self.scopes[scope.index()].1.contains(&local) {
                    self.scopes[scope.index()].1.push(local)
                }
                let (first, others): (Vec<_>, Vec<_>) = self.fresh.drain(..).partition(|write| write.0 == local);
                self.fresh = others;
                for (_, block, n) in first {
                    if let Do::Act(act) = &mut self.blocks[block].acts[n] {
                        act.is_first = true
                    }
                }
            }
            Step::End(local) => {
                if self.is_live && self.follows[local.index()] {
                    self.blocks[self.now].acts.push(Do::End(local))
                }
            }
            Step::Label(label) => {
                let next = self.labels[label.index()].expect("named in the first round");
                if self.is_live {
                    self.blocks[self.now].next.push((next, None))
                }
                self.now = next;
                self.count += 2;
                self.blocks[next].order = self.count;
                self.is_live = true;
                self.blocks[next].scope = self.open.last().copied()
            }
            Step::Jump(label) => {
                if self.is_live {
                    let next = self.labels[label.index()].expect("named in the first round");
                    self.blocks[self.now].next.push((next, self.open.last().copied()));
                    // What follows is a block of its own, as what it does must not count for the jump.
                    let on = self.blocks.len();
                    self.count += 2;
                    self.blocks.push(Block { order: self.count, ..Block::default() });
                    self.blocks[self.now].next.push((on, None));
                    self.now = on
                }
            }
            Step::Stop => self.is_live = false,
            Step::Look(..) | Step::Runs(_) | Step::Apart | Step::Type(_) => {}
            Step::Do { how, place, way } => {
                if self.is_live && self.follows[place.local.index()] {
                    let at = at.found(self.code);
                    if how == How::Write && place.len == 0 {
                        self.fresh.push((place.local, self.now, self.blocks[self.now].acts.len()))
                    } else if how != How::Drop {
                        self.fresh.retain(|write| write.0 != place.local)
                    }
                    self.blocks[self.now]
                        .acts
                        .push(Do::Act(Act { how, place, way, at, is_first: false }))
                }
            }
        }
    }
    /// The variables that end on a jump from one scope to another.
    fn left(&self, from: Option<LiveScope>, to: Option<LiveScope>) -> Vec<LocalId> {
        let around = |scope: Option<LiveScope>| std::iter::successors(scope, |scope| self.scopes[scope.index()].0);
        let kept: Vec<LiveScope> = around(to).collect();
        let ended = around(from).take_while(|scope| !kept.contains(scope));
        ended.flat_map(|scope| self.scopes[scope.index()].1.iter().copied()).collect()
    }
    fn end(&mut self) {
        // The scopes at a label are known only when it was reached, so what ends on a jump is found now.
        for at in 0..self.blocks.len() {
            for n in 0..self.blocks[at].next.len() {
                let (next, from) = self.blocks[at].next[n];
                if from.is_none() {
                    continue;
                }
                let ended = self.left(from, self.blocks[next].scope);
                if ended.is_empty() {
                    continue;
                }
                let between = self.blocks.len();
                let acts = ended.into_iter().map(Do::End).collect();
                self.blocks.push(Block {
                    acts,
                    next: vec![(next, None)],
                    scope: None,
                    order: self.blocks[at].order + 1,
                });
                self.blocks[at].next[n].0 = between
            }
        }
    }

    // ---- the state

    fn set_bit(&self, node: usize) -> usize {
        self.nodes.len() + self.nodes[node].root
    }
    fn act(&self, state: &mut State, what: Do) {
        match what {
            Do::End(local) => {
                let Some(root) = self.roots[local.index()] else { return };
                for node in self.within(root) {
                    put(state, node, true)
                }
                put(state, self.set_bit(root), false)
            }
            Do::Act(Act { how: How::Move, place, way, .. }) => {
                if let Some(len) = self.owned(place, way) {
                    let node = self.closest(Place { len: len as u32, ..place }).node;
                    for node in self.within(node) {
                        put(state, node, true)
                    }
                }
            }
            Do::Act(Act { how: How::Write, place, way, .. }) => {
                let Some(len) = self.owned(place, way) else { return };
                let Closest { node, steps } = self.closest(Place { len: len as u32, ..place });
                if steps == len {
                    for node in self.within(node) {
                        put(state, node, false)
                    }
                }
                if len == 0 {
                    put(state, self.set_bit(node), true)
                }
            }
            Do::Act(_) => {}
        }
    }
    /// Whether the variable has a value from the beginning.
    fn is_given(&self, local: LocalId) -> bool {
        self.params.contains(&local.index()) || self.code.locals[local.index()].owner != self.id
    }
    fn run(&self, faults: &mut Vec<Found>) {
        let bits = self.nodes.len() * 2;
        let mut first: State = vec![0; bits.div_ceil(64)];
        for (local, root) in self.roots.iter().enumerate() {
            let Some(root) = *root else { continue };
            let is_given = self.is_given(LocalId::new(local));
            put(&mut first, self.set_bit(root), is_given);
            if !is_given {
                self.within(root).for_each(|node| put(&mut first, node, true))
            }
        }
        let mut states: Vec<Option<State>> = vec![None; self.blocks.len()];
        states[BEGIN] = Some(first);
        let mut todo = BTreeSet::from([BEGIN]);
        while let Some(at) = todo.pop_first() {
            let mut state = states[at].clone().expect("it was reached");
            self.blocks[at].acts.iter().for_each(|act| self.act(&mut state, *act));
            for (next, _) in &self.blocks[at].next {
                let is_new = match &mut states[*next] {
                    Some(known) => {
                        let mut is_new = false;
                        for (known, new) in known.iter_mut().zip(&state) {
                            is_new |= *new & !*known != 0;
                            *known |= new
                        }
                        is_new
                    }
                    empty => {
                        *empty = Some(state.clone());
                        true
                    }
                };
                if is_new {
                    todo.insert(*next);
                }
            }
        }
        let mut told = Told::default();
        for (at, state) in states.into_iter().enumerate() {
            let Some(mut state) = state else { continue };
            for (n, act) in self.blocks[at].acts.iter().enumerate() {
                if let Do::Act(act) = act {
                    self.judge(&state, *act, Point { block: at, act: n }, &mut told, faults)
                }
                self.act(&mut state, *act)
            }
        }
    }

    // ---- errors

    fn judge(&self, state: &State, act: Act, here: Point, told: &mut Told, faults: &mut Vec<Found>) {
        let Act { how, place, at, .. } = act;
        if !self.code.locals[place.local.index()].mutable && place.len > 0 {
            let root = self.closest(Place { len: 0, ..place }).node;
            if !has(state, self.set_bit(root)) {
                // As long as it has no value, that is what is wrong, and not that it is not `mut`.
                faults.retain(|fault| {
                    fault.at != at
                        || fault.place != place
                        || !matches!(fault.what, What::Assigned(Fixed::NotMut) | What::LentMut(Fixed::NotMut))
                })
            }
        }
        let by = match how {
            How::Drop => return,
            How::Write if place.len == 0 => {
                let local = &self.code.locals[place.local.index()];
                let root = self.closest(place).node;
                if !act.is_first
                    && !local.mutable
                    && local.name.is_some()
                    && local.owner == self.id
                    && has(state, self.set_bit(root))
                {
                    let what = What::SetTwice { param: self.params.contains(&place.local.index()) };
                    faults.push(Found { what, place, at, by_pattern: false, moved: vec![] })
                }
                return;
            }
            How::Write => return self.judge_part(state, act, here, told, faults),
            How::Lend(_) | How::Capture(_) => Use::Borrow,
            How::Read | How::Move => Use::Use,
        };
        if let Some(gone) = self.gone(state, place, act.way, true) {
            self.tell(gone, place, by, at, here, told, faults)
        }
    }
    /// What of the place, or around it, may be gone. `parts`: also what is in it.
    fn gone(&self, state: &State, place: Place, way: Option<PlaceId>, parts: bool) -> Option<usize> {
        let Closest { node, steps } = self.closest(place);
        if has(state, node) {
            return Some(node);
        }
        // An element that nobody knows may be any.
        let any = match self.projs(place).get(steps) {
            None => parts,
            Some(Proj::Index(_)) => parts,
            Some(Proj::Sub { from, to }) if parts => {
                let elements = self.elements(way, steps).unwrap_or(u64::MAX).saturating_sub((*to).into());
                let is_in = |of: &usize| match self.first_step(*of, node) {
                    Some(Proj::At { index, from_end: false }) => (u64::from(*from)..elements).contains(&index.into()),
                    _ => true,
                };
                return self.within(node).filter(is_in).find(|node| has(state, *node));
            }
            Some(_) => false,
        };
        any.then(|| self.within(node).find(|node| has(state, *node))).flatten()
    }
    /// Whether what is known of the place is not of something that a pointer in it leads from.
    fn is_shallow(&self, place: Place) -> bool {
        let steps = self.closest(place).steps;
        !self.projs(place)[steps..].contains(&Proj::Deref)
    }
    /// How many elements the array has out of which this step leads.
    fn elements(&self, way: Option<PlaceId>, step: usize) -> Option<u64> {
        let way = self.code.way(way?);
        match kind(&Terms::new(self.terms), way.get(step)?.of.term()) {
            TyKind::Array(_, len) => length_of(self.terms, len),
            _ => None,
        }
    }
    /// The step that leads from one node towards another within it.
    fn first_step(&self, mut node: usize, around: usize) -> Option<Proj> {
        while let Some(parent) = self.nodes[node].parent {
            if parent == around {
                return self.nodes[node].proj;
            }
            node = parent
        }
        None
    }
    /// A part is assigned: what it is a part of has to be there.
    fn judge_part(&self, state: &State, act: Act, here: Point, told: &mut Told, faults: &mut Vec<Found>) {
        let Act { place, way, at, .. } = act;
        let way = way.map_or(&[][..], |id| self.code.way(id));
        for n in (0..place.len as usize).rev() {
            let base = Place { len: n as u32, ..place };
            let from = way.get(n).map(|step| step.from);
            let (by, is_last, gone) = match (self.projs(place)[n], from) {
                (Proj::Deref, _) => (Use::Use, true, self.gone(state, base, None, false)),
                (Proj::Field { .. }, Some(Within::HasDrop)) => {
                    (Use::PartOfDrop, true, self.gone(state, base, None, true))
                }
                // `U { a: 1 }` is written as a temporary and its one field.
                (Proj::Field { .. }, Some(Within::Union)) if self.code.locals[place.local.index()].name.is_none() => {
                    return;
                }
                (Proj::Field { .. }, Some(Within::Union)) => {
                    // If it was moved, a new field is a new value.
                    let gone = self.gone(state, base, None, false);
                    (Use::Part, false, gone.filter(|gone| self.origins(*gone, base, here).is_empty()))
                }
                (Proj::Field { .. }, _) => {
                    (Use::Part, false, self.gone(state, base, None, false).filter(|_| self.is_shallow(base)))
                }
                _ => (Use::Part, false, None),
            };
            if let Some(gone) = gone {
                return self.tell(gone, base, by, at, here, told, faults);
            }
            if is_last {
                return;
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn tell(
        &self,
        gone: usize,
        place: Place,
        by: Use,
        at: Spot,
        here: Point,
        told: &mut Told,
        faults: &mut Vec<Found>,
    ) {
        let moved = self.origins(gone, place, here);
        if moved.is_empty() {
            // Once for each variable.
            if told.not_set.contains(&place.local) {
                return;
            }
            told.not_set.push(place.local);
            let what = match by {
                Use::Part => What::PartOfNotSet { drops: false },
                Use::PartOfDrop => What::PartOfNotSet { drops: true },
                Use::Use | Use::Borrow => What::NotSet { sometimes: self.was_set(place, here) },
            };
            faults.push(Found { what, place, at, by_pattern: false, moved: vec![] });
            return;
        }
        // Once for the same moves, unless what is used now is larger.
        let key: Vec<Point> = moved.iter().map(|(at, _)| *at).collect();
        if let Some((_, known)) = told.moved.iter_mut().find(|(k, _)| *k == key) {
            if known.local == place.local && self.projs(*known).starts_with(self.projs(place)) {
                return;
            }
            *known = place
        } else {
            told.moved.push((key, place))
        }
        let Closest { node, steps } = self.closest(place);
        let partly = gone != node && self.is_within(gone, node);
        let mut tokens: Vec<Spot> = moved.into_iter().map(|(_, at)| at).collect();
        tokens.sort_unstable();
        tokens.dedup();
        // It is named by what was moved, not by the part of it that is used now.
        let place = Place { len: steps as u32, ..place };
        faults.push(Found { what: What::Moved { by, partly }, place, at, by_pattern: false, moved: tokens })
    }
    fn end_of(&self, block: usize) -> Point {
        Point { block, act: self.blocks[block].acts.len() }
    }
    /// Whether there is a way here on which it was set.
    fn was_set(&self, place: Place, here: Point) -> bool {
        let sets = |act: &Do| {
            matches!(act, Do::Act(act) if act.how == How::Write && act.place.local == place.local
            && act.place.len == 0)
        };
        let mut seen = BTreeSet::new();
        let mut todo = vec![here];
        while let Some(Point { block: at, act: end }) = todo.pop() {
            if self.blocks[at].acts[..end].iter().any(sets) {
                return true;
            }
            for (from, block) in self.blocks.iter().enumerate() {
                if block.next.iter().any(|(next, _)| *next == at) && seen.insert(from) {
                    todo.push(Point { block: from, act: block.acts.len() })
                }
            }
        }
        false
    }
    /// The moves that may have led to its being gone, found backwards.
    fn origins(&self, gone: usize, place: Place, here: Point) -> Vec<(Point, Spot)> {
        let mut before: Vec<Vec<usize>> = vec![Vec::new(); self.blocks.len()];
        for (at, block) in self.blocks.iter().enumerate() {
            block.next.iter().for_each(|(next, _)| before[*next].push(at))
        }
        let node = self.closest(place).node;
        let is_ours = |other: usize| self.is_within(other, node) || self.is_within(node, other) || other == gone;
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut todo = vec![here];
        // What was moved in an earlier round of a loop is not the reason if there was no value before the first.
        let mut around = Vec::new();
        let mut is_there = true;
        loop {
            let Some(Point { block: at, act: end }) = todo.pop() else {
                if !is_there || around.is_empty() {
                    break;
                }
                todo.append(&mut around);
                continue;
            };
            let mut goes_on = true;
            for n in (0..end).rev() {
                match self.blocks[at].acts[n] {
                    Do::End(local) if self.roots[local.index()] == Some(self.nodes[node].root) => goes_on = false,
                    Do::Act(Act { how: How::Move, place, way, at: tok, .. }) => {
                        let Some(len) = self.owned(place, way) else { continue };
                        let other = self.closest(Place { len: len as u32, ..place }).node;
                        if is_ours(other) {
                            let here = Point { block: at, act: n };
                            if !found.contains(&(here, tok)) {
                                found.push((here, tok))
                            }
                            // What came before does not matter, if all of it went.
                            goes_on = !self.is_within(node, other)
                        }
                    }
                    Do::Act(Act { how: How::Write, place, way, .. }) => {
                        let Some(len) = self.owned(place, way) else { continue };
                        let Closest { node: other, steps } = self.closest(Place { len: len as u32, ..place });
                        if steps == len && self.is_within(gone, other) {
                            goes_on = false
                        }
                    }
                    _ => {}
                }
                if !goes_on {
                    break;
                }
            }
            if goes_on {
                is_there &= at != BEGIN || self.is_given(place.local);
                for from in &before[at] {
                    if seen.insert(*from) {
                        let is_back = self.blocks[*from].order >= self.blocks[at].order;
                        let list = if is_back { &mut around } else { &mut todo };
                        list.push(self.end_of(*from))
                    }
                }
            }
        }
        found.sort_unstable();
        found
    }
}

/// What was told already.
#[derive(Default)]
struct Told {
    not_set: Vec<LocalId>,
    moved: Vec<(Vec<Point>, Place)>,
}
