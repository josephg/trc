//! `a | b if guard`: rustc tries one alternative after the other, and runs the guard for each that fits. If no two of
//! them can fit the same value, the first one that fits is the only one, and there is nothing to do.
//!  Else each choice of alternatives has a test of its own, behind the one before it, and behind each test runs the
//! guard. It is read once, so there is one set of types, closures and errors; its finished instructions are copied. So
//! no jump leads back but to the start of a loop, which builds with assertions check for each body.

use crate::check::Check;
use crate::code::open::{Code, Inst};
use crate::code::*;
use crate::door::Door;
use crate::emit::{FnCx, Moved, Position, What};
use crate::pat::{Pat, PatId};
use crate::told::{Tell, TellId};
use std::ops::Range;

/// Of each `|` that is met on the way, which alternative is tested.
pub type Row = Vec<(PatId, u32)>;
/// More than so many tests of one arm are not written.
const MOST_ROWS: usize = 1000;

/// A guard that has to run at one more place.
pub struct GuardCopy {
    pub f: ClosureId,
    /// Where it stands, the labels that were made in it, and the copies of guards within it, by their numbers.
    pub from: Position,
    pub to: Position,
    pub labels: Range<u32>,
    pub inner: Range<usize>,
    /// Where it runs, too, and the instruction there that reads its result. None if the body of the arm is copied
    /// with it.
    pub at: Position,
    pub result: Option<InstId>,
}

impl<W: Door> Check<'_, '_, W> {
    /// All choices that a pattern has, in the order in which they are tried. `None`: too many.
    pub fn rows(&self, n: PatId) -> Option<Vec<Row>> {
        match self.s.pats[n].pat {
            Pat::Or { subs, .. } => {
                let mut rows = Vec::new();
                for (i, sub) in (0..).zip(self.subs(subs)) {
                    rows.extend(self.rows(sub)?.into_iter().map(|row| [&[(n, i)], &row[..]].concat()))
                }
                (rows.len() <= MOST_ROWS).then_some(rows)
            }
            Pat::Bind { sub: Some(sub), .. } | Pat::Ref { sub, .. } => self.rows(sub),
            Pat::Ctor { subs, .. } | Pat::Tuple { subs } | Pat::Slice { subs } => {
                let mut rows = vec![Row::new()];
                for sub in self.subs(subs) {
                    let more = self.rows(sub)?;
                    if rows.len() * more.len() > MOST_ROWS {
                        return None;
                    }
                    let with_more =
                        |row: &Row| more.iter().map(|more| [&row[..], &more[..]].concat()).collect::<Vec<_>>();
                    rows = rows.iter().flat_map(with_more).collect();
                }
                Some(rows)
            }
            _ => Some(vec![Row::new()]),
        }
    }

    /// Copies the guards, when all that was to be told of their instructions later is told.
    pub fn copy_guards(&mut self) {
        let copies = std::mem::take(&mut self.s.guard_copies);
        for done in self.s.done.iter_mut().flatten() {
            done.moved.sort_by_key(|piece| piece.insts.from)
        }
        let known: Vec<usize> = self
            .s
            .done
            .iter()
            .map(|done| done.as_ref().map_or(0, |f| f.moved.len()))
            .collect();
        let mut made: Vec<Made> = Vec::with_capacity(copies.len());
        // Those within a guard were noted before it.
        for copy in &copies {
            let f = self.s.done[copy.f.index()].as_mut().expect("every function has ended");
            let new = Copier::new(f, &mut self.s.out, copy, &made).copy(copy, known[copy.f.index()], &made);
            made.push(new)
        }
    }
}

/// What one copy has added to its function, each at the end of a list.
struct Made {
    f: ClosureId,
    insts: Range<u32>,
    events: Range<u32>,
    labels: Range<u32>,
    moved: Range<usize>,
}

/// Instructions that are copied, with what belongs to them, and where the copy of each begins.
struct Source {
    insts: Range<u32>,
    events: Range<u32>,
    labels: Range<u32>,
    inst_to: u32,
    event_to: u32,
    label_to: u32,
}

