
 use std::ops::Deref; trait Fo { type As<'a> where Self: 'a; fn assoc(&mut self) -> Self::As<'_>; }
fn a() -> impl Deref<Target = impl Deref<Target = impl Fn()>> { if false { let f = a(); f(); } &&|| () }
fn c<T: Fo>(mut t: T) where for<'a> T::As<'a>: 'static { let x = t.assoc(); drop(t); drop(x); }
fn e<T: Fo>(mut t: T) where for<'a> T::As<'a>: 'static { let x = Some((t.assoc(), 1)); drop(t); drop(x); }
fn g() {} pub struct Bar<'a> { pub bar: &'a i32 } impl<'a> Bar<'a> { pub fn new(_b: &'a i32) -> impl Into<Self> { Bar { bar: &22 } } }
fn i() -> &'static &'static u8 { &&5 }
fn k<T: Fo>(mut t: T) where for<'a> <T::As<'a> as Id>::S: 'static { let x = t.assoc(); drop(t); drop(x); } trait Id { type S; } impl<T> Id for T { type S = T; }
fn main() {}
