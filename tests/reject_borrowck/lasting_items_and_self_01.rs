// E0505

 use std::ops::Deref; trait Fo { type As<'a> where Self: 'a; fn assoc(&mut self) -> Self::As<'_>; }
fn d<T: Fo>(mut t: T) { let x = t.assoc(); drop(t); drop(x); } //~ ERROR
fn main() {}
