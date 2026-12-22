// E0277
trait D { type T: ?Sized; }
fn g<T>(t: &T) {}
fn f<X: D>(x: &X::T) { g(x) }
fn main() {}
