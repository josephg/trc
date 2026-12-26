// E0597

 use std::ops::Deref; trait Fo { type As<'a> where Self: 'a; fn assoc(&mut self) -> Self::As<'_>; }
fn h() {} pub struct Bar<'a> { pub bar: &'a i32 } impl<'a> Bar<'a> { pub fn new(_b: &'a i32) -> impl Into<Self> { Bar { bar: &22 } } } fn u() { let x = { let b = 22; Bar::new(&b).into() }; drop(x); } //~ ERROR
fn main() {}
