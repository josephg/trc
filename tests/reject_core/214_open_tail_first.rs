// E0277
fn num(n: usize) { let _ = n; }
struct B<T: ?Sized>(u8, T); struct A<T: ?Sized> { b: B<T>, c: u8 } fn main() {}
