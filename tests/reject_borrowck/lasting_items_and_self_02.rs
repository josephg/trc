// E0505

 use std::ops::Deref; trait Fo { type As<'a> where Self: 'a; fn assoc(&mut self) -> Self::As<'_>; }
fn f<T: Fo>(mut t: T) where for<'a> T::As<'a>: 'static { let x = (t.assoc(), &t); drop(t); drop(x); } //~ ERROR
fn main() {}
