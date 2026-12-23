struct S<T: Clone> { a: T } struct N; type A = S<N>; fn f() { let s = A { a: N }; } fn main() {}
