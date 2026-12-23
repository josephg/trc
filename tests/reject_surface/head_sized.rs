// E0277: the size for values of type `X` cannot be known
// The types in the head of an impl have to be well formed: `P` wants a type with a size, and a bound on `P<X>` does not say that `X` has one.
struct P<X>(X);
trait T {}
impl<X: ?Sized> T for P<X> where P<X>: Sized {}
fn main() {}
