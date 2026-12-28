//! What is known once for the whole project: answers to questions without inference variables.
use crate::{env::EnvId, shared::Shared, solve::Cand, term::*, world::*};
use rustc_hash::FxBuildHasher;
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicU64, Ordering::*};

/// Yes, no, not yet, or deeper than allowed. A question without variables that is "not yet" can never be settled.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum V {
    Yes,
    Maybe,
    Deep,
    No,
}
/// What an answer read, so that an edit can tell whether it still holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Read {
    Bucket(D, K),
    Blanket(D),
    Impl(ImplId),
    Fields(D),
    Hidden(D),
    Answer(u32),
}
/// What an answer says.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Found {
    pub v: V,
    pub by: Option<Cand>,
    /// the value of an associated type
    pub value: Option<T>,
    /// levels of nested questions
    pub height: u16,
}
#[derive(Debug)]
pub struct Answer {
    pub goal: T,
    pub env: EnvId,
    pub said: Found,
    /// for `Deep`: the levels that were allowed
    pub allowed: u16,
    pub reads: Box<[Read]>,
    pub lives: std::sync::OnceLock<Box<[crate::lives::Rule]>>,
}
impl Answer {
    pub fn new(goal: T, env: EnvId, said: Found, allowed: u16, reads: Box<[Read]>) -> Self {
        Answer { goal, env, said, allowed, reads, lives: Default::default() }
    }
}

/// The answers of one set of rules. The first answer to a goal is also noted in the goal itself, so that who has the
/// goal need not look for it: nearly all goals are asked under one set of bounds only.
pub struct Known {
    /// which of the tables this is
    me: u8,
    pub all: Arena<Answer>,
    ids: Shared,
    pub raced: AtomicU64,
}
impl Known {
    pub fn new(me: u8) -> Self {
        Known { me, all: Arena::new(), ids: Shared::new(), raced: AtomicU64::new(0) }
    }
    fn hash(g: T, e: EnvId) -> u64 {
        FxBuildHasher.hash_one((g, e))
    }
    /// Stands in a note if the answer is a yes that lies no deeper than `LOW`: then it need not be looked at.
    const YES: u64 = 1 << 60;
    pub const LOW: u16 = 64;
    /// The note in a goal: which table, under which bounds, and the answer.
    fn note(&self, e: EnvId, answer: u32) -> u64 {
        1 << 63 | (self.me as u64) << 61 | (e as u64) << 32 | answer as u64
    }
    fn note_of(&self, i: u32) -> u64 {
        let a = self.all.get(i);
        self.note(a.env, i)
            | if a.said.v == V::Yes && a.said.height <= Self::LOW {
                Self::YES
            } else {
                0
            }
    }
    /// The answer to a goal, if it is such a yes.
    #[inline]
    pub fn yes(&self, goal: &Node, e: EnvId) -> Option<u32> {
        let note = goal.known.load(Acquire);
        (note >> 32 == (self.note(e, 0) | Self::YES) >> 32).then_some(note as u32)
    }
    pub fn find(&self, goal: &Node, g: T, e: EnvId) -> Option<u32> {
        let note = goal.known.load(Acquire);
        if (note & !Self::YES) >> 32 == self.note(e, 0) >> 32 {
            return Some(note as u32);
        }
        if note == 0 {
            return None;
        }
        self.look(g, e)
    }
    fn look(&self, g: T, e: EnvId) -> Option<u32> {
        self.ids.find(Self::hash(g, e), |i| {
            let a = self.all.get(i);
            a.goal == g && a.env == e
        })
    }
    pub fn put(&self, goal: &Node, a: Answer) -> u32 {
        let (g, e, allowed) = (a.goal, a.env, a.allowed);
        let h = Self::hash(g, e);
        let mut a = Some(a);
        let (i, there) = self.ids.enter(
            h,
            |i| {
                let b = self.all.get(i);
                g == b.goal && e == b.env
            },
            || self.all.push(a.take().unwrap()),
        );
        let Some(a) = a.filter(|_| there) else {
            let _ = goal.known.compare_exchange(0, self.note_of(i), Release, Relaxed);
            return i;
        };
        // "too deep" gives way to an answer that was allowed to go deeper
        let old = self.all.get(i);
        if old.said.v != V::Deep || allowed <= old.allowed {
            self.raced.fetch_add(1, Relaxed);
            return i;
        }
        let new = self.all.push(a);
        self.ids.replace(h, i, new);
        let _ = goal
            .known
            .compare_exchange(self.note(e, i), self.note_of(new), Release, Relaxed);
        new
    }
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn each(&self, mut f: impl FnMut(u32, &Answer)) {
        self.ids.each(|i| f(i, self.all.get(i)))
    }
}
