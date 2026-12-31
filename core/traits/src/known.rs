//! What is known once for the whole project: answers to questions without inference variables.
use crate::tables::Held;
use crate::trial::{Mistake, Trial};
use crate::{
    arena::Arena, ids::*, lifetimes::Rule, reads::Read, shared::Entered, shared::SharedIds, solve::implied_by, term::*,
    terms::Terms,
};
use derust_holding::{holds, holds_nothing, Weak};
use rustc_hash::FxBuildHasher;
use std::{
    hash::BuildHasher,
    sync::{
        atomic::{
            AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        Mutex, OnceLock,
    },
};

/// Which of rustc's two solvers is followed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rules {
    /// The one that stable rustc uses for bodies.
    Old,
    /// The one that it uses to see whether impls overlap.
    New,
}

/// What may be seen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Check,
    /// For making code: looks through opaque types and `default` items.
    Code,
    /// Counts impls that others may add.
    Overlap,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Verdict {
    Yes,
    /// Not yet. A question without variables that is so can never be settled.
    Maybe,
    /// Deeper than allowed.
    TooDeep,
    No,
}

/// What a goal about a trait holds by.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    /// A bound in scope, by its place in the set that the goal was cut down to (`Asker::cut_env`).
    Env(u32),
    /// A bound that the declaration of an associated or opaque type has.
    Declared {
        place: u32,
        /// It is about the type itself, not about one that it is within.
        own: bool,
    },
    Impl(ImplId),
    BuiltIn,
    /// The type is a `dyn` type, and the trait is this one of its main trait and that one's supertraits.
    Object(u32),
}

/// What an answer says.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Found {
    pub verdict: Verdict,
    pub by: Option<Source>,
    /// That of an associated type. It is known as soon as the impl is chosen, so also with `Maybe`.
    pub value: Option<Term>,
    /// Levels of nested questions.
    pub height: u16,
}
holds! { impl<T: From<Held>> Holds<T> for struct Found { verdict, by, value, height } }
holds_nothing!(Verdict, Source);

/// The place of a question and its answer. The number belongs to the question: an edit may empty the place, and whoever
/// asks again fills the same one. So who holds the number need not hear of it.
#[derive(Debug)]
pub struct Answer {
    pub goal: Term,
    pub env: EnvId,
    made: OnceLock<Made>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Answer { goal, env, made } }

/// What came of a question, and what from.
#[derive(Debug)]
pub(crate) struct Made {
    pub found: Found,
    /// For `TooDeep`: the levels that were allowed.
    pub allowed: u16,
    /// Empty if nobody wanted them noted. Without those that the goal says itself, see `Answer::each_read`.
    pub reads: Box<[Read]>,
    /// `Read::late` is among them.
    pub is_late: bool,
    /// What it says about lifetimes, once somebody has asked. That is counted by itself: see `Held::Lifetimes`.
    pub lifetimes: Weak<OnceLock<Box<OfLifetimes>>>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Made { found, allowed, reads, is_late, lifetimes } }

/// What an answer says about lifetimes, and what that was made from.
#[derive(Debug)]
pub(crate) struct OfLifetimes {
    pub rules: Box<[Rule]>,
    /// `Read::late` is among what it was made from.
    pub is_late: bool,
    /// For the edits, which come next.
    #[allow(dead_code)]
    pub reads: Box<[Read]>,
}
holds! { impl<T: From<Held>> Holds<T> for struct OfLifetimes { rules, is_late, reads } }

impl Answer {
    pub(crate) fn new(goal: Term, env: EnvId, found: Found, allowed: u16, reads: Box<[Read]>) -> Self {
        let is_late = reads.contains(&Read::late());
        let made = Made { found, allowed, reads, is_late, lifetimes: Weak::default() };
        Answer { goal, env, made: OnceLock::from(made) }
    }
    /// `None`: an edit has emptied it, and nobody has asked since.
    #[inline]
    pub(crate) fn made(&self) -> Option<&Made> {
        self.made.get()
    }
    pub fn found(&self) -> Option<Found> {
        self.made.get().map(|made| made.found)
    }
    /// Whether it hangs on what is only known while bodies are made; or what it says about lifetimes does.
    pub fn is_late(&self, lifetimes: bool) -> bool {
        self.made.get().is_some_and(|made| match made.lifetimes.get() {
            Some(found) if lifetimes => found.is_late,
            _ => !lifetimes && made.is_late,
        })
    }
    /// Those that are noted: without what the goal says itself.
    pub fn noted_reads(&self) -> &[Read] {
        self.made.get().map_or(&[], |made| &made.reads)
    }
    /// All that it has read.
    pub fn each_read(&self, terms: &Terms) -> impl Iterator<Item = Read> + '_ {
        let implied = implied_by(terms, self.goal).into_iter().flatten();
        implied.chain(self.noted_reads().iter().copied())
    }
}

