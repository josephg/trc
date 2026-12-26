// E0621
pub trait Lend { type Item<'a> where Self: 'a; fn lend<'a>(&'a mut self) -> Self::Item<'a>; }
pub struct W<'x>(&'x mut [i64]); impl<'x> Lend for W<'x> { type Item<'a> = &'a mut [i64] where Self: 'a; fn lend<'a>(&'a mut self) -> &'a mut [i64] { &mut *self.0 } }
fn h<'a, T: Lend>(t: &'a mut T, u: &mut T) -> <T as Lend>::Item<'a> { u.lend() } //~ lifetime may not live long enough
fn main() {}
