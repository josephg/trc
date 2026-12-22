fn g<T: Default>() -> impl Sized { T::default() } fn main() { g(); }
