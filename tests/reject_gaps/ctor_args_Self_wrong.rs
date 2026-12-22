// rustc: error[E0109]: type arguments are not allowed on this type
enum Opt<T> { None, Some(T) } impl<T> Opt<T> { fn n() -> Self { Self::None::<T> } } fn main() { }
