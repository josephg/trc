trait Iterate { type Ty: Valid; }
impl<T> Iterate for T where T: Check { type Ty = (); }
trait Check {} impl<T> Check for T where <T as Iterate>::Ty: Valid {}
trait Valid {} impl Valid for () {}
fn main() {}
