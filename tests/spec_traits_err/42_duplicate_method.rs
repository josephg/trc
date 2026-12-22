// E0201: the impl has a method twice
trait Tr {
    fn a(&self) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
    fn a(&self) -> i64 {
        2
    }
}
fn main() {}
