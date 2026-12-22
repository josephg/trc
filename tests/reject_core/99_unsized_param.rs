// E0277
fn g<T>(t: &T) {}
fn f<T: ?Sized>(t: &T) { g(t) }
fn main() { }
