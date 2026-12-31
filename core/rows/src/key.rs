//! What a table is indexed by, and a key that may be missing.
use std::marker::PhantomData;

/// What a table is indexed by: its own type of key, so that no table is read with the number of something else, or
/// `usize` for those that have none yet. For fns that are about rows of any table, such as `shared::crate_of_row`.
pub trait Key: Copy {
    /// What a new row is told by.
    type New;
    fn new(row: usize) -> Self::New;
    fn row_of(new: Self::New) -> usize;
    /// The key of a row that is there.
    fn of_row(row: usize) -> Self;
    fn row(self) -> usize;
    /// What `of_row` makes the same key from: for a `Ty` that is more than its row, as it may be a pointer.
    #[inline(always)]
    fn word(self) -> usize {
        self.row()
    }
}
impl Key for usize {
    type New = u32;
    #[inline(always)]
    fn new(row: usize) -> u32 {
        row as u32
    }
    #[inline(always)]
    fn row_of(new: u32) -> usize {
        new as usize
    }
    #[inline(always)]
    fn of_row(row: usize) -> usize {
        row
    }
    #[inline(always)]
    fn row(self) -> usize {
        self
    }
}
/// A key in a row that may have none, in 4 bytes: 0, or the number of the row + 1. Whoever wants to know asks `get`.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Maybe<K> {
    /// The number of the row + 1, or 0.
    row: u32,
    of: PhantomData<K>,
}
impl<K: Key> Maybe<K> {
    pub const NONE: Self = Maybe { row: 0, of: PhantomData };
    /// For a number that has room for something else, too, at another time.
    #[inline(always)]
    pub fn bits(self) -> u32 {
        self.row
    }
    #[inline(always)]
    pub fn of_bits(bits: u32) -> Self {
        Maybe { row: bits, of: PhantomData }
    }
    #[inline(always)]
    pub fn get(self) -> Option<K> {
        (self.row != 0).then(|| K::of_row(self.row as usize - 1))
    }
    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.row != 0
    }
    #[inline(always)]
    pub fn is_none(self) -> bool {
        self.row == 0
    }
}
impl<K: Key> From<Option<K>> for Maybe<K> {
    #[inline(always)]
    fn from(x: Option<K>) -> Self {
        Maybe { row: x.map_or(0, |k| k.word() as u32 + 1), of: PhantomData }
    }
}
impl<K: Key> Default for Maybe<K> {
    fn default() -> Self {
        Self::NONE
    }
}
crate::zeroed! { Maybe<K> { row of } }

