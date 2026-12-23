// E0606
fn num(n: usize) { let _ = n; }
struct P(str); trait A {} fn f(a: *const dyn A) -> *const P { a as *const P } fn main() { }
