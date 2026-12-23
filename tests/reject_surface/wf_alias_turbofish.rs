struct S<T: Clone>(T); struct N; type A = S<N>; fn f() { let x = None::<A>; } fn main() {}
