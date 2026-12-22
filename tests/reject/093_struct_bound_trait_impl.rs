trait B {}
struct W<T: B>(T);
trait C {}
impl<T> C for W<T> {}
fn main() {}
