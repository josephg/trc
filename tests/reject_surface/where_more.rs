trait K { fn only() -> u8; } impl<T> K for [T] { fn only() -> u8 where Self: Sized { 3 } } fn main() {}
