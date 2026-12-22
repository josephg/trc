// E0053: a parameter has another type than in the trait
trait Tr {
    fn a(&self, n: i64) -> i64;
}
struct S;
impl Tr for S {
    fn a(&self, n: i32) -> i64 {
        1
    }
}
fn main() {}
