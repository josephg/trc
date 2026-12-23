// E0276: the trait does not ask for that
trait T { type A; }
impl<X: ?Sized> T for X { type A = u8 where X: Sized; }
fn main() { }
