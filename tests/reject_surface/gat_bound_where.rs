trait F { type O<T> where T: Copy; } struct N; struct A; impl F for A { type O<T> = T where T: Copy; } fn main() { let x: <A as F>::O<N>; }
