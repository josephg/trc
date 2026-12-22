// E0277
#![feature(negative_impls, auto_traits)]
auto trait A {}
impl<T> !A for [T] {}
fn f<T: ?Sized + A>() {}
fn main() { f::<str>(); }