/// The answers under one set of rules. The first answer to a goal is also noted in the goal itself, so that who has the
/// goal need not look for it: nearly all goals are asked under one set of bounds only.
pub struct Known {
    which: u8,
    all: Arena<Answer>,
    ids: SharedIds,
    raced: AtomicU64,
    /// Those of which somebody has asked the lifetimes since `take_new` was called last.
    with_lifetimes: Mutex<Vec<AnswerId>>,
}

/// Where the answer to a goal is: in which table, under which bounds, and its number. 0: nowhere yet.
#[derive(Clone, Copy, PartialEq)]
struct Note(u64);

impl Note {
    const NONE: Note = Note(0);
    /// There may be answers, but their numbers are not here.
    const ELSEWHERE: Note = Note(1);
    /// Set if the answer is a yes that lies no deeper than `Known::LOW`: then it need not be looked at.
    const YES: u64 = 1 << 60;

    fn new(table: u8, env: EnvId, answer: u32) -> Self {
        Note(1 << 63 | u64::from(table) << 61 | u64::from(env.0) << 32 | u64::from(answer))
    }
    /// All but the answer.
    fn place(self) -> u32 {
        (self.0 >> 32) as u32
    }
    fn as_yes(self) -> Self {
        Note(self.0 | Self::YES)
    }
    fn without_yes(self) -> Self {
        Note(self.0 & !Self::YES)
    }
    fn answer(self) -> AnswerId {
        AnswerId(self.0 as u32)
    }
}

impl Known {
    /// How many tables a project has, one for each that `index` gives.
    pub const TABLES: usize = 4;
    /// How deep a yes may lie to be marked as such in the goal.
    pub(crate) const LOW: u16 = 64;

    /// The tables of a project, for `index`.
    pub fn tables() -> [Known; Self::TABLES] {
        std::array::from_fn(Self::table)
    }
    /// The one that `index` gives this number.
    pub fn table(index: usize) -> Known {
        Known {
            which: u8::try_from(index).expect("there are few of them"),
            all: Arena::new(1 << 8),
            ids: SharedIds::new(),
            raced: AtomicU64::new(0),
            with_lifetimes: Mutex::default(),
        }
    }
    /// Which of the tables has the answers for these rules. In code more is visible, so it has its own.
    /// `Mode::Overlap` has none: it counts impls that nobody has written, so its answers stay with the `Asker`, which
    /// only looks up lifetimes here after it has gone back to `Mode::Check`.
    pub fn index(rules: Rules, mode: Mode) -> usize {
        rules as usize + if mode == Mode::Code { 2 } else { 0 }
    }

    /// Which rules and mode a table is for.
    pub fn of_index(index: usize) -> (Rules, Mode) {
        let rules = if index % 2 == 0 { Rules::Old } else { Rules::New };
        (rules, if index < 2 { Mode::Check } else { Mode::Code })
    }

    fn hash(goal: Term, env: EnvId) -> u64 {
        FxBuildHasher.hash_one((goal, env))
    }
    fn note(&self, env: EnvId, answer: u32) -> Note {
        Note::new(self.which, env, answer)
    }
    fn note_of(&self, answer: u32) -> Note {
        let Answer { env, made, .. } = self.all.get(answer);
        let note = self.note(*env, answer);
        // Who uses a late one has to look at what it hangs on.
        let is_low =
            |made: &Made| made.found.verdict == Verdict::Yes && made.found.height <= Self::LOW && !made.is_late;
        if made.get().is_some_and(is_low) {
            note.as_yes()
        } else {
            note
        }
    }

    /// The answer to a goal, if it is a yes that is not deep.
    #[inline]
    pub(crate) fn yes(&self, notes: &Notes, goal: Term, env: EnvId) -> Option<AnswerId> {
        let note = Note(notes.note(goal).load(Acquire));
        (note.place() == self.note(env, 0).as_yes().place()).then(|| note.answer())
    }

    pub(crate) fn find(&self, notes: &Notes, goal: Term, env: EnvId) -> Option<AnswerId> {
        let note = Note(notes.note(goal).load(Acquire));
        if note.without_yes().place() == self.note(env, 0).place() {
            return Some(note.answer());
        }
        if note == Note::NONE {
            return None;
        }
        let same = |i| {
            let there = self.all.get(i);
            there.goal == goal && there.env == env
        };
        self.ids.find(Self::hash(goal, env), same).map(AnswerId)
    }

    pub fn get(&self, id: AnswerId) -> &Answer {
        self.all.get(id.0)
    }

