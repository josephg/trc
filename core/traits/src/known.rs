//! What is known once for the whole project: answers to questions without inference variables.
use crate::{
    arena::Arena, ids::*, lifetimes::Rule, reads::Read, shared::Entered, shared::SharedIds, solve::implied_by, term::*,
    terms::Terms,
};
use rustc_hash::FxBuildHasher;
use std::{
    hash::BuildHasher,
    sync::{
        atomic::{
            AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        OnceLock,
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
    Env(u16),
    /// A bound that the declaration of an associated or opaque type has.
    Declared {
        place: u16,
        /// It is about the type itself, not about one that it is within.
        own: bool,
    },
    Impl(ImplId),
    BuiltIn,
    /// The type is a `dyn` type, and the trait is this one of its main trait and that one's supertraits.
    Object(u16),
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

#[derive(Debug)]
pub struct Answer {
    pub goal: Term,
    pub env: EnvId,
    pub found: Found,
    /// For `TooDeep`: the levels that were allowed.
    pub(crate) allowed: u16,
    /// Empty if nobody wanted them noted. Without those that the goal says itself, see `each_read`.
    pub reads: Box<[Read]>,
    /// What it says about lifetimes, once somebody has asked.
    pub(crate) lifetimes: OnceLock<Box<OfLifetimes>>,
}

/// What an answer says about lifetimes, and what that was made from.
#[derive(Debug)]
pub(crate) struct OfLifetimes {
    pub rules: Box<[Rule]>,
    /// For the edits, which come next.
    #[allow(dead_code)]
    pub reads: Box<[Read]>,
}

impl Answer {
    /// All that it has read.
    pub fn each_read(&self, terms: &Terms) -> impl Iterator<Item = Read> + '_ {
        implied_by(terms, self.goal)
            .into_iter()
            .flatten()
            .chain(self.reads.iter().copied())
    }
    pub(crate) fn new(goal: Term, env: EnvId, found: Found, allowed: u16, reads: Box<[Read]>) -> Self {
        Answer { goal, env, found, allowed, reads, lifetimes: OnceLock::new() }
    }
}

/// The answers under one set of rules. The first answer to a goal is also noted in the goal itself, so that who has the
/// goal need not look for it: nearly all goals are asked under one set of bounds only.
pub struct Known {
    which: u8,
    all: Arena<Answer>,
    ids: SharedIds,
    raced: AtomicU64,
}

/// Where the answer to a goal is: in which table, under which bounds, and its number. 0: nowhere yet.
#[derive(Clone, Copy, PartialEq)]
struct Note(u64);

impl Note {
    const NONE: Note = Note(0);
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
        std::array::from_fn(|i| Known {
            which: i as u8,
            all: Arena::new(),
            ids: SharedIds::new(),
            raced: AtomicU64::new(0),
        })
    }
    /// Which of the tables has the answers for these rules. In code more is visible, so it has its own.
    /// `Mode::Overlap` has none: it counts impls that nobody has written, so its answers stay with the `Asker`, which
    /// only looks up lifetimes here after it has gone back to `Mode::Check`.
    pub fn index(rules: Rules, mode: Mode) -> usize {
        rules as usize + if mode == Mode::Code { 2 } else { 0 }
    }

    fn hash(goal: Term, env: EnvId) -> u64 {
        FxBuildHasher.hash_one((goal, env))
    }
    fn note(&self, env: EnvId, answer: u32) -> Note {
        Note::new(self.which, env, answer)
    }
    fn note_of(&self, answer: u32) -> Note {
        let Answer { env, found, .. } = self.all.get(answer);
        let note = self.note(*env, answer);
        if found.verdict == Verdict::Yes && found.height <= Self::LOW {
            note.as_yes()
        } else {
            note
        }
    }

    /// The answer to a goal, if it is a yes that is not deep.
    #[inline]
    pub(crate) fn yes(&self, goal: &Node, env: EnvId) -> Option<AnswerId> {
        let note = Note(goal.note.load(Acquire));
        (note.place() == self.note(env, 0).as_yes().place()).then(|| note.answer())
    }

    pub(crate) fn find(&self, node: &Node, goal: Term, env: EnvId) -> Option<AnswerId> {
        let note = Note(node.note.load(Acquire));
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
    pub(crate) fn put(&self, node: &Node, answer: Answer) -> AnswerId {
        let (goal, env, allowed) = (answer.goal, answer.env, answer.allowed);
        let hash = Self::hash(goal, env);
        let mut answer = Some(answer);
        let same = |i| {
            let there = self.all.get(i);
            goal == there.goal && env == there.env
        };
        let entered = self.ids.enter(hash, same, || self.all.push(answer.take().expect("made once")));
        let there = match entered {
            Entered::New(i) => {
                // It fails if the goal was asked before in another table or under other bounds, which is no harm.
                let _ = node.note.compare_exchange(Note::NONE.0, self.note_of(i).0, Release, Relaxed);
                return AnswerId(i);
            }
            Entered::There(i) => i,
        };
        // "Too deep" gives way to an answer that was allowed to go deeper.
        let old = self.all.get(there);
        let is_better = old.found.verdict == Verdict::TooDeep && allowed > old.allowed;
        let Some(answer) = answer.filter(|_| is_better) else {
            self.raced.fetch_add(1, Relaxed);
            return AnswerId(there);
        };
        let new = self.all.push(answer);
        self.ids.replace(hash, there, new);
        let _ = node
            .note
            .compare_exchange(self.note(env, there).0, self.note_of(new).0, Release, Relaxed);
        AnswerId(new)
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
