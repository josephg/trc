#![recursion_limit = "6"] struct A<T>(T); fn s<T: Send>(_: T) {} fn main() { s(A(A(A(A(A(A(A(A(A(1u8)))))))))); }
