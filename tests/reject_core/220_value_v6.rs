// E0277
fn num(n: usize) { let _ = n; }
struct F<T: ?Sized>(T); fn f(s: &str) { let x = &F(*s); } fn main() { f("a"); }
