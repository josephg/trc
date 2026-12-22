// E0277
fn num(n: usize) { let _ = n; }
struct F<T: ?Sized> { p: T } fn main() { let f = F { p: *"abc" }; }
