//! `Column`: one small value for each type or name, which several threads may ask for and write.
use crate::util::reserve;
use std::ops::Index;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8};

/// An atomic that is made of new memory as it is.
///
/// # Safety
/// All zero bytes must be a value of the type.
unsafe trait Zeroed {}
unsafe impl Zeroed for AtomicU8 {}
unsafe impl Zeroed for AtomicU32 {}
unsafe impl Zeroed for AtomicU64 {}

/// A row for each number from 0 on, all 0 at first. What has never been touched takes no memory.
pub struct Column<A: 'static> {
    rows: &'static [A],
}
#[allow(private_bounds)]
impl<A: Zeroed> Column<A> {
    pub fn new(rows: usize) -> Self {
        let p = reserve(rows * std::mem::size_of::<A>()) as *const A;
        // SAFETY: new memory of the system is all 0, begins at a page, and nobody else has it.
        Column { rows: unsafe { std::slice::from_raw_parts(p, rows) } }
    }
}
impl<A> Index<u32> for Column<A> {
    type Output = A;
    #[inline]
    fn index(&self, i: u32) -> &A {
        &self.rows[i as usize]
    }
}
