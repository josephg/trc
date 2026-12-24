#![feature(specialization)]
#![allow(incomplete_features)]
trait A { fn a(&self); fn b(&self); }
default impl<T> A for T { fn a(&self) {} }
impl A for u8 {}
fn main() { 1u8.a(); }