struct Copier<'a> {
    f: &'a mut FnCx,
    out: &'a mut Code,
    /// The guard itself, then the copies of guards that run within it. In each list they stand in this order.
    sources: Vec<Source>,
}

impl<'a> Copier<'a> {
    fn new(f: &'a mut FnCx, out: &'a mut Code, copy: &GuardCopy, made: &[Made]) -> Self {
        let GuardCopy { from, to, labels, inner, .. } = copy;
        let (mut inst_to, mut event_to) = (f.code.insts.len() as u32, f.events.len() as u32);
        let mut label_to = f.code.labels.len() as u32;
        let guard = (from.inst..to.inst, from.event..to.event, labels.clone());
        // Not those in closures: these are not copied.
        let within = made[inner.clone()]
            .iter()
            .filter(|made| made.f == copy.f)
            .map(|made| (made.insts.clone(), made.events.clone(), made.labels.clone()));
        let mut sources = Vec::new();
        for (insts, events, labels) in std::iter::once(guard).chain(within) {
            let (insts_len, events_len, labels_len) = (insts.len() as u32, events.len() as u32, labels.len() as u32);
            sources.push(Source { insts, events, labels, inst_to, event_to, label_to });
            (inst_to, event_to, label_to) = (inst_to + insts_len, event_to + events_len, label_to + labels_len);
        }
        Copier { f, out, sources }
    }

    /// `known`: how many moved pieces there were before the first copy, sorted by where they stand.
    fn copy(mut self, copy: &GuardCopy, known: usize, made: &[Made]) -> Made {
        let (first_inst, first_event) = (self.f.code.insts.len() as u32, self.f.events.len() as u32);
        let (first_label, first_moved) = (self.f.code.labels.len() as u32, self.f.moved.len());
        for i in 0..self.sources.len() {
            for at in self.sources[i].insts.clone() {
                let inst = self.changed(at);
                let tok = self.f.code.at[at as usize];
                self.f.code.insts.push(inst);
                self.f.code.at.push(tok)
            }
            for at in self.sources[i].events.clone() {
                let what = self.event(self.f.events[at as usize]);
                self.f.events.push(what)
            }
            for id in self.sources[i].labels.clone() {
                let at = self.f.code.labels[id as usize].at;
                // One that was never put has no place.
                self.f.code.labels.push(Label { at: self.inst(at).unwrap_or(at) })
            }
        }
        let stands = |piece: &Moved| piece.insts.from;
        let from = self.f.moved[..known].partition_point(|piece| stands(piece) < copy.from.inst);
        let to = self.f.moved[..known].partition_point(|piece| stands(piece) < copy.to.inst);
        let within = made[copy.inner.clone()].iter().filter(|made| made.f == copy.f).flat_map(|made| made.moved.clone());
        for i in (from..to).chain(within) {
            let Moved { insts, events } = self.f.moved[i];
            let piece = Moved::new(
                self.position(insts.at, events.at),
                self.position(insts.from, events.from),
                self.position(insts.to, events.to),
            );
            self.f.moved.push(piece)
        }
        let guard = &self.sources[0];
        let (from, to) = (guard.position(copy.from.inst, copy.from.event), guard.position(copy.to.inst, copy.to.event));
        self.f.moved.push(Moved::new(copy.at, from, to));
        // BACK: what waits for the guard's result reads that of this copy.
        if let Some(result) = copy.result {
            let read = self.f.code.insts[result.index()].a;
            self.f.code.insts[result.index()].a = self.operand(read)
        }
        Made {
            f: copy.f,
            insts: first_inst..self.f.code.insts.len() as u32,
            events: first_event..self.f.events.len() as u32,
            labels: first_label..self.f.code.labels.len() as u32,
            moved: first_moved..self.f.moved.len(),
        }
    }

