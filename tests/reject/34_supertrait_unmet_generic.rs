trait B {}
trait A: B {}
struct S<T>(T);
impl<T: B> B for S<T> {}
impl<T> A for S<T> {}
fn main() {}
