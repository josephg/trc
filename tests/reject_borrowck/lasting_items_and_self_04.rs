// E0505

 use std::ops::Deref; trait Fo { type As<'a> where Self: 'a; fn assoc(&mut self) -> Self::As<'_>; }
fn l<T: Fo>(mut t: T) where for<'a> <T::As<'a> as Id>::S: Send { let x = t.assoc(); drop(t); drop(x); } trait Id { type S; } impl<T> Id for T { type S = T; } //~ ERROR
fn main() {}
