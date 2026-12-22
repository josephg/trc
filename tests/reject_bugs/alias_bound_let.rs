struct S<T: Clone>(T); struct NoClone; type A = S<NoClone>; fn main() { let s: A; }
