//! Which of those that had the same number, one after the other.
#[cfg(feature = "generations")]
type Count = u32;
/// Nothing is stored, and all are equal.
#[cfg(not(feature = "generations"))]
type Count = ();

/// A place in a table has a generation, and so has each number that was given out for it. When the place is emptied the
/// next generation begins, and an older number that somebody kept shows itself. Without the feature `generations` it takes no room and
/// `check` does nothing, so the tables have to be right without it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Debug)]
#[repr(transparent)]
pub struct Generation(Count);

impl Generation {
    /// Of a place that was never emptied.
    #[cfg(feature = "generations")]
    pub const FIRST: Generation = Generation(0);
    #[cfg(not(feature = "generations"))]
    pub const FIRST: Generation = Generation(());

    /// Whether generations are told apart at all.
    pub const ARE_CHECKED: bool = size_of::<Count>() > 0;

    #[cfg(feature = "generations")]
    pub fn end(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }
    #[cfg(not(feature = "generations"))]
    pub fn end(&mut self) {}

    /// `self`: that of the place. Panics if the number is of an older one.
    #[inline]
    #[track_caller]
    pub fn check(self, number: Generation) {
        assert!(self == number, "a number that means something else by now");
    }
}
