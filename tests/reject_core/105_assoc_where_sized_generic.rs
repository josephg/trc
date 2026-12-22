// E0277
trait D { type T: ?Sized; }
fn f<X: D>() where X::T: Sized {}
fn g<X: D>() { f::<X>(); }
fn main() {}
