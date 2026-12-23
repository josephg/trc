#![feature(specialization)]
#![allow(incomplete_features)]
trait T { fn f(&self); }
trait A {} trait B {}
impl<X: A> T for X { default fn f(&self) {} }
impl<X: B> T for X { default fn f(&self) {} }
fn main() {}
