// E0050: the number of parameters differs from the trait
trait Tr {
    fn a(&self, n: i64) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self) -> i64 {
        1
    }
}
fn main() {}
