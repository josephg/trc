trait Baz {} impl Baz for () {} impl<T> Baz for (T,) {}
trait Grault { type A; }
impl Grault for () { type A = (); }
impl<T: Grault> Grault for (T,) where Self::A: Baz { type A = (); }
fn main() { let _: <((),) as Grault>::A = (); }
