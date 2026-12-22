trait F { type O<T>; } fn f<X: F>(x: X::O<u8>) -> u8 { x.clone(); 1 } fn main() {}
