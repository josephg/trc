// E0277
struct S { a: u8, b: str } fn main() { let s: &S = loop {}; let y = *s; }
