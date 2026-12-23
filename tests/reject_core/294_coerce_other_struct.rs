// E0377
#![feature(coerce_unsized)]
struct A<T>(T); struct B<T>(T); impl<T: std::ops::CoerceUnsized<U>, U> std::ops::CoerceUnsized<B<U>> for A<T> {}
fn main() {}
