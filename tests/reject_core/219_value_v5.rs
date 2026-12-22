// E0277
fn num(n: usize) { let _ = n; }
struct X { a: u8, b: str } fn f(s: &str) { let x = &X { a: 1, b: *s }; } fn main() { f("a"); }
