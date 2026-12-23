// E0277: W<X> may have no size
trait T { type A where Self: Sized; }
struct W<X: ?Sized>(u8, X);
impl<X: ?Sized> T for W<X> { type A = u8; }
fn main() { }
