//! The tables of a project that stays: terms, sets of bounds and answers go when nobody holds them any more, and an
//! edit takes back the answers that it may have changed.
//!
//! Until `begin_edits` nothing of this is there, and a process that ends pays nothing for it. From then on:
//!
//! - **Each entry is counted by who holds it.** Entries hold each other: a term its children, a set its bounds, an
//!   answer its question, its value and what it has read. These counts are kept here. What others hold, such as rows
//!   of items and the results of facts, they say by `hold` and `release`.
//! - **Some only know each other.** A type knows the reference to it, a goal its answer, a set of bounds those that it
//!   was cut down to. When the one that is known goes, it is forgotten there.
//! - **While threads ask, nothing goes.** They only enter. `absorb` counts what is new, and `sweep` gives up what of it
//!   nobody has come to hold. So a number never changes its meaning under somebody who uses it.
//!
//! **An edit** says what it changes, by `change` and its like. The answers that have read it are emptied, and those
//! that have read these. The question keeps its number, and the old answer lies beside it. Then:
//!
//! 1. `wanted` names those that somebody outside has read. They are asked again.
//! 2. `absorb` compares them with the old ones, and `take_changed` says which came out differently.
//! 3. `drop_unwanted` forgets the others.
//!
//! **What must hold after that:** an answer that is held is there, and has read only answers that are there.
use crate::{
    env::Envs,
    heads::Head,
    ids::*,
    items::Scheme,
    known::*,
    readers::{Part, Reader, Readers},
    reads::{Read, ReadKind},
    solve::implied_by,
    term::*,
    terms::Terms,
    trial::{Mistake, Trial},
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::Ordering::Relaxed;

/// Something that is counted.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Held {
    Term(Term),
    Text(TextId),
    Env(EnvId),
    /// By the number of its table.
    Answer(usize, AnswerId),
    /// What an answer says about lifetimes. It holds the answer, but the answer does not hold it: it has read the
    /// answer itself, and would else keep itself alive.
    Lifetimes(usize, AnswerId),
}

pub struct Tables {
    pub terms: Global,
    pub envs: Envs,
    pub known: [Known; Known::TABLES],
    edits: Option<Box<Edits>>,
    pub trial: Trial,
}

/// How many hold an answer.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Uses {
    /// Other answers, and what it says about lifetimes as one.
    inner: u32,
    /// Those who said so by `hold`.
    outer: u32,
    /// Who holds what it says about lifetimes: all, and those who said so by `hold_read`.
    lifetimes: u32,
    outer_lifetimes: u32,
}
impl Uses {
    fn is_wanted(self) -> bool {
        self.outer > 0 || self.outer_lifetimes > 0
    }
}

/// What an answer was before an edit.
enum Old {
    Whole(Made),
    /// Only what it says about lifetimes may have changed.
    Lifetimes(Box<OfLifetimes>),
    /// Nobody outside wants it, but another old answer has read it.
    Unwanted,
}

type Slot = (usize, AnswerId);

#[derive(Default)]
struct Edits {
    terms: Vec<u32>,
    texts: Vec<u32>,
    envs: Vec<u32>,
    answers: [Vec<Uses>; Known::TABLES],
    readers: Readers,
    old: FxHashMap<Slot, Old>,
    /// Those among them that hang on something which may come out as before.
    doubtful: FxHashSet<Slot>,
    /// Outside readers of these have to look again.
    changed: Vec<Read>,
    /// Counted, but maybe held by nobody.
    unswept: Vec<Held>,
}

/// A question that has to be asked again, in the table with this number.
#[derive(Clone, Copy, Debug)]
pub struct Wanted {
    pub table: usize,
    pub id: AnswerId,
    pub goal: Term,
    pub env: EnvId,
    /// Somebody wants to know what the answer says about lifetimes.
    pub lifetimes: bool,
}

/// How much there is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sizes {
    pub terms: u32,
    pub texts: usize,
    pub envs: u32,
    pub answers: [usize; Known::TABLES],
}

fn parts_of_reads(reads: &[Read], f: &mut impl FnMut(Held)) {
    for read in reads {
        if let Some(held) = read.holds() {
            f(held);
        }
    }
}
impl Read {
    /// What has to stay as long as somebody has read this: else its number would come to mean something else, and an
    /// edit of the new one would not find the reader.
    pub fn holds(self) -> Option<Held> {
        match self.kind() {
            ReadKind::Mark => Some(Held::Term(Term::from_bits(self.number()))),
            ReadKind::Answer => {
                let (table, id) = self.place_of_answer();
                Some(Held::Answer(table, id))
            }
            ReadKind::Lifetimes => {
                let (table, id) = self.place_of_answer();
                Some(Held::Lifetimes(table, id))
            }
            _ => None,
        }
    }
}
fn parts_of_made(made: &Made, f: &mut impl FnMut(Held)) {
    made.found.value.into_iter().for_each(|value| f(Held::Term(value)));
    parts_of_reads(&made.reads, f);
}
fn parts_of_lifetimes(found: &OfLifetimes, f: &mut impl FnMut(Held)) {
    found
        .rules
        .iter()
        .for_each(|rule| rule.each_term(&mut |term| f(Held::Term(term))));
    parts_of_reads(&found.reads, f);
}
fn parts_of_old(old: &Old, f: &mut impl FnMut(Held)) {
    match old {
        Old::Whole(made) => {
            parts_of_made(made, f);
            if let Some(found) = made.lifetimes.get() {
                parts_of_lifetimes(found, f);
            }
        }
        Old::Lifetimes(found) => parts_of_lifetimes(found, f),
        Old::Unwanted => {}
    }
}
fn parts_of_term(kind: Kind, children: &[Term], f: &mut impl FnMut(Held)) {
    kind.text().into_iter().for_each(|text| f(Held::Text(text)));
    children.iter().for_each(|&child| f(Held::Term(child)));
}
fn parts_of_bounds(bounds: &[Scheme], f: &mut impl FnMut(Held)) {
    for &Scheme { erased, written } in bounds {
        f(Held::Term(erased));
        f(Held::Term(written));
    }
}

