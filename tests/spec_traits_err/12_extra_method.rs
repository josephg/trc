// E0407: the impl has a method that the trait has not
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
    fn b(&self) -> i64 {
        2
    }
}
fn main() {}
