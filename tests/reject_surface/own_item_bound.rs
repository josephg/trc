// E0276: Self: Copy does not say that X is
trait T { type A: Copy where Self: Copy; }
impl<X> T for Vec1<X> { type A = Vec1<X> where X: Copy; }
#[derive(Clone, Copy)] struct Vec1<X>(X);
fn main() {}
