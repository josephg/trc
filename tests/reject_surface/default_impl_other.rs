#![feature(specialization)]
#![allow(incomplete_features)]
trait A { fn a(&self); }
default impl A for u8 { fn a(&self) {} }
impl A for u16 {}
fn main() { 1u16.a(); }
