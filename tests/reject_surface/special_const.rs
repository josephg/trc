// E0119: an impl that is not const does not specialize a const one
#![feature(const_trait_impl, min_specialization, rustc_attrs)]
#![allow(internal_features)]
#[rustc_specialization_trait] const trait S {}
const trait A { fn a() -> u32; }
const impl<T> A for T { default fn a() -> u32 { 2 } }
impl<T: S> A for T { fn a() -> u32 { 3 } }
fn main() {}
