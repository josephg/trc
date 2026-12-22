// recursive type has infinite size, by way of an associated type
trait A { type O: ?Sized; }
impl A for () { type O = F<()>; }
struct F<T: A>(T::O);
fn main() { let x: F<()>; }
