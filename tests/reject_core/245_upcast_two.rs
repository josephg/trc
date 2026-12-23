// E0308
fn num(n: usize) { let _ = n; }
trait B<T> { } trait F: B<u8> + B<u16> {} fn f(x: &dyn F) { let y: &dyn B<_> = x; } fn main() { }
