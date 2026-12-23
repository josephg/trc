struct S<T: Clone>(T); struct N; type A = S<N>; static X: Option<A> = None; fn main() {}
