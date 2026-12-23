// E0658
#![feature(rustc_attrs)]
#![allow(internal_features)]
#[rustc_specialization_trait] trait S {}
impl S for u8 {}
fn main() {}
