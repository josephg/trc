// E0277
fn num(n: usize) { let _ = n; }
struct X([u8]); fn f(s: &[u8]) { let x = &X(*s); } fn main() { f(&[1]); }