fn grow<X: Clone + Default>(all: &mut Vec<X>, len: usize) {
    if all.len() < len {
        all.resize(len, X::default());
    }
}
impl Edits {
    fn hold(&mut self, what: Held) {
        match what {
            Held::Term(t) => self.terms[t.place()] += 1,
            Held::Text(id) => self.texts[id.0 as usize] += 1,
            Held::Env(id) => self.envs[id.0 as usize] += 1,
            Held::Answer(table, id) => self.answers[table][id.0 as usize].inner += 1,
            Held::Lifetimes(table, id) => {
                let uses = &mut self.answers[table][id.0 as usize];
                uses.lifetimes += 1;
                uses.inner += u32::from(uses.lifetimes == 1);
            }
        }
    }
    /// Whether that was the last one.
    fn let_go(&mut self, what: Held) -> bool {
        let count = match what {
            Held::Term(t) => &mut self.terms[t.place()],
            Held::Text(id) => &mut self.texts[id.0 as usize],
            Held::Env(id) => &mut self.envs[id.0 as usize],
            Held::Answer(table, id) => {
                let uses = &mut self.answers[table][id.0 as usize];
                uses.inner = uses.inner.checked_sub(1).expect("an answer is let go more often than held");
                return *uses == Uses::default();
            }
            Held::Lifetimes(table, id) => &mut self.answers[table][id.0 as usize].lifetimes,
        };
        *count = count.checked_sub(1).expect("something is let go more often than it was held");
        *count == 0
    }
    fn is_unused(&self, what: Held) -> bool {
        match what {
            Held::Term(t) => self.terms[t.place()] == 0,
            Held::Text(id) => self.texts[id.0 as usize] == 0,
            Held::Env(id) => self.envs[id.0 as usize] == 0,
            Held::Answer(table, id) => self.answers[table][id.0 as usize] == Uses::default(),
            Held::Lifetimes(table, id) => self.answers[table][id.0 as usize].lifetimes == 0,
        }
    }
}

/// Whatever an answer has read, and what it says about lifetimes.
fn each_read(terms: &Global, known: &[Known], f: &mut dyn FnMut(Read, Reader)) {
    let terms = Terms::new(terms);
    let mut entries = vec![];
    for (table, known) in known.iter().enumerate() {
        for (id, answer) in known.iter() {
            index(&terms, table, id, answer, &mut entries);
            let reader = Reader { table: table as u8, id, part: Part::Lifetimes };
            let lifetimes = answer.made().and_then(|made| made.lifetimes.get());
            entries.extend(lifetimes.into_iter().flat_map(|l| &l.reads).map(|&read| (read, reader)));
            entries.drain(..).for_each(|(read, reader)| f(read, reader));
        }
    }
}

impl Tables {
    /// `sized`: the trait `Sized`, if there is one.
    pub fn new(sized: Option<TraitId>) -> Tables {
        let terms = Global::new();
        Tables {
            envs: Envs::new(&terms, sized),
            terms,
            known: Known::tables(),
            edits: None,
            trial: Trial::default(),
        }
    }
    pub fn sizes(&self) -> Sizes {
        Sizes {
            terms: self.terms.len(),
            texts: self.terms.text_count(),
            envs: self.envs.len(),
            answers: std::array::from_fn(|i| self.known[i].len()),
        }
    }
    pub fn has_edits(&self) -> bool {
        self.edits.is_some()
    }

    /// From now on everything is counted. Whoever holds something from before has to `hold` it, and then to `sweep`.
    pub fn begin_edits(&mut self) {
        assert!(self.edits.is_none(), "edits have begun already");
        self.edits = Some(Box::default());
        self.absorb();
        let pinned: Vec<Term> = self.terms.pinned().collect();
        for term in pinned {
            self.hold(Held::Term(term));
        }
        self.hold(Held::Env(Envs::EMPTY));
    }

