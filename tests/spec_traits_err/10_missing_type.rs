// E0046: an associated type is missing in the impl
trait Tr {
    type Out;
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
