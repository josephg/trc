#![feature(specialization)]
#![allow(incomplete_features)]
#![feature(auto_traits)]
auto trait A {}
struct S;
default impl A for S {}
fn main() {}