    // ---- counts
    pub fn hold(&mut self, what: Held) {
        let edits = self.edits.as_mut().expect("counted once there are edits");
        match what {
            Held::Answer(table, id) => edits.answers[table][id.0 as usize].outer += 1,
            _ => edits.hold(what),
        }
    }
    pub fn release(&mut self, what: Held) {
        let edits = self.edits.as_mut().expect("counted once there are edits");
        let is_last = match what {
            Held::Answer(table, id) => {
                let uses = &mut edits.answers[table][id.0 as usize];
                uses.outer = uses.outer.checked_sub(1).expect("an answer is released more often than held");
                *uses == Uses::default()
            }
            _ => edits.let_go(what),
        };
        if is_last {
            self.free(vec![what]);
        }
    }
    /// For who has read this.
    pub fn hold_read(&mut self, read: Read) {
        let Some(held) = read.holds().filter(|_| !self.trial.has(Mistake::NotHeld(read.kind()))) else {
            return;
        };
        self.hold(held);
        if let Held::Lifetimes(table, id) = held {
            self.edits.as_mut().expect("asked above").answers[table][id.0 as usize].outer_lifetimes += 1;
        }
    }
    pub fn release_read(&mut self, read: Read) {
        let Some(held) = read.holds().filter(|_| !self.trial.has(Mistake::NotHeld(read.kind()))) else {
            return;
        };
        if let Held::Lifetimes(table, id) = held {
            let edits = self.edits.as_mut().expect("counted once there are edits");
            edits.answers[table][id.0 as usize].outer_lifetimes -= 1;
        }
        self.release(held);
    }
    pub fn hold_scheme(&mut self, scheme: Scheme) {
        self.hold(Held::Term(scheme.erased));
        self.hold(Held::Term(scheme.written));
    }
    pub fn release_scheme(&mut self, scheme: Scheme) {
        self.release(Held::Term(scheme.erased));
        self.release(Held::Term(scheme.written));
    }
    /// Gives up what nobody holds, and what was only held by it.
    fn free(&mut self, mut todo: Vec<Held>) {
        let edits = self.edits.as_mut().expect("counted once there are edits");
        while let Some(what) = todo.pop() {
            let mut parts = vec![];
            let mut add = |part| parts.push(part);
            match what {
                Held::Term(term) => {
                    let (kind, children) = self.terms.take(term, self.trial);
                    parts_of_term(kind, &children, &mut add);
                }
                Held::Text(id) => self.terms.take_text(id),
                Held::Env(id) => parts_of_bounds(&self.envs.take(id, self.trial), &mut add),
                Held::Answer(table, id) => {
                    let (goal, env, made) = self.known[table].take(&self.terms, id, self.trial);
                    if let Some(made) = made {
                        parts_of_old(&Old::Whole(made), &mut add);
                    }
                    if let Some(old) = edits.old.remove(&(table, id)) {
                        parts_of_old(&old, &mut add);
                    }
                    add(Held::Term(goal));
                    add(Held::Env(env));
                }
                Held::Lifetimes(table, id) => {
                    if let Some(found) = self.known[table].take_lifetimes(id) {
                        parts_of_lifetimes(&found, &mut add);
                    }
                    if matches!(edits.old.get(&(table, id)), Some(Old::Lifetimes(_))) {
                        let old = edits.old.remove(&(table, id)).expect("seen above");
                        parts_of_old(&old, &mut add);
                    }
                    add(Held::Answer(table, id));
                }
            }
            todo.extend(parts.into_iter().filter(|&part| edits.let_go(part)));
        }
    }

