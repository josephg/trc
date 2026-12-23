#![feature(auto_traits, negative_impls, specialization)]
#![allow(incomplete_features)]
auto trait T {}
impl<X> T for X {}
impl !T for u8 {}
fn main() {}