    /// Enters an answer, unless another thread was quicker.
    pub(crate) fn put(&self, notes: &Notes, answer: Answer) -> AnswerId {
        let (goal, env) = (answer.goal, answer.env);
        let hash = Self::hash(goal, env);
        let mut answer = Some(answer);
        let same = |i| {
            let there = self.all.get(i);
            goal == there.goal && env == there.env
        };
        let entered = self.ids.enter(hash, same, || self.all.push(answer.take().expect("made once")));
        let there = match entered {
            Entered::New(i) => {
                self.note_in(notes, i);
                return AnswerId(i);
            }
            Entered::There(i) => i,
        };
        let made = answer.and_then(|answer| answer.made.into_inner());
        let old = self.all.get(there);
        let Err(made) = made.map_or(Ok(()), |made| old.made.set(made)) else {
            // An edit had emptied it.
            self.note_in(notes, there);
            return AnswerId(there);
        };
        // "Too deep" gives way to an answer that was allowed to go deeper.
        let is_better = |old: &Made| old.found.verdict == Verdict::TooDeep && made.allowed > old.allowed;
        if !old.made().is_some_and(is_better) {
            self.raced.fetch_add(1, Relaxed);
            return AnswerId(there);
        }
        let new = self.all.push(Answer { goal, env, made: OnceLock::from(made) });
        self.ids.replace(hash, there, new);
        let _ = notes
            .note(goal)
            .compare_exchange(self.note(env, there).0, self.note_of(new).0, Release, Relaxed);
        AnswerId(new)
    }
    /// Notes in a goal where its answer is, unless it has a note of another one: if it was asked before in another
    /// table or under other bounds, which is no harm.
    fn note_in(&self, notes: &Notes, answer: u32) {
        let Answer { goal, env, .. } = self.all.get(answer);
        let plain = self.note(*env, answer);
        for free in [Note::NONE, Note::ELSEWHERE, plain] {
            if notes
                .note(*goal)
                .compare_exchange(free.0, self.note_of(answer).0, Release, Relaxed)
                .is_ok()
            {
                return;
            }
        }
    }
    /// What an answer says about lifetimes, unless another thread was quicker.
    pub(crate) fn put_lifetimes(&self, id: AnswerId, found: OfLifetimes) {
        if let Some(made) = self.get(id).made() {
            if made.lifetimes.set(Box::new(found)).is_ok() {
                self.with_lifetimes.lock().unwrap().push(id);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// How often an answer was worked out twice, by two threads.
    pub fn raced(&self) -> u64 {
        self.raced.load(Relaxed)
    }
    pub fn each(&self, mut f: impl FnMut(AnswerId, &Answer)) {
        self.ids.each(|i| f(AnswerId(i), self.all.get(i)));
    }
}

// ---- giving answers up, see `tables.rs`
impl Known {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (AnswerId, &Answer)> {
        self.all.iter().map(|(i, answer)| (AnswerId(i), answer))
    }
    pub(crate) fn end(&self) -> u32 {
        self.all.len()
    }
    pub(crate) fn find_answer(&self, id: AnswerId) -> Option<&Answer> {
        self.all.find(id.0)
    }
    /// The numbers that are new, and those of which the lifetimes are.
    pub(crate) fn take_new(&mut self) -> (Vec<AnswerId>, Vec<AnswerId>) {
        let new = self.all.take_new().into_iter().map(AnswerId).collect();
        (new, std::mem::take(self.with_lifetimes.get_mut().unwrap()))
    }
    /// The question stays, its answer is taken out.
    pub(crate) fn empty(&mut self, notes: &Notes, id: AnswerId, trial: Trial) -> Option<Made> {
        let answer = self.all.get_mut(id.0);
        let (goal, env) = (answer.goal, answer.env);
        let made = answer.made.take()?;
        // Who has the goal must not take it for a yes any more.
        let note = Note(notes.note(goal).load(Relaxed));
        let plain = self.note(env, id.0);
        if note.without_yes() == plain && !trial.has(Mistake::YesStays) {
            notes.note(goal).store(plain.0, Relaxed);
        }
        Some(made)
    }
    /// As it was before it was emptied, if nobody has asked since.
    pub(crate) fn restore(&mut self, notes: &Notes, id: AnswerId, made: Made) {
        let answer = self.all.get(id.0);
        if answer.made.set(made).is_ok() {
            self.note_in(notes, id.0);
        }
    }
    pub(crate) fn restore_lifetimes(&mut self, id: AnswerId, found: Box<OfLifetimes>) {
        if let Some(made) = self.all.get(id.0).made() {
            let _ = made.lifetimes.set(found);
        }
    }
    pub(crate) fn take_lifetimes(&mut self, id: AnswerId) -> Option<Box<OfLifetimes>> {
        self.all.get_mut(id.0).made.get_mut()?.lifetimes.take()
    }
    /// Gives a question up that nobody holds. Its goal must still be there.
    pub(crate) fn take(&mut self, notes: &Notes, id: AnswerId, trial: Trial) -> Answer {
        let note = self.note(self.all.get(id.0).env, id.0);
        let answer = self.all.take(id.0);
        self.ids.remove(Self::hash(answer.goal, answer.env), id.0);
        let in_goal = notes.note(answer.goal);
        if Note(in_goal.load(Relaxed)).without_yes() == note && !trial.has(Mistake::AnswerNoteStays) {
            in_goal.store(Note::ELSEWHERE.0, Relaxed);
        }
        answer
    }
    pub(crate) fn is_crowded(&self) -> bool {
        self.all.is_crowded()
    }
    pub(crate) fn settle(&mut self, more: usize) {
        self.all.settle(more);
    }
}
