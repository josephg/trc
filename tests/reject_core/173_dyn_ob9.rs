// E0277
fn num(n: usize) { let _ = n; }
trait A {} impl A for u8 {} fn f(a: dyn A) {} fn main() {}
