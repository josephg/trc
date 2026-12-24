#![feature(specialization)]
#![allow(incomplete_features)]
trait A { fn a(&self); }
default impl<T> A for T { fn a(&self) {} }
fn main() { 1u8.a(); }
