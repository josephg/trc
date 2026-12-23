#![feature(specialization)]
#![allow(incomplete_features)]
trait T { fn f(&self) {} }
impl<X> T for X { fn f(&self) {} }
impl T for u8 { fn f(&self) {} }
fn main() {}
