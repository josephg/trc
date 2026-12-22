trait A {}
trait B {}
trait C {}
impl<T: B> A for T {}
impl<T: C> A for T {}
fn main() {}
