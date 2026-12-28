//! Tables with something for each type: `ByType`, as long as `G::tys`, and `Column`, one small value that several
//! threads may ask for and write.
use crate::{
    memory::Lent,
    types::{Ty, LOCAL},
    util::VArr,
    zeroed::Zeroed,
};
use std::ops::Index;

/// A row for each type, all 0 at first. What has never been touched takes no memory.
pub struct Column<A: Zeroed>(Lent<A>);
impl<A: Zeroed> Column<A> {
    pub fn new(n: usize) -> Self {
        Column(Lent::new(n))
    }
}
impl<A: Zeroed> Index<Ty> for Column<A> {
    type Output = A;
    #[inline]
    fn index(&self, t: Ty) -> &A {
        &self.0[t.bits() as usize]
    }
}

/// A row for each type, for any `Ty` that is one: neither local nor with a pointer. It has room for all of them, so
/// nothing needs to be checked to read it.
pub struct ByType<T>(VArr<T, Ty>);
impl<T: Zeroed> ByType<T> {
    pub fn new() -> Self {
        ByType(VArr::new(LOCAL as usize))
    }
    /// See `VArr::lent`.
    pub fn lent() -> Self {
        ByType(VArr::lent(LOCAL as usize))
    }
    /// The same table, with all that is and will be in it.
    pub fn shared(&self) -> Self {
        ByType(self.0.shared())
    }
    /// The row of `t`, whether it is written yet or not. For what is no row it is some other one, and debug assertions
    /// tell.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn row(&self, t: Ty) -> &T {
        debug_assert!(t.is_row(), "no row of a table by type: {t:?}");
        self.0.row(t)
    }
}
impl<T> std::ops::Deref for ByType<T> {
    type Target = VArr<T, Ty>;
    fn deref(&self) -> &VArr<T, Ty> {
        &self.0
    }
}
impl<T: Zeroed> Index<Ty> for ByType<T> {
    type Output = T;
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    fn index(&self, t: Ty) -> &T {
        self.row(t)
    }
}
