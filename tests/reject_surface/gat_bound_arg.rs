trait F { type O<T: Copy>; } struct N; struct A; impl F for A { type O<T: Copy> = T; } fn main() { let x: <A as F>::O<N>; }
