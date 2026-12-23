// error: conflicting implementations
#![feature(negative_impls, with_negative_coherence)] trait Foo {} trait Bar {}  impl<T: 'static> !Foo for Box<T> {} impl<T> Bar for T where T: Foo {} impl<T> Bar for Box<T> {} fn main() {}
