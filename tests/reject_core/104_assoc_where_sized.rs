// E0277
trait D { type T: ?Sized; }
impl D for u8 { type T = str; }
fn f<X: D>() where X::T: Sized {}
fn main() { f::<u8>(); }
