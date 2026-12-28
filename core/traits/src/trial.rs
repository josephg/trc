//! Mistakes that can be planted, to see that the tests find them. Without the feature `trial` nothing of it is there.
use crate::reads::ReadKind;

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
