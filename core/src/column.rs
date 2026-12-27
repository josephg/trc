//! `Column`: one small value for each type, which several threads may ask for and write.
use crate::{types::Ty, util::rows, zeroed::Zeroed};
use std::ops::Index;

/// A row for each type, all 0 at first. What has never been touched takes no memory.
pub struct Column<A: 'static> {
    rows: &'static [A],
}
impl<A: Zeroed> Column<A> {
    pub fn new(n: usize) -> Self {
        Column { rows: rows(n) }
    }
}
impl<A> Index<Ty> for Column<A> {
    type Output = A;
    #[inline]
    fn index(&self, t: Ty) -> &A {
        &self.rows[t.bits() as usize]
    }
}
