struct S<T: Clone> { a: T } struct NoClone; type A = S<NoClone>; fn main() { let s = A { a: NoClone }; }