    /// Of an answer of which nobody has read what it says about lifetimes.
    fn drop_lifetimes(&mut self, table: usize, id: AnswerId) {
        let is_there = self.known[table].find_answer(id).is_some();
        let Some(found) = is_there.then(|| self.known[table].take_lifetimes(id)).flatten() else {
            return;
        };
        let edits = self.edits.as_mut().expect("counted once there are edits");
        let mut gone = vec![];
        parts_of_lifetimes(&found, &mut |part| gone.push(part));
        gone.retain(|&part| edits.let_go(part));
        self.free(gone);
    }
    /// Counts what was entered since this was called last, and compares answers that were made again with the old ones.
    pub fn absorb(&mut self) {
        let Some(edits) = &mut self.edits else {
            return;
        };
        grow(&mut edits.terms, self.terms.end() as usize);
        grow(&mut edits.texts, self.terms.text_end());
        grow(&mut edits.envs, self.envs.end() as usize);
        for (uses, known) in edits.answers.iter_mut().zip(&self.known) {
            grow(uses, known.end() as usize);
        }
        // First all that is new holds its parts.
        edits.unswept.extend(self.terms.take_new_texts().into_iter().map(Held::Text));
        for term in self.terms.take_new() {
            let node = self.terms.node(term);
            parts_of_term(node.kind, &node.children, &mut |part| edits.hold(part));
            edits.unswept.push(Held::Term(term));
        }
        for id in self.envs.take_new() {
            parts_of_bounds(self.envs.get(id).clauses(), &mut |part| edits.hold(part));
            edits.unswept.push(Held::Env(id));
        }
        let terms = Terms::new(&self.terms);
        let mut entries = vec![];
        let mut refilled = vec![];
        let mut with_lifetimes = vec![];
        for (table, known) in self.known.iter_mut().enumerate() {
            let (new, new_lifetimes) = known.take_new();
            for id in new {
                let answer = known.get(id);
                edits.hold(Held::Term(answer.goal));
                edits.hold(Held::Env(answer.env));
                if let Some(made) = answer.made() {
                    parts_of_made(made, &mut |part| edits.hold(part));
                    index(&terms, table, id, answer, &mut entries);
                }
                edits.unswept.push(Held::Answer(table, id));
            }
            with_lifetimes.extend(new_lifetimes.into_iter().map(|id| (table, id)));
        }
        for (&(table, id), old) in &edits.old {
            if matches!(old, Old::Whole(_) | Old::Unwanted) && self.known[table].get(id).made().is_some() {
                refilled.push((table, id));
            }
        }
        for &(table, id) in &refilled {
            let answer = self.known[table].get(id);
            parts_of_made(answer.made().expect("made again"), &mut |part| edits.hold(part));
            index(&terms, table, id, answer, &mut entries);
        }
        for &(table, id) in &with_lifetimes {
            // It may have been emptied since.
            let Some(found) = self.known[table].get(id).made().and_then(|made| made.lifetimes.get()) else {
                continue;
            };
            parts_of_lifetimes(found, &mut |part| edits.hold(part));
            edits.unswept.push(Held::Lifetimes(table, id));
            let reader = Reader { table: table as u8, id, part: Part::Lifetimes };
            entries.extend(found.reads.iter().map(|&read| (read, reader)));
        }
        if self.trial.has(Mistake::NewAnswersUnknown) && !edits.terms.is_empty() && !edits.old.is_empty() {
            entries.clear();
        }
        if edits.readers.len() == 0 {
            // The beginning: these are all.
            let each = |f: &mut dyn FnMut(Read, Reader)| entries.iter().for_each(|&(read, reader)| f(read, reader));
            edits.readers.sort_anew(entries.len(), each);
        } else if entries.len() > 1 << 16 {
            let about = edits.readers.len() + entries.len();
            drop(entries);
            self.sort_readers(about);
        } else {
            let edits = self.edits.as_mut().expect("asked above");
            entries.into_iter().for_each(|(read, reader)| edits.readers.add(read, reader));
        }
        // Then the old ones let go.
        let mut gone = vec![];
        let edits = self.edits.as_mut().expect("asked above");
        for slot in refilled {
            let Some(Old::Whole(old)) = edits.old.remove(&slot) else {
                continue;
            };
            let now = self.known[slot.0].get(slot.1).found().expect("made again");
            if !is_same(&old.found, &now) {
                edits.changed.push(Read::answer(slot.0, slot.1));
            }
            parts_of_made(&old, &mut |part| gone.push(part));
            let uses = edits.answers[slot.0][slot.1 .0 as usize];
            match old.lifetimes.into_inner() {
                Some(lifetimes) if uses.lifetimes > 0 => drop(edits.old.insert(slot, Old::Lifetimes(lifetimes))),
                Some(lifetimes) => parts_of_lifetimes(&lifetimes, &mut |part| gone.push(part)),
                None => {}
            }
        }
        for slot in with_lifetimes {
            if !matches!(edits.old.get(&slot), Some(Old::Lifetimes(_))) {
                continue;
            }
            let made = self.known[slot.0].get(slot.1).made();
            let Some(now) = made.and_then(|made| made.lifetimes.get()) else {
                continue;
            };
            let Some(Old::Lifetimes(old)) = edits.old.remove(&slot) else {
                unreachable!("seen above")
            };
            if old.rules != now.rules {
                edits.changed.push(Read::lifetimes(slot.0, slot.1));
            }
            parts_of_lifetimes(&old, &mut |part| gone.push(part));
        }
        gone.retain(|&part| edits.let_go(part));
        self.free(gone);
    }
    fn sort_readers(&mut self, about: usize) {
        let edits = self.edits.as_mut().expect("readers are known once there are edits");
        edits.readers.sort_anew(about, |f| each_read(&self.terms, &self.known, f));
    }
    /// Gives up what was entered and nobody came to hold: the end of a build.
    pub fn sweep(&mut self, is_complete: bool) {
        self.absorb();
        if is_complete {
            self.end_doubt();
            // Whoever has read one of these was made again.
            self.take_changed();
        }
        self.drop_unwanted();
        let Some(edits) = &mut self.edits else {
            return;
        };
        for what in std::mem::take(&mut edits.unswept) {
            let is_there = match what {
                Held::Term(term) => self.terms.find_node(term).is_some(),
                Held::Text(id) => self.terms.has_text(id),
                Held::Env(id) => self.envs.find(id).is_some(),
                Held::Answer(table, id) => self.known[table].find_answer(id).is_some(),
                Held::Lifetimes(table, id) => {
                    // It has not come to hold its answer.
                    if self.edits.as_ref().expect("asked above").is_unused(what) {
                        self.drop_lifetimes(table, id);
                    }
                    false
                }
            };
            if is_there && self.edits.as_ref().expect("asked above").is_unused(what) {
                self.free(vec![what]);
            }
        }
        let edits = self.edits.as_ref().expect("asked above");
        if edits.readers.is_untidy() {
            self.sort_readers(edits.readers.len());
        }
        // Nobody reads the tables now, so their rows can grow.
        if self.terms.is_crowded() {
            self.terms.settle(self.terms.end() as usize / 2);
        }
        if self.envs.is_crowded() {
            self.envs.settle(self.envs.end() as usize / 2);
        }
        for known in &mut self.known {
            if known.is_crowded() {
                known.settle(known.end() as usize / 2);
            }
        }
    }

