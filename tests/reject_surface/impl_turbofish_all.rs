fn f<T: Copy>(x: T, g: impl Fn(T) -> T) -> T { g(g(x)) } fn main() { f::<u8, _>(1, |x| x + 1); }
