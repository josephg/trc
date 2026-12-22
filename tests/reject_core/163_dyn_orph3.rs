// E0321
fn num(n: usize) { let _ = n; }
trait A {} unsafe impl Send for dyn A {} fn main() {}
