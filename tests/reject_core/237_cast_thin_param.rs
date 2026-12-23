// E0607
fn num(n: usize) { let _ = n; }
fn f<T: ?Sized>(a: *const u8) -> *const T { a as *const T } fn main() { }
