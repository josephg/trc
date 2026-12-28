//! Mistakes that can be planted, to see that the tests find them. Without the feature `trial` nothing of it is there.
use crate::reads::ReadKind;

/// A compiler that is handed out must refuse to be built with this: `const _: () =
/// assert!(!derust_traits::trial::IS_ON)`. The feature is on for all crates of one call of cargo if a test among them
/// wants it.
pub const IS_ON: bool = cfg!(feature = "trial");

#[cfg_attr(not(feature = "trial"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mistake {
    /// This kind of thing is not noted as read.
    NotNoted(ReadKind),
    /// What a goal says itself that it has read is not looked at.
    GoalsUnread,
    /// What a member of a cycle has read is lost, as its answer gets no number.
    CycleForgets,
    /// What is read for a remembered goal counts only for the first who asked.
    MemoryForgets,
    /// `{integer}: Trait` does not say that it looked at the impls for each integer type.
    IntegersForgotten,
    /// Two that ask the same thing in a row count as one, though the second works on something else.
    BeginningForgotten,
    /// Whoever has read this kind of thing does not hold it.
    NotHeld(ReadKind),
    /// Answers that were made after the first edit are not known to those after it.
    NewAnswersUnknown,
    /// For auto traits, too, only impls whose header fits a goal count for it.
    AutoTraitsAreCompared,
    /// Marks stay when a declaration changes.
    MarksStay,
    /// Marks go, but not the answers that relied on them.
    MarksUnread,
    /// Who uses an answer that hangs on what is behind an opaque type does not say that he hangs on it too.
    LateUntouched,
    /// An answer does not say so itself if only one that it uses hangs on such a thing.
    LateUnsaid,
    /// Answers that hang on what is behind an opaque type stay when that may change in the middle of a build.
    LateStays,
    /// Readers of an answer that nobody could give again are not told.
    MissingUntold,
    /// Only the answers that read the changed thing itself are emptied.
    ReadersNotEmptied,
    /// A type still names the reference to it that is gone.
    ReferenceStays,
    /// A set of bounds still names the one that it was cut down to and that is gone.
    CutStays,
    /// A goal still says yes after its answer was emptied.
    YesStays,
    /// A goal still names its answer, which is gone.
    AnswerNoteStays,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Trial(pub Option<Mistake>);

impl Trial {
    #[inline]
    pub(crate) fn has(self, mistake: Mistake) -> bool {
        cfg!(feature = "trial") && self.0 == Some(mistake)
    }
}
