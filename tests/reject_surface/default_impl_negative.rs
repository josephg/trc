#![feature(specialization)]
#![allow(incomplete_features)]
#![feature(negative_impls)]
trait A {}
default impl !A for u8 {}
fn main() {}
