// E0276: that W<X> has a size does not say it of X
trait T { type A where Self: Sized; }
struct W<X: ?Sized>(u8, X);
impl<X: ?Sized> T for W<X> { type A = u8 where X: Sized; }
fn main() { }
