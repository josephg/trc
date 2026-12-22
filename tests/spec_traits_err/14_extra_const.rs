// E0438: the impl has a const that the trait has not
trait Tr {}
struct S;
impl Tr for S {
    const N: u8 = 1;
}
fn main() {}
