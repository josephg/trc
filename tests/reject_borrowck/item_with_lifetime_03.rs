// E0499
pub trait Lend { type Item<'a> where Self: 'a; fn lend<'a>(&'a mut self) -> Self::Item<'a>; }
pub struct W<'x>(&'x mut [i64]); impl<'x> Lend for W<'x> { type Item<'a> = &'a mut [i64] where Self: 'a; fn lend<'a>(&'a mut self) -> &'a mut [i64] { &mut *self.0 } }
fn c<T: for<'a> Lend<Item<'a> = &'a mut [i64]>>(mut t: T) { let a = t.lend(); let b = t.lend(); drop(a); } //~ E0499
fn main() {}
