trait T { type A; } struct W<X>(X); impl<X> T for W<X> where W<W<X>>: T { type A = <W<W<X>> as T>::A; } fn main() { let x: <W<i32> as T>::A; }
