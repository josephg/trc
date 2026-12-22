trait T {} struct W<X>(X); impl<X> T for W<X> where W<W<X>>: T {} fn n<X: T>() {} fn main() { n::<W<_>>(); }
