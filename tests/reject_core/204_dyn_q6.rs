// E0277
fn num(n: usize) { let _ = n; }
trait A { fn f(self: Self); } impl A for str { fn f(self: Self) {} } fn main() {}
