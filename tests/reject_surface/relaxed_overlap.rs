// E0119: a str is one of the types without a size that the first impl is for
trait T { fn f(&self); }
impl<X: ?Sized> T for X { fn f(&self) {} }
impl T for str { fn f(&self) {} }
fn main() {}
