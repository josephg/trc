// E0277
fn num(n: usize) { let _ = n; }
fn f(s: &str) { let x = &(1, *s); } fn main() { f("a"); }
