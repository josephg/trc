#![feature(specialization)]
#![allow(incomplete_features)]
trait T { fn f(&self) {} fn g(&self); }
impl<X> T for X { default fn f(&self) {} default fn g(&self) {} }
impl<X: Copy> T for X { default fn g(&self) {} }
impl T for u8 { fn f(&self) {} }
fn main() {}
