// E0046: a required method is missing in the impl
trait Tr {
    fn a(&self) -> i64;
    fn b(&self) -> i64;
    fn c(&self) -> i64 {
        3
    }
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