    /// Where the copy of something is that may stand at the end of a piece.
    fn position(&self, inst: u32, event: u32) -> Position {
        let i = self.sources.partition_point(|s| s.insts.end < inst);
        self.sources[i].position(inst, event)
    }
    /// Where the copy of an instruction stands.
    fn inst(&self, at: u32) -> Option<u32> {
        let source = &self.sources.get(self.sources.partition_point(|s| s.insts.end <= at))?;
        source.insts.contains(&at).then(|| source.inst_to + at - source.insts.start)
    }
    fn inst_id(&self, id: InstId) -> InstId {
        self.inst(id.index() as u32).map_or(id, |at| InstId::new(at as usize))
    }
    fn label(&self, id: LabelId) -> LabelId {
        let source = self.sources.get(self.sources.partition_point(|s| s.labels.end <= id.0));
        match source {
            Some(source) if source.labels.contains(&id.0) => LabelId(source.label_to + id.0 - source.labels.start),
            _ => id,
        }
    }
    fn operand(&mut self, bits: u32) -> u32 {
        self.new_operand(Operand::of_bits(bits)).bits()
    }
    fn new_operand(&mut self, op: Operand) -> Operand {
        match op.view() {
            _ if op == Operand::NOTHING => op,
            View::Value(inst) => Operand::result(Some(self.inst_id(inst))),
            View::Copy(place) => Operand::copy(self.place(place)),
            View::Move(place) => Operand::moved(self.place(place)),
            View::Const(_) => op,
        }
    }
    /// The same place, but for an index that was worked out in the guard.
    fn place(&mut self, id: PlaceId) -> PlaceId {
        let Place { local, from, len } = self.out.places[id.index()];
        let projs = from as usize..(from + len) as usize;
        let is_own = |proj: &Proj| matches!(proj, Proj::Index(op) if op.inst().is_some_and(|i| self.inst_id(i) != i));
        if !self.out.projs[projs.clone()].iter().any(is_own) {
            return id;
        }
        let mut new = Vec::new();
        for i in projs {
            new.push(match self.out.projs[i] {
                Proj::Index(op) => Proj::Index(self.new_operand(op)),
                proj => proj,
            })
        }
        let from = self.out.projs.len() as u32;
        self.out.projs.extend(new);
        self.out.places.push(Place { local, from, len });
        PlaceId::new(self.out.places.len() - 1)
    }
    fn list(&mut self, from: u32, count: u32) -> u32 {
        let new = self.out.lists.len() as u32;
        for i in from..from + count {
            let op = self.new_operand(self.out.lists[i as usize]);
            self.out.lists.push(op)
        }
        new
    }

