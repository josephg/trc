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
    /// What a member of a cycle has read is lost, as its answer gets no number.
    CycleForgets,
    /// What is read for a remembered goal counts only for the first who asked.
    MemoryForgets,
    /// `{integer}: Trait` does not say that it looked at the impls for each integer type.
    IntegersForgotten,
    /// Two that ask the same thing in a row count as one, though the second works on something else.
    BeginningForgotten,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Trial(pub Option<Mistake>);

impl Trial {
    #[inline]
    pub(crate) fn has(self, mistake: Mistake) -> bool {
        cfg!(feature = "trial") && self.0 == Some(mistake)
    }
}
