// E0053: the result has another type than in the trait
trait Tr {
    fn a(&self) -> Self;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
