trait F { type O; } fn f<T: F>(x: T::O<u8>) {} fn main() {}
