// E0277
struct S { a: u8, b: str } fn g<T>(t: &T) {} fn main() { let x: &S = loop {}; g(x); }
