//! Numbers of facts, questions, and what a fact has read, which is either.
use rustc_hash::FxHasher;
use std::{
    hash::{Hash, Hasher},
    num::NonZeroU32,
};

/// The number of a fact. It may mean another fact after a complete build, if this one was forgotten.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FactId(NonZeroU32);
impl FactId {
    /// Of 2^31 facts at most: see `Read`.
    pub(crate) fn new(slot: u32) -> FactId {
        assert!(slot < QUESTION - 1, "too many facts");
        FactId(NonZeroU32::MIN.saturating_add(slot))
    }
    pub(crate) fn slot(self) -> u32 {
        self.0.get() - 1
    }
}

const QUESTION: u32 = 1 << 31;

/// A question to the world, as a hash. Two that collide cost a needless look, and never a wrong answer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Question(u32);
impl Question {
    /// `what` has to name the kind of question too: an enum, or a tuple that begins with a number for it.
    pub fn new(what: impl Hash) -> Question {
        let mut hasher = FxHasher::default();
        what.hash(&mut hasher);
        Question((hasher.finish() >> 32) as u32 | QUESTION)
    }
}

/// Something that a fact has read, in four bytes, as there are several for each fact.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Read(u32);
impl Read {
    pub fn fact(self) -> Option<FactId> {
        (self.0 & QUESTION == 0).then(|| FactId::new(self.0))
    }
    /// A place in a table of 2^`bits`.
    pub fn place(self, bits: u32) -> usize {
        (self.0.wrapping_mul(0x9E37_79B9) >> (32 - bits)) as usize
    }
}
impl From<FactId> for Read {
    fn from(id: FactId) -> Read {
        Read(id.slot())
    }
}
impl From<Question> for Read {
    fn from(question: Question) -> Read {
        Read(question.0)
    }
}
