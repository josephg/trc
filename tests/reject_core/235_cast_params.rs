// E0606
fn num(n: usize) { let _ = n; }
fn f<T: ?Sized, U: ?Sized>(a: *const T) -> *const U { a as *const U } fn main() { }
