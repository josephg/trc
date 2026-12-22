// E0437: the impl has an associated type that the trait has not
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    type Out = u8;
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
