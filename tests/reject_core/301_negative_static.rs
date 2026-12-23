// error: conflicting implementations
#![feature(negative_impls, with_negative_coherence)] trait Foo {} trait Bar {}  impl<T> !Foo for &'static T {} impl<T> Bar for T where T: Foo {} impl<T> Bar for &T {} fn main() {}
