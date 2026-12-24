#![feature(specialization)]
#![allow(incomplete_features)]
trait A { fn a(&self); }
default impl<T> A for T { fn a(&self) { self.clone(); } }
fn main() {}
