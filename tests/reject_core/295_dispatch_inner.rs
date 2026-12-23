// E0277: a reference to a reference does not become wide.
#![feature(unsize, dispatch_from_dyn)]
struct A<'a, T: ?Sized>(&'a &'a T); impl<'a, T: ?Sized + std::marker::Unsize<U>, U: ?Sized> std::ops::DispatchFromDyn<A<'a, U>> for A<'a, T> {}
fn main() {}