    fn changed(&mut self, at: u32) -> Inst {
        let inst = self.f.code.insts[at as usize];
        let Inst { op, n, a, b, .. } = inst;
        match op {
            Op::Nop | Op::Closure | Op::Unreachable => inst,
            Op::Use | Op::Un | Op::Cast | Op::Coerce | Op::Repeat | Op::Return => Inst { a: self.operand(a), ..inst },
            Op::Bin => Inst { a: self.operand(a), b: self.operand(b), ..inst },
            Op::Borrow | Op::Variant | Op::Len | Op::Drop => Inst { a: self.place(PlaceId(a)).0, ..inst },
            Op::Bounds | Op::Store => Inst { a: self.place(PlaceId(a)).0, b: self.operand(b), ..inst },
            Op::Make => Inst { a: self.list(a, b), ..inst },
            Op::Call | Op::Format => Inst { a: self.list(a, n.into()), ..inst },
            Op::Join => {
                // What changes a value on its way goes by where the instruction stands, so this one has its own join.
                let Join { place, changes } = &self.out.joins[a as usize];
                let change = changes.iter().find(|(before, _)| at < *before).map(|(_, change)| *change);
                let new = self.inst(at).expect("it is copied");
                let join = Join {
                    place: *place,
                    changes: change.map(|change| (new + 1, change)).into_iter().collect(),
                };
                self.out.joins.push(join);
                Inst { a: self.out.joins.len() as u32 - 1, b: self.operand(b), ..inst }
            }
            Op::Jump => Inst { a: self.label(LabelId(a)).0, ..inst },
            Op::Yield => {
                let Rest { to, takes, .. } = self.f.code.rests[b as usize];
                let rest = Rest { to: self.label(to), takes, drops: None };
                self.f.code.rests.push(rest);
                Inst { a: self.operand(a), b: self.f.code.rests.len() as u32 - 1, ..inst }
            }
            Op::Unless => Inst { a: self.operand(a), b: self.label(LabelId(b)).0, ..inst },
            Op::Exit => Inst { b: self.label(LabelId(b)).0, ..inst },
            Op::Switch => {
                let from = self.out.cases.len() as u32;
                for i in b..b + u32::from(n) {
                    let (value, label) = self.out.cases[i as usize];
                    self.out.cases.push((value, self.label(label)))
                }
                Inst { a: self.operand(a), b: from, ..inst }
            }
        }
    }
    fn event(&mut self, what: What) -> What {
        match what {
            What::Look(inst) => What::Look(self.inst_id(inst)),
            What::Drop { path, inst, stored } => What::Drop { path, inst: self.inst_id(inst), stored },
            What::Open { label, depth } => What::Open { label: self.label(label), depth },
            What::Like { label, like } => What::Like { label: self.label(label), like: self.label(like) },
            What::Edge(label) => What::Edge(self.label(label)),
            What::Place { label, from_above } => What::Place { label: self.label(label), from_above },
            What::Loop { label, depth } => What::Loop { label: self.label(label), depth },
            What::Full(_)
            | What::Empty(_)
            | What::Enter { .. }
            | What::Leave(_)
            | What::Capture(_)
            | What::Call(..) => what,
            What::Told(id) => {
                let (inst, tell) = self.f.telling.list[id.index()];
                let tell = match tell {
                    Tell::Label(label) => Tell::Label(self.label(label)),
                    Tell::Valued(op, ty) => Tell::Valued(self.new_operand(op), ty),
                    tell => tell,
                };
                // One at the end of the guard stands behind its last instruction.
                let i = self.sources.partition_point(|s| s.insts.end < inst);
                let inst = self.sources[i].position(inst, self.sources[i].events.start).inst;
                self.f.telling.list.push((inst, tell));
                What::Told(TellId::new(self.f.telling.list.len() - 1))
            }
        }
    }
}

impl Source {
    /// Where the copy of something in it is.
    fn position(&self, inst: u32, event: u32) -> Position {
        Position {
            inst: self.inst_to + inst - self.insts.start,
            event: self.event_to + event - self.events.start,
        }
    }
}

/// An instruction that leads back, and not to the start of a loop. There should be none.
pub fn leads_back(done: &FnCx, code: &crate::code::FnCode, cases: &[(u128, LabelId)]) -> Option<InstId> {
    let whole = [(0, code.insts.len() as u32)];
    let order = if code.order.is_empty() {
        &whole[..]
    } else {
        &code.order[..]
    };
    let mut runs = vec![0; code.insts.len()];
    for (n, inst) in order.iter().flat_map(|(from, to)| *from..*to).enumerate() {
        runs[inst as usize] = n
    }
    let mut is_loop = vec![false; code.labels.len()];
    for what in &done.events {
        if let What::Loop { label, .. } = what {
            is_loop[label.index()] = true
        }
    }
    let leads_back = |(at, inst): &(usize, &crate::code::Inst)| {
        let back = |label: LabelId| {
            let to = code.labels[label.index()].at as usize;
            runs.get(to).is_some_and(|to| *to <= runs[*at]) && !is_loop[label.index()]
        };
        match inst.op {
            Op::Jump => back(LabelId(inst.a)),
            Op::Unless | Op::Exit => back(LabelId(inst.b)),
            Op::Switch => cases[inst.b as usize..][..inst.n as usize]
                .iter()
                .any(|(_, label)| back(*label)),
            _ => false,
        }
    };
    let found = code.insts.iter().enumerate().find(leads_back);
    found.map(|(at, _)| InstId::new(at))
}