    // ---- edits
    /// Whether an answer, or what it says about lifetimes, has really read this. `None`: the goal itself says so, and
    /// not a goal below it.
    fn has_read(&self, terms: &Terms, reader: Reader, read: Read) -> Option<HasRead> {
        let answer = self.known[reader.table as usize].find_answer(reader.id)?;
        let made = answer.made()?;
        match reader.part {
            Part::Lifetimes => made.lifetimes.get()?.reads.contains(&read).then_some(HasRead::Noted),
            Part::Found if made.reads.contains(&read) => Some(HasRead::Noted),
            Part::Found if self.trial.has(Mistake::GoalsUnread) => None,
            Part::Found => implied_by(terms, answer.goal)
                .contains(&Some(read))
                .then_some(HasRead::ByGoal(answer.goal)),
        }
    }
    fn readers_of(&self, read: Read) -> Vec<(Reader, HasRead)> {
        let Some(edits) = &self.edits else {
            return vec![];
        };
        let terms = Terms::new(&self.terms);
        let mut found = vec![];
        let mut add = |reader| {
            if let Some(how) = self.has_read(&terms, reader, read) {
                found.push((reader, how));
            }
        };
        edits.readers.of(read).for_each(&mut add);
        // Who asks about a trait stands in the list only once.
        if matches!(read.kind(), ReadKind::Blanket | ReadKind::Special) {
            let of_trait = Read::of(ReadKind::Trait, read.number());
            edits.readers.of(of_trait).for_each(&mut add);
        }
        found
    }
    /// This may have changed: the answers that have read it are emptied, and those that have read these. How many.
    /// Whoever else has read it must be told by the caller.
    pub fn change(&mut self, read: Read) -> usize {
        let readers = self.readers_of(read).into_iter().map(|(reader, _)| reader).collect();
        self.empty(readers)
    }
    /// The answers that hang on whether there is an impl with this header, for types with this head or for any type.
    /// `fits` says whether a goal could be met by it. For an auto trait any impl for the head of a type counts,
    /// whatever its arguments are: it takes the built-in rule away.
    pub fn readers_of_impl(
        &self,
        of: TraitId,
        head: Option<Head>,
        is_auto: bool,
        mut fits: impl FnMut(Term) -> bool,
    ) -> Affected {
        let read = match head {
            Some(head) => Read::bucket(of, head),
            None => Read::of(ReadKind::Blanket, of.0),
        };
        let mut readers = self.readers_of(read);
        let is_whole = is_auto && !self.trial.has(Mistake::AutoTraitsAreCompared);
        readers.retain(|(_, how)| match *how {
            HasRead::ByGoal(goal) => is_whole || fits(goal),
            HasRead::Noted => true,
        });
        Affected(readers.into_iter().map(|(reader, _)| reader).collect())
    }
    /// For measurements: all answers that would be emptied with these, themselves included, if only what goals say
    /// themselves counted (`by_goals`) or everything that was noted. Nothing is emptied.
    pub fn reached_by(&self, affected: &Affected, by_goals: bool) -> FxHashSet<(usize, AnswerId)> {
        let mut todo: Vec<Reader> = affected.0.clone();
        let mut seen = FxHashSet::default();
        while let Some(reader) = todo.pop() {
            let slot = (usize::from(reader.table), reader.id);
            if reader.part == Part::Lifetimes || !seen.insert(slot) {
                continue;
            }
            if !by_goals {
                todo.extend(
                    self.readers_of(Read::answer(slot.0, slot.1))
                        .into_iter()
                        .map(|(reader, _)| reader),
                );
            }
        }
        seen
    }
    /// For measurements: who has read this, or only those whose goal says so.
    pub fn affected_by(&self, read: Read, by_goals: bool) -> Affected {
        let readers = self.readers_of(read).into_iter();
        let counts = |how: &HasRead| !by_goals || matches!(how, HasRead::ByGoal(_));
        Affected(readers.filter(|(_, how)| counts(how)).map(|(reader, _)| reader).collect())
    }
    pub fn change_these(&mut self, affected: Affected) -> usize {
        self.empty(affected.0)
    }
    /// The declarations of what these kinds name have changed so that marks on types may have: all types with one of
    /// them in it lose theirs. The marks that somebody may have read.
    pub fn change_marks(&mut self, is_changed: impl Fn(Kind) -> bool) -> Vec<Read> {
        #[derive(Clone, Copy, PartialEq)]
        enum Has {
            Unknown,
            It,
            Not,
        }
        fn look(terms: &Global, term: Term, is_changed: &impl Fn(Kind) -> bool, seen: &mut [Has]) -> bool {
            let node = terms.node(term);
            if !node.flags.any_of(Flags::DECLARED) {
                return false;
            }
            if seen[term.place()] == Has::Unknown {
                let has = is_changed(node.kind) || node.children.iter().any(|&t| look(terms, t, is_changed, seen));
                seen[term.place()] = if has { Has::It } else { Has::Not };
            }
            seen[term.place()] == Has::It
        }
        if self.trial.has(Mistake::MarksStay) {
            return vec![];
        }
        let mut seen = vec![Has::Unknown; self.terms.end() as usize];
        let mut changed = vec![];
        for (term, node) in self.terms.iter() {
            if node.marks.load(Relaxed) != 0 && look(&self.terms, term, &is_changed, &mut seen) {
                node.marks.store(0, Relaxed);
                changed.push(Read::of(ReadKind::Mark, term.bits()));
            }
        }
        if !self.trial.has(Mistake::MarksUnread) {
            for &read in &changed {
                self.change(read);
            }
        }
        changed
    }
    /// A build that was cancelled has left some in doubt. Nobody knows any more what for, so all count as changed.
    pub fn begin_build(&mut self) {
        if let Some(edits) = &mut self.edits {
            edits.doubtful.clear();
        }
    }
    /// What is behind an opaque type, or the like, will be made in the round that comes, and may be what it was. The
    /// answers that hang on it are emptied until then: who needs one asks, and so waits for what it hangs on. Their
    /// readers need not be told, as each of them hangs on the same thing himself.
    pub fn doubt(&mut self, read: Read) -> usize {
        if self.edits.is_none() || self.trial.has(Mistake::LateStays) {
            return 0;
        }
        let before: FxHashSet<Slot> = self.edits.as_ref().expect("asked above").old.keys().copied().collect();
        let count = self.change(read);
        let edits = self.edits.as_mut().expect("asked above");
        edits.doubtful.extend(edits.old.keys().filter(|slot| !before.contains(slot)));
        count
    }
    /// After a complete build: what was in doubt and is still held was right all the time. For all that it could hang
    /// on has come out as before; else its readers would have been made again, and would have asked.
    fn end_doubt(&mut self) {
        let Some(edits) = &mut self.edits else {
            return;
        };
        let doubtful = std::mem::take(&mut edits.doubtful);
        let mut todo: Vec<Slot> = doubtful
            .iter()
            .copied()
            .filter(|&(table, id)| edits.answers[table].get(id.0 as usize).is_some_and(|uses| uses.is_wanted()))
            .collect();
        while let Some(slot) = todo.pop() {
            if !doubtful.contains(&slot) {
                continue;
            }
            let Some(old) = edits.old.remove(&slot) else { continue };
            parts_of_old(&old, &mut |held| {
                if let Held::Answer(table, id) | Held::Lifetimes(table, id) = held {
                    todo.push((table, id));
                }
            });
            let known = &mut self.known[slot.0];
            match old {
                Old::Whole(made) => known.restore(&self.terms, slot.1, made),
                // Somebody has asked again, but not for the lifetimes.
                Old::Lifetimes(found) => known.restore_lifetimes(slot.1, found),
                Old::Unwanted => {}
            }
        }
    }
    fn empty(&mut self, mut todo: Vec<Reader>) -> usize {
        let mut count = 0;
        while let Some(Reader { table, id, part }) = todo.pop() {
            let slot = (usize::from(table), id);
            let known = &mut self.known[slot.0];
            let edits = self.edits.as_mut().expect("readers are known once there are edits");
            let was = edits.old.remove(&slot);
            let old = match (part, was) {
                (Part::Lifetimes, was @ Some(Old::Whole(_) | Old::Unwanted)) => was,
                (Part::Lifetimes, was) => {
                    let lifetimes = known.take_lifetimes(id);
                    if lifetimes.is_some() {
                        let readers = self.readers_of(Read::lifetimes(slot.0, id));
                        todo.extend(readers.into_iter().map(|(reader, _)| reader));
                    }
                    was.or(lifetimes.map(Old::Lifetimes))
                }
                (Part::Found, was) => match known.empty(&self.terms, id, self.trial) {
                    None => was,
                    Some(made) => {
                        count += 1;
                        if !self.trial.has(Mistake::ReadersNotEmptied) {
                            let mut add = |read| {
                                let readers = self.readers_of(read);
                                todo.extend(readers.into_iter().map(|(reader, _)| reader));
                            };
                            add(Read::answer(slot.0, id));
                            add(Read::lifetimes(slot.0, id));
                        }
                        if let Some(Old::Lifetimes(older)) = was {
                            let _ = made.lifetimes.set(older);
                        }
                        Some(Old::Whole(made))
                    }
                },
            };
            if let Some(old) = old {
                self.edits.as_mut().expect("asked above").old.insert(slot, old);
            }
        }
        count
    }
    /// The questions that were emptied and that somebody outside has read. They are to be asked again before the next
    /// facts are made, but for those that hang on something that only comes with these.
    pub fn wanted(&self) -> Vec<Wanted> {
        let Some(edits) = &self.edits else {
            return vec![];
        };
        let mut wanted: Vec<(Slot, Wanted)> = vec![];
        for &slot in edits.old.keys().filter(|slot| !edits.doubtful.contains(slot)) {
            let answer = self.known[slot.0].get(slot.1);
            let uses = edits.answers[slot.0][slot.1 .0 as usize];
            if uses.is_wanted() {
                let Answer { goal, env, .. } = *answer;
                wanted
                    .push((slot, Wanted { table: slot.0, id: slot.1, goal, env, lifetimes: uses.outer_lifetimes > 0 }));
            }
        }
        // The same order in each run.
        wanted.sort_by_key(|(slot, _)| *slot);
        wanted.into_iter().map(|(_, wanted)| wanted).collect()
    }
    /// These were asked. One that has no answer that others may use, as it runs too deep or hangs on what is not known
    /// yet, is another one than it was: its readers have to ask for themselves.
    pub fn were_asked(&mut self, wanted: &[Wanted]) {
        self.absorb();
        let Some(edits) = &mut self.edits else {
            return;
        };
        for wanted in wanted {
            let made = self.known[wanted.table].get(wanted.id).made();
            if made.is_none() && !self.trial.has(Mistake::MissingUntold) {
                edits.changed.push(Read::answer(wanted.table, wanted.id));
            }
            if wanted.lifetimes && made.is_none_or(|made| made.lifetimes.get().is_none()) {
                edits.changed.push(Read::lifetimes(wanted.table, wanted.id));
            }
        }
    }
    /// For measurements: all that were emptied, whether somebody wants them or not.
    pub fn all_emptied(&self) -> Vec<Wanted> {
        let edits = self.edits.as_ref().expect("counted once there are edits");
        let whole = edits.old.iter().filter(|(_, old)| matches!(old, Old::Whole(_)));
        let wanted = whole.map(|(&(table, id), _)| {
            let Answer { goal, env, .. } = *self.known[table].get(id);
            Wanted { table, id, goal, env, lifetimes: false }
        });
        wanted.collect()
    }
    /// What outside readers have to hear of: answers that came out differently.
    pub fn take_changed(&mut self) -> Vec<Read> {
        self.edits.as_mut().map_or(vec![], |edits| std::mem::take(&mut edits.changed))
    }
    /// After all that is wanted was asked: what is still empty is no use to anybody.
    pub fn drop_unwanted(&mut self) {
        self.absorb();
        let Some(edits) = &mut self.edits else {
            return;
        };
        let mut gone = vec![];
        for (&slot, old) in &mut edits.old {
            let uses = edits.answers[slot.0][slot.1 .0 as usize];
            let is_wanted = edits.doubtful.contains(&slot)
                || match old {
                    Old::Whole(_) => uses.is_wanted(),
                    Old::Lifetimes(_) => uses.outer_lifetimes > 0,
                    Old::Unwanted => true,
                };
            if !is_wanted {
                parts_of_old(old, &mut |part| gone.push(part));
                *old = Old::Unwanted;
            }
        }
        gone.retain(|&part| edits.let_go(part));
        self.free(gone);
        // The place itself goes when no other old answer has read it. One whose answer is there was only waiting for
        // what that says about lifetimes.
        let edits = self.edits.as_mut().expect("asked above");
        let unwanted = |old: &Old| matches!(old, Old::Unwanted);
        let slots: Vec<Slot> = edits
            .old
            .iter()
            .filter(|(_, old)| unwanted(old))
            .map(|(&slot, _)| slot)
            .collect();
        let mut unused = vec![];
        for slot in slots {
            let what = Held::Answer(slot.0, slot.1);
            if self.known[slot.0].get(slot.1).made().is_some() {
                edits.old.remove(&slot);
            } else if edits.is_unused(what) {
                unused.push(what);
            }
        }
        self.free(unused);
    }

