//! Numbers of facts, questions, and what a fact has read, which is either.
use crate::slots::Number;
use derust_holding::{Generation, Holds};
use rustc_hash::FxHasher;
use std::{
    hash::{Hash, Hasher},
    num::NonZeroU32,
};

/// The number of a fact. It may mean another fact after a complete build, if this one was forgotten.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FactId {
    /// The slot, and one more.
    counted: NonZeroU32,
    generation: Generation,
}
impl FactId {
    /// Of 2^31 facts at most: see `Read`.
    pub(crate) fn new(Number { slot, generation }: Number) -> FactId {
        assert!(slot < QUESTION - 1, "too many facts");
        FactId { counted: NonZeroU32::MIN.saturating_add(slot), generation }
    }
    pub(crate) fn number(self) -> Number {
        Number { slot: self.hint().0, generation: self.generation }
    }
    pub(crate) fn hint(self) -> FactHint {
        FactHint(self.counted.get() - 1)
    }
}
/// A fact that may be gone since. Then it means whoever has the number now.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct FactHint(pub u32);

/// What the value of a fact holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held<S> {
    /// A fact that this one leads to: whom an instance calls. It is one that the roots keep, and it was not read.
    Fact(FactId),
    /// Something that the world counts.
    Shared(S),
}
impl<S> From<S> for Held<S> {
    fn from(shared: S) -> Self {
        Held::Shared(shared)
    }
}
impl<S> Holds<Held<S>> for FactId {
    fn each_held(&self, found: &mut dyn FnMut(Held<S>)) {
        found(Held::Fact(*self))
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
pub(crate) struct Read {
    bits: u32,
    /// Of a fact.
    generation: Generation,
}
impl Read {
    pub fn fact(self) -> Option<FactId> {
        let Read { bits, generation } = self;
        (bits & QUESTION == 0).then(|| FactId::new(Number { slot: bits, generation }))
    }
    pub fn hint(self) -> ReadHint {
        ReadHint(self.bits)
    }
}
/// The same without saying which of the facts that had the number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct ReadHint(u32);
impl ReadHint {
    /// A place in a table of 2^`bits`.
    pub fn place(self, bits: u32) -> usize {
        (self.0.wrapping_mul(0x9E37_79B9) >> (32 - bits)) as usize
    }
}
impl From<FactId> for Read {
    fn from(id: FactId) -> Read {
        Read { bits: id.hint().0, generation: id.generation }
    }
}
impl From<Question> for Read {
    fn from(question: Question) -> Read {
        Read { bits: question.0, generation: Generation::default() }
    }
}
