// E0207: a parameter of the impl appears neither in the trait nor in the self type
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl<T: Tr> Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
