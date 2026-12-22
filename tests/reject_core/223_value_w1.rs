// E0161
fn num(n: usize) { let _ = n; }
fn f(s: &str) { let x = [*s]; } fn main() { f("a"); }