    /// Counts can agree though some answers only hold each other: every one must be reached from outside.
    fn check_reached(&self, again: &Edits) -> Result<(), String> {
        let mut todo = vec![];
        for (table, all) in again.answers.iter().enumerate() {
            for (i, uses) in all.iter().enumerate() {
                let id = AnswerId(i as u32);
                todo.extend((uses.outer > 0).then_some(Held::Answer(table, id)));
                todo.extend((uses.outer_lifetimes > 0).then_some(Held::Lifetimes(table, id)));
            }
        }
        let mut seen: FxHashSet<Held> = FxHashSet::default();
        while let Some(what) = todo.pop() {
            if !seen.insert(what) {
                continue;
            }
            let mut add = |part| todo.push(part);
            match what {
                Held::Answer(table, id) => {
                    parts_of_made(self.known[table].get(id).made().expect("looked at before"), &mut add);
                }
                Held::Lifetimes(table, id) => {
                    let made = self.known[table].get(id).made().expect("looked at before");
                    let Some(found) = made.lifetimes.get() else {
                        return Err(format!("somebody has read the lifetimes of {id:?}, and they are not there"));
                    };
                    parts_of_lifetimes(found, &mut add);
                    add(Held::Answer(table, id));
                }
                _ => {}
            }
        }
        for (table, known) in self.known.iter().enumerate() {
            for (id, answer) in known.iter() {
                let lifetimes = answer.made().and_then(|made| made.lifetimes.get());
                if !seen.contains(&Held::Answer(table, id)) {
                    return Err(format!("the answer {id:?} in table {table} is only held by those that it holds"));
                }
                if lifetimes.is_some() && !seen.contains(&Held::Lifetimes(table, id)) {
                    return Err(format!("nobody has read what {id:?} in table {table} says about lifetimes"));
                }
            }
        }
        Ok(())
    }
    /// For tests: the goals of the answers that hold a term because of what they have read.
    pub fn readers_of_mark(&self, term: Term) -> Vec<Term> {
        let read = Read::of(ReadKind::Mark, term.bits());
        let all = self.known.iter().flat_map(|known| known.iter());
        all.filter(|(_, answer)| answer.noted_reads().contains(&read))
            .map(|(_, answer)| answer.goal)
            .collect()
    }

