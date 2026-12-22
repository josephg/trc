// E0606
fn num(n: usize) { let _ = n; }
fn f<T: ?Sized>(a: *const str) -> *const T { a as *const T } fn main() { }
