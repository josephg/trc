// error: explicit impls for the `Unsize` trait
#![feature(unsize)]
struct S; impl<T> std::marker::Unsize<T> for S {}
fn main() {}