    /// For tests: the answers that hold one because of what they say about lifetimes.
    pub fn who_reads_for_lifetimes(&self, table: usize, id: AnswerId) -> Vec<AnswerId> {
        let reads = [Read::answer(table, id), Read::lifetimes(table, id)];
        let of = |answer: &Answer| {
            let found = answer.made().and_then(|made| made.lifetimes.get());
            found.is_some_and(|found| reads.iter().any(|read| found.reads.contains(read)))
        };
        self.known[table]
            .iter()
            .filter(|(_, answer)| of(answer))
            .map(|(id, _)| id)
            .collect()
    }
    /// For tests: who has read an answer, and how many outside have.
    pub fn who_reads(&self, table: usize, id: AnswerId) -> (Vec<AnswerId>, u32) {
        let read = Read::answer(table, id);
        let all = self.known[table].iter();
        let inner = all
            .filter(|(_, answer)| answer.noted_reads().contains(&read))
            .map(|(id, _)| id)
            .collect();
        let outer = self.edits.as_ref().map_or(0, |edits| edits.answers[table][id.0 as usize].outer);
        (inner, outer)
    }

    // ---- looking at everything from scratch
    /// Counts again who holds what, and looks whether all that only know each other are right. `outside`: all that was
    /// said by `hold`, and `reads` all by `hold_read`. Slow. Says what is wrong.
    pub fn check(&self, outside: &[Held], reads: &[Read]) -> Result<(), String> {
        let Some(edits) = &self.edits else {
            return Ok(());
        };
        let mut again = Edits {
            terms: vec![0; edits.terms.len()],
            texts: vec![0; edits.texts.len()],
            envs: vec![0; edits.envs.len()],
            answers: std::array::from_fn(|i| vec![Uses::default(); edits.answers[i].len()]),
            ..Edits::default()
        };
        for term in self.terms.pinned() {
            again.hold(Held::Term(term));
        }
        again.hold(Held::Env(Envs::EMPTY));
        for &what in outside {
            match what {
                Held::Answer(table, id) => again.answers[table][id.0 as usize].outer += 1,
                _ => again.hold(what),
            }
        }
        for &read in reads {
            match read.holds() {
                Some(Held::Answer(table, id)) => again.answers[table][id.0 as usize].outer += 1,
                Some(held @ Held::Lifetimes(table, id)) => {
                    again.hold(held);
                    again.answers[table][id.0 as usize].outer_lifetimes += 1;
                }
                Some(held) => again.hold(held),
                None => {}
            }
        }
        for (_, node) in self.terms.iter() {
            for &child in node.children.iter() {
                if self.terms.find_node(child).is_none() {
                    return Err(format!("a term of the kind {:?} has a child that is gone", node.kind));
                }
            }
            parts_of_term(node.kind, &node.children, &mut |part| again.hold(part));
        }
        for (_, env) in self.envs.iter() {
            parts_of_bounds(env.clauses(), &mut |part| again.hold(part));
        }
        for (table, known) in self.known.iter().enumerate() {
            for (id, answer) in known.iter() {
                again.hold(Held::Term(answer.goal));
                again.hold(Held::Env(answer.env));
                match answer.made() {
                    None => return Err(format!("the answer {id:?} in table {table} is held and empty")),
                    Some(made) => {
                        parts_of_made(made, &mut |part| again.hold(part));
                        if let Some(found) = made.lifetimes.get() {
                            parts_of_lifetimes(found, &mut |part| again.hold(part));
                        }
                    }
                }
                if known.find(self.terms.node(answer.goal), answer.goal, answer.env) != Some(id) {
                    return Err(format!("the answer {id:?} in table {table} is not found by its goal"));
                }
            }
        }
        if !edits.old.is_empty() {
            return Err(format!("{} old answers are left", edits.old.len()));
        }
        fn compare<X: PartialEq + std::fmt::Debug + Default>(
            what: &str,
            a: &[X],
            b: &[X],
            is_there: impl Fn(u32) -> bool,
        ) -> Result<(), String> {
            for (i, (counted, again)) in a.iter().zip(b).enumerate() {
                if counted != again {
                    return Err(format!("{what} {i} is counted as {counted:?} and held {again:?}"));
                }
                let is_there = is_there(i as u32);
                if is_there != (*again != X::default()) {
                    return Err(format!("{what} {i} is held {again:?}, is it there? {is_there}"));
                }
            }
            Ok(())
        }
        compare("term", &edits.terms, &again.terms, |i| self.terms.find_node(Term::from_bits(i)).is_some())?;
        compare("text", &edits.texts, &again.texts, |i| self.terms.has_text(TextId(i)))?;
        compare("set of bounds", &edits.envs, &again.envs, |i| self.envs.find(EnvId(i)).is_some())?;
        for (table, known) in self.known.iter().enumerate() {
            let is_there = |i| known.find_answer(AnswerId(i)).is_some();
            compare("answer", &edits.answers[table], &again.answers[table], is_there)?;
        }
        self.check_reached(&again)?;
        self.terms.check_notes()?;
        self.envs.check_cuts()
    }
}

/// Answers that an edit may change.
#[derive(Default)]
pub struct Affected(Vec<Reader>);
impl Affected {
    pub fn join(&mut self, other: Affected) {
        self.0.extend(other.0);
    }
}

/// How somebody has read something.
#[derive(Clone, Copy)]
enum HasRead {
    Noted,
    /// The question itself, which is this goal, says so.
    ByGoal(Term),
}

fn is_same(old: &Found, new: &Found) -> bool {
    (old.verdict, old.by, old.value) == (new.verdict, new.by, new.value)
}

/// The entries of an answer in the index. What a goal about a trait implies stands there under the trait and its list.
fn index(terms: &Terms, table: usize, id: AnswerId, answer: &Answer, entries: &mut Vec<(Read, Reader)>) {
    let reader = Reader { table: table as u8, id, part: Part::Found };
    let is_listed = |read: &Read| !matches!(read.kind(), ReadKind::Blanket | ReadKind::Special);
    let implied = implied_by(terms, answer.goal).into_iter().flatten().filter(is_listed);
    let made = answer.made().into_iter().flat_map(|made| made.reads.iter().copied());
    entries.extend(implied.chain(made).map(|read| (read, reader)));
}
