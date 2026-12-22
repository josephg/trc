struct S<const N: usize>; impl<const N: usize> S<N> { const K: usize = N; fn g() -> [u8; Self::K] { [0; Self::K] } } fn main() { }
