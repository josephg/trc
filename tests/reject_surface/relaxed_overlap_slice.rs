// E0119: a slice is one of the types without a size that the first impl is for
trait T { fn f(&self); }
impl<X: ?Sized> T for X { fn f(&self) {} }
impl T for [u8] { fn f(&self) {} }
fn main() {}
