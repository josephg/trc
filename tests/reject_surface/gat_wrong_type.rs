trait F { type O<T>; fn m<T>(t: T) -> Self::O<T>; } struct V<T>(T); struct A; impl F for A { type O<T> = V<T>; fn m<T>(t: T) -> V<T> { V(t) } } fn main() { let x: <A as F>::O<u8> = V('a'); }
