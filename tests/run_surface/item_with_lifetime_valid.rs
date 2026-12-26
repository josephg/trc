pub trait Lend { type Item<'a> where Self: 'a; fn lend<'a>(&'a mut self) -> Self::Item<'a>; }
pub struct W<'x>(&'x mut [i64]); impl<'x> Lend for W<'x> { type Item<'a> = &'a mut [i64] where Self: 'a; fn lend<'a>(&'a mut self) -> &'a mut [i64] { &mut *self.0 } }
fn d<T: Lend>(mut t: T) { let a = t.lend(); drop(a); let b = t.lend(); drop(b); }
fn e<T: for<'a> Lend<Item<'a> = &'a mut [i64]>>(mut t: T) -> i64 { let a = t.lend()[0]; let b = t.lend(); a + b[0] }
fn g<'a, T: Lend>(t: &'a mut T, u: &mut T) -> T::Item<'a> { t.lend() }
fn i<T: Lend>(t: &mut T, f: impl for<'a> Fn(T::Item<'a>)) { f(t.lend()); f(t.lend()); }
fn main() {}
