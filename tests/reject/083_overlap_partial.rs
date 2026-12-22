trait A {}
struct P<X, Y>(X, Y);
impl<X> A for P<X, u8> {}
impl<Y> A for P<u8, Y> {}
fn main() {}
