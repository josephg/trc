#![feature(specialization)]
#![allow(incomplete_features)]
trait T { fn f(&self); fn g(&self); }
impl<X> T for X { default fn f(&self) {} }
fn main() {}
