//! Which of those that had the same number, one after the other.
#[cfg(any(debug_assertions, feature = "generations"))]
type Count = u32;
/// Nothing is stored, and all are equal.
#[cfg(not(any(debug_assertions, feature = "generations")))]
type Count = ();

/// A place in a table has a generation, and so has each number that was given out for it. When the place is emptied the
/// next generation begins, and an older number that somebody kept shows itself. In release builds it takes no room and
/// `check` does nothing, so the tables have to be right without it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Debug)]
pub struct Generation(Count);

impl Generation {
    /// Whether generations are told apart at all.
    pub const ARE_CHECKED: bool = size_of::<Count>() > 0;

    #[cfg(any(debug_assertions, feature = "generations"))]
    pub fn end(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }
    #[cfg(not(any(debug_assertions, feature = "generations")))]
    pub fn end(&mut self) {}

    /// `self`: that of the place. Panics if the number is of an older one.
    #[inline]
    #[track_caller]
    pub fn check(self, number: Generation) {
        assert!(self == number, "a number that means something else by now");
    }
}
