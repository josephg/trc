trait B {}
trait C<X: B> {}
impl C<u8> for u8 {}
fn main() {}
