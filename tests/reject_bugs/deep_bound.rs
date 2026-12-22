trait T {} struct W<X>(X); impl<X> T for X where W<X>: T {} fn n<X: T>() {} fn main() { n::<i32>(); }
