#![feature(specialization)]
#![allow(incomplete_features)]
trait A { fn a(&self); }
fn c<T: Copy>() {}
default impl<T> A for T { fn a(&self) { c::<T>(); } }
fn main() {}
