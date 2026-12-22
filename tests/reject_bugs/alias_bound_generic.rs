struct S<T: Clone>(T); struct NoClone; type A<T> = S<T>; fn main() { let x: Option<A<NoClone>> = None; }
